#!/usr/bin/env bash
set -euo pipefail

# Run E2E tests locally. Requires:
# - TEST_DATABASE_URL in the shell or backend/.env (start-services creates SUDATTAS_CLONED)
# - Redis (optional; set REDIS_URL or leave unset for session-disabled)
# Run from backend/: ./run_e2e_local.sh

backend="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${backend}"

source scripts/test-env.sh
# Not encrypted, like the shop: see docker-compose.yml.
export DATABASE_URL="${TEST_DATABASE_URL%%\?*}?ssl-mode=DISABLED"
# Own ports: 8080 and 50051 belong to the running shop.
export GRPC_SERVER="127.0.0.1:15051"
export GRPC_URL="http://127.0.0.1:15051"
export GRAPHQL_LISTEN_ADDR="127.0.0.1:18080"
export GRAPHQL_URL="http://127.0.0.1:18080"
export E2E_TEST_SERVER=1
# The background jobs would act on the orders copied from the shop.
export OUTBOX_DISABLE_WORKER=1
export STALE_ORDER_EXPIRY_DISABLE_WORKER=1
export CANCEL_PENDING_LOGISTICS_DISABLE_WORKER=1
export DELAYED_SHIPMENT_CREATION_DISABLE_WORKER=1
export COURIER_FOLLOW_UP_DISABLE_WORKER=1
export REFUND_ATTEMPTS_DISABLE_WORKER=1
export GRAPHQL_SESSION_ID="${GRAPHQL_SESSION_ID:-ci-e2e-session}"
export REDIS_URL="${REDIS_URL:-redis://127.0.0.1:6379}"
export OAUTH_DOMAIN="${OAUTH_DOMAIN:-https://accounts.google.com/}"
export OAUTH_AUDIENCE="${OAUTH_AUDIENCE:-https://www.googleapis.com/oauth2/v3/tokeninfo}"
export RATE_LIMIT_PER_MINUTE="${RATE_LIMIT_PER_MINUTE:-1000}"
export INTERNAL_API_SECRET="${INTERNAL_API_SECRET:-e2e-internal-secret}"
export GRAPHQL_E2E_CUSTOMER_USER_ID="${GRAPHQL_E2E_CUSTOMER_USER_ID:-2}"
export GRAPHQL_E2E_ADMIN_USER_ID="${GRAPHQL_E2E_ADMIN_USER_ID:-1}"
export ADMIN_ALLOWED_USER_IDS="${ADMIN_ALLOWED_USER_IDS:-${GRAPHQL_E2E_ADMIN_USER_ID}}"
export E2E_ALLOW_INTERNAL_CUSTOMER_ADMIN=true

if command -v redis-cli >/dev/null 2>&1; then
  redis-cli -h 127.0.0.1 SET session:ci-e2e-session 1 >/dev/null 2>&1 || true
fi

echo "Building core_operations, graphql, and E2E test binaries..."
built="$(cargo build -p core_operations -p graphql --all-features --bins \
  --test e2e_tests --test e2e_all_graphql_operations --test e2e_business_flows \
  --message-format=json-render-diagnostics)"

# Take the paths cargo reports: target/debug/deps can also hold copies from older builds.
test_programs=()
for name in e2e_tests e2e_all_graphql_operations e2e_business_flows; do
  program="$(sed -n "/\"kind\":\[\"test\"\]/{/\"name\":\"${name}\"/s/.*\"executable\":\"\([^\"]*\)\".*/\1/p;}" <<<"${built}" | tail -n 1)"
  if [[ -z "${program}" ]]; then
    echo "cargo did not report a test program for ${name}." >&2
    exit 1
  fi
  # JSON doubles the backslashes in Windows paths.
  test_programs+=("${program//\\\\//}")
done

echo "Starting core_operations (gRPC) on 15051..."
./target/debug/core_operations >/tmp/sudattas_core_operations.log 2>&1 &
grpc_pid=$!
sleep 5

echo "Starting graphql on 18080..."
./target/debug/graphql >/tmp/sudattas_graphql.log 2>&1 &
gql_pid=$!

cleanup() {
  kill "${grpc_pid}" "${gql_pid}" >/dev/null 2>&1 || true
  wait "${grpc_pid}" "${gql_pid}" >/dev/null 2>&1 || true
  echo "Stopped servers."
}
trap cleanup EXIT

max=30
for ((i=0; i<max; i++)); do
  if curl -fsS "$GRAPHQL_URL/" >/dev/null 2>&1; then
    echo "GraphQL server ready."
    break
  fi
  if (( i == max - 1 )); then
    echo "GraphQL server did not become ready."
    exit 1
  fi
  sleep 2
done

echo "Running E2E tests (using the test programs just built)..."
for program in "${test_programs[@]}"; do
  "${program}" --ignored
done

echo "E2E tests passed."

