# Lists, and with -Remove deletes, the Windows Firewall rules left by
# development builds of sharebhai.
#
# Windows keys each rule to one program path, and its prompt makes a TCP and a
# UDP rule each time. Every worktree, cargo target folder and test exe is a new
# path, so development leaves many duplicate "sharebhai", "phone-share" and
# "*_flow-<hash>" entries in the allowed apps list. Day-to-day runs go through
# scripts\run.ps1, which always starts the same copy, so that copy keeps its
# one pair of rules and this script leaves it alone.
#
# Usage (removing needs an elevated PowerShell):
#   powershell -File scripts\firewall-clean.ps1            # list only
#   powershell -File scripts\firewall-clean.ps1 -Remove    # delete them
param([switch]$Remove)

$ErrorActionPreference = 'Stop'
$keep = Join-Path $env:USERPROFILE '.sharebhai-dev\sharebhai.exe'

function Test-DevBuild([string]$program) {
    if (-not $program -or $program -eq 'Any') { return $false }
    if ($program -ieq $keep) { return $false }
    $leaf = Split-Path $program -Leaf
    # A sharebhai or phone-share exe anywhere, or any exe built inside a
    # phone-share worktree or cargo target folder (the test binaries).
    return ($leaf -match '^(sharebhai|phone-share)\.exe$') -or ($program -match '\\phone-share[^\\]*\\')
}

$found = foreach ($f in Get-NetFirewallApplicationFilter) {
    if (Test-DevBuild $f.Program) {
        $r = $f | Get-NetFirewallRule
        [pscustomobject]@{ Name = $r.Name; DisplayName = $r.DisplayName; Profile = "$($r.Profile)"; Action = "$($r.Action)"; Program = $f.Program }
    }
}

if (-not $found) {
    Write-Host 'No development firewall rules for sharebhai were found.'
    exit 0
}

$found | Sort-Object Program | Format-Table DisplayName, Action, Profile, Program -AutoSize -Wrap
Write-Host "$(@($found).Count) rules for $(@($found | Select-Object -ExpandProperty Program -Unique).Count) programs."

if (-not $Remove) {
    Write-Host 'Nothing was changed. Run again with -Remove, in an elevated PowerShell, to delete them.'
    exit 0
}

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    Write-Host 'Removing firewall rules needs an elevated PowerShell. Nothing was changed.'
    exit 1
}

foreach ($r in $found) { Remove-NetFirewallRule -Name $r.Name }
Write-Host "Removed $(@($found).Count) rules."
