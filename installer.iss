#define MyAppName "Caffeine"
#ifndef MyAppVersion
  #define MyAppVersion GetStringFileInfo("target\release\Caffeine.exe", "ProductVersion")
#endif
#define MyAppPublisher "Caffeine"
#define MyAppExeName "Caffeine.exe"

[Setup]
AppId={{A1B2C3D4-E5F6-7890-ABCD-EF1234567890}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=installer_output
OutputBaseFilename=Caffeine_Setup_{#MyAppVersion}_x64
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
UninstallDisplayName={#MyAppName}
UninstallDisplayIcon={app}\{#MyAppExeName}
AppMutex=Local\Caffeine-Rust
CloseApplications=no
UninstallLogMode=overwrite
RestartApplications=no
ArchitecturesAllowed=x64compatible
SetupIconFile=src\icons\app.ico

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "chinesesimplified"; MessagesFile: "languages\ChineseSimplified.isl"

[Messages]
english.SetupAppRunningError=Please quit %1 from the system tray so it can restore your power settings. Then click OK to continue.
english.UninstallAppRunningError=Please quit %1 from the system tray before uninstalling. This lets it restore your power settings. Then click OK.
chinesesimplified.SetupAppRunningError=请先从系统托盘退出 %1，以便恢复原有电源设置。退出后单击“确定”继续安装。
chinesesimplified.UninstallAppRunningError=卸载前请先从系统托盘退出 %1，以便恢复原有电源设置。退出后单击“确定”继续卸载。

[CustomMessages]
english.OpenPanel=Open the Caffeine control center
chinesesimplified.OpenPanel=打开 Caffeine 控制中心
english.LidRecovery=Your laptop may stay awake with its lid closed. Choose No to restore the original settings under Power & lid in Caffeine or check your Windows lid settings first. Continue uninstalling anyway?
chinesesimplified.LidRecovery=检测到未恢复的合盖设置。继续卸载后，电脑合盖时可能仍不会睡眠。建议选择“否”，先在 Caffeine 的“电源与合盖”中恢复设置，或手动核对 Windows 合盖设置。仍要继续卸载吗？

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "target\release\Caffeine.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Parameters: "--ui"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Parameters: "--ui"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--ui"; Description: "{cm:OpenPanel}"; Flags: nowait postinstall skipifsilent

[Code]
function InitializeUninstall(): Boolean;
begin
  Result := True;
  if FileExists(ExpandConstant('{userappdata}\Caffeine\lid-settings-backup.txt')) then
    Result := SuppressibleMsgBox(CustomMessage('LidRecovery'), mbError, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Startup, Key, Exe: String;
begin
  if CurUninstallStep <> usUninstall then Exit;
  Key := 'Software\Microsoft\Windows\CurrentVersion\Run';
  Exe := ExpandConstant('{app}\{#MyAppExeName}');
  if RegQueryStringValue(HKCU, Key, '{#MyAppName}', Startup) and
     ((CompareText(Startup, '"' + Exe + '"') = 0) or
      (CompareText(Startup, Exe) = 0)) then
    RegDeleteValue(HKCU, Key, '{#MyAppName}');
end;
