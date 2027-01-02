#!/usr/bin/env bash
#
# Start the backend on a development PC. On the production server use start-server.sh, which never
# rebuilds source code and never makes a test copy. The database lives in the Docker volume "sudattas-mysql-data" and is
# left as it is; a backup is taken first, and nothing starts if that backup fails.
# 1) Back up the current DB
# 2) Remove existing sudattas* containers (not the data volume) and start MySQL, Redis, ntfy
# 3) DB mode:
#    - --preserve-data (default): keep the current data. A MySQL container from before the
#      volume existed has its data moved into the volume, once.
#    - --restore-latest: replace the data with the newest file in database/db-backups/, or finish
#      the restore that was interrupted last time
#    - --fresh: replace the data with an empty database/sql_dump/01_schema.sql
# 4) Apply forward migrations, regenerate SeaORM entities
# 5) Start Core Operations + GraphQL (skipped with --orm)
#
# Usage (from backend/):
#   ./start-dev.sh
#   ./start-dev.sh --preserve-data
#   ./start-dev.sh --restore-latest
#   ./start-dev.sh --fresh
#   ./start-dev.sh --orm
#   ./start-dev.sh --fresh --orm

set -e
BACKEND_ROOT="$(cd "$(dirname "$0")" && pwd)"
ENV_FILE="$BACKEND_ROOT/.env"
SCHEMA_FILE="$BACKEND_ROOT/database/sql_dump/01_schema.sql"
DB_CONTAINER_NAME="sudattas-mysql"
DB_VOLUME_NAME="sudattas-mysql-data"
BACKUP_DIR="$BACKEND_ROOT/database/db-backups"
# Names the dump still to be restored, so an interrupted restore is finished by the next start.
PENDING_FILE="$BACKUP_DIR/.restore-pending"
DB_MODE="preserve-data"
ORM_ONLY=false

# docker compose prefers a variable of this shell to the one in .env, and a test script or another
# project may have left some. So forget every setting that docker-compose.yml reads.
for name in $(grep -oE '^ +[A-Z][A-Z0-9_]*:[[:space:]]*$|\$\{[A-Z][A-Z0-9_]*' "$BACKEND_ROOT/docker-compose.yml" |
  tr -cd 'A-Z0-9_\n'); do
  unset "$name"
done

while [[ $# -gt 0 ]]; do
  case "$1" in
    --fresh)
      DB_MODE="fresh"
      shift
      ;;
    --preserve-data)
      DB_MODE="preserve-data"
      shift
      ;;
    --restore-latest)
      DB_MODE="restore-latest"
      shift
      ;;
    --orm)
      ORM_ONLY=true
      shift
      ;;
    *)
      echo "Unknown option: $1" >&2
      echo "Usage: ./start-dev.sh [--fresh|--preserve-data|--restore-latest] [--orm]" >&2
      exit 1
      ;;
  esac
done

