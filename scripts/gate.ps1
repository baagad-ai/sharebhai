# gate: the project's check runner.
#   scripts\gate.ps1 -Fast   while working (format and lint)
#   scripts\gate.ps1         before calling work done (adds tests and a release build)
#   scripts\gate.ps1 -NativeParity   adds the native island pixel parity check (off by default until P1)
# Exits non-zero on any failed check. Runs only real checks.
param([switch]$Fast, [switch]$NativeParity)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Invoke-Step([string]$Name, [scriptblock]$Command) {
    Write-Host "== $Name"
    & $Command
    if ($LASTEXITCODE -ne 0) {
        Write-Host "FAILED: $Name"
        exit 1
    }
}

if (-not (Test-Path 'Cargo.toml')) {
    Write-Host 'FAILED: no Cargo.toml. The gate cannot check anything.'
    exit 1
}

if (-not (Test-Path 'web\package.json')) {
    Write-Host 'FAILED: web\package.json is missing. The front end cannot be checked.'
    exit 1
}
if (-not (Test-Path 'web\node_modules')) {
    Invoke-Step 'npm ci' { npm --prefix web ci }
}
Invoke-Step 'web ui rules' { npm --prefix web run ui-rules }
Invoke-Step 'web typecheck' { npm --prefix web run typecheck }
Invoke-Step 'web test' { npm --prefix web run test }
Invoke-Step 'web contrast' { npm --prefix web run contrast }
Invoke-Step 'web build' { npm --prefix web run build }
Invoke-Step 'web island frames' { npm --prefix web run layout:island }

Invoke-Step 'third-party notices' { powershell -NoProfile -File scripts\notices.ps1 -Check }
Invoke-Step 'cargo fmt --check' { cargo fmt --all -- --check }
Invoke-Step 'cargo clippy' { cargo clippy --workspace --all-targets -- -D warnings }

if (-not $Fast) {
    Invoke-Step 'web layout' { npm --prefix web run layout }
    Invoke-Step 'cargo test' { cargo test --workspace }
    Invoke-Step 'cargo build --release' { cargo build --release --workspace }
    if ($NativeParity) {
        Invoke-Step 'native parity: oracle' { npm --prefix web run native:oracle }
        Invoke-Step 'native parity: compare' { cargo test -p sharebhai-glass --test parity -- --ignored }
    }
}

Write-Host 'gate: ok'
