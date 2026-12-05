[CmdletBinding()]
param()
. "$PSScriptRoot/common.ps1"

Push-Location -LiteralPath $Repo
try {
    $git = Require-Program 'git'
    $rustup = Require-Program 'rustup'
    $python = Find-Program 'python3'
    if ($OnWindows -or -not $python) { $python = Require-Program 'python' }
    Invoke-Checked $python @('-c', "import sys; sys.exit(0 if sys.version_info >= (3, 10) else 'Python 3.10+ is required')")
    Invoke-Checked $rustup @('show', 'active-toolchain')

    New-Item -ItemType Directory -Force -Path $ToolCache | Out-Null
    if (-not (Test-Path -LiteralPath $Limine)) {
        Invoke-Checked $git @('clone', '--quiet', '--depth', '1', '--branch', 'v9.5.0-binary',
            'https://github.com/limine-bootloader/limine.git', $Limine)
    }
    Assert-Limine $git
    if (-not $OnWindows) {
        $cc = Require-Program 'cc'
        Invoke-Checked $cc @('-std=c99', '-O2', '-o', (Join-Path $Limine 'limine'), (Join-Path $Limine 'limine.c'))
    }

    if (-not (Test-Path -LiteralPath $VenvPython -PathType Leaf)) {
        Invoke-Checked $python @('-m', 'venv', (Join-Path $ToolCache 'python'))
    }
    Invoke-Checked $VenvPython @('-m', 'pip', 'install', '--disable-pip-version-check',
        '--require-hashes', '--only-binary=:all:', '-r', (Join-Path $PSScriptRoot 'requirements.txt'))
    try { Write-Host "QEMU: $(Find-Qemu)" }
    catch { Write-Warning $_.Exception.Message }
    Write-Host 'Build dependencies are ready.'
} finally {
    Pop-Location
}
