. "$PSScriptRoot\scripts\test-env.ps1"

Push-Location $PSScriptRoot
$cargoExit = 0
try {
    $env:INTERNAL_API_SECRET = Get-TestSetting 'INTERNAL_API_SECRET'
    # The shop keeps its sessions in database 0.
    $env:REDIS_URL = "redis://127.0.0.1:6379/15"
    $env:TEST_REDIS_URL = $env:REDIS_URL
    $env:COMMERCE_TEST_ISOLATED_REDIS = "1"
    $env:COMMERCE_TEST_ISOLATED_STORAGE = "1"
    # The tests against the real providers are only ever run by hand.
    $env:RUN_LIVE_LOGISTICS_TESTS = "0"
    $env:RUN_RAZORPAY_SANDBOX = "0"
    # The e2e_ tests need a server on the test database: run_e2e_local starts one.
    cargo test --workspace --no-fail-fast -- --include-ignored --skip e2e_ --skip razorpay_sandbox --test-threads=1 --nocapture
    $cargoExit = $LASTEXITCODE
}
finally {
    Pop-Location
}
exit $cargoExit
