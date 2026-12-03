[Setup]
AppId={{6F3B9C2E-1A44-4E5D-8B7A-9C2D5E1F0A33}
AppName=Astral Client
AppVersion=1.0.0
AppVerName=Astral Client 1.0.0
AppPublisher=Astral Client
DefaultDirName={sd}\AstralLauncher
DirExistsWarning=no
AppendDefaultDirName=no
DefaultGroupName=Astral Client
UninstallDisplayIcon={app}\launcher.exe
SetupIconFile=..\assets\icons\app-icon.ico
OutputDir=..\dist
OutputBaseFilename=launcher-setup
Compression=lzma2
SolidCompression=yes
PrivilegesRequired=admin
WizardStyle=modern
Uninstallable=yes

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcuts:"

[Files]
Source: "..\target\release\launcher.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Astral Client"; Filename: "{app}\launcher.exe"
Name: "{group}\AstralLauncher folder"; Filename: "{app}"
Name: "{autodesktop}\Astral Client"; Filename: "{app}\launcher.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\launcher.exe"; Description: "Launch Astral Client"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}\cache"
Type: filesandordirs; Name: "{app}\natives"
