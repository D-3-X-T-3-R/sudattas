<#
Install or update the shop on the production server. Run it once for the first install, and again
after every `git pull`. It needs Docker and nothing else. On a development PC use start-dev.ps1.
See docs/SERVER_SETUP.md. It does the same as start-server.sh.

1) Build the new version while the old one keeps running
2) Start MySQL, Redis and ntfy if they are not running, and back up the database
3) Apply the migrations and set up the site's database account
4) Switch to the new version and wait until it is healthy

If a step before 4 fails, the old version is still running.

Run from backend/: .\start-server.ps1
#>

$ErrorActionPreference = "Stop"
$BackendRoot = $PSScriptRoot
$EnvFile = Join-Path $BackendRoot ".env"
$BackupDir = Join-Path $BackendRoot "database\db-backups"
$DbContainerName = "sudattas-mysql"
$DbVolumeName = "sudattas-mysql-data"

function Stop-WithError {
    param([string[]]$Lines)
    foreach ($line in $Lines) { Write-Host "ERROR: $line" -ForegroundColor Red }
    exit 1
}

# The value of a line in .env, without quotes.
function Get-Setting {
    param([string]$Name)
    $line = Get-Content $EnvFile | Where-Object { $_ -match "^\s*$Name=" } | Select-Object -First 1
    if (-not $line) { return "" }
    return ($line.Split('=', 2)[1].Trim() -replace '^"(.*)"$', '$1')
}

# Whether `docker compose` succeeded. docker reports its progress on stderr, which "Stop" would
# turn into an error.
function Invoke-Compose {
    $ErrorActionPreference = "Continue"
    Push-Location $BackendRoot
    # docker compose prefers a variable of this window to the one in .env, and run_e2e_local.ps1 leaves
    # some behind. So hide every setting that docker-compose.yml reads, and put it back afterwards.
    $window = @{}
    $composeFile = Get-Content -LiteralPath (Join-Path $BackendRoot "docker-compose.yml") -Raw
    foreach ($match in [regex]::Matches($composeFile, '(?m)^ +([A-Z][A-Z0-9_]*):[ \r]*$|\$\{([A-Z][A-Z0-9_]*)')) {
        $name = $match.Groups[1].Value + $match.Groups[2].Value
        if ($window.ContainsKey($name)) { continue }
        $window[$name] = [Environment]::GetEnvironmentVariable($name)
        [Environment]::SetEnvironmentVariable($name, $null)
    }
    $env:APP_ENV = "production"
    try {
        & docker compose @args | Out-Host
        return $LASTEXITCODE -eq 0
    } finally {
        foreach ($name in $window.Keys) { [Environment]::SetEnvironmentVariable($name, $window[$name]) }
        Pop-Location
    }
}

# The health check says "healthy" too early on a first start, while MySQL still loads the schema.
function Wait-ForMysql {
    $ErrorActionPreference = "Continue"
    Write-Host "Waiting for MySQL to accept connections..." -ForegroundColor Yellow
    foreach ($attempt in 1..90) {
        $answer = docker exec -e MYSQL_PWD=$DbPassword $DbContainerName sh -c "mysql -h127.0.0.1 -u$DbUser -e 'select 1'" 2>&1 | Out-String
        if ($LASTEXITCODE -eq 0) { return }
        if ($answer -match "Access denied") {
            Stop-WithError "MySQL refused the password in DATABASE_URL. The database keeps its old password when",
                ".env changes: see docs/SECRETS_ROTATION.md. Never run 'docker compose down -v'."
        }
        Start-Sleep -Seconds 2
    }
    Stop-WithError "MySQL did not become ready in time."
}

# Runs another script of this folder and says whether it succeeded.
function Invoke-Script {
    param([string]$Name, [hashtable]$Arguments = @{})
    try {
        $global:LASTEXITCODE = 0
        & (Join-Path $BackendRoot $Name) @Arguments | Out-Host
        return $LASTEXITCODE -eq 0
    } catch {
        Write-Host $_ -ForegroundColor Red
        return $false
    }
}

