[CmdletBinding()]
param(
    [string] $Iso,
    [string] $UefiFirmware,
    [string] $UefiVars,
    [switch] $ShowDisplay,
    [switch] $DebugGdb
)
. "$PSScriptRoot/common.ps1"

if ($Iso) { $Image = $Iso }
if (-not (Test-Path -LiteralPath $Image -PathType Leaf)) {
    throw 'Boot image is missing. Run scripts/build.ps1.'
}
$Image = (Resolve-Path -LiteralPath $Image).Path
$qemuArgs = @('-machine', 'pc,accel=tcg', '-cpu', 'qemu64', '-m', '128M',
    '-boot', 'd', '-cdrom', $Image, '-serial', 'mon:stdio',
    '-nic', 'none', '-no-reboot')
if (-not $ShowDisplay) {
    $qemuArgs += @('-display', 'none')
}
if ([bool]$UefiFirmware -ne [bool]$UefiVars) {
    throw 'Pass both -UefiFirmware and -UefiVars for UEFI boot.'
}
if ($UefiFirmware) {
    $code = (Resolve-Path -LiteralPath $UefiFirmware).Path.Replace(',', ',,')
    $vars = (Resolve-Path -LiteralPath $UefiVars).Path.Replace(',', ',,')
    $qemuArgs += @('-drive', "if=pflash,unit=0,format=raw,readonly=on,file=$code",
        '-drive', "if=pflash,unit=1,format=raw,snapshot=on,file=$vars")
}
if ($DebugGdb) {
    $qemuArgs += @('-gdb', 'tcp:127.0.0.1:1234', '-S')
}
Invoke-Checked (Find-Qemu) $qemuArgs
