# Build from the generated mod components with Python 3.11+, PyInstaller and mpyq.
param([string]$Output = (Join-Path $PSScriptRoot 'dist'))
$ErrorActionPreference = 'Stop'
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("ums-build-" + [guid]::NewGuid())
$mod = Join-Path $PSScriptRoot 'UniversalMultiSave.SC2Mod'
$projectLicense = Join-Path $PSScriptRoot '../LICENSE'
$license = Join-Path $PSScriptRoot '../docs/mpyq-license.txt'
$vmLicense = Join-Path $PSScriptRoot '../docs/quickjs-licenses.txt'
$entry = Join-Path $PSScriptRoot 'setup_ums.py'
python -c 'import mpyq, tkinter, tkinterdnd2, PyInstaller'
if ($LASTEXITCODE) { throw 'Install mpyq, tkinterdnd2 and PyInstaller in Python with Tk support.' }
& (Join-Path $PSScriptRoot '../tools/build_native.ps1')
python -m PyInstaller --hidden-import ums_scenario.parser._ums_native --noconfirm --onefile --windowed --collect-all tkinterdnd2 --add-data "$PSScriptRoot/ums_scenario/frontend/recovery;ums_scenario/frontend/recovery" --add-data "$PSScriptRoot/ums_scenario/catalog/signatures.json;ums_scenario/catalog" --add-data "$PSScriptRoot/ums_scenario/catalog/gui_types.json;ums_scenario/catalog" --add-data "$PSScriptRoot/ums_scenario/catalog/gui_presets.json;ums_scenario/catalog" --add-data "$PSScriptRoot/ums_scenario/catalog/sdk_types.json;ums_scenario/catalog" --add-data "$PSScriptRoot/packer;packer" --name UMS-Setup `
    --distpath $Output --workpath $work --specpath $work `
    --add-data "$PSScriptRoot/ums_scenario/galaxy;ums_scenario/galaxy" --add-data "$mod;UniversalMultiSave.SC2Mod" --add-data "$projectLicense;." --add-data "$license;." --add-data "$vmLicense;." $entry
if ($LASTEXITCODE) { throw 'Could not build UMS-Setup.exe.' }
Copy-Item -LiteralPath $projectLicense,$license,$vmLicense -Destination $Output
