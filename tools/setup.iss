#define Version GetFileVersion("..\dist\voyager.exe")
#ifdef TestBuild
  #define Prefix "Software\VoyagerSetupTest\"
#else
  #define Prefix ""
#endif
[Setup]
AppName=voyager
AppVersion={#Version}
AppPublisher=zzj62
AppPublisherURL=https://github.com/zzj62/voyager
AppUpdatesURL=https://github.com/zzj62/voyager/releases
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0.19041
DefaultGroupName=voyager
DisableProgramGroupPage=yes
DisableDirPage=yes
SetupIconFile=..\voyager.ico
UninstallDisplayIcon={app}\voyager.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
OutputDir=..\dist
#ifdef TestBuild
AppId=VoyagerSetupTest
DefaultDirName={src}\sandbox
OutputBaseFilename=setup-test
CreateUninstallRegKey=no
#else
AppId=zzj62.voyager
DefaultDirName={localappdata}\Programs\voyager
OutputBaseFilename=voyager-Setup-x64
ChangesAssociations=yes
#endif
[Languages]
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"
[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
[Files]
Source: "..\dist\voyager.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\vista-codecs.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\pdfium.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\PDFium-Licenses.zip"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\Codecs-Licenses.zip"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
#ifdef TestBuild
Name: "{app}\Start\voyager"; Filename: "{app}\voyager.exe"
Name: "{app}\Desktop\voyager"; Filename: "{app}\voyager.exe"; Tasks: desktopicon
#else
Name: "{userprograms}\voyager"; Filename: "{app}\voyager.exe"
Name: "{userdesktop}\voyager"; Filename: "{app}\voyager.exe"; Tasks: desktopicon
#endif
[Registry]
#include "..\target\associations.iss"
#ifndef TestBuild
[Run]
Filename: "{app}\voyager.exe"; Description: "{cm:LaunchProgram,voyager}"; Flags: postinstall nowait skipifsilent
Filename: "ms-settings:defaultapps"; Description: "Elegir aplicaciones predeterminadas"; Languages: es; Flags: shellexec postinstall nowait unchecked skipifsilent
Filename: "ms-settings:defaultapps"; Description: "Choose default apps"; Languages: en; Flags: shellexec postinstall nowait unchecked skipifsilent
[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var OldPath: String;
begin
  if (CurStep = ssPostInstall) and RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\VoyagerVistaPrevia', 'InstallLocation', OldPath) and (CompareText(OldPath, ExpandConstant('{app}')) = 0) then
  begin
    RegDeleteKeyIncludingSubkeys(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\VoyagerVistaPrevia');
    DeleteFile(ExpandConstant('{app}\Instalar.ps1'));
  end;
end;
#endif
