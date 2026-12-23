; Timbre's installer (Inno Setup 6), built by "cargo run -p check --release -- installer" from the rust folder
; (rust\check\src\installer.rs), which passes every name below, the version, the staged files and where the installer
; goes: the app's names are in one place there.
;
; Installed for the current Windows user only, with no administrator prompt (Equalizer APO lets every user change its
; config folder, so nothing needs more): the program in %LOCALAPPDATA%\Programs\Timbre, a Start menu shortcut (a
; desktop one if ticked), listed in Windows' Installed apps with its version and an uninstaller. Your files aren't in
; the program's folder: an update replaces the program and keeps them. Uninstalling takes Timbre out of
; Equalizer APO and Start with Windows (--uninstall), and asks before deleting the settings, History and downloaded
; curves; your targets, measurements and saved EQs in Documents\Timbre always stay.
;
; It installs over 1.7.17 (the Python app, called AutoEQ Studio) in place, and 1.7.17's installer over it: the same app
; id and folder, and shortcuts with the same target, arguments and taskbar id, so a pin on the taskbar and Start with
; Windows keep working both ways. For that the program keeps 1.7.17's file name there, runtime\AutoEQ Studio.exe, and
; the icon its own (ProgramExe, ProgramIcon below); only a new installation has Timbre.exe. The program passes over the
; argument app\start.py, an empty file here: 1.7.17's installer looks for it before it asks the program to quit.
; Folders with your settings and files under the old name stay in use as they are (base::places does the same).

#define Needed(str Name) Error("Build it with: cargo run -p check --release -- installer (no " + Name + " was given)")
#ifndef AppName
  #expr Needed("AppName")
#endif
#ifndef AppGuid
  #expr Needed("AppGuid")
#endif
#ifndef TaskbarId
  #expr Needed("TaskbarId")
#endif
#ifndef Mutex
  #expr Needed("Mutex")
#endif
#ifndef ExeName
  #expr Needed("ExeName")
#endif
#ifndef IconName
  #expr Needed("IconName")
#endif
; (1.7.17's: the app's name, its program's file name and its icon's)
#ifndef OldName
  #expr Needed("OldName")
#endif
#ifndef OldExeName
  #expr Needed("OldExeName")
#endif
#ifndef OldIconName
  #expr Needed("OldIconName")
#endif
#ifndef AppVersion
  #expr Needed("AppVersion")
#endif
#ifndef Stage
  #expr Needed("Stage")
#endif
#ifndef OutDir
  #expr Needed("OutDir")
#endif

