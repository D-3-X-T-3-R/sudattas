# Rebuild the SeaORM entities from the database in DATABASE_URL (backend/.env). MySQL must already be
# running. `.\start-dev.ps1 -Orm` in backend/ starts it, applies the migrations and does this too.

$ErrorActionPreference = "Stop"
if (-not (docker ps --format "{{.Names}}" | Where-Object { $_ -eq "sudattas-mysql" })) {
    Write-Host "ERROR: MySQL is not running. Use .\start-dev.ps1 -Orm in backend/ instead." -ForegroundColor Red
    exit 1
}
Push-Location (Join-Path $PSScriptRoot "src\entity")
try {
    & .\generate.ps1
    exit $LASTEXITCODE
} finally {
    Pop-Location
}
