#!/bin/sh
# Stand-in for `docker` in deployment_files.rs. It models only what the scripts rely on: one
# MySQL container whose data sits either in an unnamed volume that is lost with the container
# ($STATE/unnamed) or in the named volume ($STATE/named). $STATE/container says which.
name=sudattas-mysql
data() { echo "$STATE/$(cat "$STATE/container")"; }
all="$*"
# Questions about what is running are not worth writing down.
case "$1" in ps | inspect) ;; *) echo "$all" >> "$STATE/calls" ;; esac
# The migration rehearsal's own container is a separate folder, so it cannot affect the shop's.
export BOX="$STATE/box"
case "$all" in
  *sudattas-rehearsal-*)
    case "$1" in
      run) mkdir "$BOX" && : > "$BOX/db" ;;
      rm) rm -rf "$BOX" ;;
      cp)
        case "$2" in
          *:/tmp/*) cp "$BOX/$(basename "$2")" "$3" ;;
          *) cp "$2" "$BOX/$(basename "$3")" ;;
        esac ;;
      exec)
        for command; do :; done
        cd "$BOX" || exit 1
        chmod +x ../../boxbin/mysql
        PATH="$(cd ../../boxbin && pwd):$PATH" sh -c "$(echo "$command" | sed "s#/tmp/#./#g")" ;;
    esac
    exit $? ;;
esac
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
    case "$all" in *" up "*) echo "${APP_ENV:-not set}" >> "$STATE/app_env"; env >> "$STATE/env" ;; esac
    case "$all" in
      *" build graphql"*) [ -z "$FAIL_BUILD" ] || exit 1 ;;
      *" up "*mysql*)
        if [ ! -f "$STATE/container" ]; then
          kind=unnamed
          grep -q 'mysql-data:/var/lib/mysql' docker-compose.yml && kind=named
          echo $kind > "$STATE/container"
          [ -f "$STATE/$kind" ] || echo "empty schema" > "$STATE/$kind"
        fi
        touch "$STATE/running" ;;
      *" up "*graphql*) [ -z "$FAIL_START" ] || exit 1; touch "$STATE/site" ;;
    esac ;;
  cp)
    case "$2" in
      *:/tmp/*) cp "$STATE/tmp-$(basename "$2")" "$3" ;;
      *) cp "$2" "$STATE/tmp-$(basename "$3")" ;;
    esac ;;
  exec)
    [ -f "$STATE/running" ] || exit 1
    if [ -n "$WRONG_PASSWORD" ]; then
      echo "ERROR 1045 (28000): Access denied for user 'root'@'127.0.0.1' (using password: YES)" >&2
      exit 1
    fi
    # PowerShell copies its question into the container first.
    case "$all" in *"< /tmp/schema-assert.sql"*) all="$all $(cat "$STATE/tmp-schema-assert.sql")" ;; esac
    case "$all" in
      *"FROM information_schema.tables"*) cat "$STATE/tables" ;;
      *"FROM schema_migrations"*) cat "$STATE/applied" ;;
      *"CREATE USER"*) [ -z "$FAIL_ACCOUNT" ] ;;
      *anonymise_test_copy.sql*)
        [ -z "$FAIL_ANONYMISE" ] || exit 1
        grep -q "UPDATE Users" "$STATE/tmp-anonymise_test_copy.sql" && echo anonymised > "$STATE/clone" ;;
      *mysqldump*SUDATTAS_CLONED*)
        if [ -n "$FAIL_COPY" ]; then echo partial > "$STATE/clone"; echo "ERROR 1114: table is full" >&2; exit 1; fi
        cat "$(data)" > "$STATE/clone" ;;
      *"DROP DATABASE"*SUDATTAS_CLONED*) rm -f "$STATE/clone" ;;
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
      *"< /tmp/rehearsal-schema.sql"*) cp "$STATE/tmp-rehearsal-schema.sql" "$(data)" ;;
      *"< /tmp/01_schema.sql"*)
        # A new container already has the tables, so loading them again needs an empty database.
        case "$all" in *"DROP DATABASE"*) ;; *) echo "ERROR 1050: table exists" >&2; exit 1 ;; esac
        echo "empty schema" > "$(data)" ;;
    esac ;;
esac
