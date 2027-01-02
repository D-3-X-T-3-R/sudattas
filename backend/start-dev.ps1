<#
Start backend services. The database lives in the Docker volume "sudattas-mysql-data" and is left
as it is; a backup is taken first, and nothing starts if that backup fails.
1) Back up the current DB
2) Remove existing sudattas* containers (not the data volume) and start MySQL, Redis, ntfy
3) DB mode:
   - -PreserveData (default): keep the current data. A MySQL container from before the volume
     existed has its data moved into the volume, once.
   - -RestoreLatest: replace the data with the newest file in database/db-backups/, or finish the
     restore that was interrupted last time
   - -Fresh: replace the data with an empty database/sql_dump/01_schema.sql
4) Apply forward migrations, regenerate SeaORM entities
5) Build and start Core Operations + GraphQL + Caddy reverse proxy (skipped with -Orm)

Run from backend/: .\start-dev.ps1 [-Fresh | -PreserveData | -RestoreLatest] [-Orm]
#>

param(
    [switch]$Fresh,
    [switch]$PreserveData,
    [switch]$RestoreLatest,
    [switch]$Orm
)

$ErrorActionPreference = "Stop"
$BackendRoot = $PSScriptRoot
$DbContainerName = "sudattas-mysql"
$DbVolumeName = "sudattas-mysql-data"
$BackupDir = Join-Path $BackendRoot "database\db-backups"
# Names the dump still to be restored, so an interrupted restore is finished by the next start.
$PendingFile = Join-Path $BackupDir ".restore-pending"
$EnvFile = Join-Path $BackendRoot ".env"
$SchemaFile = Join-Path $BackendRoot "database\sql_dump\01_schema.sql"
$AssertSchemaScript = Join-Path $BackendRoot "assert-required-schema.ps1"

if (([int][bool]$Fresh + [int][bool]$PreserveData + [int][bool]$RestoreLatest) -gt 1) {
    throw "Use only one of -Fresh, -PreserveData and -RestoreLatest."
}

$DbMode = if ($Fresh) { "fresh" } elseif ($RestoreLatest) { "restore-latest" } else { "preserve-data" }

function Invoke-Compose {
    param(
        [Parameter(Mandatory = $true)]
        [string[]]$Args
    )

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
    # Without APP_ENV the services check their settings as on the live server.
    if (-not (Select-String -LiteralPath $EnvFile -Pattern '^\s*APP_ENV=' -Quiet)) { $env:APP_ENV = "development" }
    try {
        & docker compose version *> $null
        if ($LASTEXITCODE -eq 0) {
            & docker compose @Args | Out-Host
            return [int]$LASTEXITCODE
        }
        & docker-compose @Args | Out-Host
        return [int]$LASTEXITCODE
    } finally {
        foreach ($name in $window.Keys) { [Environment]::SetEnvironmentVariable($name, $window[$name]) }
        Pop-Location
    }
}

function Get-DbCredentials {
    if (-not (Test-Path $EnvFile)) {
        throw "ERROR: .env not found. Cannot resolve DATABASE_URL."
    }
    $databaseLine = Get-Content $EnvFile | Where-Object { $_ -match '^\s*DATABASE_URL=' } | Select-Object -First 1
    if (-not $databaseLine) {
        throw "ERROR: DATABASE_URL not found in .env."
    }
    $url = $databaseLine.Split('=', 2)[1].Trim()
    if ($url -notmatch '^mysql://([^:]+):([^@]+)@[^/]+/([^?]+)') {
        throw "ERROR: DATABASE_URL format not recognized."
    }

    return @{
        User = $matches[1]
        Password = $matches[2]
    }
}

