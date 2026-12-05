[CmdletBinding()]
param(
    [string] $Iso,
    [string] $UefiFirmware,
    [switch] $DebugGdb
)
. "$PSScriptRoot/common.ps1"

if ($Iso) { $Image = $Iso }
if (-not (Test-Path -LiteralPath $Image -PathType Leaf)) {
    throw 'Boot image is missing. Run scripts/build.ps1.'
}
$Image = (Resolve-Path -LiteralPath $Image).Path
$qemuArgs = @('-machine', 'pc,accel=tcg', '-cpu', 'qemu64', '-m', '128M',
    '-boot', 'd', '-cdrom', $Image, '-display', 'none', '-serial', 'mon:stdio',
    '-nic', 'none', '-no-reboot')
if ($UefiFirmware) {
    $qemuArgs += @('-bios', (Resolve-Path -LiteralPath $UefiFirmware).Path)
}
if ($DebugGdb) {
    $qemuArgs += @('-gdb', 'tcp:127.0.0.1:1234', '-S')
}
Invoke-Checked (Find-Qemu) $qemuArgs
