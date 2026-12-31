# Sourced by the test scripts. Exports TEST_DATABASE_URL and refuses anything that is not clearly
# a test database, because the tests change and delete rows.

test_env_file="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/.env"

# Takes one value from the shell or, failing that, from backend/.env. Only the values the tests
# need are read: the rest of .env holds live credentials.
setting() {
  local value="${!1:-}"
  if [ -z "$value" ] && [ -f "$test_env_file" ]; then
    value="$(sed -n "s/^[[:space:]]*$1=//p" "$test_env_file" | head -n 1 | tr -d '\r')"
    value="${value%\"}"
    value="${value#\"}"
  fi
  if [ -z "$value" ]; then
    echo "$1 is missing: set it in backend/.env" >&2
    return 1
  fi
  printf '%s' "$value"
}

TEST_DATABASE_URL="$(setting TEST_DATABASE_URL)" || exit 1
export TEST_DATABASE_URL

test_schema="${TEST_DATABASE_URL%%\?*}"
test_schema="${test_schema##*/}"
case "$(printf '%s' "$test_schema" | tr '[:lower:]' '[:upper:]')" in
  *TEST*|*CLONED*) ;;
  *)
    echo "TEST_DATABASE_URL points at '$test_schema', which is not a test database: its name must contain TEST or CLONED." >&2
    exit 1 ;;
esac

# .env selects the real email provider and push server; what is set here wins over it.
export EMAIL_PROVIDER=log
export NTFY_URL="http://127.0.0.1:9"
