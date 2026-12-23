; SPDX-License-Identifier: MIT
; Inno Setup 6 script for the per-user Windows installer.
; Build with scripts\build-installer.ps1 (passes AppVersion, SourceDir, OutputDir).
; Keep this file ASCII-only: Inno Setup reads scripts without a BOM as ANSI.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef SourceDir
  #define SourceDir ".."
#endif
#ifndef OutputDir
  #define OutputDir "..\dist\installer"
#endif

#define AppName "GutoFlow Modeler"
#define AppExe "gutoflow-modeler.exe"
#define AppUrl "https://github.com/ItsGlutos/gutoflow-modeler"

[Setup]
AppId={{650B7580-BAC3-4258-A26C-23A42F1B608E}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=ItsGlutos
AppPublisherURL={#AppUrl}
AppSupportURL={#AppUrl}/issues
AppUpdatesURL={#AppUrl}/releases
AppCopyright=Copyright (C) 2026 ItsGlutos - codigo MIT, documentacao CC BY 4.0
VersionInfoProductName={#AppName}
VersionInfoDescription=Instalador do {#AppName}
VersionInfoCompany=ItsGlutos
VersionInfoCopyright=Copyright (C) 2026 ItsGlutos

; Per-user installation in %LOCALAPPDATA%\Programs: no administrator prompt and
; the in-app updater can run the installer again without elevation.
PrivilegesRequired=lowest
DefaultDirName={autopf}\GutoFlow Modeler
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
AllowNoIcons=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

OutputDir={#OutputDir}
OutputBaseFilename=GutoFlow-Modeler-Setup-{#AppVersion}
SetupIconFile=gutoflow.ico
UninstallDisplayIcon={app}\gutoflow.ico
UninstallDisplayName={#AppName} {#AppVersion}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\LICENSE
InfoBeforeFile=before-install.txt
ChangesAssociations=yes
CloseApplications=yes
RestartApplications=no
SetupLogging=yes
ShowLanguageDialog=no

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "associate"; Description: "Abrir arquivos .bpm com o GutoFlow Modeler"; GroupDescription: "Integracao com o Windows:"; Flags: checkedonce
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\installer\gutoflow.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\CHANGELOG.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE-DOCS.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\AGENTS.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\SECURITY.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\docs\*.png"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#SourceDir}\docs\ROADMAP.md"; DestDir: "{app}\docs"; Flags: ignoreversion
Source: "{#SourceDir}\docs\SECURITY-AUDIT.md"; DestDir: "{app}\docs"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\gutoflow.ico"; Comment: "Abrir o {#AppName}"
Name: "{group}\Guia do usuario"; Filename: "{app}\README.md"; Comment: "Guia do {#AppName}"
Name: "{group}\Desinstalar o {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; IconFilename: "{app}\gutoflow.ico"; Tasks: desktopicon

[Registry]
Root: HKA; Subkey: "Software\Classes\GutoFlow.Modeler.Project"; ValueType: string; ValueName: ""; ValueData: "Projeto do GutoFlow Modeler"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Classes\GutoFlow.Modeler.Project"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "Projeto do GutoFlow Modeler"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\GutoFlow.Modeler.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\gutoflow.ico"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\GutoFlow.Modeler.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#AppExe}"" ""%1"""; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.bpm"; ValueType: string; ValueName: ""; ValueData: "GutoFlow.Modeler.Project"; Tasks: associate

[Run]
Filename: "{app}\{#AppExe}"; Description: "Abrir o {#AppName}"; Flags: nowait postinstall skipifsilent

[Code]
function HasSwitch(const Switch: String): Boolean;
var
  Index: Integer;
begin
  Result := False;
  for Index := 1 to ParamCount do
  begin
    if CompareText(ParamStr(Index), Switch) = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ErrorCode: Integer;
begin
  { The in-app updater runs Setup with /SILENT /RELAUNCH=1 and then closes the
    app. Launch the installed copy again after a successful silent update. }
  if (CurStep = ssPostInstall) and WizardSilent and HasSwitch('/RELAUNCH=1') then
  begin
    ShellExec('open', ExpandConstant('{app}\{#AppExe}'), '', ExpandConstant('{app}'),
      SW_SHOWNORMAL, ewNoWait, ErrorCode);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Current: String;
begin
  { Remove the .bpm association only when it still points to our ProgID; do not
    erase a choice the person made later in Windows Settings. }
  if CurUninstallStep = usUninstall then
  begin
    if RegQueryStringValue(HKCU, 'Software\Classes\.bpm', '', Current) then
    begin
      if CompareText(Current, 'GutoFlow.Modeler.Project') = 0 then
        RegDeleteValue(HKCU, 'Software\Classes\.bpm', '');
    end;
  end;
end;
