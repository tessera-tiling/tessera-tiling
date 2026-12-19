# Catalog glossary (en → pt-BR)

One term per concept. A message that names one of these concepts uses the term
below in both catalogs; a new pt-BR message reuses it instead of a synonym.

| en | pt-BR | Definition |
| --- | --- | --- |
| tiling; tile (a window) | organização; organizar | Tessera placing windows side by side so they fill the area without overlapping. The design's terminology table (§Termos) uses "organização, organizar" in every visible message; "mosaico", "ladrilhamento" and "ladrilhar" stay only as search synonyms. Other locales use their own word for organizing, never a loanword of "tiling". |
| tiled window | janela organizada | A window Tessera places in the layout. |
| retile | reorganizar as janelas | Place the tiled windows again after something changed. |
| layout | layout (plural layouts) | The rule that places the windows of an output, such as Tall or Grid; "disposições" stays only as a search synonym. |
| layout cycle | ciclo | The ordered list of layouts the cycle commands step through. |
| custom layout | layout personalizado | A layout defined by a user script. |
| worker (custom layout) | processo auxiliar | The separate process that runs custom layout scripts. |
| main pane | área principal | The part of a layout that holds the main window or windows. The Areas window badge (`ui-areas-main-pane`) says "Painel principal", as the approved prototype does; every other message says "área principal". |
| floating window; float | janela flutuante; flutuar | A window Tessera leaves out of the layout, at the size and place it already has. |
| floating rule | regra de flutuação | A pattern that makes matching windows float. |
| application class | classe do aplicativo | The name a window gives its application (the `WM_CLASS` class, or its instance when there is no class); rules and pickers use it. |
| output | monitor | A display connected to the session, as the window system reports it. The design's terminology table (§Termos) retires "saída", "HUD" and "espaço de trabalho" from visible messages; they stay only as search synonyms. ("saída de logs" is the log stream, not a display.) |
| screen (in commands that mirror Amethyst) | tela | The same display as a monitor, kept in the command names Amethyst uses. |
| workspace | área de trabalho | One of the virtual desktops of the session. |
| sticky window | janela fixa em todas as áreas de trabalho | A window shown on every workspace; the command toggles its "fixação". |
| focus; focused window | foco; janela em foco | The window that receives the keyboard input. |
| pointer | ponteiro | The on-screen arrow moved by the mouse; "mouse" names only the device. |
| title bar and border; decorations | barra de título e borda; decorações | The frame the window manager draws around a window. |
| frame | moldura | The rectangle a window occupies on screen. |
| hide | ocultar | Make an element stop being shown, without removing it. |
| padding; margin; spacing | espaçamento; margem; espaçamento | The space kept around the screen edges and between windows. |
| Spacing (Preferences section) | Espaçamento | The Preferences section for gaps between windows, screen edges, usable area and title bars. Formerly "Appearance"/"Aparência"; "appearance" stays a search synonym. |
| Issues (About group) | Problemas | The About group that lists detected problems; the Application group of notices stays "Notices"/"Avisos". |
| overflow | transbordamento | What happens to windows beyond the maximum window count. |
| window count; maximum window count | quantidade de janelas; quantidade máxima de janelas | How many windows a layout holds, and its upper bound. |
| shortcut | atalho | A key combination that runs a command. |
| binding | associação | The link between a shortcut and the command it runs. |
| HUD | sobreposição na tela | The on-screen notification shown when a layout or scope changes. |
| snapshot | instantâneo | The state of the session (windows, outputs, workspaces) read at one moment. |
| debug info; diagnostics | informações de depuração; diagnóstico | The report and section that describe the running session for troubleshooting. |
| about and diagnostics page (`ui-tab-about-diagnostics`) | Sobre e diagnóstico | The name of the one preferences page that shows the facts about the app, the session state and the copyable report. Every surface that names it (navigation, page title, breadcrumb, search results, tray entry, report heading) uses `ui-tab-about-diagnostics`, never "Debug". Other locales: es Acerca de y diagnóstico, fr À propos et diagnostic, de Info und Diagnose, it Informazioni e diagnostica, ja 情報と診断, ko 정보 및 진단, ru О программе и диагностика, zh-CN 关于与诊断. |
| request | solicitação | A call Tessera sends to the window system or to a helper. |
| unsupported | não suportado | Something this session, adapter or platform does not offer. |
| window manager | gerenciador de janelas | The program that draws and moves the windows of the session (Xfwm4, KWin…). |
| backend; adapter | backend; adaptador | The part of Tessera that talks to one window system. |
| preferences | preferências | The settings window and its sections. |
| configuration file | arquivo de configuração | The YAML file Tessera reads its settings from. |
| autostart; start at login | inicialização automática; iniciar ao entrar | Tessera starting by itself when the user logs in. |
| relaunch | reiniciar | Replace the running Tessera with a fresh process. |
| pick (by click) | escolha (por clique) | Selecting a window by clicking it, to fill in a rule. |
| enter (a value) | digitar | The verb for typing a value into a field ("Digite…"). |
| by hand | manualmente | Typed by the user rather than filled in by a picker. |
| desktop (window type) | fundo da área de trabalho | The window that draws the desktop background and icons. |
| Xfce | Xfce | The desktop environment, always spelled this way. |
| socket | socket | The local endpoint the MCP bridge connects to; "soquete" is not used. |
| folder | pasta | A directory named in a user-facing message; "diretório" stays only where the message is about the filesystem concept itself (`error-ui-folder-not-directory`). |

## Other locales

The table above is the pt-BR contract. The sections below record, per locale,
the word the catalog uses for a display (the `ui-label-output` and
`ui-section-general-monitors` messages), the words kept only in the
`ui-search-synonym-monitors` search keywords, and why. Every term was checked
against `crates/tessera-i18n/i18n/<locale>/tessera.ftl`.

