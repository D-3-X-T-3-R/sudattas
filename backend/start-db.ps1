# Development PC: start MySQL with the shop's data, apply the migrations and rebuild the SeaORM
# entities, without starting the app. The same as .\start-dev.ps1 -Orm, and takes its other options.

& (Join-Path $PSScriptRoot "start-dev.ps1") -Orm @args
exit $LASTEXITCODE
