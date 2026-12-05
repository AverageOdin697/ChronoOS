[CmdletBinding(SupportsShouldProcess)]
param([switch] $Tools)
. "$PSScriptRoot/common.ps1"

$root = [IO.Path]::GetFullPath($Repo).TrimEnd([IO.Path]::DirectorySeparatorChar)
$names = @('target', 'dist')
if ($PSBoundParameters['Tools']) { $names += '.tools' }
foreach ($name in $names) {
    $path = [IO.Path]::GetFullPath((Join-Path $root $name))
    if ((Split-Path -Parent $path) -ne $root) { throw "Outside the project: $path" }
    if (Test-Path -LiteralPath $path) {
        $item = Get-Item -LiteralPath $path -Force
        if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw "Refusing to recurse into a link: $path"
        }
        if ($PSCmdlet.ShouldProcess($path, 'Remove build files')) {
            Remove-Item -LiteralPath $path -Recurse -Force
        }
    }
}
