# Build from the generated mod components with Python 3.11+, PyInstaller and mpyq.
param([string]$Output = (Join-Path $PSScriptRoot 'dist'))
$ErrorActionPreference = 'Stop'
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("ums-build-" + [guid]::NewGuid())
$mod = Join-Path $PSScriptRoot 'UniversalMultiSave.SC2Mod'
$license = Join-Path $PSScriptRoot '../docs/mpyq-license.txt'
$entry = Join-Path $PSScriptRoot 'setup_ums.py'
python -c 'import mpyq, tkinter, PyInstaller'
if ($LASTEXITCODE) { throw 'Install mpyq and PyInstaller in Python with Tk support.' }
python -m PyInstaller --noconfirm --onefile --windowed --collect-all tkinterdnd2 --add-data "$PSScriptRoot/ums_scenario/catalog/signatures.json;ums_scenario/catalog" --name UMS-Setup `
    --distpath $Output --workpath $work --specpath $work `
    --add-data "$PSScriptRoot/ums_scenario/galaxy;ums_scenario/galaxy" --add-data "$mod;UniversalMultiSave.SC2Mod" --add-data "$license;." $entry
if ($LASTEXITCODE) { throw 'Could not build UMS-Setup.exe.' }
Copy-Item -LiteralPath $license -Destination $Output
