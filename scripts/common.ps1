$ErrorActionPreference = 'Stop'
$Repo = Split-Path -Parent $PSScriptRoot
$ToolCache = Join-Path $Repo '.tools'
$Target = Join-Path $Repo 'target'
$Dist = Join-Path $Repo 'dist'
$Image = Join-Path $Dist 'ChronoOS-v0.1.0-x86_64.iso'
$Limine = Join-Path $ToolCache 'limine-9.5.0'
$LimineCommit = '0765b5db055680471cea3180e8277dcf701847dc'
$OnWindows = [Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT
if ($OnWindows) {
    $VenvPython = Join-Path $ToolCache 'python/Scripts/python.exe'
} else {
    $VenvPython = Join-Path $ToolCache 'python/bin/python'
}

function Find-Program([string] $Name) {
    $command = Get-Command -Name $Name -CommandType Application -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if ($command) { return $command.Source }
}

function Require-Program([string] $Name) {
    $program = Find-Program $Name
    if (-not $program) { throw "Missing $Name. See docs/BUILDING.md for installation instructions." }
    return $program
}

function Invoke-Checked([string] $Program, [string[]] $Arguments) {
    # PowerShell 7 can optionally turn a native exit code into a terminating error.
    $PSNativeCommandUseErrorActionPreference = $false
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program exited with code $LASTEXITCODE." }
}

function Find-Qemu {
    if ($env:CHRONO_QEMU) {
        if (-not (Test-Path -LiteralPath $env:CHRONO_QEMU -PathType Leaf)) {
            throw 'CHRONO_QEMU must point to the QEMU executable.'
        }
        return (Resolve-Path -LiteralPath $env:CHRONO_QEMU).Path
    }
    $program = Find-Program 'qemu-system-x86_64'
    if ($program) { return $program }
    if ($OnWindows) {
        $candidates = @((Join-Path $ToolCache 'qemu/qemu-system-x86_64.exe'))
        if ($env:ProgramFiles) {
            $candidates += Join-Path $env:ProgramFiles 'qemu/qemu-system-x86_64.exe'
        }
        foreach ($candidate in $candidates) {
            if (Test-Path -LiteralPath $candidate -PathType Leaf) { return $candidate }
        }
    }
    throw 'QEMU x86-64 is missing. Install it or set CHRONO_QEMU. See docs/BUILDING.md.'
}

function Assert-Limine([string] $Git) {
    if (-not (Test-Path -LiteralPath (Join-Path $Limine '.git') -PathType Container)) {
        throw 'Limine is missing. Run scripts/setup.ps1.'
    }
    $commit = Invoke-Checked $Git @('-C', $Limine, 'rev-parse', 'HEAD')
    if ($commit -ne $LimineCommit) {
        throw "Unexpected Limine revision in $Limine. Use scripts/clean.ps1 -Tools, then run setup."
    }
    Invoke-Checked $Git @('-C', $Limine, 'diff', '--quiet', 'HEAD', '--')
}
