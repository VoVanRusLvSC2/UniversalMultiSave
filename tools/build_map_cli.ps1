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
    # Load trusted language tools from the package, never from a map include.
    $compiler = Join-Path $destination 'ums_scenario'
    $frontend = Join-Path $compiler 'frontend'
    $catalog = Join-Path $compiler 'catalog'
    New-Item -ItemType Directory -Path $frontend, $catalog | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'src/ums_scenario/frontend/recovery') -Destination $frontend -Recurse
    foreach ($table in 'sdk_types.json','signatures.json','gui_types.json') {
        Copy-Item -LiteralPath (Join-Path $root "src/ums_scenario/catalog/$table") -Destination $catalog
    }
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination $destination
    $binary = Join-Path $destination 'ums-map.exe'
    $sample = Join-Path $root 'src/UniversalMultiSave_Test.SC2Map'
    $coverage = & $binary --coverage $sample --audit-all
    if ($LASTEXITCODE) { throw 'Packaged Recovery analysis failed.' }
    $report = $coverage | ConvertFrom-Json -AsHashtable
    if ($report.waitCapacity -lt 512 -or $report.functions.Count -eq 0 -or
        !$report.syntaxTrees.Count -or !$report.audit.catalog.Count -or !$report.stateDependencies) {
        throw 'Packaged Recovery returned incomplete coverage.'
    }
    & $binary --help
    if ($LASTEXITCODE) { throw 'Standalone tool did not start.' }
    Get-FileHash -LiteralPath (Join-Path $destination 'ums-map.exe') -Algorithm SHA256
} finally {
    Pop-Location
}
