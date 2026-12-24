[Setup]
AppId=CrosshairFR_Vasco
AppName=CrosshairFR
AppVersion=4.0
DefaultDirName={autopf}\CrosshairFR
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=installateur
OutputBaseFilename=CrosshairFR_Installation
UninstallDisplayIcon={app}\crosshairfr.exe
WizardStyle=modern
#if FileExists(AddBackslash(SourcePath) + "icone.ico")
  #define AvecIcone
SetupIconFile=icone.ico
#endif

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Files]
Source: "target\release\crosshairfr.exe"; DestDir: "{app}"; Flags: ignoreversion
#ifdef AvecIcone
Source: "icone.ico"; DestDir: "{app}"; Flags: ignoreversion
#endif

[Icons]
#ifdef AvecIcone
Name: "{autodesktop}\CrosshairFR"; Filename: "{app}\crosshairfr.exe"; IconFilename: "{app}\icone.ico"
Name: "{autoprograms}\CrosshairFR"; Filename: "{app}\crosshairfr.exe"; IconFilename: "{app}\icone.ico"
#else
Name: "{autodesktop}\CrosshairFR"; Filename: "{app}\crosshairfr.exe"
Name: "{autoprograms}\CrosshairFR"; Filename: "{app}\crosshairfr.exe"
#endif

[Run]
Filename: "{app}\crosshairfr.exe"; Description: "Lancer CrosshairFR"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/IM crosshairfr.exe /F"; Flags: runhidden; RunOnceId: "Arret"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM crosshairfr.exe /F', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Sleep(500);
  Result := '';
end;
