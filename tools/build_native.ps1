# Build the temporary Python adapter against the same interpreter as the wizard.
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$previousPython = $env:PYO3_PYTHON
Push-Location -LiteralPath $root
try {
    $env:PYO3_PYTHON = python -c "import sys; print(sys.executable)"
    if ($LASTEXITCODE) { throw 'Unable to locate the Python interpreter.' }
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo workspace metadata is unavailable.' }
    cargo build --locked --release -p ums-bridge
    if ($LASTEXITCODE) { throw 'Native Galaxy build failed.' }
    $dll = Join-Path $metadata.target_directory 'release/_ums_native.dll'
    Copy-Item -LiteralPath $dll -Destination 'src/ums_scenario/parser/_ums_native.pyd' -Force
    python -B -c "import sys; sys.path.insert(0,'src'); from ums_scenario.native import core as m; assert m.pairs(list(m.scan('a()'))) == {2:1,1:2} and m.statements('a();','a') == [(0,4,None)]"
    if ($LASTEXITCODE) { throw 'The compiled extension failed its import or delimiter check.' }
} finally {
    $env:PYO3_PYTHON = $previousPython
    Pop-Location
}
