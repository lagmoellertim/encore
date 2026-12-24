; Encore's Windows installer (Inno Setup 7). One click: opening it installs Encore for the current user,
; without admin rights, and starts it.
;
;   ISCC /DVersion=1.2.3 /DArch=x64 /DFiles=<folder> /O<folder> /F<name> encore.iss
;
; Files is a folder with exactly what goes onto the PC: encore.exe, ffmpeg.exe, uv.exe, the DLLs and the
; licences. Arch is x64 or arm64.
;
; It also takes over what earlier Encore versions installed (Tauri's NSIS installer, and the MSI of 0.1 and
; 0.2). Their updater starts this installer as `/P /UPDATE /R /ARGS <Encore's arguments>`.
; Encore's own options, next to Inno Setup's (/SILENT, /VERYSILENT, /DIR=…):
;   /P       ask nothing
;   /UPDATE  don't bring back shortcuts that were deleted
;   /R       start Encore afterwards. Only needed with /P, /SILENT and /VERYSILENT; else it always starts.
;   /ARGS …  the arguments it starts with: everything after it belongs to Encore

#ifndef Version
  #error Version is missing (/DVersion=1.2.3)
#endif
#ifndef Arch
  #error Arch is missing (/DArch=x64 or /DArch=arm64)
#endif
#ifndef Files
  #error Files is missing (/DFiles=<folder>)
#endif
#define AppId "de.lagmoellertim.encore"
#define Publisher "Tim-Luca Lagmöller"

