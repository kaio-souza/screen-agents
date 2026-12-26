; Per-user installer (no admin rights). Built in CI with:
;   iscc /DVersion=0.0.2 /DSrc=<folder with screen-agents.exe, assets, README.md, LICENSE> installer.iss
#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
AppId={{6B1F3C2E-5A7D-4E8B-9C21-3D4F5A6B7C8D}
AppName=Screen Agents
AppVersion={#Version}
AppPublisher=Kaio Souza
AppPublisherURL=https://github.com/kaio-souza/screen-agents
DefaultDirName={localappdata}\Programs\screen-agents
DefaultGroupName=Screen Agents
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputBaseFilename=screen-agents-setup
LicenseFile={#Src}\LICENSE
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\screen-agents.exe
CloseApplications=yes

[Files]
Source: "{#Src}\screen-agents.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Src}\README.md"; DestDir: "{app}"
Source: "{#Src}\LICENSE"; DestDir: "{app}"
Source: "{#Src}\assets\*"; DestDir: "{app}\assets"; Flags: recursesubdirs

[Icons]
Name: "{userprograms}\Screen Agents"; Filename: "{app}\screen-agents.exe"

[Run]
Filename: "{app}\screen-agents.exe"; Description: "Start Screen Agents"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Leave Claude Code's settings clean and drop the open-at-login entry.
Filename: "{app}\screen-agents.exe"; Parameters: "uninstall"; Flags: runhidden; RunOnceId: "RemoveHooks"
