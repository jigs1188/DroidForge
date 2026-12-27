; DroidForge Windows installer (per-user, no administrator rights required).
#ifndef AppVersion
#define AppVersion "0.1.0"
#endif
#ifndef SourceDir
#define SourceDir "..\..\target\x86_64-pc-windows-msvc\release"
#endif
#ifndef OutputDir
#define OutputDir "..\..\dist\windows"
#endif
#ifndef AppIcon
#define AppIcon "..\..\crates\droidforge-app\icon.ico"
#endif

[Setup]
AppId={{D1D0F0E1-7E90-4E33-A5A1-D0D0F0A10001}
AppName=DroidForge
AppVersion={#AppVersion}
AppPublisher=DroidForge Contributors
DefaultDirName={localappdata}\Programs\DroidForge
DefaultGroupName=DroidForge
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename=DroidForge-Setup-x64
SetupIconFile={#AppIcon}
UninstallDisplayIcon={app}\droidforge.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "{#SourceDir}\droidforge.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\DroidForge"; Filename: "{app}\droidforge.exe"
Name: "{autodesktop}\DroidForge"; Filename: "{app}\droidforge.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\droidforge.exe"; Description: "Launch DroidForge"; Flags: postinstall nowait skipifsilent