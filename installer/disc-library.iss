; Inno Setup 6 script for the Disc Library Windows installer (per-user, no admin rights).
; Build: iscc /DAppVersion=x.y.z /DAppNumVersion=x.y.z installer\disc-library.iss  (needs target\release\disc-library.exe)

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif
#ifndef ExePath
  #define ExePath "..\target\release\disc-library.exe"
#endif

#ifndef AppNumVersion
  #define AppNumVersion "0.0.0"
#endif

#define AppName "Disc Library"
#define ExeName "disc-library.exe"

[Setup]
AppId={{F6962C59-4FAA-48AE-A379-64F10ACFC1D5}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
VersionInfoVersion={#AppNumVersion}
AppPublisher=john3sobieski
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableDirPage=yes
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern
ShowLanguageDialog=yes
UninstallDisplayIcon={app}\{#ExeName}
UninstallDisplayName={#AppName}
OutputDir=..\dist
OutputBaseFilename=disc-library-v{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes

[Languages]
; The language picked here is also written to install.ini as the app language.
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Files]
Source: "{#ExePath}"; DestDir: "{app}"; DestName: "{#ExeName}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#ExeName}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#ExeName}"

[Run]
Filename: "{app}\{#ExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Only the installer's own file. The data folder (library, covers, settings) is never touched.
Type: files; Name: "{app}\install.ini"

[CustomMessages]
en.DataDirTitle=Data folder
en.DataDirDescription=Where should Disc Library keep your library?
en.DataDirSubCaption=The library, covers, settings and API key are stored in this folder. Uninstalling the app does not delete it. If you choose a different folder than before, the old library stays where it was (use Backup to move it).
en.DataDirNotAbsolute=Please enter a full folder path, for example C:\Users\Name\Documents\Disc Library.
en.DataDirCreateFailed=Could not create the data folder:%n%1%n%nDisc Library will try again when it starts.
en.CurrencyTitle=Currency
en.CurrencyDescription=Default currency for prices
en.CurrencyText=New items will use this currency. You can still choose another one for each item.
en.IniWriteFailed=Could not write the settings file:%n%1%n%nThe app will keep its data next to the program file.
ru.DataDirTitle=Папка данных
ru.DataDirDescription=Где Disc Library будет хранить вашу библиотеку?
ru.DataDirSubCaption=В этой папке хранятся библиотека, обложки, настройки и API-ключ. При удалении программы она не удаляется. Если выбрать другую папку, чем раньше, старая библиотека останется на прежнем месте (перенести её можно через Backup).
ru.DataDirNotAbsolute=Укажите полный путь к папке, например C:\Users\Имя\Documents\Disc Library.
ru.DataDirCreateFailed=Не удалось создать папку данных:%n%1%n%nDisc Library попробует ещё раз при запуске.
ru.CurrencyTitle=Валюта
ru.CurrencyDescription=Валюта цен по умолчанию
ru.CurrencyText=Новые записи будут создаваться в этой валюте. Для каждой записи её всё равно можно сменить.
ru.IniWriteFailed=Не удалось записать файл настроек:%n%1%n%nПриложение будет хранить данные рядом с программой.

[Code]
// Keep in sync with CURRENCIES in src/form.rs (first entry is the default).
const
  Currencies = 'EUR,USD,GBP,CHF,PLN,CZK,SEK,NOK,DKK,HUF,JPY,CAD,AUD,UAH,TRY,RUB';

var
  DataDirPage: TInputDirWizardPage;
  CurrencyPage: TWizardPage;
  CurrencyCombo: TNewComboBox;

function IsAbsolutePath(const Path: String): Boolean;
begin
  Result := ((Length(Path) >= 3) and (Copy(Path, 2, 2) = ':\')) or (Copy(Path, 1, 2) = '\\');
end;

function DataDir(): String;
begin
  Result := RemoveBackslashUnlessRoot(Trim(DataDirPage.Values[0]));
end;

procedure InitializeWizard();
var
  HintText: TNewStaticText;
  List, Code, Previous: String;
  P: Integer;
begin
  DataDirPage := CreateInputDirPage(wpWelcome, CustomMessage('DataDirTitle'),
    CustomMessage('DataDirDescription'), CustomMessage('DataDirSubCaption'), False, '');
  DataDirPage.Add('');
  DataDirPage.Values[0] := GetPreviousData('DataDir', ExpandConstant('{userdocs}\Disc Library'));

  CurrencyPage := CreateCustomPage(DataDirPage.ID, CustomMessage('CurrencyTitle'),
    CustomMessage('CurrencyDescription'));
  HintText := TNewStaticText.Create(CurrencyPage);
  HintText.Parent := CurrencyPage.Surface;
  HintText.WordWrap := True;
  HintText.Width := CurrencyPage.SurfaceWidth;
  HintText.Caption := CustomMessage('CurrencyText');
  HintText.AdjustHeight();
  CurrencyCombo := TNewComboBox.Create(CurrencyPage);
  CurrencyCombo.Parent := CurrencyPage.Surface;
  CurrencyCombo.Style := csDropDownList;
  CurrencyCombo.Top := HintText.Top + HintText.Height + ScaleY(12);
  CurrencyCombo.Width := ScaleX(120);

  List := Currencies + ',';
  repeat
    P := Pos(',', List);
    Code := Copy(List, 1, P - 1);
    Delete(List, 1, P);
    CurrencyCombo.Items.Add(Code);
  until List = '';

  Previous := GetPreviousData('Currency', 'EUR');
  CurrencyCombo.ItemIndex := CurrencyCombo.Items.IndexOf(Previous);
  if CurrencyCombo.ItemIndex < 0 then
    CurrencyCombo.ItemIndex := 0;
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = DataDirPage.ID) and not IsAbsolutePath(DataDir()) then
  begin
    MsgBox(CustomMessage('DataDirNotAbsolute'), mbError, MB_OK);
    Result := False;
  end;
end;

procedure RegisterPreviousData(PreviousDataKey: Integer);
begin
  // Pre-fills both pages on the next install or update.
  SetPreviousData(PreviousDataKey, 'DataDir', DataDir());
  SetPreviousData(PreviousDataKey, 'Currency', CurrencyCombo.Text);
end;

procedure CurStepChanged(CurStep: TSetupStep);
var
  Lines: TArrayOfString;
  IniPath: String;
begin
  if CurStep <> ssPostInstall then
    Exit;

  if not ForceDirectories(DataDir()) then
    MsgBox(FmtMessage(CustomMessage('DataDirCreateFailed'), [DataDir()]), mbError, MB_OK);

  SetArrayLength(Lines, 4);
  Lines[0] := '# Written by the Disc Library installer.';
  Lines[1] := 'data_dir=' + DataDir();
  Lines[2] := 'currency=' + CurrencyCombo.Text;
  Lines[3] := 'language=' + ActiveLanguage();
  IniPath := ExpandConstant('{app}\install.ini');
  // UTF-8 because the path may contain non-ASCII characters (Windows user names).
  if not SaveStringsToUTF8File(IniPath, Lines, False) then
    MsgBox(FmtMessage(CustomMessage('IniWriteFailed'), [IniPath]), mbError, MB_OK);
end;
