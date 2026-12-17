# Starts the release build from one fixed place for manual testing.
#
# Windows Firewall keys its rules to the program path, so running the exe from
# each worktree's target folder adds a new pair of rules every time. This copies
# the build to %USERPROFILE%\.sharebhai-dev\sharebhai.exe and starts that copy,
# so Windows asks once and keeps a single entry.
#
# Usage, from the repo root after `cargo build --release`:
#   powershell -File scripts\run.ps1
$ErrorActionPreference = 'Stop'

$src = Join-Path $PSScriptRoot '..\target\release\sharebhai.exe'
if (-not (Test-Path $src)) {
    Write-Host 'No release build found. Run cargo build --release first.'
    exit 1
}

$dir = Join-Path $env:USERPROFILE '.sharebhai-dev'
$dst = Join-Path $dir 'sharebhai.exe'
New-Item -ItemType Directory -Force $dir | Out-Null

# Only one sharebhai may run, and a running exe cannot be replaced.
$running = Get-CimInstance Win32_Process -Filter "Name='sharebhai.exe'"
if ($running) {
    $paths = ($running | Select-Object -ExpandProperty ExecutablePath) -join ', '
    Write-Host "sharebhai is already running ($paths). Quit it from the tray, then run this again."
    exit 1
}

Copy-Item $src $dst -Force
Write-Host "Starting $dst"
Start-Process $dst
