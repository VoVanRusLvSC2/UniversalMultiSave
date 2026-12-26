#define Version "0.49"
#ifndef WizardDir
#define WizardDir "dist"
#endif

#ifndef PayloadDir
#define PayloadDir ".."
#endif

[Setup]
#ifdef IsolatedSmokeTest
AppId=VoVanRusLvSC2.UniversalMultiSave.Smoke
CreateUninstallRegKey=no
UsePreviousAppDir=no
#else
AppId=VoVanRusLvSC2.UniversalMultiSave
#endif
AppName=Universal Multi Save
AppVersion={#Version}
AppPublisher=VoVanRusLvSC2
AppPublisherURL=https://github.com/VoVanRusLvSC2/UniversalMultiSave
DefaultDirName={localappdata}\Programs\Universal Multi Save
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
DefaultGroupName=Universal Multi Save
AllowNoIcons=yes
WizardStyle=modern
OutputDir=dist
OutputBaseFilename=UMS-Installer-{#Version}
Uninstallable=yes
UninstallDisplayName=Universal Multi Save {#Version}
UninstallDisplayIcon={app}\UMS-Setup.exe
Compression=lzma2
SolidCompression=yes
SetupLogging=no
ArchitecturesAllowed=x64compatible
VersionInfoVersion={#Version}.0.0

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "packer\*.txt"; DestDir: "{app}\packer"; Flags: ignoreversion
Source: "{#WizardDir}\UMS-Setup.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\mpyq-license.txt"; DestDir: "{app}"
Source: "..\README.md"; DestDir: "{app}"
Source: "..\docs\ru.md"; DestDir: "{app}\docs"
Source: "{#PayloadDir}\UniversalMultiSave.SC2Mod"; DestDir: "{app}"
Source: "{#PayloadDir}\UniversalMultiSave.SC2Lib"; DestDir: "{app}"
Source: "{#PayloadDir}\UniversalMultiSave_Test.SC2Map"; DestDir: "{app}"

[Icons]
Name: "{group}\Universal Multi Save"; Filename: "{app}\UMS-Setup.exe"
Name: "{group}\Uninstall Universal Multi Save"; Filename: "{uninstallexe}"
Name: "{group}\Open installed files"; Filename: "{app}"
Name: "{autodesktop}\Universal Multi Save"; Filename: "{app}\UMS-Setup.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\UMS-Setup.exe"; Description: "Open Universal Multi Save"; Flags: postinstall nowait skipifsilent
