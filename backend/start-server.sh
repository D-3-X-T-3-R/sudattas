#!/usr/bin/env bash
#
# Install or update the shop on the production server. Run it once for the first install, and again
# after every `git pull`. It needs Docker and nothing else. On a development PC use start-dev.sh.
# See docs/SERVER_SETUP.md.
#
# 1) Build the new version while the old one keeps running
# 2) Start MySQL, Redis and ntfy if they are not running, and back up the database
# 3) Apply the migrations and set up the site's database account
# 4) Switch to the new version and wait until it is healthy
#
# If a step before 4 fails, the old version is still running.
#
# Usage (from backend/): ./start-server.sh

set -euo pipefail
BACKEND_ROOT="$(cd "$(dirname "$0")" && pwd)"
ENV_FILE="$BACKEND_ROOT/.env"
BACKUP_DIR="$BACKEND_ROOT/database/db-backups"
DB_CONTAINER_NAME="sudattas-mysql"
DB_VOLUME_NAME="sudattas-mysql-data"

# docker compose prefers a variable of this shell to the one in .env, and a test script or another
# project may have left some. So forget every setting that docker-compose.yml reads.
for name in $(grep -oE '^ +[A-Z][A-Z0-9_]*:[[:space:]]*$|\$\{[A-Z][A-Z0-9_]*' "$BACKEND_ROOT/docker-compose.yml" |
  tr -cd 'A-Z0-9_\n'); do
  unset "$name"
done

fail() {
  printf 'ERROR: %s\n' "$@" >&2
  exit 1
}

# The value of a line in .env, without quotes.
setting() {
  grep -E "^[[:space:]]*$1=" "$ENV_FILE" | head -1 | cut -d= -f2- |
    sed -e 's/[[:space:]]*$//' -e 's/^"\(.*\)"$/\1/' || true
}

compose() {
  (cd "$BACKEND_ROOT" && APP_ENV=production docker compose "$@")
}

# The health check says "healthy" too early on a first start, while MySQL still loads the schema.
wait_for_mysql() {
  local attempt answer
  echo "Waiting for MySQL to accept connections..."
  for attempt in $(seq 90); do
    if answer="$(docker exec -e MYSQL_PWD="$DB_PASSWORD" "$DB_CONTAINER_NAME" \
      sh -c "mysql -h127.0.0.1 -u$DB_USER -e 'select 1'" 2>&1)"; then
      return 0
    fi
    if [[ "$answer" == *"Access denied"* ]]; then
      fail "MySQL refused the password in DATABASE_URL. The database keeps its old password when" \
        ".env changes: see docs/SECRETS_ROTATION.md. Never run 'docker compose down -v'."
    fi
    sleep 2
  done
  fail "MySQL did not become ready in time."
}

[[ -f "$ENV_FILE" ]] || fail "backend/.env is missing. See docs/SERVER_SETUP.md."
[[ "$(setting APP_ENV)" == "production" ]] ||
  fail "this script is for the production server, and .env does not say APP_ENV=production." \
    "On a development PC, use ./start-dev.sh."
[[ "$(setting DATABASE_URL)" =~ ^mysql://([^:]+):([^@]+)@[^/]+/([^?]+) ]] ||
  fail "DATABASE_URL is missing from .env or is not mysql://user:password@host:port/database."
DB_USER="${BASH_REMATCH[1]}"
DB_PASSWORD="${BASH_REMATCH[2]}"
APP_USER="$(setting DB_APP_USER)"
APP_PASSWORD="$(setting DB_APP_PASSWORD)"
[[ "$APP_USER" =~ ^[A-Za-z0-9_]+$ && "$APP_USER" != "root" ]] ||
  fail "DB_APP_USER is missing from .env, is root, or has other characters than letters, digits and _."
[[ "$APP_PASSWORD" =~ ^[A-Za-z0-9]+$ ]] ||
  fail "DB_APP_PASSWORD is missing from .env or has other characters than letters and digits."
[[ "$(setting NTFY_SITE_ADDRESS)" == https://?* ]] ||
  fail "NTFY_SITE_ADDRESS is missing from .env or does not start with https://."
docker ps >/dev/null || fail "Docker is not running."

LATEST_BACKUP="$(ls -t "$BACKUP_DIR"/db-backup-*.sql 2>/dev/null | head -1 || true)"
if [[ -n "$LATEST_BACKUP" ]] && ! docker volume inspect "$DB_VOLUME_NAME" &>/dev/null; then
  fail "there is no database, but there are backups. The newest is $LATEST_BACKUP" \
    "To use it: docker compose up -d mysql, then bash ./restore-db.sh <that file>, then this script." \
    "To start with an empty shop: move the backups out of $BACKUP_DIR."
fi

# 1) One at a time, because building both at once needs a lot of memory.
for service in mysql core_operations graphql; do
  echo "Building $service..."
  compose build "$service" || fail "could not build $service. Nothing was changed."
done

# 2) --no-recreate: the backup comes before anything that is already running is replaced.
compose up -d --no-recreate mysql redis ntfy || fail "could not start MySQL, Redis and ntfy."
wait_for_mysql
BACKUP_FILE="$BACKUP_DIR/db-backup-$(date +%Y%m%d-%H%M%S).sql"
bash "$BACKEND_ROOT/backup-db.sh" "$BACKUP_FILE" || fail "the backup failed. Nothing was changed."
compose up -d mysql redis ntfy || fail "could not update MySQL, Redis and ntfy."
wait_for_mysql

# 3)
bash "$BACKEND_ROOT/apply-db-migrations.sh" ||
  fail "a migration failed. The old version is still running. The backup is $BACKUP_FILE"
bash "$BACKEND_ROOT/assert-required-schema.sh" ||
  fail "the database is not complete. The old version is still running."
# The account the site uses. It can read and write rows, but not change or drop tables.
APP_SQL="CREATE USER IF NOT EXISTS $APP_USER IDENTIFIED BY '$APP_PASSWORD'; \
ALTER USER $APP_USER IDENTIFIED BY '$APP_PASSWORD' REQUIRE SSL; \
REVOKE ALL PRIVILEGES, GRANT OPTION FROM $APP_USER; \
GRANT SELECT, INSERT, UPDATE, DELETE ON SUDATTAS.* TO $APP_USER;"
docker exec -e MYSQL_PWD="$DB_PASSWORD" -e APP_SQL="$APP_SQL" "$DB_CONTAINER_NAME" \
  sh -c "printenv APP_SQL | mysql -h127.0.0.1 -u$DB_USER" ||
  fail "could not set up the database account $APP_USER. The old version is still running."

# 4) Caddy reads the Caddyfile only when its container starts, so it is always replaced.
if ! compose up -d --wait --wait-timeout 300 core_operations graphql ||
  ! compose up -d --wait --wait-timeout 60 --no-deps --force-recreate caddy; then
  fail "the new version is not healthy. Look at: docker compose logs --tail 100 core_operations graphql caddy" \
    "To go back: git checkout the version you had, then run this script again."
fi

echo "Removing old database backups (keeping the latest 50)..."
ls -t "$BACKUP_DIR"/db-backup-*.sql | tail -n +51 | while IFS= read -r old; do rm -f "$old"; done

echo ""
echo "Done. The backend is running the new version."
echo "  Backup: $BACKUP_FILE"
echo "  The storefront is separate: rebuild and restart it if frontend/ changed."
echo "  Stop with: docker compose down  (keeps the data; never add -v, which deletes it)"
