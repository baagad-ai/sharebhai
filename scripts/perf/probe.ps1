param(
    [Parameter(Mandatory)][ValidateSet('tree', 'watch')][string]$Mode,
    [int]$TargetPid = 0,
    [int]$ParentPid = 0,
    [int]$IntervalMs = 250,
    [string]$Image = '',
    [int]$Port = 0,
    [string]$Title = '',
    [int]$TimeoutMs = 60000
)
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition (Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'probe.cs'))
if ($Mode -eq 'tree') {
    [Probe]::Run([uint32]$TargetPid, [uint32]$ParentPid, $IntervalMs)
} else {
    [Probe]::Watch($Image, $Port, $Title, $TimeoutMs)
}
