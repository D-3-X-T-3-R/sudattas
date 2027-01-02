#!/bin/sh
# The database part of rehearse-migration-rollback.*, which copies this file into a throwaway
# MySQL container and runs it there. Do not run it anywhere else: it replaces the database.
#
# Argument: none | migration (apply on top of the data) | full (apply to an empty database)

set -eu
cd "$(dirname "$0")"
DB=SUDATTAS

run_mysql() {
  mysql -h127.0.0.1 -uroot --max_allowed_packet=1073741824 "$@"
}

# One line per table with a checksum of its rows.
snapshot() {
  run_mysql -N -e "SHOW TABLES" $DB | sed 's/.*/CHECKSUM TABLE `&`;/' > rehearsal-tables.sql
  run_mysql -N $DB < rehearsal-tables.sql
}

echo "Loading the backup into the throwaway database..."
run_mysql $DB < rehearsal-backup.sql
snapshot > rehearsal-pre.txt

case "$1" in
  full)
    echo "Applying the full schema to an empty database..."
    run_mysql -e "DROP DATABASE $DB; CREATE DATABASE $DB"
    run_mysql $DB < rehearsal-schema.sql ;;
  migration)
    echo "Applying the migration..."
    run_mysql $DB < rehearsal-schema.sql ;;
esac

echo "Checking the required tables..."
run_mysql -N -e "SHOW TABLES" $DB > rehearsal-names.txt
for table in Users Products Orders OrderDetails PaymentIntents; do
  if ! grep -qx "$table" rehearsal-names.txt; then
    echo "Smoke check failed: missing required table '$table'" >&2
    exit 1
  fi
done

echo "Rolling back to the backup..."
run_mysql $DB < rehearsal-backup.sql
snapshot > rehearsal-post.txt
