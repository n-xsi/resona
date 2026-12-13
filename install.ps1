# Installs Resona for the current user, with Desktop and Start menu shortcuts.
#
# Run it from an extracted release (next to resona.exe) or from a source checkout, where it
# builds a release binary first (needs Rust):
#
#   powershell -ExecutionPolicy Bypass -File install.ps1

$ErrorActionPreference = 'Stop'

$here = $PSScriptRoot
$exe = Join-Path $here 'resona.exe'
if (-not (Test-Path $exe)) {
    if (-not (Test-Path (Join-Path $here 'Cargo.toml'))) {
        throw 'resona.exe not found. Run this script from the extracted release folder.'
    }
    Write-Host 'Building Resona...'
    Push-Location $here
    try { cargo build --release } finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { throw 'Build failed.' }
    $exe = Join-Path $here 'target\release\resona.exe'
}

$dest = Join-Path $env:LOCALAPPDATA 'Programs\Resona'
New-Item -ItemType Directory -Force $dest | Out-Null
$target = Join-Path $dest 'resona.exe'

# A running Resona keeps its exe locked, but it can still be renamed out of the way.
if (Test-Path $target) {
    $old = Join-Path $dest 'resona.old.exe'
    Remove-Item $old -Force -ErrorAction SilentlyContinue
    Rename-Item $target 'resona.old.exe'
}
Copy-Item $exe $target

$shell = New-Object -ComObject WScript.Shell
$startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
foreach ($dir in [Environment]::GetFolderPath('Desktop'), $startMenu) {
    $lnk = $shell.CreateShortcut((Join-Path $dir 'Resona.lnk'))
    $lnk.TargetPath = $target
    $lnk.WorkingDirectory = $dest
    $lnk.IconLocation = "$target,0"
    $lnk.Description = 'Resona'
    $lnk.Save()
}

Write-Host "Installed to $target"
