[CmdletBinding()]
param()
. "$PSScriptRoot/common.ps1"

Push-Location -LiteralPath $Repo
try {
    $cargo = Require-Program 'cargo'
    Assert-Limine (Require-Program 'git')
    if ($OnWindows) { $installer = Join-Path $Limine 'limine.exe' }
    else { $installer = Join-Path $Limine 'limine' }
    if (-not ((Test-Path -LiteralPath $VenvPython -PathType Leaf) -and
              (Test-Path -LiteralPath $installer -PathType Leaf))) {
        throw 'Image tools are missing. Run scripts/setup.ps1.'
    }
    Invoke-Checked $cargo @('build', '--locked', '--release', '--target', 'x86_64-unknown-none',
        '--target-dir', $Target, '-p', 'chrono-kernel')
    $kernel = Join-Path $Target 'x86_64-unknown-none/release/chrono-kernel'
    Invoke-Checked $VenvPython @((Join-Path $PSScriptRoot 'make_iso.py'), $Limine, $installer, $kernel, $Image)
    Write-Host "Boot image: $Image"
} finally {
    Pop-Location
}
