#!/bin/sh
# Stand-in for `mysql` inside the rehearsal's throwaway container. $BOX/db is the SQL that was
# loaded: a dump replaces it, a migration adds to it, and SQL containing BROKEN fails.
query=
for arg; do
  [ "$previous" = -e ] && query="$arg"
  previous="$arg"
done
case "$query" in
  "SHOW TABLES"*) sed -n 's/^CREATE TABLE `\([^`]*\)`.*/\1/p' "$BOX/db" ;;
  "DROP DATABASE"*) : > "$BOX/db" ;;
  "")
    cat > "$BOX/input"
    if grep -q BROKEN "$BOX/input"; then echo "ERROR 1064: syntax" >&2; exit 1; fi
    if grep -q '^CHECKSUM TABLE' "$BOX/input"; then cat "$BOX/input"; cksum < "$BOX/db"
    elif grep -q '^-- Dump completed' "$BOX/input"; then cp "$BOX/input" "$BOX/db"
    else cat "$BOX/input" >> "$BOX/db"; fi ;;
esac