#define Exe "{app}\runtime\{code:ProgramExe}"
#define Icon "{app}\{code:ProgramIcon}"
; (start.py's path in quotes, written for inside a quoted parameter: "" is one ")
#define Start '""{app}\app\start.py""'
; (the test build, --test-build: every name is its own, so installing and uninstalling it never touches your own
; installation. Its shortcuts can also be sent to a folder of the test's, not your Start menu and desktop)
#ifdef TestBuild
  #define Programs "{param:PROGRAMS|{autoprograms}}"
  #define Desktop "{param:DESKTOP|{autodesktop}}"
#else
  #define Programs "{autoprograms}"
  #define Desktop "{autodesktop}"
#endif

[Setup]
; (the app's id for Windows: never changed, or an update would install a second copy)
AppId={{{#AppGuid}}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppName}
AppComments=Makes EQs for headphones and IEMs, and gives each playback device an EQ with Equalizer APO
VersionInfoVersion={#AppVersion}.0
VersionInfoDescription={#AppName} Setup
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
UsePreviousAppDir=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern dynamic
SetupIconFile={#Stage}\{#IconName}
UninstallDisplayIcon={#Icon}
UninstallDisplayName={#AppName}
OutputDir={#OutDir}
OutputBaseFilename={#AppName} Setup {#AppVersion}
Compression=lzma2/max
SolidCompression=yes
; (Cancel only before the files are copied: the old program is deleted first, and Setup can't bring it back)
AllowCancelDuringInstall=no
; (a running copy is asked to quit by the [Code] below, not by Windows' Restart Manager)
CloseApplications=no
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[InstallDelete]
; (an update: the old program goes first, so no file of the old version is left behind, 1.7.17's Python among them; in
; a folder without the app nothing is deleted: a samples folder there is yours)
Type: filesandordirs; Name: "{app}\app"; Check: AppIsHere
Type: filesandordirs; Name: "{app}\runtime"; Check: AppIsHere
Type: filesandordirs; Name: "{app}\samples"; Check: AppIsHere
Type: filesandordirs; Name: "{app}\first-start"; Check: AppIsHere
; (1.7.17's shortcuts: the ones below take their place)
Type: files; Name: "{#Programs}\{#OldName}.lnk"
Type: files; Name: "{#Desktop}\{#OldName}.lnk"; Tasks: desktopicon

[Files]
Source: "{#Stage}\*"; Excludes: "\runtime\{#ExeName},\{#IconName}"; DestDir: "{app}"; \
  Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Stage}\runtime\{#ExeName}"; DestDir: "{app}\runtime"; DestName: "{code:ProgramExe}"; Flags: ignoreversion
Source: "{#Stage}\{#IconName}"; DestDir: "{app}"; DestName: "{code:ProgramIcon}"; Flags: ignoreversion

[Icons]
Name: "{#Programs}\{#AppName}"; Filename: "{#Exe}"; Parameters: "{#Start}"; WorkingDir: "{app}"; \
  IconFilename: "{#Icon}"; AppUserModelID: "{#TaskbarId}"; \
  Comment: "Makes EQs for headphones and IEMs, and gives each playback device an EQ"
Name: "{#Desktop}\{#AppName}"; Filename: "{#Exe}"; Parameters: "{#Start}"; WorkingDir: "{app}"; \
  IconFilename: "{#Icon}"; AppUserModelID: "{#TaskbarId}"; Tasks: desktopicon

[Run]
Filename: "{#Exe}"; Parameters: "{#Start}"; WorkingDir: "{app}"; Description: "{cm:LaunchProgram,{#AppName}}"; \
  Flags: nowait postinstall skipifsilent

[UninstallRun]
; (quits a running copy, takes Timbre out of Equalizer APO's config.txt and this copy's Start with Windows.
; Windows keeps one list of what to undo for every version installed here: with 1.7.17's own RunOnceId, word for word,
; its entry and this one run once together)
Filename: "{#Exe}"; Parameters: "{#Start} --uninstall"; WorkingDir: "{app}"; Flags: waituntilterminated runhidden; \
  RunOnceId: "TakeOutOfApo"

[UninstallDelete]
; (what the program wrote in its own folder while it ran: 1.7.17's compiled Python files)
Type: filesandordirs; Name: "{app}\app"
Type: filesandordirs; Name: "{app}\runtime"
Type: dirifempty; Name: "{app}"

[Code]
const
  Mutex = '{#Mutex}';  { (the program holds it while it runs) }

var
  Installed: Boolean; { (the app is in the chosen folder already: PrepareToInstall looks) }
  OldNamed: Boolean;  { (the program installed here has 1.7.17's file name: PrepareToInstall looks, before it is deleted) }

{ The file names of the program and its icon: 1.7.17's over 1.7.17, and over each version that was installed over it. }
function ProgramExe(Param: String): String;
begin
  if OldNamed then
    Result := '{#OldExeName}'
  else
    Result := '{#ExeName}';
end;

function AppIsHere(): Boolean;
begin
  Result := Installed;
end;

function ProgramIcon(Param: String): String;
begin
  if OldNamed then
    Result := '{#OldIconName}'
  else
    Result := '{#IconName}';
end;

{ Ask the installed copy to quit (--quit waits until it has), 1.7.17 as this version: its launcher is at the same path
  and needs start.py's. False when it isn't there to ask. }
function QuitInstalled(Dir: String): Boolean;
var
  Exe: String;
  Code, Waited: Integer;
begin
  Exe := Dir + '\runtime\{#OldExeName}';
  if not FileExists(Exe) then
    Exe := Dir + '\runtime\{#ExeName}';
  Result := FileExists(Exe) and FileExists(Dir + '\app\start.py');
  if Result then
  begin
    Exec(Exe, AddQuotes(Dir + '\app\start.py') + ' --quit', Dir, SW_HIDE,
         ewWaitUntilTerminated, Code);
    { (it lets go of the mutex as its last step, a moment after it has answered) }
    Waited := 0;
    while (Code = 0) and CheckForMutexes(Mutex) and (Waited < 5000) do
    begin
      Sleep(50);
      Waited := Waited + 50;
    end;
  end;
end;

{ What the app that runs calls itself: the one installed here is 1.7.17 when it has its screens' code in app\ui (this one
  has none); with none installed here it is a 1.7.17 run from its own folder (this one comes only by Setup). }
function RunningName(Dir: String): String;
begin
  if DirExists(Dir + '\app\ui') or not (FileExists(Dir + '\runtime\{#OldExeName}') or
                                         FileExists(Dir + '\runtime\{#ExeName}')) then
    Result := '{#OldName}'
  else
    Result := '{#AppName}';
end;

{ The app running: close it (the installed copy is asked to quit; another copy, e.g. one run from its own folder, is
  quit by you from its tray icon), or stop. }
function CloseRunning(Dir: String; Silent: Boolean): Boolean;
var
  App: String;
begin
  App := RunningName(Dir);
  Result := True;
  while CheckForMutexes(Mutex) do
  begin
    if Silent then
      QuitInstalled(Dir)
    else if MsgBox(App + ' is open. Close it and continue?' + #13#10#13#10 +
                   '(If it does not close, right-click its icon in the tray. Then click "Exit ' + App + '".)',
                   mbConfirmation, MB_OKCANCEL) = IDOK then
      QuitInstalled(Dir)
    else
    begin
      Result := False;
      Exit;
    end;
    if Silent and CheckForMutexes(Mutex) then
    begin
      Result := False;
      Exit;
    end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  { (its icon too: a Setup that was cut off may have deleted runtime already) }
  OldNamed := FileExists(ExpandConstant('{app}\runtime\{#OldExeName}')) or
              FileExists(ExpandConstant('{app}\{#OldIconName}'));
  Installed := OldNamed or FileExists(ExpandConstant('{app}\runtime\{#ExeName}')) or
               FileExists(ExpandConstant('{app}\{#IconName}'));
  if not CloseRunning(ExpandConstant('{app}'), WizardSilent) then
    Result := RunningName(ExpandConstant('{app}')) + ' is open. Stop it from its icon in the tray. Then start Setup again.';
end;

{ Windows' 260-character limit on paths: rust\check holds the program's deepest file to it (installer.rs, MOST_BELOW). }
function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpSelectDir) and (Length(WizardDirValue) > 130) then
  begin
    { (a silent run logs it and stops) }
    SuppressibleMsgBox('This folder''s path is too long for {#AppName}''s files (the maximum in Windows is 260 ' +
                       'characters). Select a shorter path.', mbError, MB_OK, IDOK);
    Result := False;
  end;
end;

function InitializeUninstall(): Boolean;
begin
  Result := CloseRunning(ExpandConstant('{app}'), UninstallSilent);
end;

{ APPDATA or LOCALAPPDATA as the app reads them, so the folders deleted are the ones it used. }
function EnvTop(Name, Fallback: String): String;
begin
  Result := GetEnv(Name);
  if Result = '' then
    Result := ExpandConstant(Fallback);
  Result := AddBackslash(Result);
end;

{ What the app's folders are called, one name for all: its old one on a PC that had 1.7.17 (base::places, on_old_name). }
function OwnName(): String;
var
  Roaming: String;
begin
  Roaming := EnvTop('APPDATA', '{userappdata}');
  Result := '{#AppName}';
  if FileExists(Roaming + '{#AppName}\settings.json') and FileExists(Roaming + '{#AppName}\app.log') then
    Exit;
  if DirExists(Roaming + '{#OldName}') or DirExists(EnvTop('LOCALAPPDATA', '{localappdata}') + '{#OldName}') or
     DirExists(ExpandConstant('{userdocs}\{#OldName}')) then
    Result := '{#OldName}';
end;

{ Whether the settings, History and downloaded curves go too: your answer; a silent uninstall keeps them. }
function DeleteData(): Boolean;
begin
  if UninstallSilent then
  begin
    Result := False;
#ifdef TestBuild
    { (the test's answer) }
    Result := ExpandConstant('{param:DELETEDATA|no}') = 'yes';
#endif
  end
  else
    Result := MsgBox('Also delete your {#AppName} settings, History and downloaded curves?' + #13#10#13#10 +
                     'Your targets, measurements and saved EQs stay in Documents\' +
                     OwnName() + '.',
                     mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Name, Local: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    { (asked once, before a folder that says it is deleted) }
    Name := OwnName();
    Local := EnvTop('LOCALAPPDATA', '{localappdata}') + Name;
    { (the browser part's working files, made again at each install: nothing of yours) }
    DelTree(Local + '\WebView2', True, True, True);
    if DeleteData() then
    begin
      DelTree(EnvTop('APPDATA', '{userappdata}') + Name, True, True, True);
      { (only the installed app's own parts of it: a copy of 1.7.17 run from a long folder keeps its Python environment
        in venv there) }
      DelTree(Local + '\cache', True, True, True);
      DelTree(Local + '\downloads', True, True, True);
    end;
    { (only when nothing is left in it) }
    RemoveDir(Local);
  end;
end;

{ (what the compiler read, every name put in: rust\check's tests compare the test build's with the real one's) }
#ifdef Written
  #expr SaveToFile(Written)
#endif
