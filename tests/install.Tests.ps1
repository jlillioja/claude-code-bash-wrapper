# Installer test, without network or environment changes: installs a local build into a temp folder, reinstalls while
# that copy runs, then uninstalls. Run from the repo root after `cargo build --release`, in either PowerShell:
#     powershell -NoProfile -ExecutionPolicy Bypass -File tests\install.Tests.ps1
#     pwsh -NoProfile -File tests\install.Tests.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$installer = Join-Path $root 'install.ps1'
$build = Join-Path $root 'target\release\bash.exe'
$dir = Join-Path ([IO.Path]::GetTempPath()) ("cbw-install-test-" + [Guid]::NewGuid())
$failures = 0
function Assert-True([bool]$condition, [string]$message) {
    if ($condition) { Write-Host "ok   $message" } else { Write-Host "FAIL $message"; $script:failures++ }
}

try {
    & $installer -FromFile $build -InstallDir $dir -NoEnvironment | Out-Null
    $installed = Join-Path $dir 'bash.exe'
    Assert-True (Test-Path $installed) 'installs bash.exe'
    Assert-True ((& $installed -c "printf '%s' 'a\\b'") -eq 'a\\b') 'installed copy keeps backslashes'

    $running = Start-Process -FilePath $installed -ArgumentList '-c', '"sleep 3"' -PassThru -WindowStyle Hidden
    Start-Sleep -Milliseconds 500
    & $installer -FromFile $build -InstallDir $dir -NoEnvironment | Out-Null
    Assert-True ((& $installed -c 'echo ok') -eq 'ok') 'reinstalls while the old copy runs'
    Assert-True (@(Get-ChildItem $dir -Filter 'bash.exe.old-*').Count -eq 1) 'keeps the running copy aside'
    $running.WaitForExit()

    & $installer -InstallDir $dir -Uninstall | Out-Null
    Assert-True (-not (Test-Path $dir)) 'uninstall removes the folder once nothing runs'
} finally {
    Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
}
if ($failures) { Write-Host "$failures failed"; exit 1 }
Write-Host 'all passed'
