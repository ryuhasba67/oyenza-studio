; One-click installer for the signed sideloaded MSIX produced by store.yml.
; Windows requires package identity and notification access consent. Install
; the packaged app as the current user; only certificate trust needs elevation.
#ifndef AppVersion
  #define AppVersion "0.2.42"
#endif
#ifndef PackageDir
  #define PackageDir "..\test-copy"
#endif
[Setup]
VersionInfoVersion={#AppVersion}.0
VersionInfoProductVersion={#AppVersion}.0
VersionInfoTextVersion={#AppVersion}
VersionInfoProductTextVersion={#AppVersion}
AppName=Oyenza Studio (Notifications)
AppVersion={#AppVersion}
AppPublisher=Oyenza Studio
PrivilegesRequired=lowest
CreateAppDir=no
Uninstallable=no
DisableWelcomePage=no
OutputDir=..\dist
OutputBaseFilename=Oyenza-Studio-Notifications-Setup
SetupIconFile=..\crates\poni\res\poni.ico
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
MinVersion=10.0.19041

[Files]
Source: "{#PackageDir}\Oyenza-Studio-notifications-test.msix"; Flags: dontcopy
Source: "{#PackageDir}\oyenza-studio-test.cer"; Flags: dontcopy
Source: "{#PackageDir}\Install-Test-Copy.ps1"; Flags: dontcopy

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ExitCode: Integer;
  ScriptPath: String;
begin
  ExtractTemporaryFile('Oyenza-Studio-notifications-test.msix');
#ifdef PackageHash
  if CompareText(GetSHA256OfFile(ExpandConstant('{tmp}\Oyenza-Studio-notifications-test.msix')), '{#PackageHash}') <> 0 then
  begin
    Result := 'The embedded Windows package does not match this build.';
    Exit;
  end;
#endif
  ExtractTemporaryFile('oyenza-studio-test.cer');
  ExtractTemporaryFile('Install-Test-Copy.ps1');
  ScriptPath := ExpandConstant('{tmp}\Install-Test-Copy.ps1');
  if not Exec(ExpandConstant('{sys}\WindowsPowerShell\v1.0\powershell.exe'),
    '-NoProfile -ExecutionPolicy Bypass -File "' + ScriptPath + '" -ExpectedVersion "{#AppVersion}"',
    ExpandConstant('{tmp}'), SW_SHOW, ewWaitUntilTerminated, ExitCode) then
    Result := 'Could not start Windows package installation.'
  else if ExitCode <> 0 then
    Result := 'Windows package installation failed. See the PowerShell output.'
  else
    Result := '';
end;
