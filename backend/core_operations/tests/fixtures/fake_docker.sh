#!/bin/sh
# Stand-in for `docker` in deployment_files.rs. It models only what the scripts rely on: one
# MySQL container whose data sits either in an unnamed volume that is lost with the container
# ($STATE/unnamed) or in the named volume ($STATE/named). $STATE/container says which.
name=sudattas-mysql
data() { echo "$STATE/$(cat "$STATE/container")"; }
all="$*"
case "$1" in
  ps)
    [ -f "$STATE/container" ] || exit 0
    case "$all" in *" -a "*) echo $name ;; *) [ -f "$STATE/running" ] && echo $name ;; esac
    exit 0 ;;
  inspect) echo "/var/lib/mysql=$([ "$(cat "$STATE/container")" = named ] && echo sudattas-mysql-data || echo 0123abcd);" ;;
  start) [ -f "$STATE/container" ] && touch "$STATE/running" ;;
  rm) rm -f "$STATE/container" "$STATE/running" "$STATE/unnamed" ;;
  volume)
    case "$2" in
      inspect) [ -f "$STATE/named" ] ;;
      rm) [ ! -f "$STATE/container" ] && rm "$STATE/named" ;;
    esac ;;
  compose)
    case "$all" in
      *" up "*mysql*)
        if [ ! -f "$STATE/container" ]; then
          kind=unnamed
          grep -q 'mysql-data:/var/lib/mysql' docker-compose.yml && kind=named
          echo $kind > "$STATE/container"
          [ -f "$STATE/$kind" ] || echo "empty schema" > "$STATE/$kind"
        fi
        touch "$STATE/running" ;;
    esac ;;
  cp)
    case "$2" in
      *:/tmp/*) cp "$STATE/tmp-$(basename "$2")" "$3" ;;
      *) cp "$2" "$STATE/tmp-$(basename "$3")" ;;
    esac ;;
  exec)
    [ -f "$STATE/running" ] || exit 1
    case "$all" in
      *SUDATTAS_CLONED*) ;;
      *mysqldump*)
        dump="$STATE/dump"
        case "$all" in *--result-file=*) dump="$STATE/tmp-$(basename "$(echo "$all" | sed 's/.*--result-file=\([^ ]*\).*/\1/')")" ;; esac
        cat "$(data)" > "$dump"
        [ -n "$FAIL_DUMP" ] || echo "-- Dump completed on 2026-12-31" >> "$dump"
        case "$all" in *--result-file=*) ;; *) cat "$dump" ;; esac
        if [ -n "$FAIL_DUMP" ]; then echo "mysqldump: lost connection" >&2; exit 2; fi ;;
      *"< /tmp/db-restore.sql"*)
        if [ -n "$FAIL_RESTORE" ]; then echo "half restored" > "$(data)"; exit 1; fi
        grep -v '^-- Dump completed' "$STATE/tmp-db-restore.sql" > "$(data)" ;;
      *"< /tmp/01_schema.sql"*) echo "empty schema" > "$(data)" ;;
    esac ;;
esac
