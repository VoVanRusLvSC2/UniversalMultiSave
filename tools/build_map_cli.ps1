# Package the standalone map CLI without a Python build environment.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Output)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$destination = [IO.Path]::GetFullPath($Output, (Get-Location).Path)
if (Test-Path -LiteralPath $destination) { throw 'Choose a new output directory.' }
Push-Location -LiteralPath $root
try {
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo workspace metadata is unavailable.' }
    cargo build --locked --release -p ums-map
    if ($LASTEXITCODE) { throw 'Rust map build failed.' }
    cargo test --locked --release -p ums-map --test operations -- --ignored
    if ($LASTEXITCODE) { throw 'Map installation and recovery failed.' }
    $binary = Join-Path $metadata.target_directory 'release/ums-map.exe'
    New-Item -ItemType Directory -Path $destination -ErrorAction Stop | Out-Null
    Copy-Item -LiteralPath $binary -Destination $destination
    foreach ($asset in 'packer','UniversalMultiSave.SC2Mod') {
        Copy-Item -LiteralPath (Join-Path $root "src/$asset") -Destination $destination -Recurse
    }
    & (Join-Path $destination 'ums-map.exe') --help
    if ($LASTEXITCODE) { throw 'Standalone tool did not start.' }
    Get-FileHash -LiteralPath (Join-Path $destination 'ums-map.exe') -Algorithm SHA256
} finally {
    Pop-Location
}
