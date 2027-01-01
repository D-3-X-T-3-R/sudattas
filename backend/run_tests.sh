#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"
source scripts/test-env.sh

INTERNAL_API_SECRET="$(setting INTERNAL_API_SECRET)"
export INTERNAL_API_SECRET
# The shop keeps its sessions in database 0.
export REDIS_URL="redis://127.0.0.1:6379/15"
export TEST_REDIS_URL="$REDIS_URL"
export COMMERCE_TEST_ISOLATED_REDIS=1
export COMMERCE_TEST_ISOLATED_STORAGE=1
# The tests against the real providers are only ever run by hand.
export RUN_LIVE_LOGISTICS_TESTS=0
export RUN_RAZORPAY_SANDBOX=0
# The e2e_ tests need a server on the test database: run_e2e_local starts one.
cargo test --workspace --no-fail-fast -- \
  --include-ignored --skip e2e_ --skip razorpay_sandbox --test-threads=1 --nocapture
