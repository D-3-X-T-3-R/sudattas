#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

# Takes one value from the shell or, failing that, from backend/.env. Only the values the tests
# need are read: the rest of .env holds live credentials.
setting() {
  local value="${!1:-}"
  if [ -z "$value" ] && [ -f .env ]; then
    value="$(sed -n "s/^[[:space:]]*$1=//p" .env | head -n 1 | tr -d '\r')"
    value="${value%\"}"
    value="${value#\"}"
  fi
  if [ -z "$value" ]; then
    echo "$1 is missing: set it in backend/.env" >&2
    return 1
  fi
  printf '%s' "$value"
}

TEST_DATABASE_URL="$(setting TEST_DATABASE_URL)"
INTERNAL_API_SECRET="$(setting INTERNAL_API_SECRET)"
export TEST_DATABASE_URL INTERNAL_API_SECRET
export DATABASE_URL="$TEST_DATABASE_URL"
export GRPC_URL="http://127.0.0.1:50051"
export REDIS_URL="redis://127.0.0.1:6379"
export RUN_LIVE_LOGISTICS_TESTS="${RUN_LIVE_LOGISTICS_TESTS:-1}"
cargo test --workspace -- --include-ignored --test-threads=1 --nocapture
