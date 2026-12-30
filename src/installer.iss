#define Version "1.0"
#define BuildLabel "1.0 Native Preview"
#ifndef WizardDir
#define WizardDir "..\dist\native"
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
AppId=VoVanRusLvSC2.UniversalMultiSave.NativePreview
#endif
AppName=Universal Multi Save Preview
AppVersion={#BuildLabel}
AppPublisher=VoVanRusLvSC2
AppPublisherURL=https://github.com/VoVanRusLvSC2/UniversalMultiSave
DefaultDirName={localappdata}\Programs\Universal Multi Save Preview
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
DefaultGroupName=Universal Multi Save Preview
AllowNoIcons=yes
WizardStyle=modern
OutputDir=dist
OutputBaseFilename=UMS-Installer-Native-Preview
Uninstallable=yes
UninstallDisplayName=Universal Multi Save {#BuildLabel}
UninstallDisplayIcon={app}\UMS-Setup.exe
Compression=lzma2
SolidCompression=yes
SetupLogging=no
ArchitecturesAllowed=x64compatible
VersionInfoVersion={#Version}.0.0

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#WizardDir}\packer\*"; DestDir: "{app}\packer"; Flags: ignoreversion recursesubdirs
Source: "{#WizardDir}\ums-map.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#WizardDir}\ums_scenario\*"; DestDir: "{app}\ums_scenario"; Flags: ignoreversion recursesubdirs
Source: "{#WizardDir}\UniversalMultiSave.SC2Mod\*"; DestDir: "{app}\UniversalMultiSave.SC2Mod"; Flags: ignoreversion recursesubdirs
Source: "{#WizardDir}\UMS-Setup.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#WizardDir}\LICENSE"; DestDir: "{app}"
Source: "{#WizardDir}\quickjs-licenses.txt"; DestDir: "{app}"
Source: "..\README.md"; DestDir: "{app}"
Source: "..\docs\ru.md"; DestDir: "{app}\docs"
Source: "..\docs\rust-transfer.md"; DestDir: "{app}\docs"
Source: "{#PayloadDir}\UniversalMultiSave.SC2Lib"; DestDir: "{app}"
Source: "{#PayloadDir}\UniversalMultiSave_Test.SC2Map"; DestDir: "{app}"

[Icons]
Name: "{group}\Universal Multi Save"; Filename: "{app}\UMS-Setup.exe"
Name: "{group}\Uninstall Universal Multi Save"; Filename: "{uninstallexe}"
Name: "{group}\Open installed files"; Filename: "{app}"
Name: "{autodesktop}\Universal Multi Save Preview"; Filename: "{app}\UMS-Setup.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\UMS-Setup.exe"; Description: "Open Universal Multi Save"; Flags: postinstall nowait skipifsilent
