; Inno Setup script for CaptionShot (Inno Setup 7; also compiles with 6.x).
; Per-user install: no admin rights, no UAC prompt. Built by build.bat.

#define AppName "CaptionShot"
#define AppVersion "2.2.1"
#define AppExe "CaptionShot.exe"

[Setup]
; Never change AppId: Windows uses it to recognise upgrades of the same app.
AppId={{6E4C2B1A-9F3D-4C7E-A2B8-5D1F0E7C3A94}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=alokstates
AppCopyright=Copyright (c) 2026 alokstates
AppPublisherURL=https://github.com/alokstates/captionshot
VersionInfoVersion={#AppVersion}
PrivilegesRequired=lowest
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=CaptionShot-Setup-{#AppVersion}
SetupIconFile=captionshot.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
; The app holds this mutex while running: setup and uninstall ask to close it first.
AppMutex=Local\CaptionShot_single_instance,CaptionShot_single_instance
CloseApplications=yes
RestartApplications=no

[Tasks]
Name: "startup"; Description: "Start {#AppName} when I sign in to Windows"; GroupDescription: "Options:"
Name: "prtsc"; Description: "Use the Print Screen key for {#AppName} (turns off Snipping Tool's use of it)"; GroupDescription: "Options:"
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Options:"; Flags: unchecked

[InstallDelete]
; 2.0.0 was a Rust build that put its licence files next to the exe; this build ships them
; inside the app folder, so remove the old copies (the Rust library list no longer applies).
Type: files; Name: "{app}\LICENSE.txt"
Type: files; Name: "{app}\NOTICE.md"
Type: files; Name: "{app}\Mukta-OFL.txt"
Type: filesandordirs; Name: "{app}\licenses"

[Files]
Source: "..\dist\CaptionShot\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{group}\Uninstall {#AppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
; An in-app update (/UPDATE) leaves these as the user last set them in Settings.
; Same value name the app's own "Start with Windows" switch uses, so both stay in sync.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "{#AppName}"; ValueData: """{app}\{#AppExe}"""; Flags: uninsdeletevalue; Tasks: startup; Check: not IsUpdate
Root: HKCU; Subkey: "Control Panel\Keyboard"; ValueType: dword; ValueName: "PrintScreenKeyForSnippingEnabled"; ValueData: 0; Tasks: prtsc; Check: not IsUpdate

[Run]
Filename: "{app}\{#AppExe}"; Description: "Start {#AppName} now"; Flags: nowait postinstall skipifsilent
; Settings > Updates runs this installer with /SILENT /UPDATE after quitting the app: open it again.
Filename: "{app}\{#AppExe}"; Flags: nowait; Check: IsUpdate

; Uninstall keeps %APPDATA%\CaptionShot (settings, learned Hindi words) so a reinstall keeps them,
; and leaves the Print Screen setting as the user chose it.

[Code]
function IsUpdate: Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/UPDATE') = 0 then
      Result := True;
end;