read_db_credentials() {
  if [[ ! -f "$ENV_FILE" ]]; then
    echo "ERROR: .env not found. Cannot resolve DATABASE_URL." >&2
    exit 1
  fi
  local database_line url
  database_line="$(grep -E '^[[:space:]]*DATABASE_URL=' "$ENV_FILE" | head -1)"
  if [[ -z "$database_line" ]]; then
    echo "ERROR: DATABASE_URL not found in .env." >&2
    exit 1
  fi
  url="${database_line#*=}"
  url="${url//[[:space:]]/}"
  if [[ ! "$url" =~ ^mysql://([^:]+):([^@]+)@[^/]+/([^?]+) ]]; then
    echo "ERROR: DATABASE_URL format not recognized." >&2
    exit 1
  fi
  DB_USER="${BASH_REMATCH[1]}"
  DB_PASSWORD="${BASH_REMATCH[2]}"
}

wait_for_mysql() {
  local max_attempts=45 attempt=0 answer
  echo "Waiting for MySQL to accept connections..."
  while [[ $attempt -lt $max_attempts ]]; do
    attempt=$((attempt + 1))
    if answer="$(docker exec -e MYSQL_PWD="$DB_PASSWORD" "$DB_CONTAINER_NAME" \
      sh -c "mysql -h127.0.0.1 -u$DB_USER -e 'select 1'" 2>&1)"; then
      return 0
    fi
    if [[ "$answer" == *"Access denied"* ]]; then
      echo "ERROR: MySQL refused the password in DATABASE_URL. The database keeps its old password" >&2
      echo "when .env changes. Put the old one back in .env, or change it inside MySQL first:" >&2
      echo "see docs/SECRETS_ROTATION.md. Never run 'docker compose down -v': it deletes the data." >&2
      return 1
    fi
    sleep 2
  done
  echo "ERROR: MySQL did not become ready in time." >&2
  return 1
}

load_fresh_schema() {
  if [[ ! -f "$SCHEMA_FILE" ]]; then
    echo "ERROR: schema file not found: $SCHEMA_FILE" >&2
    exit 1
  fi
  read_db_credentials
  echo "Loading fresh schema from 01_schema.sql..."
  docker cp "$SCHEMA_FILE" "${DB_CONTAINER_NAME}:/tmp/01_schema.sql"
  docker exec -e MYSQL_PWD="$DB_PASSWORD" "$DB_CONTAINER_NAME" \
    sh -c "mysql -h127.0.0.1 -u$DB_USER -e 'DROP DATABASE IF EXISTS SUDATTAS' && mysql -h127.0.0.1 -u$DB_USER < /tmp/01_schema.sql"
  echo "Fresh schema loaded."
}

# Clone SUDATTAS into SUDATTAS_CLONED for integration tests (TEST_DATABASE_URL), without its
# customers, unsent emails, and waiting bookings and refunds.
make_test_copy() {
  docker cp "$BACKEND_ROOT/database/anonymise_test_copy.sql" "$DB_CONTAINER_NAME:/tmp/anonymise_test_copy.sql" &&
    docker exec -i -e MYSQL_PWD="$DB_PASSWORD" "$DB_CONTAINER_NAME" sh -c \
      "set -o pipefail; mysql -u$DB_USER -e 'DROP DATABASE IF EXISTS SUDATTAS_CLONED; CREATE DATABASE SUDATTAS_CLONED;' && mysqldump --set-gtid-purged=OFF -u$DB_USER SUDATTAS | mysql -u$DB_USER SUDATTAS_CLONED" &&
    docker exec -e MYSQL_PWD="$DB_PASSWORD" "$DB_CONTAINER_NAME" sh -c \
      "mysql -u$DB_USER SUDATTAS_CLONED < /tmp/anonymise_test_copy.sql"
}

compose() {
  # Without APP_ENV the services check their settings as on the live server.
  if ! grep -qE '^[[:space:]]*APP_ENV=' "$ENV_FILE"; then
    local -x APP_ENV=development
  fi
  if docker compose version &>/dev/null; then
    (cd "$BACKEND_ROOT" && docker compose "$@")
  else
    (cd "$BACKEND_ROOT" && docker-compose "$@")
  fi
}

db_container_exists() {
  docker ps -a --format '{{.Names}}' | grep -qx "$DB_CONTAINER_NAME"
}

db_volume_exists() {
  docker volume inspect "$DB_VOLUME_NAME" &>/dev/null
}

container_uses_volume() {
  docker inspect --format '{{range .Mounts}}{{.Destination}}={{.Name}};{{end}}' "$DB_CONTAINER_NAME" |
    grep -q "/var/lib/mysql=$DB_VOLUME_NAME;"
}

if ! docker ps >/dev/null; then
  echo "ERROR: Docker is not running." >&2
  exit 1
fi
mkdir -p "$BACKUP_DIR"
read_db_credentials

LATEST_BACKUP="$(ls -t "$BACKUP_DIR"/db-backup-*.sql 2>/dev/null | head -1 || true)"
RESTORE_FILE=""

if db_container_exists && db_volume_exists && ! container_uses_volume; then
  echo "ERROR: There are two databases: one in the container '$DB_CONTAINER_NAME' and one in the" >&2
  echo "Docker volume '$DB_VOLUME_NAME'. Nothing was changed. To keep both safe:" >&2
  echo "  1. docker start $DB_CONTAINER_NAME, then ./backup-db.sh (saves the container's data)" >&2
  echo "  2. docker rm -f $DB_CONTAINER_NAME" >&2
  echo "  3. ./start-dev.sh to use the volume's data, or" >&2
  echo "     ./start-dev.sh --restore-latest to use the container's data" >&2
  exit 1
fi

# 1) Back up the current database
if [[ -f "$PENDING_FILE" && "$DB_MODE" != "fresh" ]]; then
  RESTORE_FILE="$BACKUP_DIR/$(cat "$PENDING_FILE")"
  echo "The last restore did not finish. Restoring $RESTORE_FILE again."
elif db_container_exists || db_volume_exists; then
  if db_container_exists; then
    docker start "$DB_CONTAINER_NAME" >/dev/null
  else
    compose up -d mysql
  fi
  wait_for_mysql
  BACKUP_FILE="$BACKUP_DIR/db-backup-$(date +%Y%m%d-%H%M%S).sql"
  if ! bash "$BACKEND_ROOT/backup-db.sh" "$BACKUP_FILE"; then
    echo "ERROR: Backup failed, so nothing was changed." >&2
    exit 1
  fi
  # A container from before the named volume existed takes its data with it when removed.
  if [[ "$DB_MODE" == "preserve-data" ]] && ! container_uses_volume; then
    echo "Moving the database into the Docker volume '$DB_VOLUME_NAME'..."
    RESTORE_FILE="$BACKUP_FILE"
  fi
elif [[ "$DB_MODE" == "preserve-data" && -n "$LATEST_BACKUP" ]]; then
  echo "ERROR: There is no database, but there are backups. The newest is:" >&2
  echo "  $LATEST_BACKUP" >&2
  echo "Anything saved after it would be missing. Run again with --restore-latest to use it," >&2
  echo "or with --fresh to start with an empty shop." >&2
  exit 1
fi

if [[ "$DB_MODE" == "restore-latest" && -z "$RESTORE_FILE" ]]; then
  if [[ -z "$LATEST_BACKUP" ]]; then
    echo "ERROR: No db-backup-*.sql files in '$BACKUP_DIR'." >&2
    exit 1
  fi
  RESTORE_FILE="$LATEST_BACKUP"
fi
if [[ -n "$RESTORE_FILE" ]]; then
  basename "$RESTORE_FILE" > "$PENDING_FILE"
fi

# 2) Replace the containers; the data stays in the volume
echo "Stopping existing sudattas containers..."
CONTAINERS="$(docker ps -a --format '{{.Names}}' | grep -E '^sudattas' || true)"
if [[ -n "$CONTAINERS" ]]; then
  for c in $CONTAINERS; do docker rm -f "$c" >/dev/null; done
  echo "Removed: $CONTAINERS"
else
  echo "No existing sudattas containers found."
fi

if [[ "$DB_MODE" == "fresh" ]]; then
  rm -f "$PENDING_FILE"
  if db_volume_exists; then docker volume rm "$DB_VOLUME_NAME" >/dev/null; fi
fi

echo "Starting database dependencies (MySQL, Redis)..."
compose up -d mysql redis ntfy || { echo "Docker Compose (mysql/redis/ntfy) failed." >&2; exit 1; }
wait_for_mysql

# 3) DB mode
if [[ "$DB_MODE" == "fresh" ]]; then
  load_fresh_schema
elif [[ -n "$RESTORE_FILE" ]]; then
  if ! bash "$BACKEND_ROOT/restore-db.sh" "$RESTORE_FILE"; then
    echo "ERROR: Restore failed. The data is safe in $RESTORE_FILE; run this script again to retry." >&2
    exit 1
  fi
fi

echo "Applying forward DB migrations..."
bash "$BACKEND_ROOT/apply-db-migrations.sh"

echo "Validating required DB schema..."
ASSERT_SCHEMA_SCRIPT="$BACKEND_ROOT/assert-required-schema.sh"
if [[ ! -f "$ASSERT_SCHEMA_SCRIPT" ]]; then
  echo "Required schema validator not found: $ASSERT_SCHEMA_SCRIPT" >&2
  exit 1
fi
bash "$ASSERT_SCHEMA_SCRIPT"

# 4) Regenerate SeaORM entities from current DB schema
echo "Regenerating SeaORM entities..."
ENTITY_GENERATE_SCRIPT="$BACKEND_ROOT/core_db_entities/src/entity/generate.sh"
if [[ ! -f "$ENTITY_GENERATE_SCRIPT" ]]; then
  echo "Entity generation script not found: $ENTITY_GENERATE_SCRIPT"
else
  (
    cd "$(dirname "$ENTITY_GENERATE_SCRIPT")"
    sh "$ENTITY_GENERATE_SCRIPT"
  ) || { echo "Entity regeneration failed." >&2; exit 1; }
fi

# 5) Build and start app services after DB + entities are ready (optional)
if [[ "$ORM_ONLY" == "true" ]]; then
  echo "ORM-only mode (--orm): skipping Core Operations and GraphQL."
else
  echo "Building and starting app services (Core Operations, GraphQL)..."
  compose up -d --build core_operations graphql caddy || { echo "Docker Compose (core services) failed." >&2; exit 1; }
fi

# The shop is up by now, so nothing here may stop the script.
if grep -qiE '^[[:space:]]*APP_ENV="?production' "$ENV_FILE"; then
  echo "Production server: not making a test copy of the database."
elif ! make_test_copy; then
  echo "WARNING: could not make the test copy SUDATTAS_CLONED. Removing it; the tests will not run." >&2
  docker exec -e MYSQL_PWD="$DB_PASSWORD" "$DB_CONTAINER_NAME" sh -c \
    "mysql -u$DB_USER -e 'DROP DATABASE IF EXISTS SUDATTAS_CLONED'" ||
    echo "WARNING: could not remove SUDATTAS_CLONED. It may hold real customer data." >&2
fi

# Keep only the latest 50 DB dumps under database/db-backups
echo "Pruning old DB backups (keeping latest 50)..."
BACKUP_PRUNE_DIR="$BACKUP_DIR"
if [[ -d "$BACKUP_PRUNE_DIR" ]]; then
  _i=0
  while IFS= read -r f; do
    [[ -f "$f" ]] || continue
    _i=$((_i + 1))
    if ((_i > 50)); then
      rm -f "$f"
      echo "  Removed: $(basename "$f")"
    fi
  done < <(ls -t "$BACKUP_PRUNE_DIR"/db-backup-*.sql 2>/dev/null)
fi

echo ""
if [[ "$ORM_ONLY" == "true" ]]; then
  echo "Done (ORM-only). MySQL + Redis are running; SeaORM entities were regenerated."
  echo "  MySQL (3306), Redis (6379) — Core Operations / GraphQL were not started."
else
  echo "Done. All services running in Docker:"
  echo "  MySQL (3306), Redis (6379), ntfy (8090), Core Operations (50051), GraphQL (8080), Caddy (8000)"
fi
echo "  DB mode: $DB_MODE"
echo "  SeaORM entities refreshed from current DB schema"
echo "  Stop with: docker compose down  (keeps the data; never add -v, which deletes it)"