function Wait-ForMysqlReady {
    param(
        [Parameter(Mandatory = $true)]
        [string]$DbUser,
        [Parameter(Mandatory = $true)]
        [string]$DbPassword
    )

    # "Stop" would turn the first line docker writes to stderr into an error.
    $ErrorActionPreference = "Continue"
    $maxAttempts = 45
    $attempt = 0
    Write-Host "Waiting for MySQL to accept connections..." -ForegroundColor Yellow
    while ($attempt -lt $maxAttempts) {
        $attempt++
        $answer = docker exec -e MYSQL_PWD=$DbPassword $DbContainerName sh -c "mysql -h127.0.0.1 -u$DbUser -e 'select 1'" 2>&1 | Out-String
        if ($LASTEXITCODE -eq 0) {
            return
        }
        if ($answer -match "Access denied") {
            Write-Host "The database keeps its old password when .env changes. Put the old one back in .env, or" -ForegroundColor Red
            Write-Host "change it inside MySQL first: see docs/SECRETS_ROTATION.md." -ForegroundColor Red
            Write-Host "Never run 'docker compose down -v': it deletes the data." -ForegroundColor Red
            throw "ERROR: MySQL refused the password in DATABASE_URL."
        }
        Start-Sleep -Seconds 2
    }
    throw "ERROR: MySQL did not become ready in time."
}

function Load-FreshSchema {
    if (-not (Test-Path -Path $SchemaFile -PathType Leaf)) {
        throw "ERROR: schema file not found: $SchemaFile"
    }

    $creds = Get-DbCredentials
    Write-Host "Loading fresh schema from 01_schema.sql..." -ForegroundColor Yellow
    $null = docker cp $SchemaFile "${DbContainerName}:/tmp/01_schema.sql" 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to copy 01_schema.sql into DB container."
    }

    docker exec -e MYSQL_PWD=$($creds.Password) $DbContainerName sh -c "mysql -h127.0.0.1 -u$($creds.User) -e 'DROP DATABASE IF EXISTS SUDATTAS' && mysql -h127.0.0.1 -u$($creds.User) < /tmp/01_schema.sql" 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to load fresh schema."
    }
    Write-Host "Fresh schema loaded." -ForegroundColor Green
}

function Test-DbContainer {
    return [bool](docker ps -a --format "{{.Names}}" | Where-Object { $_ -eq $DbContainerName })
}

function Test-DbVolume {
    # docker writes to stderr when the volume is missing, which "Stop" would turn into an error.
    $ErrorActionPreference = "Continue"
    docker volume inspect $DbVolumeName *> $null
    return $LASTEXITCODE -eq 0
}

function Test-DbContainerUsesVolume {
    $mounts = docker inspect --format "{{range .Mounts}}{{.Destination}}={{.Name}};{{end}}" $DbContainerName
    return "$mounts" -like "*/var/lib/mysql=$DbVolumeName;*"
}

# Clone SUDATTAS into SUDATTAS_CLONED for integration tests (TEST_DATABASE_URL), without its
# customers, unsent emails, and waiting bookings and refunds.
function New-TestCopy {
    docker cp (Join-Path $BackendRoot "database\anonymise_test_copy.sql") "${DbContainerName}:/tmp/anonymise_test_copy.sql" | Out-Host
    if ($LASTEXITCODE -ne 0) { return $false }
    docker exec -i -e MYSQL_PWD=$($dbCreds.Password) $DbContainerName sh -c "set -o pipefail; mysql -u$($dbCreds.User) -e 'DROP DATABASE IF EXISTS SUDATTAS_CLONED; CREATE DATABASE SUDATTAS_CLONED;' && mysqldump --set-gtid-purged=OFF -u$($dbCreds.User) SUDATTAS | mysql -u$($dbCreds.User) SUDATTAS_CLONED" | Out-Host
    if ($LASTEXITCODE -ne 0) { return $false }
    docker exec -e MYSQL_PWD=$($dbCreds.Password) $DbContainerName sh -c "mysql -u$($dbCreds.User) SUDATTAS_CLONED < /tmp/anonymise_test_copy.sql" | Out-Host
    return $LASTEXITCODE -eq 0
}

docker ps | Out-Null
if ($LASTEXITCODE -ne 0) { throw "Docker is not running." }
New-Item -ItemType Directory -Force -Path $BackupDir | Out-Null
$dbCreds = Get-DbCredentials

$latestBackup = Get-ChildItem -Path $BackupDir -Filter "db-backup-*.sql" -File |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1 -ExpandProperty FullName
$restoreFile = $null

