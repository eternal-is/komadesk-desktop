param(
    [switch]$SmokeTest
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

cargo build --manifest-path Cargo.toml --release -p komadesk-desktop
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$Exe = Join-Path $Root "target\release\komadesk.exe"
if ($SmokeTest) {
    & $Exe --smoke-test
} else {
    Write-Host "Built native KomaDesk at $Exe"
}