if (-not (Test-Path $EnvFile)) { Stop-WithError "backend/.env is missing. See docs/SERVER_SETUP.md." }
if ((Get-Setting "APP_ENV") -cne "production") {
    Stop-WithError "this script is for the production server, and .env does not say APP_ENV=production.",
        "On a development PC, use .\start-dev.ps1."
}
if ((Get-Setting "DATABASE_URL") -notmatch '^mysql://([^:]+):([^@]+)@[^/]+/([^?]+)') {
    Stop-WithError "DATABASE_URL is missing from .env or is not mysql://user:password@host:port/database."
}
$DbUser = $matches[1]
$DbPassword = $matches[2]
$AppUser = Get-Setting "DB_APP_USER"
$AppPassword = Get-Setting "DB_APP_PASSWORD"
if ($AppUser -notmatch '^[A-Za-z0-9_]+$' -or $AppUser -eq "root") {
    Stop-WithError "DB_APP_USER is missing from .env, is root, or has other characters than letters, digits and _."
}
if ($AppPassword -notmatch '^[A-Za-z0-9]+$') {
    Stop-WithError "DB_APP_PASSWORD is missing from .env or has other characters than letters and digits."
}
if ((Get-Setting "NTFY_SITE_ADDRESS") -notmatch '^https://.') {
    Stop-WithError "NTFY_SITE_ADDRESS is missing from .env or does not start with https://."
}
docker ps | Out-Null
if ($LASTEXITCODE -ne 0) { Stop-WithError "Docker is not running." }
New-Item -ItemType Directory -Force -Path $BackupDir | Out-Null

function Test-DbVolume {
    $ErrorActionPreference = "Continue"
    docker volume inspect $DbVolumeName *> $null
    return $LASTEXITCODE -eq 0
}

$latestBackup = Get-ChildItem -Path $BackupDir -Filter "db-backup-*.sql" -File |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1 -ExpandProperty FullName
if ($latestBackup -and -not (Test-DbVolume)) {
    Stop-WithError "there is no database, but there are backups. The newest is $latestBackup",
        "To use it: docker compose up -d mysql, then .\restore-db.ps1 -BackupFile <that file>, then this script.",
        "To start with an empty shop: move the backups out of $BackupDir."
}

# 1) One at a time, because building both at once needs a lot of memory.
foreach ($service in "mysql", "core_operations", "graphql") {
    Write-Host "Building $service..." -ForegroundColor Cyan
    if (-not (Invoke-Compose build $service)) { Stop-WithError "could not build $service. Nothing was changed." }
}

# 2) --no-recreate: the backup comes before anything that is already running is replaced.
if (-not (Invoke-Compose up -d --no-recreate mysql redis ntfy)) { Stop-WithError "could not start MySQL, Redis and ntfy." }
Wait-ForMysql
$backupFile = Join-Path $BackupDir ("db-backup-{0}.sql" -f (Get-Date -Format "yyyyMMdd-HHmmss"))
if (-not (Invoke-Script "backup-db.ps1" @{ BackupFile = $backupFile })) {
    Stop-WithError "the backup failed. Nothing was changed."
}
if (-not (Invoke-Compose up -d mysql redis ntfy)) { Stop-WithError "could not update MySQL, Redis and ntfy." }
Wait-ForMysql

# 3)
if (-not (Invoke-Script "apply-db-migrations.ps1")) {
    Stop-WithError "a migration failed. The old version is still running. The backup is $backupFile"
}
if (-not (Invoke-Script "assert-required-schema.ps1")) {
    Stop-WithError "the database is not complete. The old version is still running."
}
# The account the site uses. It can read and write rows, but not change or drop tables.
$appSql = "CREATE USER IF NOT EXISTS $AppUser IDENTIFIED BY '$AppPassword'; " +
    "ALTER USER $AppUser IDENTIFIED BY '$AppPassword' REQUIRE SSL; " +
    "REVOKE ALL PRIVILEGES, GRANT OPTION FROM $AppUser; " +
    "GRANT SELECT, INSERT, UPDATE, DELETE ON SUDATTAS.* TO $AppUser;"
docker exec -e MYSQL_PWD=$DbPassword -e "APP_SQL=$appSql" $DbContainerName sh -c "printenv APP_SQL | mysql -h127.0.0.1 -u$DbUser"
if ($LASTEXITCODE -ne 0) {
    Stop-WithError "could not set up the database account $AppUser. The old version is still running."
}

# 4) Caddy reads the Caddyfile only when its container starts, so it is always replaced.
if (-not (Invoke-Compose up -d --wait --wait-timeout 300 core_operations graphql) -or
    -not (Invoke-Compose up -d --wait --wait-timeout 60 --no-deps --force-recreate caddy)) {
    Stop-WithError "the new version is not healthy. Look at: docker compose logs --tail 100 core_operations graphql caddy",
        "To go back: git checkout the version you had, then run this script again."
}

Write-Host "Removing old database backups (keeping the latest 50)..." -ForegroundColor Yellow
Get-ChildItem -Path $BackupDir -Filter "db-backup-*.sql" -File |
    Sort-Object LastWriteTime -Descending | Select-Object -Skip 50 | Remove-Item -Force

Write-Host ""
Write-Host "Done. The backend is running the new version." -ForegroundColor Green
Write-Host "  Backup: $backupFile"
Write-Host "  The storefront is separate: rebuild and restart it if frontend/ changed."
Write-Host "  Stop with: docker compose down (keeps the data; never add -v, which deletes it)"
