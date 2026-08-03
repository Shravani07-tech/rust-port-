# Builds the PyO3 bridge and runs the Version-scoped upstream Python tests.
#
#   .\bridge\build_and_test.ps1
#
# Requires: Rust stable, Python 3, and a checkout of the original repository at
# ../source-original. No maturin needed -- the extension is a plain cdylib that
# Python loads once renamed to .pyd.

# NOTE: deliberately NOT $ErrorActionPreference = "Stop". Windows PowerShell 5.1
# wraps a native command's stderr in an ErrorRecord, so "Stop" aborts on cargo's
# ordinary progress output. Exit codes are checked explicitly instead.
$ErrorActionPreference = "Continue"

$repo = Split-Path -Parent $PSScriptRoot
$bridge = Join-Path $repo "bridge"
$sourceOriginal = Join-Path (Split-Path -Parent $repo) "source-original"

if (-not (Test-Path $sourceOriginal)) {
    Write-Error "original repo not found at $sourceOriginal"
    exit 1
}

if (-not $env:CARGO_TARGET_DIR) {
    $env:CARGO_TARGET_DIR = Join-Path $env:TEMP "semver-bridge-target"
}
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"

Write-Host "==> building bridge (release)" -ForegroundColor Cyan
Push-Location $bridge
cargo build --release
$buildExit = $LASTEXITCODE
Pop-Location
if ($buildExit -ne 0) { Write-Error "cargo build failed"; exit $buildExit }

# Python loads extensions named *.pyd on Windows; cargo emits *.dll.
$ext = Join-Path $bridge "_ext"
New-Item -ItemType Directory -Force $ext | Out-Null
$dll = Join-Path $env:CARGO_TARGET_DIR "release\_semver_rs.dll"
if (-not (Test-Path $dll)) { Write-Error "expected $dll"; exit 1 }
Copy-Item $dll (Join-Path $ext "_semver_rs.pyd") -Force
Write-Host "==> extension staged at $ext" -ForegroundColor Cyan

Write-Host "==> running upstream Python tests" -ForegroundColor Cyan
python (Join-Path $bridge "run_upstream_tests.py") $sourceOriginal $ext
exit $LASTEXITCODE
