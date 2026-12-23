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
#define RawClsid "{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}"
#define AppClsid "{{A7AA0327-26DA-4EB4-9AEF-E0F214BEDB55}"
#define AppRepoUrl "https://github.com/rand0mC0d3r/PikaPikaView"
#define DllFile "rightclick_shell.dll"
#define ConfigureExe "PikaPikaView-Configure.exe"
#define ClassicMenuRawClsid "{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}"
#define ClassicMenuClsid "{{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}"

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
FinishedLabel=Setup has finished configuring [name] on your computer.%n%nHow to use it:%nRight-click any supported image and choose "Show more options" (or press Shift+F10) to preview it in the classic context menu.%n%nYou can change formats, behavior, or preview size anytime via "Configure PikaPikaView" in the Start Menu or "Modify" in Installed apps.
FinishedLabelNoIcons=Setup has finished configuring [name] on your computer.%n%nHow to use it:%nRight-click any supported image and choose "Show more options" (or press Shift+F10) to preview it in the classic context menu.%n%nYou can change formats, behavior, or preview size anytime via "Modify" in Installed apps.

[Files]
Source: "..\target\{#RustTarget}\release\{#DllFile}"; DestDir: "{app}"; Flags: ignoreversion restartreplace
Source: "pikapikaview.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Expose Configure and Uninstall in the Start Menu (and Windows Search)
Name: "{autoprograms}\{#AppName}\Configure {#AppName}"; Filename: "{app}\{#ConfigureExe}"; Parameters: "/modify"
Name: "{autoprograms}\{#AppName}\Uninstall {#AppName}"; Filename: "{uninstallexe}"

