; Resona's Windows installer (Inno Setup 6).
;
; Installs for the current user only, without an admin prompt, to
; %LOCALAPPDATA%\Programs\Resona, so Resona's own updater can replace its exe in place.
;
; Build a release binary first, then:
;
;   iscc /DAppVersion=0.4.1 installer\resona.iss
;
; The setup file is written to target\installer.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef AppExe
  #define AppExe "..\target\release\resona.exe"
#endif

; Never change this: Windows knows an installed Resona by it (and so does the updater).
#ifndef AppId
  #define AppId "D9E05330-9B48-4FB9-BBD0-120B39FE3973"
#endif
; Only changed to try the installer out without touching a real install.
#ifndef AppName
  #define AppName "Resona"
#endif

[Setup]
AppId={{{#AppId}}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Resona contributors
AppPublisherURL=https://github.com/n-xsi/resona
AppSupportURL=https://github.com/n-xsi/resona/issues
AppUpdatesURL=https://github.com/n-xsi/resona/releases
VersionInfoVersion={#AppVersion}
VersionInfoDescription=Resona Setup
PrivilegesRequired=lowest
DefaultDirName={autopf}\Resona
DisableDirPage=auto
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern dynamic
WizardImageFile=wizard-1x.png,wizard-2x.png
WizardSmallImageFile=wizard-small-1x.png,wizard-small-2x.png
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\resona.exe
UninstallDisplayName={#AppName}
CloseApplications=yes
RestartApplications=no
Compression=lzma2/ultra64
SolidCompression=yes
OutputDir=..\target\installer
OutputBaseFilename=resona-{#AppVersion}-setup

[Tasks]
Name: desktopicon; Description: "Create a &desktop shortcut"

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "resona.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\resona.exe"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\resona.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\resona.exe"; Description: "Open Resona"; Flags: nowait postinstall skipifsilent

[InstallDelete]
; Left over from an update Resona installed itself.
Type: files; Name: "{app}\resona.old.exe"

[UninstallDelete]
Type: files; Name: "{app}\resona.old.exe"

[Code]
// Offer to remove settings and caches too (kept by default, for a reinstall).
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if (CurUninstallStep = usPostUninstall) and not UninstallSilent then
    if MsgBox('Also remove your Resona settings, sign-in and cached music?' + #13#10 + #13#10 +
              'Your Spotify account and library are not affected.',
              mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    begin
      DelTree(ExpandConstant('{userappdata}\Resona'), True, True, True);
      DelTree(ExpandConstant('{localappdata}\Resona'), True, True, True);
    end;
end;
