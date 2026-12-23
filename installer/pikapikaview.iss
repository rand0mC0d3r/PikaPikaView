; PikaPikaView Inno Setup Installer Script (per-user, no admin required)
;
; Requires Inno Setup 6.6+ (for dynamic dark mode support).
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
#define AppRepoUrl "https://github.com/rand0mC0d3r/PikaPikaView"
#define DllFile "rightclick_shell.dll"

[Setup]
AppId={{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion} ({#Arch})
AppPublisher=PikaPikaView
AppPublisherURL={#AppRepoUrl}
AppSupportURL={#AppRepoUrl}/issues
AppUpdatesURL={#AppRepoUrl}/releases
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany=PikaPikaView
VersionInfoDescription=PikaPikaView Shell Extension Installer ({#Arch})
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}
VersionInfoCopyright=Copyright (C) PikaPikaView
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed={#SetupArchAllowed}
ArchitecturesInstallIn64BitMode={#SetupArch64Bit}
OutputDir=..\dist
OutputBaseFilename={#AppName}-{#AppVersion}-setup-{#Arch}
Compression=lzma2/ultra64
SolidCompression=yes
ShowLanguageDialog=no
UsePreviousTasks=yes
WizardStyle=modern dynamic
WizardSizePercent=105,105
SetupIconFile=pikapikaview.ico
WizardImageFile=wizard-banner.bmp,wizard-banner-200.bmp
WizardSmallImageFile=wizard-small.bmp,wizard-small-200.bmp
WizardImageFileDynamicDark=wizard-banner-dark.bmp,wizard-banner-dark-200.bmp
WizardSmallImageFileDynamicDark=wizard-small-dark.bmp,wizard-small-dark-200.bmp
Uninstallable=yes
CreateUninstallRegKey=yes
UninstallDisplayName={#AppName} ({#Arch})
UninstallDisplayIcon={app}\pikapikaview.ico
LicenseFile=..\LICENSE
CloseApplications=no
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
FinishedLabel=Setup has finished installing [name] on your computer.%n%nHow to use it:%nRight-click any supported image and choose "Show more options" (or press Shift+F10) to preview it in the classic context menu.
FinishedLabelNoIcons=Setup has finished installing [name] on your computer.%n%nHow to use it:%nRight-click any supported image and choose "Show more options" (or press Shift+F10) to preview it in the classic context menu.

[Tasks]
Name: "ext_jpg"; Description: "JPEG images (.jpg, .jpeg)"; GroupDescription: "Register preview handler for:"; Flags: checkedonce
Name: "ext_png"; Description: "PNG images (.png)"; GroupDescription: "Register preview handler for:"; Flags: checkedonce
Name: "ext_bmp"; Description: "BMP images (.bmp, .dib)"; GroupDescription: "Register preview handler for:"; Flags: checkedonce
Name: "ext_gif"; Description: "GIF images (.gif)"; GroupDescription: "Register preview handler for:"; Flags: checkedonce
Name: "ext_tiff"; Description: "TIFF images (.tif, .tiff)"; GroupDescription: "Register preview handler for:"; Flags: checkedonce
Name: "ext_ico"; Description: "ICO icons (.ico)"; GroupDescription: "Register preview handler for:"; Flags: checkedonce
Name: "ext_jxr"; Description: "JPEG XR images (.jxr, .hdp, .wdp)"; GroupDescription: "Register preview handler for:"; Flags: checkedonce
Name: "open_on_click"; Description: "Open image in default viewer when clicking the preview"; GroupDescription: "Behavior:"; Flags: checkedonce
Name: "size_192"; Description: "Small (192 px)"; GroupDescription: "Preview size:"; Flags: exclusive unchecked
Name: "size_256"; Description: "Default (256 px)"; GroupDescription: "Preview size:"; Flags: exclusive
Name: "size_384"; Description: "Large (384 px)"; GroupDescription: "Preview size:"; Flags: exclusive unchecked
Name: "size_512"; Description: "Extra large (512 px)"; GroupDescription: "Preview size:"; Flags: exclusive unchecked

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

; Register classic context menu handler for selected image formats
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_jpg
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_jpg
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_png
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.bmp\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_bmp
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.dib\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_bmp
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gif\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_gif
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tif\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_tiff
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tiff\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_tiff
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.ico\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_ico
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jxr\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_jxr
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.hdp\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_jxr
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.wdp\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Tasks: ext_jxr

; Remove extension registrations if the user unchecked them during reinstall/upgrade
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_jpg')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_jpg')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_png')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.bmp\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_bmp')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.dib\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_bmp')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gif\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_gif')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tif\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_tiff')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tiff\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_tiff')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.ico\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_ico')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jxr\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_jxr')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.hdp\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_jxr')
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.wdp\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not WizardIsTaskSelected('ext_jxr')

; Behavior preferences (read dynamically by PikaPikaView)
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "OpenOnClick"; ValueData: "1"; Flags: uninsdeletekey; Tasks: open_on_click
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "OpenOnClick"; ValueData: "0"; Flags: uninsdeletekey; Check: not WizardIsTaskSelected('open_on_click')
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "192"; Flags: uninsdeletekey; Tasks: size_192
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "256"; Flags: uninsdeletekey; Tasks: size_256
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "384"; Flags: uninsdeletekey; Tasks: size_384
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "512"; Flags: uninsdeletekey; Tasks: size_512

; Clean up legacy handler names if present from earlier builds
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\RustyClicks"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\RustyClicks"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\RustyClicks"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\RightClick"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\RightClick"; Flags: deletekey dontcreatekey
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\RightClick"; Flags: deletekey dontcreatekey

[InstallDelete]
; Remove legacy Start Menu folders from earlier project names
Type: filesandordirs; Name: "{autoprograms}\RustyClicks"
Type: filesandordirs; Name: "{autoprograms}\RightClick"

[Run]
Filename: "{cmd}"; Parameters: "/c taskkill /F /IM explorer.exe >nul 2>&1 & timeout /t 1 /nobreak >nul & start """" explorer.exe"; Description: "Restart Windows Explorer now to activate {#AppName}"; Flags: postinstall nowait runhidden skipifsilent; Check: not ExplorerRestartedDuringUpgrade
Filename: "{app}\README.md"; Description: "View README"; Flags: postinstall shellexec skipifsilent unchecked
Filename: "{#AppRepoUrl}/releases"; Description: "Open GitHub Releases"; Flags: postinstall shellexec skipifsilent unchecked

[UninstallDelete]
Type: dirifempty; Name: "{app}"
Type: filesandordirs; Name: "{autoprograms}\RustyClicks"
Type: filesandordirs; Name: "{autoprograms}\RightClick"

[Code]
var
  ExplorerStoppedForInstall: Boolean;
  ExplorerRestarted: Boolean;
  ExplorerStoppedForUninstall: Boolean;

function ExplorerRestartedDuringUpgrade(): Boolean;
begin
  Result := ExplorerRestarted;
end;

function InitializeSetup(): Boolean;
begin
  ExplorerStoppedForInstall := False;
  ExplorerRestarted := False;
  Result := True;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
  ExistingDll: String;
begin
  Result := '';
  ExistingDll := ExpandConstant('{app}\{#DllFile}');

  if FileExists(ExistingDll) then
  begin
    if not WizardSilent() then
    begin
      MsgBox(
        'An existing installation of {#AppName} was detected.' + #13#10 + #13#10 +
        'Windows Explorer will briefly restart to replace {#DllFile} cleanly without requiring a reboot.',
        mbInformation,
        MB_OK
      );
    end;

    if Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM explorer.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) then
    begin
      ExplorerStoppedForInstall := True;
      Sleep(500);
    end;
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  ResultCode: Integer;
begin
  if (CurStep = ssPostInstall) and ExplorerStoppedForInstall then
  begin
    Exec(ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
    ExplorerStoppedForInstall := False;
    ExplorerRestarted := True;
  end;
end;

function InitializeUninstall(): Boolean;
begin
  ExplorerStoppedForUninstall := False;
  Result := True;

  if not UninstallSilent() then
  begin
    if MsgBox(
      'Windows Explorer will briefly restart to unload and remove {#AppName}.' + #13#10 + #13#10 +
      'Continue uninstalling?',
      mbConfirmation,
      MB_YESNO
    ) = IDNO then
    begin
      Result := False;
    end;
  end;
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
      ExplorerStoppedForUninstall := True;
      Sleep(500);
    end;
  end
  else if (CurUninstallStep = usPostUninstall) and ExplorerStoppedForUninstall then
  begin
    Exec(ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
    ExplorerStoppedForUninstall := False;
  end;
end;
