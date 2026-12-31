. "$PSScriptRoot\scripts\test-env.ps1"

Push-Location $PSScriptRoot
$cargoExit = 0
try {
    $env:DATABASE_URL = $env:TEST_DATABASE_URL;
    $env:GRPC_URL = "http://127.0.0.1:50051";
    $env:REDIS_URL = "redis://127.0.0.1:6379";
    # $env:SHIPROCKET_LIVE_TEST_CONFIRM="I_UNDERSTAND_THIS_HITS_REAL_PROVIDER";
    $env:INTERNAL_API_SECRET = Get-TestSetting 'INTERNAL_API_SECRET'
    if ([string]::IsNullOrWhiteSpace($env:RUN_LIVE_LOGISTICS_TESTS)) {
        $env:RUN_LIVE_LOGISTICS_TESTS = "1";
    }
    # The e2e_ tests need a server on the test database: run_e2e_local starts one.
    cargo test --workspace -- --include-ignored --skip e2e_ --test-threads=1 --nocapture
    $cargoExit = $LASTEXITCODE
}
finally {
    Pop-Location
}
exit $cargoExit
