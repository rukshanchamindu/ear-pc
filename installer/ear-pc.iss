; Inno Setup script for ear (pc)
; Per-user installation (no admin/UAC prompt required).

#ifndef AppVersion
  #define AppVersion "0.4.0" ; x-release-please-version
#endif

#ifndef SourceExe
  #define SourceExe "..\target\release\ear-pc.exe"
#endif

[Setup]
AppId={{8D6B9E2A-4C71-4A1E-9B0D-E4A1C0F29101}
AppName=ear (pc)
AppVersion={#AppVersion}
AppVerName=ear (pc) v{#AppVersion}
AppPublisher=rukshanchamindu
AppPublisherURL=https://github.com/rukshanchamindu/ear-pc
AppSupportURL=https://github.com/rukshanchamindu/ear-pc/issues
AppUpdatesURL=https://github.com/rukshanchamindu/ear-pc/releases
DefaultDirName={localappdata}\Programs\ear-pc
DefaultGroupName=ear (pc)
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=ear-pc-v{#AppVersion}-setup-x86_64
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
SetupIconFile=..\assets\ear-pc.ico
UninstallDisplayIcon={app}\ear-pc.ico
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop shortcut"; GroupDescription: "Additional options:"; Flags: unchecked
Name: "startup"; Description: "Launch ear (pc) hidden in the system tray at Windows &startup"; GroupDescription: "Additional options:"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "ear-pc.exe"; Flags: ignoreversion
Source: "..\assets\ear-pc.ico"; DestDir: "{app}"; DestName: "ear-pc.ico"; Flags: ignoreversion

[Icons]
Name: "{group}\ear (pc)"; Filename: "{app}\ear-pc.exe"; IconFilename: "{app}\ear-pc.ico"
Name: "{autodesktop}\ear (pc)"; Filename: "{app}\ear-pc.exe"; IconFilename: "{app}\ear-pc.ico"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "ear-pc"; ValueData: """{app}\ear-pc.exe"" --minimized"; Tasks: startup; Flags: uninsdeletevalue

[Run]
Filename: "{app}\ear-pc.exe"; Description: "Launch ear (pc)"; Flags: nowait postinstall skipifsilent
