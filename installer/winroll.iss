#ifndef PackageDir
  #error PackageDir must point to the staged public package
#endif
#ifndef OutputDir
  #error OutputDir must point to the release output directory
#endif
#ifndef AppVersion
  #error AppVersion must be supplied by the package script
#endif

[Setup]
AppId={{4A9106DA-A87A-4CD2-8BD8-2177786DA580}
AppName=WinRoll RS
AppVersion={#AppVersion}
AppPublisher=Kin Tam
AppPublisherURL=https://github.com/jedipi/WinRoll-RS
AppSupportURL=https://github.com/jedipi/WinRoll-RS/issues
DefaultDirName={localappdata}\Programs\WinRoll RS
DefaultGroupName=WinRoll RS
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
MinVersion=10.0.19045
AppMutex=Local\WinRoll-RS.Experiment
CloseApplications=no
RestartApplications=no
UninstallDisplayIcon={app}\winroll.exe
SetupIconFile=..\assets\icons\winroll-expanded.ico
OutputDir={#OutputDir}
OutputBaseFilename=winroll-{#AppVersion}-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "chinesesimplified"; MessagesFile: "languages\ChineseSimplified.isl"
Name: "chinesetraditional"; MessagesFile: "languages\ChineseTraditional.isl"

[CustomMessages]
english.UpdateLocation=The update must use the existing current-user WinRoll RS installation folder.
chinesesimplified.UpdateLocation=更新必须使用当前用户已有的 WinRoll RS 安装文件夹。
chinesetraditional.UpdateLocation=更新必須使用目前使用者既有的 WinRoll RS 安裝資料夾。
english.ExitBeforeUpdate=Exit WinRoll RS through its tray and finish restoring its windows before updating.
chinesesimplified.ExitBeforeUpdate=更新前，请通过托盘退出 WinRoll RS，并完成窗口恢复。
chinesetraditional.ExitBeforeUpdate=更新前，請透過系統匣結束 WinRoll RS，並完成視窗還原。

[Files]
Source: "{#PackageDir}\winroll.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PackageDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PackageDir}\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PackageDir}\RUST-COPYRIGHT.html"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#PackageDir}\SHA256SUMS.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\WinRoll RS"; Filename: "{app}\winroll.exe"
Name: "{group}\Uninstall WinRoll RS"; Filename: "{uninstallexe}"

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "WinRoll RS"; Flags: dontcreatekey uninsdeletevalue

[Code]
var
  UpdateMode: Boolean;

function InitializeSetup: Boolean;
var
  I: Integer;
begin
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/WINROLLUPDATE') = 0 then
      UpdateMode := True;
  Result := ProcessorArchitecture = paX64;
  if not Result then
    SuppressibleMsgBox('WinRoll RS requires x64 Windows 10 22H2 or Windows 11 21H2 or newer.',
      mbCriticalError, MB_OK, IDOK);
end;

procedure InitializeWizard;
begin
  if UpdateMode then
    WizardForm.CancelButton.Enabled := False;
end;

procedure CancelButtonClick(CurPageID: Integer; var Cancel, Confirm: Boolean);
begin
  if UpdateMode then
    Cancel := False;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Location: String;
begin
  Result := '';
  if UpdateMode then begin
    if not RegQueryStringValue(HKCU64,
      'Software\Microsoft\Windows\CurrentVersion\Uninstall\{4A9106DA-A87A-4CD2-8BD8-2177786DA580}_is1',
      'InstallLocation', Location) then
      Result := CustomMessage('UpdateLocation')
    else if (CompareText(RemoveBackslashUnlessRoot(ExpandFileName(Location)),
        RemoveBackslashUnlessRoot(ExpandFileName(WizardDirValue))) <> 0) or
        not FileExists(AddBackslash(Location) + 'winroll.exe') or
        not FileExists(AddBackslash(Location) + 'unins000.exe') then
      Result := CustomMessage('UpdateLocation');
  end;
  if (Result = '') and CheckForMutexes('Local\WinRoll-RS.Experiment') then
    Result := CustomMessage('ExitBeforeUpdate');
end;
