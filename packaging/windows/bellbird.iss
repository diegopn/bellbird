#ifndef Arch
  #error Arch must be supplied
#endif
#ifndef AppVersion
  #error AppVersion must be supplied
#endif
#ifndef Stage
  #error Stage must be supplied
#endif

[Setup]
AppId=io.github.diegopn.Bellbird
AppName=Bellbird
AppVersion={#AppVersion}
AppPublisher=Bellbird
DefaultDirName={localappdata}\Programs\Bellbird
DefaultGroupName=Bellbird
PrivilegesRequired=lowest
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible and not arm64
ArchitecturesInstallIn64BitMode=x64compatible
#endif
OutputBaseFilename=Bellbird-{#AppVersion}-windows-{#Arch}-setup
Compression=lzma2
SolidCompression=yes
UninstallDisplayIcon={app}\bin\bellbird.exe

[Files]
Source: "{#Stage}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\Bellbird"; Filename: "{app}\bin\bellbird.exe"
Name: "{group}\Uninstall Bellbird"; Filename: "{uninstallexe}"

[Run]
Filename: "{app}\bin\bellbird.exe"; Description: "Launch Bellbird"; Flags: nowait postinstall skipifsilent
