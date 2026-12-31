# Takes one value from the shell or, failing that, from backend/.env. Only the values the tests
# need are read: the rest of .env holds live credentials.
function Get-TestSetting([string]$Name) {
    $value = [Environment]::GetEnvironmentVariable($Name)
    if ([string]::IsNullOrWhiteSpace($value) -and (Test-Path "$PSScriptRoot\.env")) {
        $line = Get-Content "$PSScriptRoot\.env" | Where-Object { $_ -match "^\s*$Name=" } | Select-Object -First 1
        if ($line) { $value = ($line -split '=', 2)[1].Trim().Trim('"') }
    }
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$Name is missing: set it in backend/.env" }
    return $value
}

Push-Location $PSScriptRoot
$cargoExit = 0
try {
    $env:TEST_DATABASE_URL = Get-TestSetting 'TEST_DATABASE_URL'
    $env:DATABASE_URL = $env:TEST_DATABASE_URL;
    $env:GRPC_URL = "http://127.0.0.1:50051";
    $env:REDIS_URL = "redis://127.0.0.1:6379";
    # $env:SHIPROCKET_LIVE_TEST_CONFIRM="I_UNDERSTAND_THIS_HITS_REAL_PROVIDER";
    $env:INTERNAL_API_SECRET = Get-TestSetting 'INTERNAL_API_SECRET'
    if ([string]::IsNullOrWhiteSpace($env:RUN_LIVE_LOGISTICS_TESTS)) {
        $env:RUN_LIVE_LOGISTICS_TESTS = "1";
    }
    cargo test --workspace -- --include-ignored --test-threads=1 --nocapture
    $cargoExit = $LASTEXITCODE
}
finally {
    Pop-Location
}
exit $cargoExit
