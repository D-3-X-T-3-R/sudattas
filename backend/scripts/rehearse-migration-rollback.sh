#!/usr/bin/env bash
#
# Rehearse schema migration + rollback on a copy of the database.
#
# Usage (from backend/):
#   ./scripts/rehearse-migration-rollback.sh --apply-schema
#   ./scripts/rehearse-migration-rollback.sh --apply-schema --schema-file ./database/migrations/next.sql
#
# The shop's own container (sudattas-mysql) is only read, to take a backup. Everything else
# happens in a throwaway container that is deleted at the end, also when a step fails:
#   1) Backs up the shop's database (backup-db.sh)
#   2) Starts the throwaway container
#   3) Loads the backup, applies the SQL, checks the required tables and rolls back
#      (rehearsal-steps.sh). 01_schema.sql is applied to an empty database, any other file
#      on top of the data.
#   4) Compares table checksums from before and after; exit code 2 means they differ

set -euo pipefail

BACKEND_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SCHEMA_FILE="$BACKEND_ROOT/database/sql_dump/01_schema.sql"
IMAGE="sudattas-mysql:local"
CONTAINER="sudattas-rehearsal-$$"
MODE=none

while [[ $# -gt 0 ]]; do
  case "$1" in
    --apply-schema)
      MODE=migration
      shift
      ;;
    --schema-file)
      SCHEMA_FILE="$2"
      shift 2
      ;;
    *)
      echo "Unknown argument: $1" >&2
      exit 1
      ;;
  esac
done

[[ -f "$SCHEMA_FILE" ]] || { echo "Schema file not found: $SCHEMA_FILE" >&2; exit 1; }
if [[ "$MODE" == migration && "$(basename "$SCHEMA_FILE")" == 01_schema.sql ]]; then
  MODE=full
fi

in_container() {
  docker exec -e MYSQL_PWD=rehearsal "$CONTAINER" sh -c "$1"
}

echo "== Migration + Rollback Rehearsal =="
TS="$(date +%Y%m%d-%H%M%S)"
REHEARSAL_DIR="$BACKEND_ROOT/database/db-backups/rehearsal"
BACKUP_PATH="$REHEARSAL_DIR/backup-$TS.sql"
PRE_SNAPSHOT="$REHEARSAL_DIR/snapshot-pre-$TS.txt"
POST_SNAPSHOT="$REHEARSAL_DIR/snapshot-post-$TS.txt"
mkdir -p "$REHEARSAL_DIR"

echo "Step 1/4: backing up the shop's database..."
bash "$BACKEND_ROOT/backup-db.sh" "$BACKUP_PATH"

echo "Step 2/4: starting throwaway container '$CONTAINER'..."
trap 'docker rm -f -v "$CONTAINER" >/dev/null 2>&1 || true' EXIT
docker run -d --name "$CONTAINER" -e MYSQL_ROOT_PASSWORD=rehearsal -e MYSQL_DATABASE=SUDATTAS \
  "$IMAGE" --max_allowed_packet=1073741824 >/dev/null
ready=0
for _ in $(seq 60); do
  if in_container "mysql -h127.0.0.1 -uroot -e 'select 1'" &>/dev/null; then ready=1; break; fi
  sleep 2
done
[[ "$ready" -eq 1 ]] || { echo "The throwaway MySQL did not become ready in time." >&2; exit 1; }

echo "Step 3/4: rehearsing (SQL: $MODE)..."
docker cp "$BACKUP_PATH" "$CONTAINER:/tmp/rehearsal-backup.sql"
docker cp "$SCHEMA_FILE" "$CONTAINER:/tmp/rehearsal-schema.sql"
docker cp "$BACKEND_ROOT/scripts/rehearsal-steps.sh" "$CONTAINER:/tmp/rehearsal-steps.sh"
in_container "sh /tmp/rehearsal-steps.sh $MODE"
docker cp "$CONTAINER:/tmp/rehearsal-pre.txt" "$PRE_SNAPSHOT"
docker cp "$CONTAINER:/tmp/rehearsal-post.txt" "$POST_SNAPSHOT"

echo "Step 4/4: comparing snapshots..."
if ! cmp -s "$PRE_SNAPSHOT" "$POST_SNAPSHOT"; then
  echo "Rollback rehearsal completed with snapshot differences."
  echo "Review:"
  echo "  $PRE_SNAPSHOT"
  echo "  $POST_SNAPSHOT"
  exit 2
fi

echo "Rollback rehearsal completed successfully (pre/post snapshots match)."
echo "Artifacts:"
echo "  $BACKUP_PATH"
echo "  $PRE_SNAPSHOT"
echo "  $POST_SNAPSHOT"
