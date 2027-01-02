<#
  Rehearse schema migration + rollback on a copy of the database.

  Usage (from backend/):
    .\scripts\rehearse-migration-rollback.ps1 -ApplySchema
    .\scripts\rehearse-migration-rollback.ps1 -ApplySchema -SchemaFile .\database\migrations\next.sql

  The shop's own container (sudattas-mysql) is only read, to take a backup. Everything else
  happens in a throwaway container that is deleted at the end, also when a step fails:
    1) Backs up the shop's database (backup-db.ps1)
    2) Starts the throwaway container
    3) Loads the backup, applies the SQL, checks the required tables and rolls back
       (rehearsal-steps.sh). 01_schema.sql is applied to an empty database, any other file
       on top of the data.
    4) Compares table checksums from before and after; exit code 2 means they differ
#>

param(
    [switch]$ApplySchema,
    [string]$SchemaFile = ""
)

$ErrorActionPreference = "Stop"
$BackendRoot = Split-Path -Parent $PSScriptRoot
$Image = "sudattas-mysql:local"
$Container = "sudattas-rehearsal-$PID"
if (-not $SchemaFile) { $SchemaFile = Join-Path $BackendRoot "database\sql_dump\01_schema.sql" }
if (-not (Test-Path $SchemaFile)) { throw "Schema file not found: $SchemaFile" }

$mode = "none"
if ($ApplySchema) {
    $mode = if ((Split-Path -Leaf $SchemaFile) -eq "01_schema.sql") { "full" } else { "migration" }
}

function Assert-Success {
    param([string]$Step)
    if ($LASTEXITCODE -ne 0) { throw "$Step failed (exit code $LASTEXITCODE)." }
}

Write-Host "== Migration + Rollback Rehearsal ==" -ForegroundColor Cyan
$timestamp = Get-Date -Format "yyyyMMdd-HHmmss"
$rehearsalDir = Join-Path $BackendRoot "database\db-backups\rehearsal"
New-Item -ItemType Directory -Force -Path $rehearsalDir | Out-Null
$backupPath = Join-Path $rehearsalDir "backup-$timestamp.sql"
$preSnapshotPath = Join-Path $rehearsalDir "snapshot-pre-$timestamp.txt"
$postSnapshotPath = Join-Path $rehearsalDir "snapshot-post-$timestamp.txt"

Write-Host "Step 1/4: backing up the shop's database..." -ForegroundColor Yellow
& (Join-Path $BackendRoot "backup-db.ps1") -BackupFile $backupPath
Assert-Success "Backup"

try {
    Write-Host "Step 2/4: starting throwaway container '$Container'..." -ForegroundColor Yellow
    docker run -d --name $Container -e MYSQL_ROOT_PASSWORD=rehearsal -e MYSQL_DATABASE=SUDATTAS $Image --max_allowed_packet=1073741824 | Out-Null
    Assert-Success "Starting the throwaway container"
    $ready = $false
    for ($i = 0; $i -lt 60 -and -not $ready; $i++) {
        docker exec -e MYSQL_PWD=rehearsal $Container sh -c "mysql -h127.0.0.1 -uroot -e 'select 1' >/dev/null 2>&1" | Out-Null
        $ready = $LASTEXITCODE -eq 0
        if (-not $ready) { Start-Sleep -Seconds 2 }
    }
    if (-not $ready) { throw "The throwaway MySQL did not become ready in time." }

    Write-Host "Step 3/4: rehearsing (SQL: $mode)..." -ForegroundColor Yellow
    docker cp $backupPath "${Container}:/tmp/rehearsal-backup.sql"
    Assert-Success "Copying the backup"
    docker cp $SchemaFile "${Container}:/tmp/rehearsal-schema.sql"
    Assert-Success "Copying the SQL file"
    docker cp (Join-Path $PSScriptRoot "rehearsal-steps.sh") "${Container}:/tmp/rehearsal-steps.sh"
    Assert-Success "Copying the rehearsal steps"
    docker exec -e MYSQL_PWD=rehearsal $Container sh -c "sh /tmp/rehearsal-steps.sh $mode"
    Assert-Success "Rehearsal"
    docker cp "${Container}:/tmp/rehearsal-pre.txt" $preSnapshotPath
    Assert-Success "Copying the first snapshot"
    docker cp "${Container}:/tmp/rehearsal-post.txt" $postSnapshotPath
    Assert-Success "Copying the second snapshot"
} finally {
    docker rm -f -v $Container | Out-Null
}

Write-Host "Step 4/4: comparing snapshots..." -ForegroundColor Yellow
if ((Get-FileHash $preSnapshotPath).Hash -ne (Get-FileHash $postSnapshotPath).Hash) {
    Write-Host "Rollback rehearsal completed with snapshot differences." -ForegroundColor Yellow
    Write-Host "Review:"
    Write-Host "  $preSnapshotPath"
    Write-Host "  $postSnapshotPath"
    exit 2
}

Write-Host "Rollback rehearsal completed successfully (pre/post snapshots match)." -ForegroundColor Green
Write-Host "Artifacts:"
Write-Host "  $backupPath"
Write-Host "  $preSnapshotPath"
Write-Host "  $postSnapshotPath"
exit 0