### es, fr, de, it: a display is a screen

Tessera replaced the X11 word
"output" with the word the GNOME and KDE settings both use for a display. The
reason is recorded in the `RETIRED_OUTPUT_TERMS` comment of
`crates/tessera-i18n/tests/locale_parity/retired_terms.rs`, which also keeps the retired
stems out of every message except the exempt ids (the log stream and leaving
at exit).

| locale | canonical (`ui-label-output`; plural in `ui-section-general-monitors`) | search synonyms only (`ui-search-synonym-monitors`) |
| --- | --- | --- |
| es | Pantalla; Pantallas | monitor(es), salida(s) |
| fr | Écran; Écrans | moniteur(s), sortie(s) |
| de | Bildschirm; Bildschirme | monitor(e), Ausgang, Ausgänge |
| it | Schermo; Schermi | monitor, uscita, uscite |

"Monitor" in the keywords lets a user who types the English or hardware word
still find the section.

### ru, zh-CN, ja, ko: a display is a display

Tessera replaced the X11 word "output" (Выход, 输出, 出力, 출력) in
these four catalogs too. A word was chosen only where two of GNOME, KDE and
Windows agree; the old word stays in `ui-search-synonym-monitors` and in no
other message except the exempt log-stream id (`error-app-logging-init`, and
"к выходу" = leaving at exit in ru). `RETIRED_OUTPUT_TERMS` in
`crates/tessera-i18n/tests/locale_parity/retired_terms.rs` enforces it. "Logical monitor" in
`error-app-degraded-physical-outputs` follows same word.

| locale | canonical (`ui-label-output`; plural in `ui-section-general-monitors`) | search synonyms only | agreeing sources |
| --- | --- | --- | --- |
| ru | Дисплей; Дисплеи | выход(ы) (kept next to мониторы монитор) | GNOME "Displays" = Дисплеи (gnome-control-center po/ru.po); Windows ru Settings "Система > Дисплей", "Несколько дисплеев" (support.microsoft.com/ru-ru/windows/hardware/display-graphics/how-to-use-multiple-monitors-in-windows). KDE kcm_kscreen ru says "экран" for the same msgid, so ru is a GNOME+Windows decision. |
| zh-CN | 显示器 | 输出 (kept next to 屏幕) | GNOME "Displays" = 显示器 (po/zh_CN.po); KDE kcm_kscreen "this display" = 此显示器, "Keep display configuration?" = 保留显示器配置吗？ (po/zh_CN/kcm_kscreen.po) |
| ja | ディスプレイ | 出力 (kept next to モニター) | GNOME "Displays" = ディスプレイ (po/ja.po); KDE kcm_kscreen "this display" = このディスプレイ, "Keep display configuration?" = ディスプレイの設定を保持しますか？ |
| ko | 디스플레이 | 출력 (kept next to 모니터 화면) | GNOME "Displays" = 디스플레이 (po/ko.po); KDE kcm_kscreen "this display" = 이 디스플레이, "Keep display configuration?" = 디스플레이 설정을 유지하시겠습니까? |

Sources: GNOME `https://gitlab.gnome.org/GNOME/gnome-control-center/-/raw/main/po/<locale>.po`
(msgid "Displays"); KDE
`https://invent.kde.org/plasma/kscreen/-/raw/master/po/<locale>/kcm_kscreen.po`.
Divergence kept on record: KDE's ru and its second noun in every locale
("Screens" = экраны, 屏幕, スクリーン, 화면) still say screen for the same
hardware, and Windows' zh-CN settings page says 显示; those words stay as the
`ui-command-*-screen` wording and as search synonyms.

### Request is one word per locale

`request` keeps a single word in the messages that name a call sent to the
window system, enforced by `CANONICAL_REQUEST_TERMS` in
`crates/tessera-i18n/tests/locale_parity/glossary.rs`: pt-BR "solicitação" (never
"pedido"), es "solicitud", fr "requête" (never "demande", which stays the verb
elsewhere), de "Anforderung".

### Open questions

- **HUD.** No locale has a common word for the on-screen notification: es, fr,
  it, de, ru, zh-CN, ja and ko keep the English "HUD" in `hud-window-title`
  (e.g. "HUD de Tessera", "Tessera-HUD"), while pt-BR says "sobreposição na
  tela". Decide whether the other locales should get a descriptive term too.
- **Workspace.** The catalogs follow different desktops: es "espacio de
  trabajo", fr "espace de travail", it "spazio di lavoro", ru "рабочее
  пространство", zh-CN "工作区", ja "ワークスペース", ko "작업 공간", but de
  "Arbeitsfläche" and pt-BR "área de trabalho", with "desktop"/"escritorio"/
  "bureau"/"arbeitsbereich" and similar only as search keywords. Decide
  whether to follow GNOME (workspace) or KDE/Windows (desktop) per locale.
- **Layout.** es "Disposición", fr "Disposition" and de "Anordnung" translate
  the word, while pt-BR, it, ja and ko keep the loanword "layout"/"レイアウト"/
  "레이아웃" (ru "Раскладка", zh-CN "布局" translate it). pt-BR keeps "layout"
  with "disposição" as a search synonym; decide whether es/fr/de should follow
  the loanword or pt-BR should follow them.
- **Backend.** fr says "moteur" in most messages (`error-app-backend*`,
  `log-warning-app-*`) and "backend" in a few
  (`error-config-rule-selector-unsupported`,
  `error-observation-window-metadata-unsupported`), while the glossary row
  above fixes pt-BR "backend". Decide which word fr uses.
- **Request in ja.** ja mixes "リクエスト" and "要求" for the same noun. Only
  es, fr, de and pt-BR are enforced above.
