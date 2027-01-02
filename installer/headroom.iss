[Setup]
AppName=Headroom
AppVersion=0.1.0
AppPublisher=Headroom
DefaultDirName={localappdata}\Programs\Headroom
DefaultGroupName=Headroom
OutputDir=..\dist
OutputBaseFilename=Headroom-Setup-x64
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\headroom.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\themes\*"; DestDir: "{app}\themes"; Flags: ignoreversion recursesubdirs
Source: "..\skins\*"; DestDir: "{app}\skins"; Flags: ignoreversion recursesubdirs

[Icons]
Name: "{group}\Headroom"; Filename: "{app}\headroom.exe"
Name: "{autodesktop}\Headroom"; Filename: "{app}\headroom.exe"; Tasks: desktopicon

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: unchecked
Name: "startup"; Description: "Launch Headroom at Windows sign-in"; GroupDescription: "Startup:"; Flags: unchecked

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Headroom"; ValueData: """{app}\headroom.exe"" --tray"; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\headroom.exe"; Description: "Launch Headroom"; Flags: nowait postinstall skipifsilent
