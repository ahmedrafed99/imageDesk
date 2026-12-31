# Builds ImageDesk, installs it for the current user (no admin), adds a Start
# menu shortcut and registers it as an image app.
# Run:  powershell -ExecutionPolicy Bypass -File tools\install.ps1 [-NoSettings]
# -NoSettings skips opening the Windows page where you make it the default.
param([switch]$NoSettings)
$ErrorActionPreference = 'Stop'

$root = Split-Path $PSScriptRoot -Parent
cargo build --release --manifest-path "$root\Cargo.toml"
if ($LASTEXITCODE -ne 0) { throw 'Build failed' }

$dest = Join-Path $env:LOCALAPPDATA 'Programs\ImageDesk'
New-Item -ItemType Directory -Force $dest | Out-Null
foreach ($name in 'imagedesk.exe', 'imagedesk-cli.exe') {
    # Fails if ImageDesk is running: close it and run this again.
    Copy-Item "$root\target\release\$name" $dest -Force
}

$programs = [Environment]::GetFolderPath('Programs')
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut("$programs\ImageDesk.lnk")
$shortcut.TargetPath = "$dest\imagedesk.exe"
$shortcut.Save()

$register = @('register')
if (-not $NoSettings) { $register += '--settings' }
& "$dest\imagedesk-cli.exe" @register
if ($LASTEXITCODE -ne 0) { throw 'Registration failed' }
Write-Host "Installed to $dest"
