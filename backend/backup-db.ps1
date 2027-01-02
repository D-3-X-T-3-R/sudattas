<# 
  Backup the MySQL database running in the sudattas-mysql container.

  Usage (from backend/):
    .\backup-db.ps1                    # timestamped file in database/db-backups/
    .\backup-db.ps1 -BackupFile path   # specific file

  - Reads DATABASE_URL from .env to get DB name/user/password.
  - mysqldump writes the file inside the container and docker cp copies it out. Never pipe the
    dump through PowerShell: it decodes the text with the wrong code page and garbles it.
  - A dump gets its .sql name only once it is complete.
#>

param(
    [string]$BackupFile
)

$ErrorActionPreference = "Stop"
$BackendRoot = $PSScriptRoot

$DbContainerName = "sudattas-mysql"
# Store backups under backend/database/db-backups
$DatabaseDir = Join-Path $BackendRoot "database"
$BackupDir = Join-Path $DatabaseDir "db-backups"

# Derive DB credentials strictly from backend/.env → DATABASE_URL=mysql://user:pass@host:port/DBNAME
$envFile = Join-Path $BackendRoot ".env"
if (-not (Test-Path $envFile)) {
    Write-Host "ERROR: .env file not found at '$envFile'. Cannot resolve DATABASE_URL." -ForegroundColor Red
    exit 1
}

$databaseLine = Get-Content $envFile | Where-Object { $_ -match '^\s*DATABASE_URL=' } | Select-Object -First 1
if (-not $databaseLine) {
    Write-Host "ERROR: DATABASE_URL not found in .env. Cannot determine DB credentials." -ForegroundColor Red
    exit 1
}

$url = $databaseLine.Split('=', 2)[1].Trim()
# Basic parse: mysql://user:password@host:port/dbname
if ($url -notmatch '^mysql://([^:]+):([^@]+)@[^/]+/([^?]+)') {
    Write-Host "ERROR: DATABASE_URL is not in expected mysql://user:pass@host:port/db format." -ForegroundColor Red
    exit 1
}

$DbUser     = $matches[1]
$DbPassword = $matches[2]
$DbName     = $matches[3]

Write-Host "Using DB credentials from DATABASE_URL: user='$DbUser', db='$DbName'." -ForegroundColor Gray

# Ensure backup directory exists
if (-not (Test-Path $BackupDir)) {
    New-Item -ItemType Directory -Path $BackupDir | Out-Null
}

# Check that the DB container is running
Write-Host "Checking if DB container '$DbContainerName' is running..." -ForegroundColor Yellow
$running = docker ps --format "{{.Names}}" 2>$null | Where-Object { $_ -eq $DbContainerName }
if (-not $running) {
    Write-Host "ERROR: DB container '$DbContainerName' is not running. Start services first." -ForegroundColor Red
    exit 1
}

$timestamp = Get-Date -Format "yyyyMMdd-HHmmss"
if (-not $BackupFile) { $BackupFile = Join-Path $BackupDir ("db-backup-{0}.sql" -f $timestamp) }
$partialFile = "$BackupFile.partial"
$containerPath = "/tmp/db-backup.sql"

Write-Host "Creating backup from container '$DbContainerName' into '$BackupFile'..." -ForegroundColor Cyan

try {
    # --single-transaction copies the data as it was at the start, so orders are not blocked.
    # --set-gtid-purged=OFF avoids GTID warning on single-DB dumps and keeps the backup portable.
    $mysqlHost = "127.0.0.1"
    $maxPacket = 1073741824
    docker exec -e MYSQL_PWD=$DbPassword $DbContainerName mysqldump "--single-transaction" "--set-gtid-purged=OFF" "--max_allowed_packet=$maxPacket" "-h$mysqlHost" "-u$DbUser" "--result-file=$containerPath" $DbName
    if ($LASTEXITCODE -ne 0) { throw "mysqldump exited with $LASTEXITCODE" }
    docker cp "${DbContainerName}:$containerPath" $partialFile
    if ($LASTEXITCODE -ne 0) { throw "docker cp exited with $LASTEXITCODE" }
    docker exec $DbContainerName rm -f $containerPath

    if (-not (Get-Content $partialFile -Tail 5 | Select-String -SimpleMatch "-- Dump completed" -Quiet)) {
        throw "the dump is incomplete."
    }
    Move-Item -LiteralPath $partialFile -Destination $BackupFile -Force
    Write-Host "Backup created successfully: '$BackupFile'." -ForegroundColor Green
    exit 0
} catch {
    Remove-Item -LiteralPath $partialFile -Force -ErrorAction SilentlyContinue
    Write-Host "ERROR: Failed to create DB backup: $_" -ForegroundColor Red
    exit 1
}

