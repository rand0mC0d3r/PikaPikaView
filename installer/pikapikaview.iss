; PikaPikaView Inno Setup Installer Script (per-user, no admin required)
;
; Build examples:
;   ISCC.exe /DAppVersion=0.1.0 /DArch=arm64 installer\pikapikaview.iss
;   ISCC.exe /DAppVersion=0.1.0 /DArch=x64   installer\pikapikaview.iss

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif

#ifndef Arch
  #define Arch "x64"
#endif

#if Arch == "arm64"
  #define RustTarget "aarch64-pc-windows-msvc"
  #define SetupArchAllowed "arm64"
  #define SetupArch64Bit "arm64"
#else
  #define RustTarget "x86_64-pc-windows-msvc"
  #define SetupArchAllowed "x64compatible"
  #define SetupArch64Bit "x64compatible"
#endif

#define AppName "PikaPikaView"
#define AppClsid "{{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}"
#define DllFile "rightclick_shell.dll"

[Setup]
AppId={{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion} ({#Arch})
AppPublisher=PikaPikaView
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed={#SetupArchAllowed}
ArchitecturesInstallIn64BitMode={#SetupArch64Bit}
OutputDir=..\dist
OutputBaseFilename={#AppName}-{#AppVersion}-setup-{#Arch}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
Uninstallable=yes
CreateUninstallRegKey=yes
UninstallDisplayName={#AppName} ({#Arch})
UninstallDisplayIcon={app}\pikapikaview.ico
SetupIconFile=pikapikaview.ico
WizardImageFile=wizard-banner.bmp,wizard-banner-200.bmp
WizardSmallImageFile=wizard-small.bmp,wizard-small-200.bmp
LicenseFile=..\LICENSE
CloseApplications=no
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "..\target\{#RustTarget}\release\{#DllFile}"; DestDir: "{app}"; Flags: ignoreversion restartreplace
Source: "pikapikaview.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Expose the uninstaller in the Start Menu (and Windows Search)
Name: "{autoprograms}\{#AppName}\Uninstall {#AppName}"; Filename: "{uninstallexe}"

[Registry]
; Per-user COM CLSID registration (HKCU, no administrator privileges required)
Root: HKCU; Subkey: "Software\Classes\CLSID\{#AppClsid}"; ValueType: string; ValueName: ""; ValueData: "PikaPikaView Shell Extension"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{#AppClsid}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: "{app}\{#DllFile}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{#AppClsid}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Apartment"

; Register classic context menu handler for JPEG and PNG only
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey

; Clean up legacy handler names if present from earlier builds
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\RustyClicks"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\RustyClicks"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\RustyClicks"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\RightClick"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\RightClick"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\RightClick"; Flags: deletekey dontcreatekey

[UninstallDelete]
Type: dirifempty; Name: "{app}"

[Code]
var
  ExplorerStopped: Boolean;

function InitializeUninstall(): Boolean;
begin
  ExplorerStopped := False;
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    { Stop Explorer so it releases rightclick_shell.dll before deletion }
    if Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM explorer.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    begin
      ExplorerStopped := True;
      Sleep(500);
    end;
  end
  else if (CurUninstallStep = usPostUninstall) and ExplorerStopped then
  begin
    Exec(ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
    ExplorerStopped := False;
  end;
end;
