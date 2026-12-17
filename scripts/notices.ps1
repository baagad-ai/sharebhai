# notices: regenerates THIRD-PARTY-NOTICES.md.
#   scripts\notices.ps1          write the file
#   scripts\notices.ps1 -Check   fail if the file is out of date with Cargo.lock or web\package-lock.json
# Rust: cargo-about (cargo install cargo-about --locked --features cli), shipped binary only,
#   Windows target, no build or dev dependencies (settings in about.toml).
# npm: production dependencies from web\package-lock.json (scripts\npm-notices.mjs).
param([switch]$Check)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

function Get-Digest([string]$Path) {
    $text = [IO.File]::ReadAllText((Join-Path $root $Path)).Replace("`r`n", "`n")
    $bytes = [Text.Encoding]::UTF8.GetBytes($text)
    $hash = [Security.Cryptography.SHA256]::Create().ComputeHash($bytes)
    return ([BitConverter]::ToString($hash) -replace '-', '').ToLower()
}

$cargoDigest = Get-Digest 'Cargo.lock'
$npmDigest = Get-Digest 'web\package-lock.json'
$stamp = "Source: Cargo.lock sha256 $cargoDigest, web/package-lock.json sha256 $npmDigest"
$target = Join-Path $root 'THIRD-PARTY-NOTICES.md'

if ($Check) {
    if (-not (Test-Path $target) -or -not (Select-String -Path $target -SimpleMatch -Quiet -Pattern $stamp)) {
        Write-Host 'FAILED: THIRD-PARTY-NOTICES.md is out of date with Cargo.lock or web\package-lock.json.'
        Write-Host 'Regenerate it with: powershell -File scripts\notices.ps1'
        exit 1
    }
    exit 0
}

if (-not (Get-Command cargo-about -ErrorAction SilentlyContinue)) {
    Write-Host 'cargo-about is missing. Install it with: cargo install cargo-about --locked --features cli'
    exit 1
}

$rustFile = Join-Path ([IO.Path]::GetTempPath()) 'sharebhai-rust-notices.md'
cargo about generate --manifest-path app/Cargo.toml -c about.toml about.hbs -o $rustFile
if ($LASTEXITCODE -ne 0) { exit 1 }

$npmRaw = node scripts/npm-notices.mjs
if ($LASTEXITCODE -ne 0) { exit 1 }
$npmLines = @($npmRaw -split "`n")
$npmBody = ($npmLines | Select-Object -Skip 1) -join "`n"

$rustBody = [IO.File]::ReadAllText($rustFile).Replace("`r`n", "`n").TrimEnd()
$assets = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'notices-assets.md')).Replace("`r`n", "`n").TrimEnd()

$intro = @"
# Third-party notices

sharebhai is MIT licensed (see LICENSE). It includes the software and assets below, each under its own licence. Components under the Mozilla Public License 2.0 (MPL-2.0) are used unmodified, and their source is available from the crate registry at https://crates.io.

$stamp

"@

$out = $intro + "`n" + $assets + "`n`n## Rust crates in the sharebhai binary`n`n" + $rustBody + "`n`n## npm packages in the web UI`n`n" + $npmBody.TrimEnd() + "`n"
[IO.File]::WriteAllText($target, $out, (New-Object Text.UTF8Encoding($false)))
Write-Host "wrote THIRD-PARTY-NOTICES.md"
