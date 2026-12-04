<#
.SYNOPSIS
Installs claude-code-bash-wrapper and points Claude Code at it.

.DESCRIPTION
Downloads the release binary for this machine (x64 or ARM64), checks its SHA-256, installs it as bash.exe, and sets
the user environment variable CLAUDE_CODE_GIT_BASH_PATH to it. Restart Claude Code afterwards (from a new terminal).
Safe to rerun to update, even while Claude Code sessions are using the installed copy: Windows lets a running exe be
renamed, so the old copy is moved aside and removed on a later run.

One line, from PowerShell:
    irm https://raw.githubusercontent.com/jlillioja/claude-code-bash-wrapper/main/install.ps1 | iex
With options:
    & ([scriptblock]::Create((irm https://raw.githubusercontent.com/jlillioja/claude-code-bash-wrapper/main/install.ps1))) -Uninstall

.PARAMETER Version
A release tag such as v0.1.0. Default: the latest release.

.PARAMETER InstallDir
Where bash.exe goes. Default: %LOCALAPPDATA%\Programs\claude-code-bash-wrapper.

.PARAMETER FromFile
Install this bash.exe (a local build, e.g. target\release\bash.exe) instead of downloading.

.PARAMETER NoEnvironment
Do not set CLAUDE_CODE_GIT_BASH_PATH.

.PARAMETER Uninstall
Remove the installed copy and the environment variable.
#>
[CmdletBinding()]
param(
    [string]$Version = 'latest',
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'Programs\claude-code-bash-wrapper'),
    [string]$FromFile,
    [switch]$NoEnvironment,
    [switch]$Uninstall
)

$ErrorActionPreference = 'Stop'
$Repository = 'jlillioja/claude-code-bash-wrapper'
$VariableName = 'CLAUDE_CODE_GIT_BASH_PATH'
$Target = Join-Path $InstallDir 'bash.exe'

function Remove-OldCopies {
    Get-ChildItem -Path $InstallDir -Filter 'bash.exe.old-*' -ErrorAction SilentlyContinue | ForEach-Object {
        try { Remove-Item -LiteralPath $_.FullName -Force -ErrorAction Stop } catch { }  # still running
    }
}

function Move-Aside([string]$Path) {
    if (Test-Path -LiteralPath $Path) {
        Rename-Item -LiteralPath $Path -NewName ("bash.exe.old-{0}" -f [DateTime]::UtcNow.Ticks)
    }
}

function Get-AssetName {
    $architecture = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
    switch ($architecture) {
        'X64' { return 'bash-x86_64.exe' }
        'Arm64' { return 'bash-aarch64.exe' }
        default { throw "Unsupported architecture: $architecture (x64 and ARM64 are built)" }
    }
}

function Get-ReleaseFile([string]$Name, [string]$Destination) {
    $base = if ($Version -eq 'latest') { "https://github.com/$Repository/releases/latest/download" }
            else { "https://github.com/$Repository/releases/download/$Version" }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    Invoke-WebRequest -Uri "$base/$Name" -OutFile $Destination -UseBasicParsing
}

function Get-VerifiedDownload([string]$Directory) {
    $asset = Get-AssetName
    $binary = Join-Path $Directory $asset
    $sums = Join-Path $Directory 'SHA256SUMS.txt'
    Write-Host "Downloading $asset ($Version)..."
    Get-ReleaseFile $asset $binary
    Get-ReleaseFile 'SHA256SUMS.txt' $sums
    $expected = (Get-Content $sums | Where-Object { $_ -match "\s\*?$([regex]::Escape($asset))$" } | Select-Object -First 1)
    if (-not $expected) { throw "SHA256SUMS.txt has no entry for $asset" }
    $expected = ($expected -split '\s+')[0].ToLowerInvariant()
    $actual = (Get-FileHash -Algorithm SHA256 -LiteralPath $binary).Hash.ToLowerInvariant()
    if ($actual -ne $expected) { throw "Checksum mismatch for $asset (expected $expected, got $actual)" }
    return $binary
}

function Find-GitBash {
    $roots = @()
    foreach ($key in 'HKLM:\SOFTWARE\GitForWindows', 'HKCU:\SOFTWARE\GitForWindows') {
        $value = (Get-ItemProperty -Path $key -Name InstallPath -ErrorAction SilentlyContinue).InstallPath
        if ($value) { $roots += $value }
    }
    $git = Get-Command git.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($git) { $roots += (Split-Path (Split-Path $git.Source)); $roots += (Split-Path (Split-Path (Split-Path $git.Source))) }
    $roots += (Join-Path $env:ProgramFiles 'Git'), (Join-Path $env:LOCALAPPDATA 'Programs\Git')
    foreach ($root in $roots) {
        $bash = Join-Path $root 'bin\bash.exe'
        if (Test-Path -LiteralPath $bash) { return $bash }
    }
    return $null
}

function Get-SettingsOverride {
    $settings = Join-Path $env:USERPROFILE '.claude\settings.json'
    if (-not (Test-Path -LiteralPath $settings)) { return $null }
    try { $json = Get-Content -Raw -LiteralPath $settings | ConvertFrom-Json } catch { return $null }
    if ($json.env -and $json.env.$VariableName) { return $json.env.$VariableName }
    return $null
}

if ($Uninstall) {
    if ([Environment]::GetEnvironmentVariable($VariableName, 'User') -eq $Target) {
        [Environment]::SetEnvironmentVariable($VariableName, $null, 'User')
        Write-Host "Removed $VariableName."
    }
    Move-Aside $Target
    Remove-OldCopies
    if (-not (Get-ChildItem -LiteralPath $InstallDir -ErrorAction SilentlyContinue)) {
        Remove-Item -LiteralPath $InstallDir -Force -ErrorAction SilentlyContinue
    }
    Write-Host "Uninstalled. Restart Claude Code to go back to plain Git Bash (a copy still running is removed on the next install or uninstall)."
    return
}

$work = Join-Path ([IO.Path]::GetTempPath()) ("claude-code-bash-wrapper-install-" + [Guid]::NewGuid())
New-Item -ItemType Directory -Path $work | Out-Null
try {
    $source = if ($FromFile) { (Resolve-Path -LiteralPath $FromFile).Path } else { Get-VerifiedDownload $work }
    New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
    Remove-OldCopies
    $staged = Join-Path $InstallDir 'bash.exe.new'
    Copy-Item -LiteralPath $source -Destination $staged -Force
    Move-Aside $Target
    Move-Item -LiteralPath $staged -Destination $Target
    Remove-OldCopies
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host "Installed $Target"

$check = & $Target -c "printf '%s' 'a\\b'"
if ($check -ne 'a\\b') { Write-Warning "Self-check failed: expected a\\b, got '$check'" }
else { Write-Host "Self-check passed: backslashes arrive intact." }

if (-not (Find-GitBash)) {
    Write-Warning "Git for Windows was not found. The wrapper runs Git Bash, so install it (https://git-scm.com/downloads/win), or set BASH_WRAPPER_REAL_BASH to its bash.exe."
}

if (-not $NoEnvironment) {
    [Environment]::SetEnvironmentVariable($VariableName, $Target, 'User')
    $env:CLAUDE_CODE_GIT_BASH_PATH = $Target
    Write-Host "Set $VariableName for your user."
    $override = Get-SettingsOverride
    if ($override -and $override -ne $Target) {
        Write-Warning "~/.claude/settings.json sets $VariableName to '$override', which takes precedence. Change it to '$Target' or remove it."
    }
    Write-Host "Restart Claude Code from a new terminal to use it."
}