if ((Test-DbContainer) -and (Test-DbVolume) -and -not (Test-DbContainerUsesVolume)) {
    Write-Host "There are two databases: one in the container '$DbContainerName' and one in the" -ForegroundColor Red
    Write-Host "Docker volume '$DbVolumeName'. Nothing was changed. To keep both safe:" -ForegroundColor Red
    Write-Host "  1. docker start $DbContainerName, then .\backup-db.ps1 (saves the container's data)"
    Write-Host "  2. docker rm -f $DbContainerName"
    Write-Host "  3. .\start-dev.ps1 to use the volume's data, or"
    Write-Host "     .\start-dev.ps1 -RestoreLatest to use the container's data"
    throw "ERROR: Two databases exist."
}

# 1) Back up the current database
if ((Test-Path $PendingFile) -and $DbMode -ne "fresh") {
    $restoreFile = Join-Path $BackupDir (Get-Content $PendingFile -TotalCount 1).Trim()
    Write-Host "The last restore did not finish. Restoring $restoreFile again." -ForegroundColor Yellow
} elseif ((Test-DbContainer) -or (Test-DbVolume)) {
    if (Test-DbContainer) {
        docker start $DbContainerName | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Could not start $DbContainerName to back it up." }
    } else {
        $composeStatus = Invoke-Compose -Args @("up", "-d", "mysql")
        if ($composeStatus -ne 0) { throw "docker compose mysql failed" }
    }
    Wait-ForMysqlReady -DbUser $dbCreds.User -DbPassword $dbCreds.Password
    $backupFile = Join-Path $BackupDir ("db-backup-{0}.sql" -f (Get-Date -Format "yyyyMMdd-HHmmss"))
    & "$BackendRoot\backup-db.ps1" -BackupFile $backupFile
    if ($LASTEXITCODE -ne 0) { throw "Backup failed, so nothing was changed." }

    # A container from before the named volume existed takes its data with it when removed.
    if ($DbMode -eq "preserve-data" -and -not (Test-DbContainerUsesVolume)) {
        Write-Host "Moving the database into the Docker volume '$DbVolumeName'..." -ForegroundColor Yellow
        $restoreFile = $backupFile
    }
} elseif ($DbMode -eq "preserve-data" -and $latestBackup) {
    throw "There is no database, but there are backups. The newest is $latestBackup. Anything saved after it would be missing. Run again with -RestoreLatest to use it, or with -Fresh to start with an empty shop."
}

if ($DbMode -eq "restore-latest" -and -not $restoreFile) {
    if (-not $latestBackup) { throw "No db-backup-*.sql files in '$BackupDir'." }
    $restoreFile = $latestBackup
}
if ($restoreFile) {
    Set-Content -LiteralPath $PendingFile -Value (Split-Path -Leaf $restoreFile) -Encoding Ascii
}

# 2) Replace the containers; the data stays in the volume
Write-Host "Stopping existing sudattas containers..." -ForegroundColor Yellow
$containers = docker ps -a --format "{{.Names}}" | Where-Object { $_ -match "^sudattas" }
if ($containers) {
    foreach ($container in $containers) {
        docker rm -f $container | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Could not remove $container." }
    }
    Write-Host "Removed: $($containers -join ', ')" -ForegroundColor Gray
} else {
    Write-Host "No existing sudattas containers found." -ForegroundColor Gray
}

if ($DbMode -eq "fresh") {
    Remove-Item -LiteralPath $PendingFile -Force -ErrorAction SilentlyContinue
    if (Test-DbVolume) {
        docker volume rm $DbVolumeName | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Could not remove the volume $DbVolumeName." }
    }
}

Write-Host "Starting dependencies (MySQL, Redis, ntfy)..." -ForegroundColor Cyan
$composeStatus = Invoke-Compose -Args @("up", "-d", "mysql", "redis", "ntfy")
if ($composeStatus -ne 0) { throw "docker compose mysql/redis/ntfy failed" }
Wait-ForMysqlReady -DbUser $dbCreds.User -DbPassword $dbCreds.Password

# 3) DB mode
if ($DbMode -eq "fresh") {
    Load-FreshSchema
} elseif ($restoreFile) {
    & "$BackendRoot\restore-db.ps1" -BackupFile $restoreFile
    if ($LASTEXITCODE -ne 0) {
        throw "Restore failed. The data is safe in $restoreFile; run this script again to retry."
    }
}

