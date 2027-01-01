; The installer of kibaek, a personal copy of Arke (Inno Setup 6.7.4 or later; 6.6 brought dark
; mode). Its name, AppId, COM class and folders are its own, so it installs beside the original
; Arke and neither touches the other. Comments that say Arke mean this copy.
;
;   iscc /DAppVersion=0.4.0 /DArch=x64 /DSourceExe=..\dist\kibaek.exe /O..\dist installer\arke.iss
;
; `cargo xtask build` runs this when Inno Setup is installed. It installs for the current user by
; default (%LOCALAPPDATA%\Programs\kibaek, no administrator approval); the first dialog also offers
; "all users" (Program Files). Besides the files it only writes the uninstall entry Windows lists
; under Settings > Apps, and for all users Arke's COM class (see [Registry]).
;
; Arke's own updater runs a newer setup with /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
; /NOREDIRECTIONGUARD, and /LAUNCH to start Arke again when it is done (with /BACKGROUND: in the
; background, no window). Without /LAUNCH (Arke was quit) nothing starts; the next start is the new
; version.
;
; RedirectionGuard (#406): Inno Setup 6.7.0 and later turn on this Windows mitigation for Setup,
; and a process with it can't follow junctions a standard user made (Scoop's `current`: os error
; 448). 6.7.0 to 6.7.3 pass it on to the Arke started by [Run], and so does 6.7.4 when Setup didn't
; have to ask for elevation, as in a per-user install; Arke then starts itself again through the
; desktop shell (crates/app/src/platform/windows/redirection_guard.rs). An update is per-user and
; silent, so the updater turns the mitigation off for it (/NOREDIRECTIONGUARD); an install started
; by hand keeps it.
; Uninstalling runs `kibaek.exe --uninstall --quiet` first, which undoes what Arke changed itself
; (the search service, "Open folders in Arke", saved passwords, its data folders). Settings are
; kept or removed as asked; /KEEPSETTINGS or /REMOVESETTINGS answer for the in-app "Remove Arke".
;
; The program file goes in as kibaek.exe.new, is started once to see that it runs, and takes the name
; kibaek.exe by two renames, the old one becoming kibaek.exe.kept (`PutNewIn`). Left to Inno Setup, the
; old file is deleted before the new one takes its name, and rolling back doesn't bring it back, so
; a rename that failed left no Arke at all (#1723); and whatever runs from kibaek.exe had to be ended
; first, with the windows of the programs in Arke's menu helper (#1739). A running program can be
; renamed, and goes on with the file it started from.
; When an update fails, the old version is there or goes back, and is started again. If no kibaek.exe
; can be had at all (something refuses the name, #3043), folders are handed back to File Explorer and
; the old version runs as kibaek.exe.kept until it can take its name back. Setup's log is kept as
; setup-failed.log beside Arke's own log, and the download's signature is renamed to .failed: no
; Arke runs a download without its signature, and one that knows the mark doesn't put that version
; in by itself again (crates/app/src/update.rs, `failed_setups`).

; 6.7.0 to 6.7.3 pass RedirectionGuard on to the programs [Run] starts (see above).
#if Ver < EncodeVer(6,7,4)
  #error Inno Setup 6.7.4 or later is needed (6.7.0 to 6.7.3 pass RedirectionGuard on to Arke, #406)
#endif

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Arch
  #define Arch "x64"
#endif
; Previews only: /DWizardMode=light or dark; releases follow Windows (dynamic).
#ifndef WizardMode
  #define WizardMode "dynamic"
#endif
#ifndef SourceExe
  #error Pass /DSourceExe=<path to kibaek.exe>
#endif
#if Arch == "arm64"
  #define ArchSuffix "-arm64"
  #define ArchAllowed "arm64"
#else
  #define ArchSuffix ""
  #define ArchAllowed "x64compatible"
#endif

[Setup]
AppId={{755CE268-5660-43A7-8A75-19339367C93D}
AppName=kibaek
AppVersion={#AppVersion}
AppVerName=kibaek {#AppVersion}
AppPublisher=Arke contributors
AppPublisherURL=https://github.com/rlqorclsrn01-blip/my-arke
AppSupportURL=https://github.com/rlqorclsrn01-blip/my-arke/issues
AppUpdatesURL=https://github.com/rlqorclsrn01-blip/my-arke/releases
VersionInfoVersion={#Copy(AppVersion, 1, Pos("-", AppVersion + "-") - 1)}
VersionInfoProductName=kibaek
VersionInfoDescription=kibaek setup
DefaultDirName={autopf}\kibaek
DisableProgramGroupPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ArchitecturesAllowed={#ArchAllowed}
ArchitecturesInstallIn64BitMode={#ArchAllowed}
MinVersion=10.0.17763
OutputBaseFilename=kibaek-{#AppVersion}{#ArchSuffix}-setup
SetupIconFile=..\crates\app\assets\brand\arke.ico
UninstallDisplayIcon={app}\kibaek.exe
UninstallDisplayName=kibaek
WizardStyle=modern {#WizardMode}
WizardSizePercent=100
WizardImageFile=wizard-100.bmp,wizard-125.bmp,wizard-150.bmp,wizard-175.bmp,wizard-200.bmp
WizardSmallImageFile=wizard-small-100.bmp,wizard-small-125.bmp,wizard-small-150.bmp,wizard-small-175.bmp,wizard-small-200.bmp
; Dynamic mode takes separate images for dark; the transparent ones work on both backgrounds.
WizardImageFileDynamicDark=wizard-100.bmp,wizard-125.bmp,wizard-150.bmp,wizard-175.bmp,wizard-200.bmp
WizardSmallImageFileDynamicDark=wizard-small-100.bmp,wizard-small-125.bmp,wizard-small-150.bmp,wizard-small-175.bmp,wizard-small-200.bmp
WizardImageAlphaFormat=defined
WizardImageStretch=no
WizardImageBackColor=$fbfbfb
WizardImageBackColorDynamicDark=$272727
Compression=lzma2/max
SolidCompression=yes
; Arke is asked to quit first (PrepareToInstall). Nothing else is closed: see above.
CloseApplications=no
RestartApplications=no
; A log in the temp folder every time: an update runs unseen, and its log says why it failed.
SetupLogging=yes

; Every language of the app that this Inno Setup has a translation for. Some ship as unofficial
; translations, and which ones differ between versions, so each is added only when its file is
; there. The names are the language codes of the app, lower case without the dash (`ptbr`).
#define ZhTw FileExists(CompilerPath + "Languages\ChineseTraditional.isl")
#define ZhCn FileExists(CompilerPath + "Languages\ChineseSimplified.isl")
#define LangJa FileExists(CompilerPath + "Languages\Japanese.isl")
#define LangDe FileExists(CompilerPath + "Languages\German.isl")
#define LangEs FileExists(CompilerPath + "Languages\Spanish.isl")
#define LangPtBr FileExists(CompilerPath + "Languages\BrazilianPortuguese.isl")
#define LangRu FileExists(CompilerPath + "Languages\Russian.isl")
#define LangFr FileExists(CompilerPath + "Languages\French.isl")
#define LangKo FileExists(CompilerPath + "Languages\Korean.isl")
#define LangTh FileExists(CompilerPath + "Languages\Thai.isl")
#define LangVi FileExists(CompilerPath + "Languages\Vietnamese.isl")
#define LangIt FileExists(CompilerPath + "Languages\Italian.isl")
#define LangPl FileExists(CompilerPath + "Languages\Polish.isl")
#define LangUk FileExists(CompilerPath + "Languages\Ukrainian.isl")
#define LangSk FileExists(CompilerPath + "Languages\Slovak.isl")
#define LangCs FileExists(CompilerPath + "Languages\Czech.isl")

; A release build sets ARKE_REQUIRE_ALL_LANGUAGES (the install-inno-setup action does), and then a
; language whose file is missing stops the build instead of being left out of the installer (#2301).
; A local build without it still skips what its Inno Setup lacks.
#define Strict (GetEnv("ARKE_REQUIRE_ALL_LANGUAGES") != "")
#if Strict
#if !ZhTw
#error Languages\ChineseTraditional.isl is missing from Inno Setup
#endif
#if !ZhCn
#error Languages\ChineseSimplified.isl is missing from Inno Setup
#endif
#if !LangJa
#error Languages\Japanese.isl is missing from Inno Setup
#endif
#if !LangDe
#error Languages\German.isl is missing from Inno Setup
#endif
#if !LangEs
#error Languages\Spanish.isl is missing from Inno Setup
#endif
#if !LangPtBr
#error Languages\BrazilianPortuguese.isl is missing from Inno Setup
#endif
#if !LangRu
#error Languages\Russian.isl is missing from Inno Setup
#endif
#if !LangFr
#error Languages\French.isl is missing from Inno Setup
#endif
#if !LangKo
#error Languages\Korean.isl is missing from Inno Setup
#endif
#if !LangTh
#error Languages\Thai.isl is missing from Inno Setup
#endif
#if !LangVi
#error Languages\Vietnamese.isl is missing from Inno Setup
#endif
#if !LangIt
#error Languages\Italian.isl is missing from Inno Setup
#endif
#if !LangPl
#error Languages\Polish.isl is missing from Inno Setup
#endif
#if !LangUk
#error Languages\Ukrainian.isl is missing from Inno Setup
#endif
#if !LangSk
#error Languages\Slovak.isl is missing from Inno Setup
#endif
#if !LangCs
#error Languages\Czech.isl is missing from Inno Setup
#endif
#endif

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
#if ZhTw
Name: "zhtw"; MessagesFile: "compiler:Languages\ChineseTraditional.isl"
#endif
#if ZhCn
Name: "zhcn"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
#endif
#if LangJa
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"
#endif
#if LangDe
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
#endif
#if LangEs
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
#endif
#if LangPtBr
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
#endif
#if LangRu
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
#endif
#if LangFr
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
#endif
#if LangKo
Name: "ko"; MessagesFile: "compiler:Languages\Korean.isl"
#endif
#if LangTh
Name: "th"; MessagesFile: "compiler:Languages\Thai.isl"
#endif
#if LangVi
Name: "vi"; MessagesFile: "compiler:Languages\Vietnamese.isl"
#endif
#if LangIt
Name: "it"; MessagesFile: "compiler:Languages\Italian.isl"
#endif
#if LangPl
Name: "pl"; MessagesFile: "compiler:Languages\Polish.isl"
#endif
#if LangUk
Name: "uk"; MessagesFile: "compiler:Languages\Ukrainian.isl"
#endif
#if LangSk
Name: "sk"; MessagesFile: "compiler:Languages\Slovak.isl"
#endif
#if LangCs
Name: "cs"; MessagesFile: "compiler:Languages\Czech.isl"
#endif

[Messages]
; The tasks page starts the install (no Ready page), and its button says so.
en.SelectTasksLabel2=Select the additional tasks you would like Setup to perform while installing [name], then click Install.
#if Arch == "arm64"
; What Setup says on a PC `ArchitecturesAllowed` leaves out (a Windows too old has a message of its
; own). Its usual text blames the version of Windows (#1507).
en.WindowsVersionNotSupported=This is the ARM64 version of kibaek, for Windows PCs with an ARM processor. This PC needs the other one: kibaek-setup.exe, on the same download page.
#if ZhTw
zhtw.WindowsVersionNotSupported=這是 kibaek 的 ARM64 版，給使用 ARM 處理器的 Windows 電腦。這台電腦要用另一個安裝檔：同一個下載頁的 kibaek-setup.exe。
#endif
#if ZhCn
zhcn.WindowsVersionNotSupported=这是 kibaek 的 ARM64 版，给使用 ARM 处理器的 Windows 电脑。这台电脑要用另一个安装包：同一个下载页的 kibaek-setup.exe。
#endif
#if LangJa
ja.WindowsVersionNotSupported=これは ARM64 版の kibaek です。ARM プロセッサを搭載した Windows PC 用です。この PC には別のインストーラー kibaek-setup.exe が必要です。同じダウンロードページにあります。
#endif
#if LangDe
de.WindowsVersionNotSupported=Dies ist die ARM64-Version von kibaek für Windows-PCs mit ARM-Prozessor. Dieser PC benötigt die andere Version: kibaek-setup.exe auf derselben Download-Seite.
#endif
#if LangEs
es.WindowsVersionNotSupported=Esta es la versión ARM64 de kibaek, para PC con Windows y procesador ARM. Este PC necesita la otra: kibaek-setup.exe, en la misma página de descarga.
#endif
#if LangPtBr
ptbr.WindowsVersionNotSupported=Esta é a versão ARM64 do kibaek, para PCs com Windows e processador ARM. Este PC precisa da outra: kibaek-setup.exe, na mesma página de download.
#endif
#if LangRu
ru.WindowsVersionNotSupported=Это версия kibaek для ARM64, предназначенная для компьютеров Windows с процессором ARM. Для этого компьютера нужна другая версия: kibaek-setup.exe на той же странице загрузки.
#endif
#if LangFr
fr.WindowsVersionNotSupported=Ceci est la version ARM64 d'kibaek, pour les PC Windows à processeur ARM. Ce PC a besoin de l'autre version : kibaek-setup.exe, sur la même page de téléchargement.
#endif
#if LangKo
ko.WindowsVersionNotSupported=이 설치 파일은 ARM 프로세서를 사용하는 Windows PC용 kibaek ARM64 버전입니다. 이 PC에는 같은 다운로드 페이지에 있는 다른 설치 파일인 kibaek-setup.exe가 필요합니다.
#endif
#if LangTh
th.WindowsVersionNotSupported=นี่คือ kibaek รุ่น ARM64 สำหรับพีซี Windows ที่ใช้โปรเซสเซอร์ ARM พีซีเครื่องนี้ต้องใช้อีกรุ่นหนึ่ง คือ kibaek-setup.exe ในหน้าดาวน์โหลดเดียวกัน
#endif
#if LangVi
vi.WindowsVersionNotSupported=Đây là bản ARM64 của kibaek, dành cho PC Windows dùng bộ xử lý ARM. PC này cần bản còn lại: kibaek-setup.exe, trên cùng trang tải xuống.
#endif
#if LangIt
it.WindowsVersionNotSupported=Questa è la versione ARM64 di kibaek, per PC Windows con processore ARM. Questo PC richiede l'altra versione: kibaek-setup.exe, nella stessa pagina di download.
#endif
#if LangPl
pl.WindowsVersionNotSupported=To jest wersja ARM64 programu kibaek, przeznaczona dla komputerów z systemem Windows i procesorem ARM. Ten komputer wymaga drugiej wersji: kibaek-setup.exe, na tej samej stronie pobierania.
#endif
#if LangUk
uk.WindowsVersionNotSupported=Це версія kibaek для ARM64, призначена для комп'ютерів Windows із процесором ARM. Цьому комп'ютеру потрібна інша версія: kibaek-setup.exe на тій самій сторінці завантаження.
#endif
#if LangSk
sk.WindowsVersionNotSupported=Toto je verzia kibaek pre ARM64, určená pre počítače s Windows a procesorom ARM. Tento počítač potrebuje druhú verziu: kibaek-setup.exe na tej istej stránke na stiahnutie.
#endif
#if LangCs
cs.WindowsVersionNotSupported=Toto je verze kibaek pro ARM64, určená pro počítače s Windows a procesorem ARM. Tento počítač potřebuje druhou verzi: kibaek-setup.exe na stejné stránce ke stažení.
#endif
#endif

[CustomMessages]
; Taking over the settings of a portable copy (ImportPage). Without a language: for every one.
ImportTitle=Settings from the portable kibaek
ImportSubtitle=Continue with the settings and folder groups you already have?
ImportCheck=&Bring over the settings and folder groups of the portable kibaek
ImportFolder=The folder with the portable kibaek.exe:
ImportNote=The files are copied. The portable folder stays as it is.
ImportNotFound=There are no kibaek settings in this folder. Choose the folder that has kibaek.exe and the data folder in it, or clear the check box.
ImportFailed=Some settings could not be copied. kibaek is installed, and the portable folder is unchanged.
PortableFolder=This folder holds a portable kibaek. Choose another folder to install into.
StillRunning=kibaek is still running. Quit it from its icon in the notification area, then try again.
#if FileExists(CompilerPath + "Languages\Korean.isl")
ko.ImportTitle=휴대용 kibaek의 설정 가져오기
ko.ImportSubtitle=지금까지 쓰던 설정과 폴더 그룹을 이어서 쓰시겠습니까?
ko.ImportCheck=휴대용 kibaek의 설정과 폴더 그룹 가져오기(&B)
ko.ImportFolder=휴대용 kibaek.exe가 있는 폴더:
ko.ImportNote=파일을 복사해 옵니다. 휴대용 폴더는 그대로 남습니다.
ko.ImportNotFound=이 폴더에는 kibaek 설정이 없습니다. kibaek.exe와 data 폴더가 함께 있는 폴더를 선택하거나, 가져오기 선택을 해제하십시오.
ko.ImportFailed=일부 설정을 복사하지 못했습니다. kibaek은 설치되었고, 휴대용 폴더는 그대로입니다.
ko.PortableFolder=이 폴더에는 휴대용 kibaek이 있습니다. 설치할 다른 폴더를 선택하십시오.
ko.StillRunning=kibaek이 아직 실행 중입니다. 작업 표시줄 오른쪽의 kibaek 아이콘에서 종료한 뒤 다시 시도하십시오.
#endif
en.KeepSettings=Keep your kibaek settings, pinned folders and workspaces for next time?
#if ZhTw
zhtw.KeepSettings=要保留 kibaek 的設定、釘選的資料夾和工作區，下次安裝時繼續使用嗎？
#endif
#if ZhCn
zhcn.KeepSettings=要保留 kibaek 的设置、固定的文件夹和工作区，下次安装时继续使用吗？
#endif
#if LangJa
ja.KeepSettings=次回のために、kibaek の設定、ピン留めしたフォルダー、ワークスペースを保持しますか？
#endif
#if LangDe
de.KeepSettings=Sollen Ihre kibaek-Einstellungen, angehefteten Ordner und Arbeitsbereiche für das nächste Mal behalten werden?
#endif
#if LangEs
es.KeepSettings=¿Quieres conservar la configuración de kibaek, las carpetas ancladas y los espacios de trabajo para la próxima vez?
#endif
#if LangPtBr
ptbr.KeepSettings=Manter as configurações do kibaek, as pastas fixadas e os espaços de trabalho para a próxima vez?
#endif
#if LangRu
ru.KeepSettings=Сохранить параметры kibaek, закреплённые папки и рабочие области для следующего раза?
#endif
#if LangFr
fr.KeepSettings=Conserver les paramètres d'kibaek, les dossiers épinglés et les espaces de travail pour la prochaine fois ?
#endif
#if LangKo
ko.KeepSettings=다음에 사용할 수 있도록 kibaek 설정, 고정한 폴더, 작업 영역을 보관하시겠습니까?
#endif
#if LangTh
th.KeepSettings=เก็บการตั้งค่า kibaek โฟลเดอร์ที่ปักหมุด และพื้นที่ทำงานไว้สำหรับครั้งถัดไปหรือไม่
#endif
#if LangVi
vi.KeepSettings=Giữ lại cài đặt kibaek, các thư mục đã ghim và không gian làm việc cho lần sau?
#endif
#if LangIt
it.KeepSettings=Mantenere le impostazioni di kibaek, le cartelle fissate e le aree di lavoro per la prossima volta?
#endif
#if LangPl
pl.KeepSettings=Zachować ustawienia kibaek, przypięte foldery i obszary robocze na następny raz?
#endif
#if LangUk
uk.KeepSettings=Зберегти параметри kibaek, закріплені папки та робочі області на наступний раз?
#endif
#if LangSk
sk.KeepSettings=Ponechať nastavenia kibaek, pripnuté priečinky a pracovné priestory na budúce?
#endif
#if LangCs
cs.KeepSettings=Ponechat nastavení kibaek, připnuté složky a pracovní prostory pro příště?
#endif

[Tasks]
; Shortcuts are made on a first install only (`Updating`, #1712): Setup would otherwise tick this
; again as the last install left it and bring back a shortcut the user deleted or moved.
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "kibaek.exe.new"; Flags: ignoreversion; AfterInstall: PutNewIn

[UninstallDelete]
; Setup only knows kibaek.exe.new.
Type: files; Name: "{app}\kibaek.exe"
Type: files; Name: "{app}\kibaek.exe.kept*"

[Icons]
; The installed copy's AppUserModelID (`crates/platform/src/windows/app_id.rs`): pinned from
; these, Arke shares the taskbar button of its windows (#589).
; An update makes none (`Updating`): one the user deleted stays deleted, one they moved stays where
; it is, and one that is there isn't touched (it points at the same kibaek.exe).
Name: "{autoprograms}\kibaek"; Filename: "{app}\kibaek.exe"; AppUserModelID: "Baek.Kibaek"; Check: IsFirstInstall
Name: "{autodesktop}\kibaek"; Filename: "{app}\kibaek.exe"; AppUserModelID: "Baek.Kibaek"; Tasks: desktopicon; Check: IsFirstInstall

[Registry]
; All users only (#451): "Open folders in Arke" points folders at Arke's COM class from HKCU, but a
; program running as administrator doesn't read per-user COM classes, so it got "Class not
; registered". The class in HKLM lets it reach Arke; RunAs "Interactive User" makes COM start
; kibaek.exe as the signed-in user, never as administrator. On its own (the setting off) nothing uses
; it. Uninstalling deletes both keys.
Root: HKLM; Subkey: "Software\Classes\CLSID\{{DC00A348-5B82-47F6-888A-626CA8B36895}"; ValueType: string; ValueName: ""; ValueData: "kibaek"; Flags: uninsdeletekey; Check: IsAdminInstallMode
Root: HKLM; Subkey: "Software\Classes\CLSID\{{DC00A348-5B82-47F6-888A-626CA8B36895}"; ValueType: string; ValueName: "AppID"; ValueData: "{{DC00A348-5B82-47F6-888A-626CA8B36895}"; Check: IsAdminInstallMode
Root: HKLM; Subkey: "Software\Classes\CLSID\{{DC00A348-5B82-47F6-888A-626CA8B36895}\LocalServer32"; ValueType: string; ValueName: ""; ValueData: """{app}\kibaek.exe"""; Check: IsAdminInstallMode
Root: HKLM; Subkey: "Software\Classes\AppID\{{DC00A348-5B82-47F6-888A-626CA8B36895}"; ValueType: string; ValueName: "RunAs"; ValueData: "Interactive User"; Flags: uninsdeletekey; Check: IsAdminInstallMode

[Run]
; Each Arke started here says so (`--from-setup`, and 0 in `--after-update 0`): it starts itself
; again through the desktop shell, or the programs it opens stay tied to Setup (#414).
Filename: "{app}\kibaek.exe"; Parameters: "--from-setup"; Description: "{cm:LaunchProgram,kibaek}"; Flags: nowait postinstall skipifsilent runasoriginaluser
; After an update Arke reopens the tabs that were open (`--after-update`; 0: the old process is
; already gone, there is nothing to wait for).
Filename: "{app}\kibaek.exe"; Parameters: "--after-update 0"; Check: LaunchAfterUpdate; Flags: nowait runasoriginaluser
; Updated while Arke ran in the background with no window open: back in the background.
Filename: "{app}\kibaek.exe"; Parameters: "--from-setup --background"; Check: LaunchInBackground; Flags: nowait runasoriginaluser

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{755CE268-5660-43A7-8A75-19339367C93D}_is1';
  { Setup's exit code when the old version is back although the files went in. }
  ExitPutBack = 100;

var
  KeepSettings: Boolean;
  { The program file, the name the old one gets, and the version Windows lists for it. }
  Exe, Kept, KeptVersion: String;
  { The new program file is in place and starts. }
  Installed: Boolean;
  { [Run] starts whatever kibaek.exe is there, the old one too. }
  StartedByRun: Boolean;
  { An Arke of this install mode is there already (set before anything is installed: Setup writes
    its own entry at the end). }
  Updating: Boolean;
  { The page that offers a portable copy's settings, and what is on it. }
  ImportPage: TWizardPage;
  ImportCheck: TNewCheckBox;
  ImportEdit: TNewEdit;
  ImportButton: TNewButton;

function HasParam(Name: String): Boolean;
begin
  Result := Pos(Uppercase(Name), Uppercase(GetCmdTail)) > 0;
end;

{ For [Icons]: a Check names a function. }
function IsFirstInstall: Boolean;
begin
  Result := not Updating;
end;

{ --- Settings of a portable copy. It keeps them in `data` beside its kibaek.exe
  (crates/platform/src/paths.rs); an installed one in %APPDATA%\kibaek. --- }

function SettingsDir: String;
begin
  Result := ExpandConstant('{userappdata}\kibaek');
end;

{ The data folder of the portable copy in `Dir`, also when `Dir` is that data folder. '' without
  settings in it. }
function PortableData(Dir: String): String;
begin
  Result := '';
  Dir := RemoveBackslashUnlessRoot(Trim(Dir));
  if Dir = '' then
    Exit;
  if FileExists(AddBackslash(Dir) + 'data\settings.json') then
    Result := AddBackslash(Dir) + 'data'
  else if FileExists(AddBackslash(Dir) + 'settings.json') then
    Result := Dir;
end;

{ A kibaek.exe installed here would find these and run as a portable copy. }
function HoldsPortable(Dir: String): Boolean;
begin
  Dir := AddBackslash(Dir);
  Result := DirExists(Dir + 'data') or FileExists(Dir + 'portable') or FileExists(Dir + 'portable.txt');
end;

{ The program files of every kibaek that runs now, each once. None when Windows doesn't tell. }
function RunningCopies: TStringList;
var
  Locator, Service, Found, Path: Variant;
  I: Integer;
begin
  Result := TStringList.Create;
  Result.CaseSensitive := False;
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Service := Locator.ConnectServer('.', 'root\CIMV2');
    Found := Service.ExecQuery('SELECT ExecutablePath FROM Win32_Process WHERE Name = "kibaek.exe"');
    for I := 0 to Found.Count - 1 do
    begin
      Path := Found.ItemIndex(I).ExecutablePath;
      if not VarIsNull(Path) then
        if Result.IndexOf(Path) < 0 then
          Result.Add(Path);
    end;
  except
    Log('Running copies not listed: ' + GetExceptionMessage);
  end;
end;

{ Looks for a portable copy in `Dir` and in its folders named kibaek*, one more level down for a
  zip unpacked into a folder of its own. `Best` becomes the one whose settings changed last. }
procedure LookForPortable(Dir: String; Depth: Integer; var Best: String; var BestTime: Int64);
var
  Rec: TFindRec;
  Time: Int64;
begin
  if FindFirst(AddBackslash(Dir) + 'data\settings.json', Rec) then
  begin
    Time := Int64(Rec.LastWriteTime.dwHighDateTime) * 65536 * 65536 + Rec.LastWriteTime.dwLowDateTime;
    FindClose(Rec);
    if FileExists(AddBackslash(Dir) + 'kibaek.exe') and (Time > BestTime) then
    begin
      Best := Dir;
      BestTime := Time;
    end;
  end;
  if (Depth > 0) and FindFirst(AddBackslash(Dir) + 'kibaek*', Rec) then
  begin
    repeat
      if Rec.Attributes and FILE_ATTRIBUTE_DIRECTORY <> 0 then
        LookForPortable(AddBackslash(Dir) + Rec.Name, Depth - 1, Best, BestTime);
    until not FindNext(Rec);
    FindClose(Rec);
  end;
end;

{ The folder of the portable copy in use: one that runs now, else the one used last in the usual
  places. `Running` says which. }
function FindPortable(var Running: Boolean): String;
var
  Copies: TStringList;
  I: Integer;
  Time: Int64;
begin
  Result := '';
  Copies := RunningCopies;
  for I := 0 to Copies.Count - 1 do
    if (Result = '') and FileExists(ExtractFilePath(Copies[I]) + 'data\settings.json') then
      Result := ExtractFileDir(Copies[I]);
  Copies.Free;
  Running := Result <> '';
  if Running then
    Exit;
  Time := 0;
  LookForPortable(ExpandConstant('{%USERPROFILE}\Downloads'), 2, Result, Time);
  LookForPortable(ExpandConstant('{userdesktop}'), 2, Result, Time);
  LookForPortable(ExpandConstant('{userdocs}'), 2, Result, Time);
  LookForPortable(ExpandConstant('{sd}\'), 2, Result, Time);
end;

procedure ImportCheckClick(Sender: TObject);
begin
  ImportEdit.Enabled := ImportCheck.Checked;
  ImportButton.Enabled := ImportCheck.Checked;
end;

procedure ImportButtonClick(Sender: TObject);
var
  Dir: String;
begin
  Dir := ImportEdit.Text;
  if BrowseForFolder(CustomMessage('ImportFolder'), Dir, False) then
    ImportEdit.Text := Dir;
end;

procedure InitializeWizard;
var
  FolderLabel, Note: TNewStaticText;
  Running: Boolean;
begin
  ImportPage := CreateCustomPage(wpSelectDir, CustomMessage('ImportTitle'), CustomMessage('ImportSubtitle'));

  ImportCheck := TNewCheckBox.Create(ImportPage);
  ImportCheck.Parent := ImportPage.Surface;
  ImportCheck.Width := ImportPage.SurfaceWidth;
  ImportCheck.Height := ScaleY(21);
  ImportCheck.Caption := CustomMessage('ImportCheck');
  ImportCheck.OnClick := @ImportCheckClick;

  FolderLabel := TNewStaticText.Create(ImportPage);
  FolderLabel.Parent := ImportPage.Surface;
  FolderLabel.Top := ImportCheck.Top + ImportCheck.Height + ScaleY(14);
  FolderLabel.Caption := CustomMessage('ImportFolder');

  ImportButton := TNewButton.Create(ImportPage);
  ImportButton.Parent := ImportPage.Surface;
  ImportButton.Caption := SetupMessage(msgButtonWizardBrowse);
  ImportButton.Width := WizardForm.DirBrowseButton.Width;
  ImportButton.Height := WizardForm.DirBrowseButton.Height;
  ImportButton.Left := ImportPage.SurfaceWidth - ImportButton.Width;
  ImportButton.Top := FolderLabel.Top + FolderLabel.Height + ScaleY(6);
  ImportButton.OnClick := @ImportButtonClick;

  ImportEdit := TNewEdit.Create(ImportPage);
  ImportEdit.Parent := ImportPage.Surface;
  ImportEdit.Top := ImportButton.Top + ScaleY(1);
  ImportEdit.Width := ImportButton.Left - ScaleX(10);

  Note := TNewStaticText.Create(ImportPage);
  Note.Parent := ImportPage.Surface;
  Note.Top := ImportButton.Top + ImportButton.Height + ScaleY(12);
  Note.Width := ImportPage.SurfaceWidth;
  Note.AutoSize := True;
  Note.WordWrap := True;
  Note.Caption := CustomMessage('ImportNote');

  { Settings that are in place already are only replaced unasked by those of a copy in use. }
  Running := False;
  ImportEdit.Text := FindPortable(Running);
  ImportCheck.Checked := (ImportEdit.Text <> '')
    and (Running or not FileExists(SettingsDir + '\settings.json'));
  ImportCheckClick(nil);
  Log(Format('Portable copy: "%s", running: %d, offered ticked: %d', [
    ImportEdit.Text, Ord(Running), Ord(ImportCheck.Checked)]));
end;

{ Where to copy settings from, '' for nowhere. Unseen, only as told: /IMPORT="<folder>". }
function ImportFrom: String;
begin
  Result := '';
  if Updating then
    Exit;
  if WizardSilent then
    Result := PortableData(ExpandConstant('{param:IMPORT|}'))
  else if ImportCheck.Checked then
    Result := PortableData(ImportEdit.Text);
end;

{ What a portable copy keeps beside its settings and an installed one makes anew. }
function IsCache(Name: String): Boolean;
begin
  Name := Lowercase(Name);
  Result := (Pos('index.bin', Name) = 1) or (Pos('menu-', Name) = 1) or (Pos('.log', Name) > 0)
    or (Pos('.tmp', Name) > 0);
end;

{ Copies the settings files. A file that is replaced goes to a `before-import` folder first. }
procedure ImportSettings(From: String);
var
  Rec: TFindRec;
  Target, Old: String;
  Failed: Boolean;
begin
  Target := AddBackslash(SettingsDir);
  Old := Target + 'before-import-' + GetDateTimeString('yyyymmdd-hhnnss', #0, #0) + '\';
  Failed := not ForceDirectories(Target);
  if not Failed and FindFirst(AddBackslash(From) + '*', Rec) then
  begin
    repeat
      if (Rec.Attributes and FILE_ATTRIBUTE_DIRECTORY = 0) and not IsCache(Rec.Name) then
      begin
        if FileExists(Target + Rec.Name)
          and not (ForceDirectories(Old) and FileCopy(Target + Rec.Name, Old + Rec.Name, True)) then
        begin
          Failed := True;
          Log('Not replaced, no copy could be kept: ' + Rec.Name);
        end
        else if FileCopy(AddBackslash(From) + Rec.Name, Target + Rec.Name, False) then
          Log('Copied: ' + Rec.Name)
        else
        begin
          Failed := True;
          Log('Not copied: ' + Rec.Name);
        end;
      end;
    until not FindNext(Rec);
    FindClose(Rec);
  end;
  if Failed and not WizardSilent then
    MsgBox(CustomMessage('ImportFailed'), mbError, MB_OK);
end;

{ Before [Run] starts kibaek, which reads them. }
procedure CurStepChanged(CurStep: TSetupStep);
var
  From: String;
begin
  if CurStep <> ssPostInstall then
    Exit;
  From := ImportFrom;
  if From <> '' then
    ImportSettings(From);
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  { A silent install comes by here too, with nobody to answer: PrepareToInstall refuses there. }
  if WizardSilent then
    Exit;
  if (CurPageID = wpSelectDir) and HoldsPortable(WizardDirValue) then
  begin
    MsgBox(CustomMessage('PortableFolder'), mbError, MB_OK);
    Result := False;
  end
  else if (CurPageID = ImportPage.ID) and ImportCheck.Checked and (PortableData(ImportEdit.Text) = '') then
  begin
    MsgBox(CustomMessage('ImportNotFound'), mbError, MB_OK);
    Result := False;
  end;
end;

{ An update has nothing to ask on the tasks page: its only task is a shortcut, and an update makes
  none. The page would offer the box ticked as the last install left it (#1712). }
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := ((PageID = wpSelectTasks) or (PageID = ImportPage.ID)) and RegKeyExists(HKA, UninstallKey);
end;

{ Arke's updater passes /LAUNCH so the new version starts when the silent update is done. }
function LaunchAfterUpdate: Boolean;
begin
  Result := WizardSilent and HasParam('/LAUNCH') and not HasParam('/BACKGROUND');
end;

{ /LAUNCH /BACKGROUND: Arke ran in the background with no window, and goes back to that. }
function LaunchInBackground: Boolean;
begin
  Result := WizardSilent and HasParam('/LAUNCH') and HasParam('/BACKGROUND');
end;

{ Without the Ready page, the page before it starts the install: say so on its button. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if CurPageID = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

{ What RenameFile does, which doesn't say why it failed. }
function MoveFile(From, Target: String): Integer;
external 'MoveFileW@kernel32.dll stdcall setuponly';

{ Renames a file, trying for up to 10 s: security software may have it open for a moment. The log
  says what Windows answered the last time it refused (#3043). }
function RenamePatiently(From, Target: String): Boolean;
var
  I: Integer;
  Error: Cardinal;
begin
  Error := 0;
  for I := 1 to 20 do
  begin
    Result := MoveFile(From, Target) <> 0;
    if Result then
      Break;
    Error := DLLGetLastError;
    Sleep(500);
  end;
  Log(Format('%s to %s: %d', [ExtractFileName(From), ExtractFileName(Target), Ord(Result)]));
  if Error <> 0 then
    Log(Format('  refused with error %d, %s', [Error, SysErrorMessage(Error)]));
end;

{ Gives `From` the name kibaek.exe, which is free. What keeps a file from being renamed may still let
  it be read: then a copy gets the name. }
function BecomeExe(From: String): Boolean;
begin
  Result := RenamePatiently(From, Exe);
  if Result then
    Exit;
  Result := FileCopy(From, Exe, True);
  Log(Format('%s copied to kibaek.exe: %d', [ExtractFileName(From), Ord(Result)]));
  if Result then
    DeleteFile(From);
end;

{ Frees the name kibaek.exe.kept. What an update before left there is deleted, or moved aside while
  something still runs from it; the next kibaek that starts deletes those too
  (crates/app/src/update.rs, `clean_up_old`). }
procedure FreeKept;
var
  I: Integer;
begin
  for I := 1 to 99 do
    DeleteFile(Kept + IntToStr(I));
  if not FileExists(Kept) or DeleteFile(Kept) then
    Exit;
  for I := 1 to 99 do
    if not FileExists(Kept + IntToStr(I)) and RenameFile(Kept, Kept + IntToStr(I)) then
      Break;
end;

{ Puts the old program file back when there is none. Returns whether there is one now. }
function PutOldBack: Boolean;
begin
  Result := FileExists(Exe) or (FileExists(Kept) and BecomeExe(Kept));
end;

{ Deletes `Key`\command when it starts this program file, and the keys above it once they are
  empty (an empty one hides Windows' own), up to but not including `Top`. }
function HandBack(Key, Top: String): Boolean;
var
  Command: String;
begin
  Result := False;
  if not RegQueryStringValue(HKCU, Key + '\command', '', Command) then
    Exit;
  if Pos(Lowercase('"' + Exe + '"'), Lowercase(Command)) <> 1 then
    Exit;
  Result := True;
  RegDeleteKeyIncludingSubkeys(HKCU, Key + '\command');
  while (CompareText(Key, Top) <> 0) and RegDeleteKeyIfEmpty(HKCU, Key) do
    Key := ExtractFileDir(Key);
  Log('Handed back to File Explorer: ' + Key);
end;

{ Removes the copy of Windows' "Open in new window" that Arke gives a place Win+E opens
  (home_specs in crates/core/src/folder_handler.rs), when it is still exactly that. Anything else
  in the key leaves all of it: it runs File Explorer as it is, and a key with no command would not
  (#2539). }
procedure HandBackHome(Clsid: String);
var
  Key, Text: String;
  Flags: Cardinal;
  Values, Keys: TArrayOfString;
begin
  Key := 'Software\Classes\CLSID\' + Clsid + '\shell\opennewwindow';
  if not RegGetValueNames(HKCU, Key, Values) or (GetArrayLength(Values) <> 3) then
    Exit;
  if not RegGetSubkeyNames(HKCU, Key, Keys) or (GetArrayLength(Keys) <> 1) then
    Exit;
  if not RegQueryDWordValue(HKCU, Key, 'LaunchExplorerFlags', Flags) or (Flags <> 1) then
    Exit;
  if not RegQueryStringValue(HKCU, Key, 'OnlyInBrowserWindow', Text) or (Text <> '') then
    Exit;
  if not RegQueryStringValue(HKCU, Key, 'MultiSelectModel', Text) or (Text <> 'Document') then
    Exit;
  if not RegGetValueNames(HKCU, Key + '\command', Values) or (GetArrayLength(Values) <> 1) then
    Exit;
  if not RegGetSubkeyNames(HKCU, Key + '\command', Keys) or (GetArrayLength(Keys) <> 0) then
    Exit;
  if not RegQueryStringValue(HKCU, Key + '\command', 'DelegateExecute', Text)
    or (CompareText(Text, '{11dbb47c-a525-400b-9e80-a54615a090c0}') <> 0) then
    Exit;
  RegDeleteKeyIncludingSubkeys(HKCU, Key);
  repeat
    Key := ExtractFileDir(Key);
  until (CompareText(Key, 'Software\Classes\CLSID') = 0) or not RegDeleteKeyIfEmpty(HKCU, Key);
end;

{ No Arke is left to open folders with: File Explorer opens them again, and Win+E. What
  `arke --restore-explorer` does, for when there is no program to run
  (crates/core/src/folder_handler.rs). The setting and kibaek's own record of what was there before
  stay, so an kibaek installed later takes folders over again. }
procedure HandFoldersBack;
var
  Opened, NewWindow: Boolean;
begin
  Opened := HandBack('Software\Classes\Folder\shell\open', 'Software\Classes\Folder');
  HandBack('Software\Classes\Folder\shell\explore', 'Software\Classes\Folder');
  NewWindow := HandBack('Software\Classes\Folder\shell\opennewwindow', 'Software\Classes\Folder');
  HandBack('Software\Classes\CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow',
    'Software\Classes\CLSID');
  { These name no program: only beside verbs that were this install's, as another install may
    still want them. }
  if not (Opened or NewWindow) then
    Exit;
  HandBackHome('{679f85cb-0220-4080-b29b-5540cc05aab6}');
  HandBackHome('{f874310e-b6b7-47dc-bc84-b9e6b38f5903}');
  HandBackHome('{20D04FE0-3AEA-1069-A2D8-08002B30309D}');
end;

{ Quits the copies that run from another folder (a portable one). It writes its session as it goes,
  which is copied afterwards, and the new kibaek would only hand over to an unpacked one that is
  resident. Each is asked by its own program file: `--quit` leaves other copies alone. }
function QuitOtherCopies: Boolean;
var
  Copies: TStringList;
  Portable: String;
  Code, I: Integer;
begin
  Copies := RunningCopies;
  { Asked even when Windows doesn't list what runs. }
  Portable := ImportFrom;
  if Portable <> '' then
  begin
    Portable := AddBackslash(ExtractFileDir(Portable)) + 'kibaek.exe';
    if FileExists(Portable) and (Copies.IndexOf(Portable) < 0) then
      Copies.Add(Portable);
  end;
  for I := 0 to Copies.Count - 1 do
    if CompareText(Copies[I], Exe) <> 0 then
      Exec(Copies[I], '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Copies.Free;
  { Its helper processes may take a moment longer. }
  for I := 1 to 20 do
  begin
    Copies := RunningCopies;
    Code := Copies.IndexOf(Exe);
    if Code >= 0 then
      Copies.Delete(Code);
    Result := Copies.Count = 0;
    Copies.Free;
    if Result then
      Exit;
    Sleep(500);
  end;
end;

{ Ask a running Arke to quit. Nothing happens when none is running. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  { Asked here too: a silent install shows no page. Exe stays empty, so nothing is put back. }
  if not RegKeyExists(HKA, UninstallKey) and HoldsPortable(ExpandConstant('{app}')) then
  begin
    Result := CustomMessage('PortableFolder');
    Exit;
  end;
  Exe := ExpandConstant('{app}\kibaek.exe');
  Kept := Exe + '.kept';
  Updating := RegKeyExists(HKA, UninstallKey);
  if not RegQueryStringValue(HKA, UninstallKey, 'DisplayVersion', KeptVersion) then
    KeptVersion := '';
  if FileExists(Exe) then
  begin
    { Returns once Arke is gone (up to 10 s). What still runs keeps the old file. }
    Exec(Exe, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  end
  else if FileExists(Kept) then
    { The last update left Arke running under this name (AfterFailure). }
    Exec(Kept, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  if not Updating and not QuitOtherCopies then
  begin
    Result := CustomMessage('StillRunning');
    Exe := '';
  end;
end;

{ The new program file is there as kibaek.exe.new (before [Run]): it takes the place of the old one if
  it starts, which security software may prevent. On a first install there is nothing to lose. }
procedure PutNewIn;
var
  New: String;
  Code: Integer;
begin
  StartedByRun := True;
  New := Exe + '.new';
  if Exec(New, '--version', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0)
    or not FileExists(Exe) and not FileExists(Kept) then
  begin
    if not FileExists(Exe) then
      Installed := BecomeExe(New)
    else
    begin
      FreeKept;
      Installed := RenamePatiently(Exe, Kept) and BecomeExe(New);
    end;
  end
  else
    Log(Format('The new version does not start: %d', [Code]));
  if Installed then
    Exit;
  PutOldBack;
  DeleteFile(New);
  { By hand: the last page says Arke was installed. }
  if not WizardSilent then
    MsgBox(SetupMessage(msgSetupAborted), mbError, MB_OK);
end;

{ What is done after a failure, with the old version back or not. }
procedure AfterFailure(Back: Boolean);
var
  Code: Integer;
  Source, Arguments: String;
  KeptRuns: Boolean;
begin
  { The old version has no name to be started by, but is there: it is started as it is, and takes
    its name back once it can (`take_name_back` in kibaek). }
  KeptRuns := not Back and FileExists(Kept);
  { Arke would find the download again and put it in by itself, over and over. The file itself is
    in use while Setup runs. }
  Source := ExpandConstant('{srcexe}');
  if Pos('\kibaek\updates\', Lowercase(Source)) > 0 then
  begin
    DeleteFile(Source + '.failed');
    RenameFile(Source + '.minisig', Source + '.failed');
  end;
  { Windows' list of apps got the new version's number when the files went in. }
  if (Back or KeptRuns) and (KeptVersion <> '') then
    RegWriteStringValue(HKA, UninstallKey, 'DisplayVersion', KeptVersion);
  if not Back then
    HandFoldersBack;
  if KeptRuns or (not StartedByRun and Back and WizardSilent and HasParam('/LAUNCH')) then
  begin
    Arguments := '--after-update 0';
    if HasParam('/BACKGROUND') then
      Arguments := '--from-setup --background';
    if KeptRuns then
    begin
      if not ExecAsOriginalUser(Kept, Arguments, '', SW_SHOWNORMAL, ewNoWait, Code) then
        Log(Format('kibaek.exe.kept does not start: %d', [Code]));
    end
    else
      ExecAsOriginalUser(Exe, Arguments, '', SW_SHOWNORMAL, ewNoWait, Code);
  end;
  Log(Format('kibaek was not installed. The version from before is there: %d, as kibaek.exe.kept: %d', [Ord(Back), Ord(KeptRuns)]));
  if DirExists(ExpandConstant('{localappdata}\kibaek')) then
    FileCopy(ExpandConstant('{log}'), ExpandConstant('{localappdata}\kibaek\setup-failed.log'), False);
end;

{ The last thing Setup does, after a failure and a cancel too. }
procedure DeinitializeSetup;
var
  Back: Boolean;
begin
  if Exe = '' then
    Exit;
  { Looked at again: the new one may be gone by now, before or after [Run] tried to start it. }
  if not FileExists(Exe) then
  begin
    Installed := False;
    StartedByRun := False;
  end;
  Back := PutOldBack;
  { Stays while something still runs from it. }
  if Installed and Back then
    DeleteFile(Kept);
  if not Installed or not Back then
    AfterFailure(Back);
end;

function GetCustomSetupExitCode: Integer;
begin
  Result := 0;
  if not Installed or not FileExists(Exe) then
    Result := ExitPutBack;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Params: String;
  Code, I: Integer;
begin
  if CurUninstallStep = usUninstall then
  begin
    if HasParam('/KEEPSETTINGS') then
      KeepSettings := True
    else if HasParam('/REMOVESETTINGS') then
      KeepSettings := False
    else if UninstallSilent then
      KeepSettings := True
    else
      KeepSettings := MsgBox(CustomMessage('KeepSettings'), mbConfirmation, MB_YESNO) = IDYES;
    Params := '--uninstall --quiet';
    if KeepSettings then
      Params := Params + ' --keep-settings';
    Exec(ExpandConstant('{app}\kibaek.exe'), Params, '', SW_HIDE, ewWaitUntilTerminated, Code);
    { Arke has quit, but Windows may hold its exe a moment longer: wait until it can go. }
    for I := 1 to 30 do
    begin
      if not FileExists(ExpandConstant('{app}\kibaek.exe')) then
        Break;
      if DeleteFile(ExpandConstant('{app}\kibaek.exe')) then
        Break;
      Sleep(500);
    end;
  end;
  { There was no kibaek.exe to undo it (#1723): folders would stay with a program that is gone. }
  if CurUninstallStep = usPostUninstall then
  begin
    Exe := ExpandConstant('{app}\kibaek.exe');
    if not FileExists(Exe) then
      HandFoldersBack;
  end;
end;
