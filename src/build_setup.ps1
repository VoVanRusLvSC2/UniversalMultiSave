# Package the same Rust wizard and CLI that are used for offline QA.
# The build never writes to the SC2 installation or an existing distribution.
[CmdletBinding()]
param(
    [string]$Output = (Join-Path $PSScriptRoot '../dist/native'),
    [switch]$Installer,
    [string]$InnoCompiler
)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
if ($Installer) {
    if (!$InnoCompiler) {
        $InnoCompiler = @(
            (Join-Path $env:LOCALAPPDATA 'Programs/Inno Setup 6/ISCC.exe'),
            (Join-Path ([Environment]::GetFolderPath('ProgramFilesX86')) 'Inno Setup 6/ISCC.exe'),
            (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
        ) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
    }
    if (!$InnoCompiler -or !(Test-Path -LiteralPath $InnoCompiler -PathType Leaf)) {
        throw 'Install Inno Setup 6 or provide -InnoCompiler for the optional installer.'
    }
}
& (Join-Path $root 'tools/build-native-wizard.ps1') -Destination $dest -WizardName 'UMS-Setup.exe'
if ($Installer) {
    $package = Join-Path $dest 'Installer'
    New-Item -ItemType Directory -Path $package | Out-Null
    & $InnoCompiler '/Qp' "/O$package" "/DWizardDir=$dest" (Join-Path $PSScriptRoot 'installer.iss')
    if ($LASTEXITCODE) { throw 'Inno Setup could not package the native wizard.' }
}
Write-Output (Join-Path $dest 'UMS-Setup.exe')
