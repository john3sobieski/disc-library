; Inno Setup 6 script for the Stacklog Windows installer (per-user, no admin rights).
; Build: iscc /DAppVersion=x.y.z /DAppNumVersion=x.y.z installer\stacklog.iss  (needs target\release\stacklog.exe)

#ifndef AppVersion
  #define AppVersion "0.0.0-dev"
#endif
#ifndef ExePath
  #define ExePath "..\target\release\stacklog.exe"
#endif

#ifndef AppNumVersion
  #define AppNumVersion "0.0.0"
#endif

#define AppName "Stacklog"
#define ExeName "stacklog.exe"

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
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#ExeName}
UninstallDisplayName={#AppName}
OutputDir=..\dist
OutputBaseFilename=stacklog-v{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes

[Languages]
; The language picked here is also written to install.ini as the app language.
; Keep the codes in sync with `Lang::code` in src/i18n.rs.
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Files]
Source: "{#ExePath}"; DestDir: "{app}"; DestName: "{#ExeName}"; Flags: ignoreversion

[InstallDelete]
; Leftovers of the app under its old name, Disc Library (same AppId, so this is an update).
Type: files; Name: "{app}\disc-library.exe"
Type: files; Name: "{autoprograms}\Disc Library.lnk"
Type: files; Name: "{autodesktop}\Disc Library.lnk"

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
en.DataDirDescription=Where should Stacklog keep your library?
en.DataDirSubCaption=The library, covers, settings and API key are stored in this folder. Uninstalling the app does not delete it. If you choose a different folder than before, the old library stays where it was (use Backup to move it).
en.DataDirNotAbsolute=Please enter a full folder path, for example C:\Users\Name\Documents\Stacklog.
en.DataDirCreateFailed=Could not create the data folder:%n%1%n%nStacklog will try again when it starts.
en.CurrencyTitle=Currency
en.CurrencyDescription=Default currency for prices
en.CurrencyText=New items will use this currency. You can still choose another one for each item.
en.IniWriteFailed=Could not write the settings file:%n%1%n%nThe app will keep its data next to the program file.
en.UpdateTitle=Update
en.UpdateDescription=Stacklog %1 is already installed and will be updated to %2. Your library, covers and settings stay where they are.
en.UpdateDescriptionNoVersion=Stacklog is already installed and will be updated to %1. Your library, covers and settings stay where they are.
en.UpdateButton=&Update
ru.DataDirTitle=Папка данных
ru.DataDirDescription=Где Stacklog будет хранить вашу библиотеку?
ru.DataDirSubCaption=В этой папке хранятся библиотека, обложки, настройки и API-ключ. При удалении программы она не удаляется. Если выбрать другую папку, чем раньше, старая библиотека останется на прежнем месте (перенести её можно через меню «Резервная копия»).
ru.DataDirNotAbsolute=Укажите полный путь к папке, например C:\Users\Имя\Documents\Stacklog.
ru.DataDirCreateFailed=Не удалось создать папку данных:%n%1%n%nStacklog попробует ещё раз при запуске.
ru.CurrencyTitle=Валюта
ru.CurrencyDescription=Валюта цен по умолчанию
ru.CurrencyText=Новые записи будут создаваться в этой валюте. Для каждой записи её всё равно можно сменить.
ru.IniWriteFailed=Не удалось записать файл настроек:%n%1%n%nПриложение будет хранить данные рядом с программой.
ru.UpdateTitle=Обновление
ru.UpdateDescription=Stacklog %1 уже установлен и будет обновлён до версии %2. Библиотека, обложки и настройки остаются на месте.
ru.UpdateDescriptionNoVersion=Stacklog уже установлен и будет обновлён до версии %1. Библиотека, обложки и настройки остаются на месте.
ru.UpdateButton=&Обновить
es.DataDirTitle=Carpeta de datos
es.DataDirDescription=¿Dónde debe guardar Stacklog tu biblioteca?
es.DataDirSubCaption=La biblioteca, las portadas, los ajustes y la clave API se guardan en esta carpeta. Al desinstalar la aplicación no se elimina. Si eliges una carpeta distinta a la anterior, la biblioteca antigua se queda donde estaba (usa «Copia de seguridad» para trasladarla).
es.DataDirNotAbsolute=Introduce la ruta completa de una carpeta, por ejemplo C:\Users\Nombre\Documents\Stacklog.
es.DataDirCreateFailed=No se pudo crear la carpeta de datos:%n%1%n%nStacklog lo intentará de nuevo al iniciarse.
es.CurrencyTitle=Moneda
es.CurrencyDescription=Moneda predeterminada para los precios
es.CurrencyText=Los elementos nuevos usarán esta moneda. Aun así, puedes elegir otra para cada elemento.
es.IniWriteFailed=No se pudo escribir el archivo de ajustes:%n%1%n%nLa aplicación guardará sus datos junto al archivo del programa.
es.UpdateTitle=Actualización
es.UpdateDescription=Stacklog %1 ya está instalado y se actualizará a la versión %2. Tu biblioteca, portadas y ajustes se quedan donde están.
es.UpdateDescriptionNoVersion=Stacklog ya está instalado y se actualizará a la versión %1. Tu biblioteca, portadas y ajustes se quedan donde están.
es.UpdateButton=&Actualizar
de.DataDirTitle=Datenordner
de.DataDirDescription=Wo soll Stacklog deine Bibliothek speichern?
de.DataDirSubCaption=Bibliothek, Cover, Einstellungen und API-Schlüssel werden in diesem Ordner gespeichert. Beim Deinstallieren der App wird er nicht gelöscht. Wenn du einen anderen Ordner als zuvor wählst, bleibt die alte Bibliothek, wo sie war (zum Umziehen nutze „Sicherung“).
de.DataDirNotAbsolute=Bitte gib einen vollständigen Ordnerpfad ein, zum Beispiel C:\Users\Name\Documents\Stacklog.
de.DataDirCreateFailed=Der Datenordner konnte nicht erstellt werden:%n%1%n%nStacklog versucht es beim Start erneut.
de.CurrencyTitle=Währung
de.CurrencyDescription=Standardwährung für Preise
de.CurrencyText=Neue Einträge verwenden diese Währung. Für jeden Eintrag kannst du trotzdem eine andere wählen.
de.IniWriteFailed=Die Einstellungsdatei konnte nicht geschrieben werden:%n%1%n%nDie App speichert ihre Daten neben der Programmdatei.
de.UpdateTitle=Aktualisierung
de.UpdateDescription=Stacklog %1 ist bereits installiert und wird auf Version %2 aktualisiert. Bibliothek, Cover und Einstellungen bleiben, wo sie sind.
de.UpdateDescriptionNoVersion=Stacklog ist bereits installiert und wird auf Version %1 aktualisiert. Bibliothek, Cover und Einstellungen bleiben, wo sie sind.
de.UpdateButton=&Aktualisieren
fr.DataDirTitle=Dossier de données
fr.DataDirDescription=Où Stacklog doit-il conserver votre bibliothèque ?
fr.DataDirSubCaption=La bibliothèque, les jaquettes, les réglages et la clé API sont enregistrés dans ce dossier. La désinstallation de l'application ne le supprime pas. Si vous choisissez un autre dossier que précédemment, l'ancienne bibliothèque reste où elle était (utilisez « Sauvegarde » pour la déplacer).
fr.DataDirNotAbsolute=Saisissez le chemin complet d'un dossier, par exemple C:\Users\Nom\Documents\Stacklog.
fr.DataDirCreateFailed=Impossible de créer le dossier de données :%n%1%n%nStacklog réessaiera au démarrage.
fr.CurrencyTitle=Devise
fr.CurrencyDescription=Devise par défaut pour les prix
fr.CurrencyText=Les nouveaux éléments utiliseront cette devise. Vous pouvez quand même en choisir une autre pour chaque élément.
fr.IniWriteFailed=Impossible d'écrire le fichier de réglages :%n%1%n%nL'application conservera ses données à côté du fichier du programme.
fr.UpdateTitle=Mise à jour
fr.UpdateDescription=Stacklog %1 est déjà installé et sera mis à jour vers la version %2. Votre bibliothèque, vos jaquettes et vos réglages restent où ils sont.
fr.UpdateDescriptionNoVersion=Stacklog est déjà installé et sera mis à jour vers la version %1. Votre bibliothèque, vos jaquettes et vos réglages restent où ils sont.
fr.UpdateButton=&Mettre à jour

[Code]
// Keep in sync with CURRENCIES in src/form.rs (first entry is the default).
const
  Currencies = 'EUR,USD,GBP,CHF,PLN,CZK,SEK,NOK,DKK,HUF,JPY,CAD,AUD,UAH,TRY,RUB';
  // Same GUID as AppId. Per-user install only (PrivilegesRequired=lowest), so the key is under HKCU.
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{F6962C59-4FAA-48AE-A379-64F10ACFC1D5}_is1';

var
  DataDirPage: TInputDirWizardPage;
  CurrencyPage: TWizardPage;
  CurrencyCombo: TNewComboBox;

function IsAbsolutePath(const Path: String): Boolean;
begin
  Result := ((Length(Path) >= 3) and (Copy(Path, 2, 2) = ':\')) or (Copy(Path, 1, 2) = '\\');
end;

// An earlier Stacklog (or Disc Library) install left its data folder in the registry: this run is an update.
function IsUpdate(): Boolean;
begin
  Result := GetPreviousData('DataDir', '') <> '';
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
  DataDirPage.Values[0] := GetPreviousData('DataDir', ExpandConstant('{userdocs}\Stacklog'));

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

// On an update the data folder and currency pages are skipped: the previous answers are reused.
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := IsUpdate() and ((PageID = DataDirPage.ID) or (PageID = CurrencyPage.ID));
end;

procedure CurPageChanged(CurPageID: Integer);
var
  OldVersion: String;
begin
  if (CurPageID <> wpReady) or not IsUpdate() then
    Exit;
  WizardForm.PageNameLabel.Caption := CustomMessage('UpdateTitle');
  if RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', OldVersion) and (OldVersion <> '') then
    WizardForm.PageDescriptionLabel.Caption :=
      FmtMessage(CustomMessage('UpdateDescription'), [OldVersion, '{#AppVersion}'])
  else
    WizardForm.PageDescriptionLabel.Caption :=
      FmtMessage(CustomMessage('UpdateDescriptionNoVersion'), ['{#AppVersion}']);
  WizardForm.NextButton.Caption := CustomMessage('UpdateButton');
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
  Lines[0] := '# Written by the Stacklog installer.';
  Lines[1] := 'data_dir=' + DataDir();
  Lines[2] := 'currency=' + CurrencyCombo.Text;
  Lines[3] := 'language=' + ActiveLanguage();
  IniPath := ExpandConstant('{app}\install.ini');
  // UTF-8 because the path may contain non-ASCII characters (Windows user names).
  if not SaveStringsToUTF8File(IniPath, Lines, False) then
    MsgBox(FmtMessage(CustomMessage('IniWriteFailed'), [IniPath]), mbError, MB_OK);
end;
