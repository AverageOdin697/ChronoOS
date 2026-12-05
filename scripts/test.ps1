[CmdletBinding()]
param(
    [ValidateRange(1, 600)][int] $TimeoutSeconds = 45,
    [string] $UefiFirmware,
    [string] $UefiVars
)
. "$PSScriptRoot/common.ps1"

if ([bool]$UefiFirmware -ne [bool]$UefiVars) {
    throw 'Pass both -UefiFirmware and -UefiVars for UEFI tests.'
}
$testArgs = @()
$mode = 'bios'
if ($UefiFirmware) {
    $testArgs += @('--uefi-code', (Resolve-Path -LiteralPath $UefiFirmware).Path,
        '--uefi-vars', (Resolve-Path -LiteralPath $UefiVars).Path)
    $mode = 'uefi'
}

$qemu = Find-Qemu
Push-Location -LiteralPath $Repo
try {
    Invoke-Checked (Require-Program 'cargo') @('test', '--locked', '--target-dir', $Target,
        '-p', 'chrono-runtime')
    & "$PSScriptRoot/build.ps1"
    $test = Join-Path $Repo 'tests/qemu_integration.py'
    $log = Join-Path $Dist "qemu-$mode.log"
    Invoke-Checked $VenvPython (@($test, '--qemu', $qemu, '--iso', $Image,
        '--timeout', "$TimeoutSeconds", '--log', $log) + $testArgs)
    Write-Host "Serial transcript: $log"
} finally {
    Pop-Location
}