[Setup]
AppId={#AppId}
AppName=Encore
AppVersion={#Version}
AppVerName=Encore
AppPublisher={#Publisher}
AppPublisherURL=https://github.com/lagmoellertim/encore
AppCopyright=Copyright © 2026 {#Publisher}
VersionInfoVersion={#Version}
VersionInfoDescription=Encore Setup
SetupIconFile=..\..\..\apps\desktop\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\encore.exe
UninstallDisplayName=Encore
MinVersion=10.0
#if Arch == "arm64"
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
#else
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
#endif
PrivilegesRequired=lowest
DefaultDirName={code:DefaultDir}
Compression=lzma2/max
SolidCompression=yes
; The code below closes Encore: it asks in one sentence, and an update doesn't ask
CloseApplications=no
RestartApplications=no

; One page: the picture, a line of text and the progress
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableFinishedPage=yes
ShowLanguageDialog=no
WizardStyle=modern dark hidebevels
WizardSizePercent=100
WizardBackColor=#0a0a0a
WizardBackImageFile=stage-*.png
WizardImageFile=
WizardSmallImageFile=

[Messages]
SetupAppTitle=Encore
SetupWindowTitle=Encore
UninstallAppTitle=Encore
UninstallAppFullTitle=Encore
ConfirmUninstall=Remove Encore from this PC? Your songs stay.
UninstalledAll=Encore was removed.

[Dirs]
; Setup removes only folders it made: also one from the earlier installer, once it's empty
Name: "{app}"; Flags: uninsalwaysuninstall

[Files]
Source: "{#Files}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[InstallDelete]
; What only the earlier installer wrote
Type: files; Name: "{app}\uninstall.exe"
Type: files; Name: "{app}\binaries\LICENSE.ffmpeg.txt"
Type: files; Name: "{app}\binaries\LICENSE.uv.txt"
Type: dirifempty; Name: "{app}\binaries"
; and its Visual C++ runtime. The files Encore needs come back with [Files].
Type: files; Name: "{app}\concrt140.dll"
Type: files; Name: "{app}\msvcp140*.dll"
Type: files; Name: "{app}\vccorlib140.dll"
Type: files; Name: "{app}\vcruntime140*.dll"

[Icons]
Name: "{userprograms}\Encore"; Filename: "{app}\encore.exe"; WorkingDir: "{app}"; AppUserModelID: "{#AppId}"; Check: WantsShortcut('{userprograms}\Encore.lnk')
Name: "{userdesktop}\Encore"; Filename: "{app}\encore.exe"; WorkingDir: "{app}"; AppUserModelID: "{#AppId}"; Check: WantsShortcut('{userdesktop}\Encore.lnk')

[Run]
Filename: "{app}\encore.exe"; Parameters: "{code:EncoreArgs}"; WorkingDir: "{app}"; Flags: nowait; Check: StartsEncore

[Code]
const
  UninstallRoot = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\';
  // Where the earlier installer kept its folder
  EarlierFolderKey = 'Software\{#Publisher}\Encore';
  WM_COMMAND = $0111;

{ ---------------- Options ---------------- }

function HasOption(const Name: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
  begin
    if CompareText(ParamStr(I), '/ARGS') = 0 then
      Exit; // the rest is Encore's
    if CompareText(ParamStr(I), Name) = 0 then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

function Asks: Boolean;
begin
  Result := not WizardSilent and not HasOption('/P');
end;

function StartsEncore: Boolean;
begin
  Result := Asks or HasOption('/R');
end;

// As they were written, quotes included
function EncoreArgs(Param: String): String;
var
  Tail: String;
  At: Integer;
begin
  Tail := GetCmdTail;
  At := Pos(' /ARGS ', Uppercase(Tail) + ' ');
  if At = 0 then
    Result := ''
  else
    Result := Trim(Copy(Tail, At + 7, Length(Tail)));
end;

function WantsShortcut(Shortcut: String): Boolean;
begin
  Result := not HasOption('/UPDATE') or FileExists(ExpandConstant(Shortcut));
end;

{ ---------------- The copy that is installed ---------------- }

function DefaultDir(Param: String): String;
begin
  if not RegQueryStringValue(HKCU, EarlierFolderKey, '', Result) or (Result = '') then
    Result := ExpandConstant('{localappdata}\Encore');
end;

function InstalledDir: String;
begin
  if not RegQueryStringValue(HKCU, UninstallRoot + '{#AppId}_is1', 'Inno Setup: App Path', Result) then
    Result := DefaultDir('');
end;

// Counts what runs from a folder (Encore, its ffmpeg and uv), and ends it when asked to.
// Windows can't replace the files of a running program.
function RunningFrom(const Dir: String; const Stop: Boolean): Integer;
var
  Locator, Service, Found, Process: Variant;
  I: Integer;
  Path, Under: String;
begin
  Result := 0;
  Under := Lowercase(AddBackslash(Dir));
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Service := Locator.ConnectServer('.', 'root\cimv2');
    Found := Service.ExecQuery('SELECT * FROM Win32_Process WHERE Name = "encore.exe" OR Name = "ffmpeg.exe" OR Name = "uv.exe"');
    for I := 0 to Found.Count - 1 do
    begin
      Process := Found.ItemIndex(I);
      if not VarIsNull(Process.ExecutablePath) then
      begin
        Path := Process.ExecutablePath;
        if Pos(Under, Lowercase(Path)) = 1 then
        begin
          Result := Result + 1;
          if Stop then
            Process.Terminate();
        end;
      end;
    end;
  except
    Log('Looking for a running Encore failed: ' + GetExceptionMessage);
  end;
end;

procedure CloseEncore(const Dir: String; const Patience: Integer);
var
  I: Integer;
begin
  // An Encore that started this update is on its way out: let it finish
  for I := 1 to Patience do
  begin
    if RunningFrom(Dir, False) = 0 then
      Exit;
    Sleep(250);
  end;
  // Twice at least: Encore may have started another ffmpeg meanwhile
  for I := 1 to 20 do
  begin
    if RunningFrom(Dir, True) = 0 then
      Exit;
    Sleep(250);
  end;
end;

// 0.1 and 0.2 came as an MSI too, for all users
procedure RemoveMsi;
var
  Names: TArrayOfString;
  I, Code: Integer;
  Name, Uninstall: String;
begin
  if not RegGetSubkeyNames(HKLM64, UninstallRoot, Names) then
    Exit;
  for I := 0 to GetArrayLength(Names) - 1 do
    if RegQueryStringValue(HKLM64, UninstallRoot + Names[I], 'DisplayName', Name) and (Name = 'Encore')
      and RegQueryStringValue(HKLM64, UninstallRoot + Names[I], 'UninstallString', Uninstall)
      and (Pos('msiexec', Lowercase(Uninstall)) = 1) then
    begin
      Log('Removing the MSI ' + Names[I]);
      if WizardSilent then
        Exec(ExpandConstant('{sys}\msiexec.exe'), '/x ' + Names[I] + ' /qn /norestart', '', SW_SHOW, ewWaitUntilTerminated, Code)
      else
        Exec(ExpandConstant('{sys}\msiexec.exe'), '/x ' + Names[I] + ' /passive /norestart', '', SW_SHOW, ewWaitUntilTerminated, Code);
      Log('msiexec ended with ' + IntToStr(Code));
    end;
end;

{ ---------------- Installing ---------------- }

function InitializeSetup: Boolean;
begin
  Result := True;
  if Asks and (RunningFrom(InstalledDir, False) > 0) then
    Result := MsgBox('Encore is running. Close it and go on?', mbConfirmation, MB_OKCANCEL) = IDOK;
end;

const
  // $BBGGRR
  BackColor = $0A0A0A;
  TrackColor = $24262A;
  DoneColor = $264AEC;

var
  Bar: TBitmapImage;
  BarFilled: Integer;

// Between two colours: 0 is From, 64 is To
function Mix(const From, Into: TColor; const Share: Integer): TColor;
var
  I, Shift, A, B: Integer;
begin
  Result := 0;
  for I := 0 to 2 do
  begin
    Shift := I * 8;
    A := (From shr Shift) and $FF;
    B := (Into shr Shift) and $FF;
    Result := Result or ((A + (B - A) * Share div 64) shl Shift);
  end;
end;

// How much of a pixel lies in the round left end of a bar, in 64ths
function InRoundEnd(const X, Y, Height: Integer): Integer;
var
  I, J, DX, DY: Integer;
begin
  Result := 0;
  for I := 0 to 7 do
    for J := 0 to 7 do
    begin
      // In 16ths of a pixel, from the middle of the round end
      DX := X * 16 + I * 2 + 1 - Height * 8;
      DY := Y * 16 + J * 2 + 1 - Height * 8;
      if DX * DX + DY * DY <= Height * Height * 64 then
        Result := Result + 1;
    end;
end;

// The system's bar is green in the dark style and takes no other colour, and its round shapes have
// jagged edges, so the bar is drawn here: round ends with smooth edges.
procedure DrawBar(const Filled: Integer);
var
  Canvas: TCanvas;
  Part: TRect;
  X, Y, W, H, Share: Integer;
  LeftColor, RightColor: TColor;
begin
  Canvas := Bar.Bitmap.Canvas;
  W := Bar.Bitmap.Width;
  H := Bar.Bitmap.Height;
  Part.Left := 0;
  Part.Top := 0;
  Part.Right := W;
  Part.Bottom := H;
  Canvas.Brush.Color := TrackColor;
  Canvas.FillRect(Part);
  Part.Right := Filled;
  Canvas.Brush.Color := DoneColor;
  Canvas.FillRect(Part);

  LeftColor := TrackColor;
  if Filled > 0 then
    LeftColor := DoneColor;
  RightColor := TrackColor;
  if Filled = W then
    RightColor := DoneColor;
  for X := 0 to (H + 1) div 2 - 1 do
    for Y := 0 to H - 1 do
    begin
      Share := InRoundEnd(X, Y, H);
      if (Filled > 0) and (Filled < W) then
        Canvas.Pixels[Filled - 1 - X, Y] := Mix(TrackColor, DoneColor, Share);
      Canvas.Pixels[X, Y] := Mix(BackColor, LeftColor, Share);
      Canvas.Pixels[W - 1 - X, Y] := Mix(BackColor, RightColor, Share);
    end;
  Bar.Repaint; // Setup draws nothing by itself while it unpacks a large file
end;

procedure InitializeWizard;
var
  Line: TNewStaticText;
begin
  // Off the wizard's frame and pages: only the picture, a line of text and the bar stay
  WizardForm.OuterNotebook.Visible := False;
  WizardForm.BackButton.Visible := False;
  // Setup shows these two again on every page, so they go out of sight instead
  WizardForm.NextButton.Top := 2 * WizardForm.ClientHeight;
  WizardForm.CancelButton.Top := 2 * WizardForm.ClientHeight;

  Line := TNewStaticText.Create(WizardForm);
  Line.Parent := WizardForm;
  Line.AutoSize := True;
  Line.Caption := 'Installing Encore {#Version}…';
  Line.Left := (WizardForm.ClientWidth - Line.Width) div 2;
  Line.Top := MulDiv(WizardForm.ClientHeight, 262, 360);

  Bar := TBitmapImage.Create(WizardForm);
  Bar.Parent := WizardForm;
  Bar.Bitmap.Width := MulDiv(WizardForm.ClientWidth, 260, 497);
  Bar.Bitmap.Height := ScaleY(6);
  Bar.SetBounds((WizardForm.ClientWidth - Bar.Bitmap.Width) div 2, MulDiv(WizardForm.ClientHeight, 292, 360), Bar.Bitmap.Width, Bar.Bitmap.Height);
  DrawBar(0);
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
var
  Filled: Integer;
begin
  if MaxProgress <= 0 then
    Exit;
  // At least as long as it is high, so it starts as a dot
  Filled := MulDiv(Bar.Bitmap.Width, CurProgress, MaxProgress);
  if Filled < Bar.Bitmap.Height then
    Filled := Bar.Bitmap.Height;
  if Filled <> BarFilled then
  begin
    BarFilled := Filled;
    DrawBar(Filled);
  end;
end;

procedure SendMouse(Flags, DX, DY, Data, Extra: DWORD); external 'mouse_event@user32.dll stdcall';
function BringToFront(Window: HWND): BOOL; external 'SetForegroundWindow@user32.dll stdcall';

// The Encore that started this update has closed, and Windows gave the front to some other program. It lets a program take
// it back only right after input of its own, so move the mouse (1) by nothing. A key won't do: Alt opens the window's menu,
// and Setup waits there. What Setup starts comes in front too.
procedure ComeForward;
begin
  if WizardSilent or not HasOption('/UPDATE') then
    Exit;
  SendMouse(1, 0, 0, 0, 0);
  if not BringToFront(WizardForm.Handle) then
    Log('Windows kept another program in front');
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpInstalling then
    ComeForward;
  // Setup always stops at "Ready to install" when it isn't silent. Opening the installer was the click.
  if CurPageID = wpReady then
    PostMessage(WizardForm.Handle, WM_COMMAND, 0, WizardForm.NextButton.Handle);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if HasOption('/UPDATE') then
    CloseEncore(ExpandConstant('{app}'), 20)
  else
    CloseEncore(ExpandConstant('{app}'), 0);
  RemoveMsi;
  Result := '';
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    ComeForward;
    // The earlier installer's entry in Installed apps: this one has its own
    RegDeleteKeyIncludingSubkeys(HKCU, UninstallRoot + 'Encore');
    RegDeleteKeyIncludingSubkeys(HKCU, EarlierFolderKey);
    RegDeleteKeyIfEmpty(HKCU, 'Software\{#Publisher}');
  end;
end;

{ ---------------- Removing ---------------- }

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    CloseEncore(ExpandConstant('{app}'), 0);
    // Shortcuts taken over from the earlier installer aren't in the uninstaller's list
    DeleteFile(ExpandConstant('{userprograms}\Encore.lnk'));
    DeleteFile(ExpandConstant('{userdesktop}\Encore.lnk'));
  end;
  if (CurUninstallStep = usPostUninstall) and not UninstallSilent then
    if MsgBox('Delete your scores, events, settings and plugins too?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
    begin
      DelTree(ExpandConstant('{userappdata}\{#AppId}'), True, True, True);
      DelTree(ExpandConstant('{localappdata}\{#AppId}'), True, True, True);
    end;
end;