[Registry]
; Per-user COM CLSID registration (HKCU, no administrator privileges required)
Root: HKCU; Subkey: "Software\Classes\CLSID\{#AppClsid}"; ValueType: string; ValueName: ""; ValueData: "PikaPikaView Shell Extension"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{#AppClsid}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: "{app}\{#DllFile}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\CLSID\{#AppClsid}\InprocServer32"; ValueType: string; ValueName: "ThreadingModel"; ValueData: "Apartment"

; Register "Modify" in Windows Settings -> Installed apps
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppClsid}_is1"; ValueType: string; ValueName: "ModifyPath"; ValueData: """{app}\{#ConfigureExe}"" /modify"; Flags: uninsdeletevalue

; Register classic context menu handler for selected image formats
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(0)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(0)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(1)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.bmp\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(2)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.dib\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(2)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gif\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(3)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tif\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(4)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tiff\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(4)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.ico\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(5)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jxr\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(6)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.hdp\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(6)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.wdp\ShellEx\ContextMenuHandlers\{#AppName}"; ValueType: string; ValueName: ""; ValueData: "{#AppClsid}"; Flags: uninsdeletekey; Check: IsFormatSelected(6)

; Remove extension registrations if the user unchecked them during reinstall/modify
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpg\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(0)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jpeg\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(0)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.png\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(1)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.bmp\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(2)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.dib\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(2)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.gif\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(3)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tif\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(4)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.tiff\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(4)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.ico\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(5)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.jxr\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(6)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.hdp\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(6)
Root: HKCU; Subkey: "Software\Classes\SystemFileAssociations\.wdp\ShellEx\ContextMenuHandlers\{#AppName}"; Flags: deletekey dontcreatekey; Check: not IsFormatSelected(6)

; Behavior and preview size preferences (read dynamically by PikaPikaView)
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "OpenOnClick"; ValueData: "1"; Flags: uninsdeletekey; Check: IsOpenOnClickSelected
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "OpenOnClick"; ValueData: "0"; Flags: uninsdeletekey; Check: not IsOpenOnClickSelected
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "192"; Flags: uninsdeletekey; Check: IsPreviewSizeSelected(0)
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "256"; Flags: uninsdeletekey; Check: IsPreviewSizeSelected(1)
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "384"; Flags: uninsdeletekey; Check: IsPreviewSizeSelected(2)
Root: HKCU; Subkey: "Software\PikaPikaView"; ValueType: dword; ValueName: "PreviewSize"; ValueData: "512"; Flags: uninsdeletekey; Check: IsPreviewSizeSelected(3)

; Optional: enable Windows 10 classic context menu (no uninsdeletekey — uninstall asks the user)
Root: HKCU; Subkey: "Software\Classes\CLSID\{#ClassicMenuClsid}\InprocServer32"; ValueType: string; ValueName: ""; ValueData: ""; Check: IsClassicMenuSelected
Root: HKCU; Subkey: "Software\Classes\CLSID\{#ClassicMenuClsid}"; Flags: deletekey dontcreatekey; Check: not IsClassicMenuSelected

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
Filename: "{app}\README.md"; Description: "View README"; Flags: postinstall shellexec skipifsilent unchecked; Check: not IsModifyMode
Filename: "{#AppRepoUrl}/releases"; Description: "Open GitHub Releases"; Flags: postinstall shellexec skipifsilent unchecked; Check: not IsModifyMode

[UninstallDelete]
Type: files; Name: "{app}\{#ConfigureExe}"
Type: dirifempty; Name: "{app}"
Type: filesandordirs; Name: "{autoprograms}\RustyClicks"
Type: filesandordirs; Name: "{autoprograms}\RightClick"

[Code]
var
  FormatsPage: TInputOptionWizardPage;
  BehaviorPage: TInputOptionWizardPage;
  PreviewSizePage: TInputOptionWizardPage;
  ExplorerStoppedForInstall: Boolean;
  ExplorerRestarted: Boolean;
  ExplorerStoppedForUninstall: Boolean;
  RestoreWin11MenuOnUninstall: Boolean;
  ModifyMode: Boolean;

function IsModifyMode(): Boolean;
begin
  Result := ModifyMode;
end;

function ExplorerRestartedDuringUpgrade(): Boolean;
begin
  Result := ExplorerRestarted;
end;

function IsFormatSelected(Index: Integer): Boolean;
begin
  Result := FormatsPage.Values[Index];
end;

function IsOpenOnClickSelected(): Boolean;
begin
  Result := BehaviorPage.Values[0];
end;

function IsClassicMenuSelected(): Boolean;
begin
  Result := BehaviorPage.Values[1];
end;

function IsClassicMenuEnabled(): Boolean;
begin
  Result := RegKeyExists(
    HKEY_CURRENT_USER,
    'Software\Classes\CLSID\{#ClassicMenuRawClsid}\InprocServer32'
  );
end;

function IsPreviewSizeSelected(SizeIndex: Integer): Boolean;
begin
  Result := PreviewSizePage.SelectedValueIndex = SizeIndex;
end;

function HasCmdFlag(const Flag: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    if CompareText(ParamStr(I), Flag) = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

function IsExtRegistered(const Ext: String): Boolean;
begin
  Result := RegKeyExists(
    HKEY_CURRENT_USER,
    'Software\Classes\SystemFileAssociations\' + Ext + '\ShellEx\ContextMenuHandlers\{#AppName}'
  );
end;

function InitializeSetup(): Boolean;
begin
  ExplorerStoppedForInstall := False;
  ExplorerRestarted := False;
  ModifyMode := HasCmdFlag('/modify');
  Result := True;
end;

procedure InitializeWizard();
var
  HasExisting: Boolean;
  DWordVal: Cardinal;
begin
  FormatsPage := CreateInputOptionPage(
    wpSelectDir,
    'Image Formats',
    'Choose which image formats {#AppName} should preview.',
    'Select the file types to register in the classic context menu:',
    False,
    False
  );
  FormatsPage.Add('JPEG images (.jpg, .jpeg)');
  FormatsPage.Add('PNG images (.png)');
  FormatsPage.Add('BMP images (.bmp, .dib)');
  FormatsPage.Add('GIF images (.gif)');
  FormatsPage.Add('TIFF images (.tif, .tiff)');
  FormatsPage.Add('ICO icons (.ico)');
  FormatsPage.Add('JPEG XR images (.jxr, .hdp, .wdp)');

  BehaviorPage := CreateInputOptionPage(
    FormatsPage.ID,
    'Behavior',
    'Choose how the preview popup behaves.',
    'Configure interaction options:',
    False,
    False
  );
  BehaviorPage.Add('Open image in default viewer when clicking the preview');
  BehaviorPage.Add('Always show classic Windows 10 context menu (skip "Show more options")');

  PreviewSizePage := CreateInputOptionPage(
    BehaviorPage.ID,
    'Preview Size',
    'Choose the maximum thumbnail size.',
    'Select a preset (scaled automatically for display DPI):',
    True,
    False
  );
  PreviewSizePage.Add('Small (192 px)');
  PreviewSizePage.Add('Default (256 px)');
  PreviewSizePage.Add('Large (384 px)');
  PreviewSizePage.Add('Extra large (512 px)');

  HasExisting := RegKeyExists(HKEY_CURRENT_USER, 'Software\Classes\CLSID\{#RawClsid}');
  BehaviorPage.Values[1] := IsClassicMenuEnabled();
  if HasExisting then
  begin
    FormatsPage.Values[0] := IsExtRegistered('.jpg');
    FormatsPage.Values[1] := IsExtRegistered('.png');
    FormatsPage.Values[2] := IsExtRegistered('.bmp');
    FormatsPage.Values[3] := IsExtRegistered('.gif');
    FormatsPage.Values[4] := IsExtRegistered('.tif');
    FormatsPage.Values[5] := IsExtRegistered('.ico');
    FormatsPage.Values[6] := IsExtRegistered('.jxr');

    if RegQueryDWordValue(HKEY_CURRENT_USER, 'Software\{#AppName}', 'OpenOnClick', DWordVal) then
      BehaviorPage.Values[0] := DWordVal <> 0
    else
      BehaviorPage.Values[0] := True;

    if RegQueryDWordValue(HKEY_CURRENT_USER, 'Software\{#AppName}', 'PreviewSize', DWordVal) then
    begin
      case DWordVal of
        192: PreviewSizePage.SelectedValueIndex := 0;
        256: PreviewSizePage.SelectedValueIndex := 1;
        384: PreviewSizePage.SelectedValueIndex := 2;
        512: PreviewSizePage.SelectedValueIndex := 3;
      else
        PreviewSizePage.SelectedValueIndex := 1;
      end;
    end
    else
      PreviewSizePage.SelectedValueIndex := 1;
  end
  else
  begin
    FormatsPage.Values[0] := True;
    FormatsPage.Values[1] := True;
    FormatsPage.Values[2] := True;
    FormatsPage.Values[3] := True;
    FormatsPage.Values[4] := True;
    FormatsPage.Values[5] := True;
    FormatsPage.Values[6] := True;
    BehaviorPage.Values[0] := True;
    PreviewSizePage.SelectedValueIndex := 1;
  end;
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := False;
  if ModifyMode then
  begin
    if (PageID = wpWelcome) or (PageID = wpLicense) or (PageID = wpSelectDir) then
      Result := True;
  end;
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
    if (not WizardSilent()) and (not ModifyMode) then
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
  SrcExe: String;
  DestExe: String;
begin
  if CurStep = ssPostInstall then
  begin
    SrcExe := ExpandConstant('{srcexe}');
    DestExe := ExpandConstant('{app}\{#ConfigureExe}');
    if CompareText(SrcExe, DestExe) <> 0 then
      CopyFile(SrcExe, DestExe, False);

    if ExplorerStoppedForInstall then
    begin
      Exec(ExpandConstant('{win}\explorer.exe'), '', '', SW_SHOWNORMAL, ewNoWait, ResultCode);
      ExplorerStoppedForInstall := False;
      ExplorerRestarted := True;
    end;
  end;
end;

function InitializeUninstall(): Boolean;
begin
  ExplorerStoppedForUninstall := False;
  RestoreWin11MenuOnUninstall := False;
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
      Exit;
    end;

    if IsClassicMenuEnabled() then
    begin
      if MsgBox(
        'The classic Windows 10 context menu is currently enabled.' + #13#10 + #13#10 +
        'Do you want to restore the default Windows 11 context menu?' + #13#10 + #13#10 +
        '  • Yes — Restore the Windows 11 menu' + #13#10 +
        '  • No  — Keep the classic Windows 10 menu',
        mbConfirmation,
        MB_YESNO
      ) = IDYES then
      begin
        RestoreWin11MenuOnUninstall := True;
      end;
    end;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ResultCode: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    if RestoreWin11MenuOnUninstall then
    begin
      RegDeleteKeyIncludingSubkeys(
        HKEY_CURRENT_USER,
        'Software\Classes\CLSID\{#ClassicMenuRawClsid}'
      );
    end;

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
