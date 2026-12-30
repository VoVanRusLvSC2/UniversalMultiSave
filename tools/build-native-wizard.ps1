# Build an isolated native preview. Never overwrite an installed wizard.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Destination)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$src = Join-Path $root 'src'
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
if (Test-Path -LiteralPath $dest) { throw 'Choose a new output directory.' }
if ($dest.StartsWith("$src\", [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Build outside the source directory.'
}
Push-Location $root
try {
    cargo build --locked --release -p ums-map --bin ums-wizard --bin ums-map
    if ($LASTEXITCODE) { throw 'Rust build failed.' }
    $metadata = cargo metadata --format-version 1 --no-deps --locked
    if ($LASTEXITCODE) { throw 'Cargo metadata failed.' }
    $target = ($metadata | ConvertFrom-Json).target_directory
    $catalog = Join-Path $dest 'ums_scenario/catalog'
    $frontend = Join-Path $dest 'ums_scenario/frontend'
    New-Item -ItemType Directory -Path $catalog, $frontend | Out-Null
    Copy-Item -LiteralPath "$root/LICENSE" -Destination $dest
    Copy-Item -LiteralPath "$src/packer", "$src/UniversalMultiSave.SC2Mod" -Destination $dest -Recurse
    Copy-Item -LiteralPath "$src/ums_scenario/frontend/recovery" -Destination $frontend -Recurse
    Copy-Item -Path "$src/ums_scenario/catalog/*.json" -Destination $catalog
    Copy-Item -LiteralPath "$target/release/ums-wizard.exe", "$target/release/ums-map.exe" -Destination $dest
} finally {
    Pop-Location
}
