#!/usr/bin/env bash
#
# Rebuild the SeaORM entities from the database in DATABASE_URL (backend/.env). MySQL must already
# be running. `./start-dev.sh --orm` in backend/ starts it, applies the migrations and does this too.

set -euo pipefail
if ! docker ps --format '{{.Names}}' | grep -qx sudattas-mysql; then
  echo "ERROR: MySQL is not running. Use ./start-dev.sh --orm in backend/ instead." >&2
  exit 1
fi
cd "$(dirname "$0")/src/entity"
sh ./generate.sh
