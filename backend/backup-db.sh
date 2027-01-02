#!/usr/bin/env bash
#
# Backup the MySQL database running in the sudattas-mysql container.
#
# Usage (from backend/):
#   ./backup-db.sh              # timestamped file in database/db-backups/
#   ./backup-db.sh path/to.sql  # specific file
#
# --single-transaction copies the data as it was at the start, so orders are not blocked meanwhile.
# Reads DATABASE_URL from .env. A dump gets its .sql name only once it is complete.

set -e
BACKEND_ROOT="$(cd "$(dirname "$0")" && pwd)"
DB_CONTAINER_NAME="sudattas-mysql"
BACKUP_DIR="$BACKEND_ROOT/database/db-backups"
ENV_FILE="$BACKEND_ROOT/.env"

if [[ ! -f "$ENV_FILE" ]]; then
  echo "ERROR: .env file not found at '$ENV_FILE'. Cannot resolve DATABASE_URL." >&2
  exit 1
fi

DATABASE_LINE="$(grep -E '^[[:space:]]*DATABASE_URL=' "$ENV_FILE" | head -1)"
if [[ -z "$DATABASE_LINE" ]]; then
  echo "ERROR: DATABASE_URL not found in .env." >&2
  exit 1
fi

URL="${DATABASE_LINE#*=}"
URL="${URL//[[:space:]]/}"
if [[ ! "$URL" =~ ^mysql://([^:]+):([^@]+)@[^/]+/([^?]+) ]]; then
  echo "ERROR: DATABASE_URL is not in expected mysql://user:pass@host:port/db format." >&2
  exit 1
fi

DB_USER="${BASH_REMATCH[1]}"
DB_PASSWORD="${BASH_REMATCH[2]}"
DB_NAME="${BASH_REMATCH[3]}"
MYSQL_HOST="127.0.0.1"

echo "Using DB credentials from DATABASE_URL: user='$DB_USER', db='$DB_NAME'."

mkdir -p "$BACKUP_DIR"

echo "Checking if DB container '$DB_CONTAINER_NAME' is running..."
if ! docker ps --format '{{.Names}}' 2>/dev/null | grep -qx "$DB_CONTAINER_NAME"; then
  echo "ERROR: DB container '$DB_CONTAINER_NAME' is not running. Start services first." >&2
  exit 1
fi

TIMESTAMP="$(date +%Y%m%d-%H%M%S)"
BACKUP_FILE="${1:-$BACKUP_DIR/db-backup-$TIMESTAMP.sql}"
PARTIAL_FILE="$BACKUP_FILE.partial"

echo "Creating backup from container '$DB_CONTAINER_NAME' into '$BACKUP_FILE'..."
if docker exec -e MYSQL_PWD="$DB_PASSWORD" "$DB_CONTAINER_NAME" \
  mysqldump --single-transaction --set-gtid-purged=OFF --max_allowed_packet=1073741824 -h"$MYSQL_HOST" -u"$DB_USER" "$DB_NAME" > "$PARTIAL_FILE"; then
  if tail -n 5 "$PARTIAL_FILE" | grep -q -- '-- Dump completed'; then
    mv "$PARTIAL_FILE" "$BACKUP_FILE"
    echo "Backup created successfully: '$BACKUP_FILE'."
    exit 0
  fi
fi

rm -f "$PARTIAL_FILE"
echo "ERROR: Failed to create DB backup." >&2
exit 1
