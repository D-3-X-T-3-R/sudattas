#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
source scripts/test-env.sh

INTERNAL_API_SECRET="$(setting INTERNAL_API_SECRET)"
export INTERNAL_API_SECRET
export DATABASE_URL="$TEST_DATABASE_URL"
export GRPC_URL="http://127.0.0.1:50051"
export REDIS_URL="redis://127.0.0.1:6379"
export RUN_LIVE_LOGISTICS_TESTS="${RUN_LIVE_LOGISTICS_TESTS:-1}"
# The e2e_ tests need a server on the test database: run_e2e_local starts one.
cargo test --workspace -- --include-ignored --skip e2e_ --test-threads=1 --nocapture
