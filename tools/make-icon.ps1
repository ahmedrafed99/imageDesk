# Regenerates assets/icon.ico from assets/icon.svg using ImageDesk itself.
# Run from anywhere:  powershell -ExecutionPolicy Bypass -File tools\make-icon.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
cargo run --release --manifest-path "$root\Cargo.toml" --bin imagedesk-cli -- `
    convert "$root\assets\icon.svg" --to ico --force
exit $LASTEXITCODE
