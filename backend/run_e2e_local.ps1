# Run E2E tests locally. Requires:
# - TEST_DATABASE_URL in the shell or backend/.env (start-services creates SUDATTAS_CLONED)
# - Redis (optional; set REDIS_URL or leave unset for session-disabled)
# Run from backend/: .\run_e2e_local.ps1

$ErrorActionPreference = "Stop"
$backend = $PSScriptRoot
Set-Location $backend

. "$backend\scripts\test-env.ps1"
# Not encrypted, like the shop: see docker-compose.yml.
$env:DATABASE_URL = ($env:TEST_DATABASE_URL -split '\?')[0] + "?ssl-mode=DISABLED"
# Own ports: 8080 and 50051 belong to the running shop.
$env:GRPC_SERVER = "127.0.0.1:15051"
$env:GRPC_URL = "http://127.0.0.1:15051"
$env:GRAPHQL_LISTEN_ADDR = "127.0.0.1:18080"
$env:GRAPHQL_URL = "http://127.0.0.1:18080"
$env:E2E_TEST_SERVER = "1"
# The background jobs would act on the orders copied from the shop.
$env:OUTBOX_DISABLE_WORKER = "1"
$env:STALE_ORDER_EXPIRY_DISABLE_WORKER = "1"
$env:CANCEL_PENDING_LOGISTICS_DISABLE_WORKER = "1"
$env:DELAYED_SHIPMENT_CREATION_DISABLE_WORKER = "1"
$env:COURIER_FOLLOW_UP_DISABLE_WORKER = "1"
$env:REFUND_ATTEMPTS_DISABLE_WORKER = "1"
$env:GRAPHQL_SESSION_ID = "ci-e2e-session"
if (-not $env:REDIS_URL) { $env:REDIS_URL = "redis://127.0.0.1:6379" }
if (-not $env:OAUTH_DOMAIN) { $env:OAUTH_DOMAIN = "https://accounts.google.com/" }
if (-not $env:OAUTH_AUDIENCE) { $env:OAUTH_AUDIENCE = "https://www.googleapis.com/oauth2/v3/tokeninfo" }
# High limit so e2e_all_graphql_operations (many requests) don't hit 429
if (-not $env:RATE_LIMIT_PER_MINUTE) { $env:RATE_LIMIT_PER_MINUTE = "1000" }
if (-not $env:INTERNAL_API_SECRET) { $env:INTERNAL_API_SECRET = "e2e-internal-secret" }
if (-not $env:GRAPHQL_E2E_CUSTOMER_USER_ID) { $env:GRAPHQL_E2E_CUSTOMER_USER_ID = "2" }
if (-not $env:GRAPHQL_E2E_ADMIN_USER_ID) { $env:GRAPHQL_E2E_ADMIN_USER_ID = "1" }
if (-not $env:ADMIN_ALLOWED_USER_IDS) { $env:ADMIN_ALLOWED_USER_IDS = $env:GRAPHQL_E2E_ADMIN_USER_ID }
$env:E2E_ALLOW_INTERNAL_CUSTOMER_ADMIN = "true"

# Seed Redis session for E2E auth (if redis-cli available)
$redisCli = Get-Command redis-cli -ErrorAction SilentlyContinue
if ($redisCli) {
    redis-cli -h 127.0.0.1 SET session:ci-e2e-session 1 2>$null
}

# Build binaries and test executables (before starting servers, so exe is not locked)
Write-Host "Building core_operations, graphql, and E2E test binaries..."
$built = cargo build -p core_operations -p graphql --all-features --bins --test e2e_tests --test e2e_all_graphql_operations --test e2e_business_flows --message-format=json-render-diagnostics
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# Take the paths cargo reports: target\debug\deps can also hold copies from older builds.
$testPrograms = foreach ($name in "e2e_tests", "e2e_all_graphql_operations", "e2e_business_flows") {
    $program = $built | Where-Object { $_ -like '*"executable":"*' } | ForEach-Object { $_ | ConvertFrom-Json } |
        Where-Object { $_.target.name -eq $name -and $_.target.kind -contains "test" } | Select-Object -Last 1
    if (-not $program) {
        Write-Host "cargo did not report a test program for $name."
        exit 1
    }
    $program.executable
}

# Start gRPC server in background
Write-Host "Starting core_operations (gRPC) on 15051..."
$grpc = Start-Process -FilePath "$backend\target\debug\core_operations.exe" -WorkingDirectory $backend -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 5

# Start GraphQL server in background
Write-Host "Starting graphql on 18080..."
$gql = Start-Process -FilePath "$backend\target\debug\graphql.exe" -WorkingDirectory $backend -PassThru -WindowStyle Hidden

# Wait for GraphQL
$max = 30
for ($i = 0; $i -lt $max; $i++) {
    try {
        $r = Invoke-WebRequest -Uri "$($env:GRAPHQL_URL)/" -UseBasicParsing -TimeoutSec 2
        Write-Host "GraphQL server ready."
        break
    } catch {
        if ($i -eq $max - 1) {
            Write-Host "GraphQL server did not become ready. Stopping processes."
            Stop-Process -Id $grpc.Id -Force -ErrorAction SilentlyContinue
            Stop-Process -Id $gql.Id -Force -ErrorAction SilentlyContinue
            exit 1
        }
        Start-Sleep -Seconds 2
    }
}

try {
    # Not through cargo test: it could try to rebuild graphql.exe, which is locked while it runs.
    Write-Host "Running E2E tests (using the test programs just built)..."
    $failed = $false
    foreach ($program in $testPrograms) {
        & $program --ignored
        if ($LASTEXITCODE -ne 0) { $failed = $true }
    }
    if ($failed) { exit 1 }
} finally {
    Stop-Process -Id $grpc.Id -Force -ErrorAction SilentlyContinue
    Stop-Process -Id $gql.Id -Force -ErrorAction SilentlyContinue
    Write-Host "Stopped servers."
}
Write-Host "E2E tests passed."
