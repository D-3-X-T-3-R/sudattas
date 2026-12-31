# Dot-sourced by the test scripts. Sets TEST_DATABASE_URL and refuses anything that is not clearly
# a test database, because the tests change and delete rows.

# Takes one value from the shell or, failing that, from backend/.env. Only the values the tests
# need are read: the rest of .env holds live credentials.
function Get-TestSetting([string]$Name) {
    $envFile = Join-Path $PSScriptRoot "..\.env"
    $value = [Environment]::GetEnvironmentVariable($Name)
    if ([string]::IsNullOrWhiteSpace($value) -and (Test-Path $envFile)) {
        $line = Get-Content $envFile | Where-Object { $_ -match "^\s*$Name=" } | Select-Object -First 1
        if ($line) { $value = ($line -split '=', 2)[1].Trim().Trim('"') }
    }
    if ([string]::IsNullOrWhiteSpace($value)) { throw "$Name is missing: set it in backend/.env" }
    return $value
}

$env:TEST_DATABASE_URL = Get-TestSetting 'TEST_DATABASE_URL'
$testSchema = ($env:TEST_DATABASE_URL -split '\?')[0].Split('/')[-1]
if ($testSchema -notmatch 'TEST|CLONED') {
    throw "TEST_DATABASE_URL points at '$testSchema', which is not a test database: its name must contain TEST or CLONED."
}

# .env selects the real email provider and push server; what is set here wins over it.
$env:EMAIL_PROVIDER = "log"
$env:NTFY_URL = "http://127.0.0.1:9"