Write-Host "Applying forward DB migrations..." -ForegroundColor Yellow
& "$BackendRoot\apply-db-migrations.ps1"
if ($LASTEXITCODE -ne 0) { throw "apply-db-migrations.ps1 failed" }

Write-Host "Validating required DB schema..." -ForegroundColor Yellow
if (-not (Test-Path -Path $AssertSchemaScript -PathType Leaf)) {
    throw "Required schema validator not found: $AssertSchemaScript"
}
& $AssertSchemaScript
if ($LASTEXITCODE -ne 0) { throw "assert-required-schema.ps1 failed" }

Write-Host "Regenerating SeaORM entities..." -ForegroundColor Yellow
$entityGenerateScript = Join-Path $BackendRoot "core_db_entities\src\entity\generate.ps1"
if (-not (Test-Path -Path $entityGenerateScript -PathType Leaf)) {
    throw "Entity generation script not found: $entityGenerateScript"
}
$entityDir = Split-Path -Parent $entityGenerateScript
Push-Location $entityDir
try {
    & $entityGenerateScript
    if ($LASTEXITCODE -ne 0) { throw "generate.ps1 exited with $LASTEXITCODE" }
} finally {
    Pop-Location
}

if ($Orm) {
    Write-Host "ORM-only mode (-Orm): skipping Core Operations and GraphQL." -ForegroundColor Yellow
} else {
    Write-Host "Building and starting app services (Core Operations, GraphQL, Caddy)..." -ForegroundColor Cyan
    $composeStatus = Invoke-Compose -Args @("up", "-d", "--build", "core_operations", "graphql", "caddy")
    if ($composeStatus -ne 0) { throw "docker compose core_operations/graphql/caddy failed" }
}

# The shop is up by now, so nothing here may stop the script.
if (Select-String -LiteralPath $EnvFile -Pattern '^\s*APP_ENV="?production' -Quiet) {
    Write-Host "Production server: not making a test copy of the database." -ForegroundColor Gray
} elseif (-not (New-TestCopy)) {
    Write-Host "WARNING: could not make the test copy SUDATTAS_CLONED. Removing it; the tests will not run." -ForegroundColor Red
    docker exec -e MYSQL_PWD=$($dbCreds.Password) $DbContainerName sh -c "mysql -u$($dbCreds.User) -e 'DROP DATABASE IF EXISTS SUDATTAS_CLONED'"
    if ($LASTEXITCODE -ne 0) {
        Write-Host "WARNING: could not remove SUDATTAS_CLONED. It may hold real customer data." -ForegroundColor Red
    }
}

Write-Host "Pruning old DB backups (keeping latest 50)..." -ForegroundColor Yellow
$BackupDirForPrune = $BackupDir
if (Test-Path -Path $BackupDirForPrune -PathType Container) {
    Get-ChildItem -Path $BackupDirForPrune -Filter "db-backup-*.sql" -File -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending |
        Select-Object -Skip 50 |
        ForEach-Object {
            Remove-Item -LiteralPath $_.FullName -Force -ErrorAction SilentlyContinue
            Write-Host "  Removed: $($_.Name)" -ForegroundColor Gray
        }
}

Write-Host ""
if ($Orm) {
    Write-Host "Done (ORM-only). MySQL + Redis + ntfy are running; SeaORM entities were regenerated." -ForegroundColor Green
    Write-Host "  MySQL (3306), Redis (6379), ntfy (8090) - Core Operations / GraphQL were not started." -ForegroundColor Gray
} else {
    Write-Host "Done. All services running in Docker:" -ForegroundColor Green
    Write-Host "  MySQL (3306), Redis (6379), ntfy (8090), Core Operations (50051), GraphQL (8080)" -ForegroundColor Gray
    Write-Host "  Caddy (8000) -> site entry point; run the frontend (npm run dev) and tunnel to http://localhost:8000" -ForegroundColor Gray
}
Write-Host "  DB mode: $DbMode" -ForegroundColor Gray
Write-Host "  SeaORM entities refreshed from current DB schema" -ForegroundColor Gray
Write-Host "  Stop with: docker compose down (keeps the data; never add -v, which deletes it)" -ForegroundColor Gray
