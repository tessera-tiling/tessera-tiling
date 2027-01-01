// SPDX-License-Identifier: GPL-3.0-or-later
//! What the Qt window tests build the same way: an open preferences window, a window picker the
//! test scripts, a QML file the test writes, the Qt key codes and the screenshot directory.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::toolkit::drawn::DrawnValues;

use tessera_ui::preferences::navigation::SectionPanel;
use tessera_ui::preferences::pages::settings_state::sections;
use tessera_ui::preferences::pages::shortcuts::command_anchor;
use tessera_ui::preferences::sections::describe_command_shortcuts;
use tessera_ui::preferences::sections::{ShortcutFilter, describe_shortcuts};
use tessera_ui::preferences::{
    ClickPickOutcome, DiagnosticSummary, OpenWindows, PreferencesChange, PreferencesModel,
    WindowPicker,
};
use tessera_ui::preview::artwork::Playback;
use tessera_ui::toolkit::component::NodeKind as ShellKind;
use tessera_ui::toolkit::component::PreviewFrame;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::view_model::UiModel;
use tessera_ui::{ChangeFailure, SectionId};
use tessera_ui_qt::platform::bridge;
use tessera_ui_qt::platform::shim::{self, Root};
use tessera_ui_qt::preferences::app::QtApp;
use tessera_ui_qt::preferences::pictures::{AboutState, DiagnosticsState, LayoutsGallery};
use tessera_ui_qt::preferences::shell::{self, NavEntry};
use tessera_ui_qt::preferences::widgets::{PageRow, rows_of_tree};
use tessera_ui_qt::preferences::window::Services;
use tessera_ui_qt::runtime::{PREFERENCES_URL, load_preferences};

/// The modifier bits Qt reports with a key press (`Qt::KeyboardModifier`).
pub const SHIFT: i32 = 0x0200_0000;
pub const CONTROL: i32 = 0x0400_0000;
pub const ALT: i32 = 0x0800_0000;
pub const META: i32 = 0x1000_0000;
pub const KEYPAD: i32 = 0x2000_0000;

/// The key codes Qt reports (`Qt::Key`); a printable key is its own code point.
pub const KEY_ESCAPE: i32 = 0x0100_0000;
pub const KEY_TAB: i32 = 0x0100_0001;
pub const KEY_BACKTAB: i32 = 0x0100_0002;
pub const KEY_BACKSPACE: i32 = 0x0100_0003;
pub const KEY_RETURN: i32 = 0x0100_0004;
pub const KEY_UP: i32 = 0x0100_0013;
pub const KEY_DOWN: i32 = 0x0100_0015;
pub const KEY_SHIFT: i32 = 0x0100_0020;
pub const KEY_CONTROL: i32 = 0x0100_0021;
pub const KEY_F5: i32 = 0x0100_0034;
pub const KEY_SPACE: i32 = 0x20;
pub const KEY_A: i32 = 0x41;
pub const KEY_K: i32 = 0x4b;
pub const KEY_U: i32 = 0x55;

/// The control of a section page that opens the panel of the section.
pub const OPEN_PANEL: &str = "open-panel";
/// The control of a panel page that goes back to the section page.
pub const BACK: &str = "panel-back";
/// The name the window gives the panel it shows.
pub const PANEL: &str = "panel";

/// The QML type the window loads for `panel`.
pub const fn component(panel: SectionPanel) -> &'static str {
    match panel {
        SectionPanel::Rules => "RulesPagePanel",
        SectionPanel::Layouts => "LayoutGalleryPanel",
        SectionPanel::About => "AboutPanel",
        SectionPanel::Areas => "AreasPanel",
        SectionPanel::Shortcuts => "ShortcutsPanel",
        SectionPanel::Settings => "SettingsPanel",
    }
}

/// Waits until nothing in the window moves: the page draws its parts at the places of their QML
/// containers first, and `PanelLayout.qml` moves them a moment later. A test that reads a place
/// too early reads the first one. A window that never stands still is read after three seconds, so
/// a fault on every page of a sweep is reported before the test runs out of time.
pub fn wait_until_still(root: shim::Root) {
    let mut last = None;
    for _ in 0..20 {
        super::settle();
        let now = root.tree_dump();
        if now == last {
            return;
        }
        last = now;
    }
}
/// The view the About page scrolls in (the ScrollView's own Flickable).
pub const ABOUT_VIEW: &str = "about-view";

/// The changes an open window's edits sent to its session.
pub type Sent = Rc<RefCell<Vec<PreferencesChange>>>;

/// An open window over a fresh state: the state, the window and the session behind it.
pub struct OpenWindow {
    pub state: Rc<State>,
    pub root: Root,
    /// What the window's edits sent to the session.
    pub sent: Sent,
    /// The model the session holds now (see `OpenWindowBuilder::follow`).
    pub held: Rc<RefCell<PreferencesModel>>,
    /// What a new window state is built on.
    pub services: Services,
}

impl OpenWindow {
    /// The window the core's controller runs for this state.
    pub fn app(&self) -> Rc<tessera_ui_qt::preferences::app::QtApp> {
        bridge::app().expect("the window has an app once its state is set")
    }
}

/// The runtime rebuilds the window state in `locale` over the session's `model`, as it does
/// after the language changed, and announces the language before the refresh.
pub fn change_language(services: &Services, model: &PreferencesModel, locale: &str) {
    bridge::open_window(
        services,
        &tessera_i18n::Localizer::with_locale(locale),
        model,
    );
    // The window controller speaks the new language first, as `set_localizer` of the runtime does.
    if let Some(app) = bridge::app() {
        app.post(
            tessera_ui::preferences::window_controller::WindowInput::LanguageChanged(
                std::rc::Rc::new(tessera_i18n::Localizer::with_locale(locale)),
            ),
        );
    }
    bridge::announce(bridge::Announcement::Language);
    bridge::announce(bridge::Announcement::Refresh);
    super::settle();
}

/// The keys of the neutral symbols the nodes of `data` whose `field` is `value` carry.
pub fn art_keys(data: &serde_json::Value, field: &str, value: &str) -> Vec<u64> {
    let mut keys = Vec::new();
    let mut pending = vec![data];
    while let Some(node) = pending.pop() {
        match node {
            serde_json::Value::Object(map) => {
                if map.get(field).and_then(|found| found.as_str()) == Some(value) {
                    keys.extend(node["symbolArt"]["key"].as_u64());
                }
                pending.extend(map.values());
            }
            serde_json::Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    keys
}

/// A window the test reads QML properties of: one definition of the waiting read, shared.
pub trait Probe {
    fn root(&self) -> &Root;

    /// `object.property`, once the window has it.
    fn text(&self, object: &str, property: &str) -> String {
        super::wait_for(&format!("{object}.{property}"), || {
            self.root().text_of(object, property)
        })
    }

    /// The neutral symbol `object` draws through `property`: its key and the raster the core
    /// paints for it. A theme name has neither.
    fn symbol(&self, object: &str, property: &str) -> (u64, tessera_ui::thumbnail::Thumbnail) {
        let source = self.text(object, property);
        let id = source
            .strip_prefix("image://tessera-symbol/")
            .unwrap_or_else(|| panic!("{object}.{property} is no neutral symbol: {source:?}"));
        let art = tessera_ui_qt::symbols::raster(id)
            .filter(|art| {
                art.rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] != 0)
            })
            .unwrap_or_else(|| panic!("the core paints nothing for {object}"));
        let key = id.split('/').next().and_then(|key| key.parse().ok());
        (key.expect("a symbol key"), art)
    }

    /// The key of the symbol the `SymbolIcon` `object` shows: Qt loaded its picture.
    fn painted_symbol(&self, object: &str) -> u64 {
        let raster = format!("{object}-raster");
        assert!(
            super::until(|| self.root().text_of(&raster, "status").as_deref() == Some("Ready")),
            "Qt cannot draw {object}"
        );
        self.symbol(object, "source").0
    }

    /// A numeric property of `object`: its position, its size.
    fn number(&self, object: &str, property: &str) -> f64 {
        self.text(object, property)
            .parse()
            .unwrap_or_else(|_| panic!("{object}.{property} is not a number"))
    }

    /// The colours (`rrggbb`) of the densest pixels `object` draws, once it draws one: the ink
    /// of a symbol raster, which has no `color` property.
    fn inks(&self, object: &str) -> std::collections::BTreeSet<String> {
        super::wait_for(&format!("the pixels of {object}"), || {
            let width = self.number(object, "width").round() as u32;
            let height = self.number(object, "height").round() as u32;
            let pixels = self.root().item_rgba(object, width, height)?;
            // A thin glyph has no fully opaque pixel: the ink is that of its densest ones.
            let densest = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel[3])
                .max()?;
            let inks: std::collections::BTreeSet<String> = pixels
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| densest > 0 && pixel[3] == densest)
                .map(|pixel| format!("{:02x}{:02x}{:02x}", pixel[0], pixel[1], pixel[2]))
                .collect();
            (!inks.is_empty()).then_some(inks)
        })
    }

    /// The corner of `object` in the window: comparable between items of different groups, whose
    /// own `x` and `y` count from their group.
    fn corner(&self, object: &str) -> [f64; 2] {
        let [x, y, ..] = super::wait_for(&format!("{object} in the window"), || {
            self.root().item_rect(object)
        });
        [x, y]
    }
}

impl Probe for Root {
    fn root(&self) -> &Root {
        self
    }
}

impl Probe for OpenWindow {
    fn root(&self) -> &Root {
        &self.root
    }
}

/// Compares what `object` paints with the settled picture the core gives for `frame`.
pub fn paints(
    open: &OpenWindow,
    object: &str,
    frame: &PreviewFrame,
    dark: bool,
) -> Result<(), String> {
    let (width, height) = (open.number(object, "width"), open.number(object, "height"));
    let expected = frame
        .artwork(
            &open.app().drawn(),
            dark,
            false,
            width,
            height,
            Playback::Still,
        )
        .and_then(|picture| picture.raster(width.round() as u32, height.round() as u32))
        .ok_or("the core draws no picture of this size")?;
    super::picture::paints(open.root, object, &expected)
}

/// Waits until `object` paints the settled picture of `frame`; the failure says how it differs.
pub fn assert_paints(open: &OpenWindow, object: &str, frame: &PreviewFrame, dark: bool) {
    super::until(|| paints(open, object, frame, dark).is_ok());
    if let Err(difference) = paints(open, object, frame, dark) {
        panic!("{object} does not paint its picture: {difference}");
    }
}

/// The session summary of `model` with `windows` managed windows and nothing to report.
pub fn diagnostic_summary(model: &PreferencesModel, windows: usize) -> DiagnosticSummary {
    DiagnosticSummary {
        layout: model.selected_layout,
        scope: model.scope.clone(),
        arrangement: model.arrangement,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: Vec::new(),
        window_count: windows,
        managed_window_count: windows,
        tiling_enabled: true,
        divergences: Vec::new(),
        geometry_outcomes: Vec::new(),
        missing_operations: Vec::new(),
        observation_failures: Vec::new(),
        workspace_layout_warnings: Vec::new(),
        workspace_assignment_diagnostics: Vec::new(),
        config_warnings: Vec::new(),
    }
}

impl OpenWindow {
    /// A window over `state` and `root`, with what its session holds.
    fn of(session: Session, state: Rc<State>, root: Root) -> Self {
        Self {
            state,
            root,
            sent: session.sent,
            held: session.held,
            services: session.services,
        }
    }

    /// A window over the default model, with a session that accepts every edit.
    pub fn open() -> Self {
        Self::builder().open()
    }

    pub fn builder() -> OpenWindowBuilder {
        OpenWindowBuilder::default()
    }

    /// The position of the page of `section`, which is also its place in the sidebar.
    pub fn page_of(&self, section: SectionId) -> usize {
        self.state
            .pages()
            .iter()
            .position(|page| page.section == section)
            .unwrap_or_else(|| panic!("no {section:?} page"))
    }

    /// Shows `section` and waits for its delegates; its position.
    pub fn show(&self, section: SectionId) -> usize {
        let page = self.page_of(section);
        assert!(
            self.root
                .invoke_text("selectSection", "", i32::try_from(page).unwrap())
        );
        super::settle();
        // A page the tree draws is a panel the window loads, and names `panel` once loaded.
        if matches!(section, SectionId::Shortcuts | SectionId::Rules)
            || sections().contains(&section)
        {
            assert!(
                super::until(|| self.root.type_of(PANEL).is_some()),
                "the {section:?} page never loaded"
            );
        }
        page
    }

    /// Clicks the control `object` and waits for what the click queued; `what` says what the
    /// reader was trying to do, so a window without the control names the gap.
    pub fn click(&self, object: &str, what: &str) {
        assert!(
            self.root.emit(object, "clicked"),
            "the window has no `{object}` control: {what}"
        );
        super::settle();
    }

    /// The reader chooses `section` in the sidebar.
    pub fn choose(&self, section: SectionId) {
        let position = self.page_of(section);
        self.click(
            &format!("section-{position}"),
            &format!("the sidebar does not list {section:?}"),
        );
    }

    /// The click of the chip of `filter` in the Shortcuts page's group filter.
    pub fn choose_filter(&self, filter: ShortcutFilter) {
        self.click(
            &format!("shortcuts-group-{}", filter_key(filter)),
            "the Shortcuts page has no such filter chip",
        );
    }

    /// The object name of the row of `anchor`: the panel of a page the tree draws names it
    /// after the control, the list of the Layouts and About pages after its position.
    pub fn row(&self, anchor: &str) -> String {
        let control: &str = match tessera_ui::preferences::navigation::control_of_key(anchor) {
            Some(id) => id.id(),
            None => anchor,
        };
        for (page, shown) in self.state.pages().iter().enumerate() {
            if sections().contains(&shown.section) {
                let has = self.state.tree(page).is_some_and(|tree| {
                    tree.nodes().any(|node| {
                        node.anchor.as_deref() == Some(control)
                            || node.id.key("row") == Some(control)
                            || node.id.key("note") == Some(control)
                    })
                });
                if has {
                    return format!("settings-row-{control}");
                }
                continue;
            }
            let Some(position) = self.state.row_of(page, anchor) else {
                continue;
            };
            return format!("row-{position}");
        }
        panic!("{anchor} is on no row of any page")
    }

    /// The object name of the item `index` of the page `page` draws: the panel of a page the
    /// tree draws names a heading after its group, a note and a row after their ids, the list of
    /// the other pages after the position.
    pub fn item(&self, page: usize, index: usize) -> String {
        let rows = self.state.rows_of(page);
        let row = &rows[index];
        if !sections().contains(&self.state.pages()[page].section) {
            return format!("row-{index}");
        }
        let key = |kind| row.node.key(kind).unwrap_or_default();
        match (row.kind, &row.control) {
            (ShellKind::Group, _) => format!("settings-group-{}", key("group")),
            (_, None) => format!("settings-note-{}", key("note")),
            _ => format!("settings-row-{}", key("row")),
        }
    }

    /// What the edits sent to the session so far.
    pub fn sent(&self) -> Vec<PreferencesChange> {
        self.sent.borrow().clone()
    }

    /// The QML type of the panel the window shows, `None` when it shows none.
    pub fn panel(&self) -> Option<String> {
        self.root.type_of(PANEL)
    }

    /// The window-coordinate bounds `[x, y, width, height]` of the item named `object`.
    pub fn item_bounds(&self, object: &str) -> [f64; 4] {
        assert!(self.root.invoke_text("measureItem", object, 0));
        let text = self.text("preferences", "itemBounds");
        let parts: Vec<f64> = text
            .split(',')
            .map(|part| {
                part.parse()
                    .unwrap_or_else(|_| panic!("no item `{object}` ({text:?})"))
            })
            .collect();
        [parts[0], parts[1], parts[2], parts[3]]
    }

    /// Top of a card or fold in the scrolling About content.
    pub fn about_top(&self, item: &str) -> f64 {
        self.item_bounds(item)[1] - self.item_bounds(ABOUT_VIEW)[1]
            + self.number(ABOUT_VIEW, "contentY")
    }

    /// Where the top of `card` (a card or a fold) sits in the About page's view, and the view's
    /// height: its place on the page less how far the page is scrolled.
    pub fn about_card_in_view(&self, card: &str) -> (f64, f64) {
        (
            self.about_top(card) - self.number(ABOUT_VIEW, "contentY"),
            self.number(ABOUT_VIEW, "height"),
        )
    }
}

/// The row of a command on the Shortcuts page, drawn from the tree `tessera_ui` declares: the
/// command id and the probe that loads the page.
pub struct Shortcut {
    pub open: OpenWindow,
    pub key: String,
}

/// The domain key of the chip of `filter`, which names the chip's control
/// (`shortcuts-group-<key>`).
pub fn filter_key(filter: ShortcutFilter) -> &'static str {
    use tessera_ui::preferences::sections::ShortcutSubject;
    match filter {
        ShortcutFilter::Primary => "primary",
        ShortcutFilter::All => "all",
        ShortcutFilter::Conflicts => "conflicts",
        ShortcutFilter::Subject(ShortcutSubject::Layouts) => "layouts",
        ShortcutFilter::Subject(ShortcutSubject::Windows) => "windows",
        ShortcutFilter::Subject(ShortcutSubject::Monitors) => "monitors",
        ShortcutFilter::Subject(ShortcutSubject::Areas) => "areas",
        ShortcutFilter::Subject(ShortcutSubject::Session) => "session",
    }
}

impl Shortcut {
    pub fn new(refuse: Option<&'static str>) -> Self {
        Self::on(refuse, None)
    }

    /// The row of `command`, or of the first main action.
    pub fn on(refuse: Option<&'static str>, command: Option<&str>) -> Self {
        let open = OpenWindow::builder().refuse(refuse).open();
        open.show(SectionId::Shortcuts);
        // The page opens on the main commands: the chip of every command lists them all.
        open.choose_filter(ShortcutFilter::All);
        let key = match command {
            None => {
                let described = describe_shortcuts(&tessera_i18n::Localizer::with_locale("en"));
                described.first().expect("a shortcut row").key.clone()
            }
            Some(command) => command.to_owned(),
        };
        // The row exists once the page drew its list; its nodes name the command.
        let command = key.strip_prefix("shortcuts.").unwrap_or(&key).to_owned();
        assert!(
            super::until(|| open
                .root
                .text_of(&format!("shortcuts-name-{command}"), "text")
                .is_some()),
            "the shortcuts page never listed {key}"
        );
        Self { open, key: command }
    }

    /// The object name of `part` of this row.
    pub fn part(&self, part: &str) -> String {
        let name = match part {
            "recorder" => "shortcuts-recorder",
            "more" => "shortcuts-more",
            "title" | "value" => "shortcuts-name",
            "error" => "shortcuts-refusal",
            "conflict" => "shortcuts-conflict",
            "band" | "controls" => "shortcuts-row",
            other => other,
        };
        format!("{name}-{}", self.key)
    }

    /// `property` of `part` of this row, of the row itself when `part` is empty.
    pub fn text(&self, part: &str, property: &str) -> String {
        let object = if part.is_empty() {
            self.part("band")
        } else {
            self.part(part)
        };
        self.open.text(&object, property)
    }

    /// Records the press of `key` with `modifiers`, as a person does.
    pub fn record(&self, key: i32, modifiers: i32) {
        let recorder = self.part("recorder");
        assert!(self.open.root.emit(&recorder, "startCapturing"));
        assert!(super::until(
            || self.open.text(&recorder, "recording") == "true"
        ));
        self.open.root.press_key("", key, modifiers, "");
        super::settle();
    }
}

/// A test's edit to the preferences model before the window opens.
type ModelEdit = Box<dyn FnOnce(&mut PreferencesModel)>;

/// How the session's snapshot changes when it accepts a change.
type ModelFollow = Box<dyn Fn(&mut PreferencesModel, &PreferencesChange)>;

/// What a snapshot is changed by when it is taken (state the application reads live).
type ModelLive = Box<dyn Fn(&mut PreferencesModel)>;

/// The session's verdict on a change, given how many changes came before it.
type Judge = Box<dyn Fn(&PreferencesChange, usize) -> Result<(), ChangeFailure>>;

/// The application side of a window: the services a window state is built on, and what the
/// window's edits and actions left there.
pub struct Session {
    pub services: Services,
    /// Every change the window sent, refused or not.
    pub sent: Sent,
    /// The model the session holds: the snapshot, with the accepted changes `follow`ed.
    pub held: Rc<RefCell<PreferencesModel>>,
    localizer: tessera_i18n::Localizer,
}

/// A window state over `model`, on the `services` of a session, speaking `localizer`'s language:
/// the one place a test builds a state by hand (as the runtime does after a reload or a switch).
pub fn state_on(
    model: PreferencesModel,
    services: &Services,
    localizer: &tessera_i18n::Localizer,
) -> Rc<State> {
    Rc::new(State::new(model, services, localizer))
}

impl Session {
    /// A window state over the model the session holds now.
    pub fn state(&self) -> Rc<State> {
        state_on((self.services.snapshot)(), &self.services, &self.localizer)
    }

    /// The runtime opens its window over `state`: the app the panels read.
    pub fn register(&self, state: &State) {
        bridge::open_window(&self.services, &self.localizer, &state.model);
    }
}

/// What a test reads of the core next to the window's QML: the pages of the sidebar, their
/// trees and rows and the texts, over the session's services. The trees are the core's own
/// (`PageSet`), made apart from the window, so reading one moves nothing on screen.
pub struct State {
    model: PreferencesModel,
    services: Services,
    localizer: Rc<tessera_i18n::Localizer>,
}

impl State {
    pub fn new(
        model: PreferencesModel,
        services: &Services,
        localizer: &tessera_i18n::Localizer,
    ) -> Self {
        Self {
            model,
            services: services.clone(),
            localizer: Rc::new(tessera_i18n::Localizer::with_locale(localizer.locale())),
        }
    }

    pub fn services(&self) -> &Services {
        &self.services
    }

    pub fn localizer(&self) -> Rc<tessera_i18n::Localizer> {
        Rc::clone(&self.localizer)
    }

    /// The text of the catalog entry `id` in the window's language.
    pub fn text(&self, id: &str) -> String {
        tessera_ui_qt::preferences::window::text_in(&self.localizer, id)
    }

    pub fn text_for_action(&self, id: &str, action: &str) -> String {
        self.localizer
            .text_with_pairs(id, &[("action", action.to_owned())])
    }

    pub fn text_for_page(&self, id: &str, page: &str) -> String {
        self.localizer
            .text_with_pairs(id, &[("page", page.to_owned())])
    }

    /// The sections of the sidebar, in order, as the shell names them.
    pub fn pages(&self) -> Vec<NavEntry> {
        shell::nav(&self.model, &self.localizer)
    }

    /// The position of the section the window opens on.
    pub fn initial_section(&self) -> usize {
        shell::initial(&self.model)
    }

    /// The session's model and the windows it lists, as they are now.
    pub fn areas_snapshot(&self) -> (PreferencesModel, OpenWindows) {
        ((self.services.snapshot)(), (self.services.open_windows)())
    }

    /// Sends `change` through the session's change channel.
    pub fn areas_change(&self, change: PreferencesChange) -> Result<(), ChangeFailure> {
        (self.services.on_change)(change)
    }

    /// The choices of the group filter, in order: Main, each subject that has commands, All
    /// and Conflicts with its count.
    pub fn shortcut_filter_choices(&self) -> Vec<(ShortcutFilter, String)> {
        use tessera_ui::preferences::sections::ShortcutSubject;
        let commands = describe_command_shortcuts(&self.localizer, &self.model);
        let conflicts = commands.iter().filter(|row| row.conflict.is_some()).count();
        let caption = |filter: ShortcutFilter| (filter, filter.caption(&self.localizer, conflicts));
        std::iter::once(caption(ShortcutFilter::Primary))
            .chain(
                ShortcutSubject::ORDER
                    .into_iter()
                    .filter(|subject| commands.iter().any(|row| row.subject == *subject))
                    .map(|subject| caption(ShortcutFilter::Subject(subject))),
            )
            .chain([
                caption(ShortcutFilter::All),
                caption(ShortcutFilter::Conflicts),
            ])
            .collect()
    }
    pub fn layouts(&self) -> LayoutsGallery {
        LayoutsGallery::new(&(self.services.snapshot)(), &self.localizer)
    }

    pub fn diagnostics(&self) -> DiagnosticsState {
        DiagnosticsState::new((self.services.snapshot)(), Rc::clone(&self.localizer))
    }

    pub fn about(&self) -> AboutState {
        AboutState::new((self.services.snapshot)(), Rc::clone(&self.localizer))
    }

    /// The tree of the page at position `page`, as the core declares it now.
    pub fn tree(&self, page: usize) -> Option<Tree> {
        let section = self.pages().get(page)?.section;
        let (_, pages) = QtApp::page_set(&self.services, &self.localizer);
        pages.open(section).ok().map(|page| page.tree().clone())
    }

    /// The rows of the page at position `page`, as its tree declares them.
    pub fn rows_of(&self, page: usize) -> Vec<PageRow> {
        self.tree(page)
            .map(|tree| rows_of_tree(&tree, &self.localizer))
            .unwrap_or_default()
    }

    /// The position of the row `anchor` names inside page `page`: the row that holds the
    /// control the anchor stands for.
    pub fn row_of(&self, page: usize, anchor: &str) -> Option<usize> {
        let tree = self.tree(page)?;
        let target: &str = match tessera_ui::preferences::navigation::control_of_key(anchor) {
            Some(id) => id.id(),
            None => anchor,
        };
        let node = tree.nodes().find(|node| {
            node.anchor.as_deref() == Some(target)
                || node.id.key("row") == Some(target)
                || node.id.key("note") == Some(target)
        })?;
        self.rows_of(page)
            .iter()
            .position(|row| row.node == node.id)
    }

    /// What the model says about the combination of the shortcut row `anchor`; empty when
    /// nothing collides (or for another row).
    pub fn shortcut_conflict(&self, anchor: &str) -> String {
        describe_command_shortcuts(&self.localizer, &self.model)
            .iter()
            .find(|row| command_anchor(&row.command) == anchor)
            .and_then(|row| row.conflict.as_deref())
            .map_or_else(String::new, |text| {
                if text.is_empty() {
                    self.localizer
                        .text("ui-shortcut-collision-occupied-unknown")
                } else {
                    text.to_owned()
                }
            })
    }
}

/// How a test wants its window (or its session alone) built. The one place a session is made:
/// a test says what it differs in, never wires `Services` by hand.
#[derive(Default)]
pub struct OpenWindowBuilder {
    locale: Option<&'static str>,
    model: Option<PreferencesModel>,
    edit: Option<ModelEdit>,
    follow: Option<ModelFollow>,
    live: Option<ModelLive>,
    judge: Option<Judge>,
    windows: Option<OpenWindows>,
    picker: Option<Rc<ScriptedPicker>>,
    drawn: Option<DrawnValues>,
    sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
}

impl OpenWindowBuilder {
    /// Every page of the window is realized with `drawn` (the core's own by default).
    pub fn drawn(mut self, drawn: DrawnValues) -> Self {
        self.drawn = Some(drawn);
        self
    }

    /// The window offers the pages `sections` contribute, as an extension build hands them.
    pub fn sections(
        mut self,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    ) -> Self {
        self.sections = sections;
        self
    }

    /// The model and the state's texts are in `locale` (the process language stays).
    pub fn locale(mut self, locale: &'static str) -> Self {
        self.locale = Some(locale);
        self
    }

    /// The session starts from `model` instead of the default one.
    pub fn model(mut self, model: PreferencesModel) -> Self {
        self.model = Some(model);
        self
    }

    /// The session refuses every edit with `reason` (none: it accepts them).
    pub fn refuse(self, reason: Option<&'static str>) -> Self {
        match reason {
            Some(reason) => self.judge(move |_, _| Err(ChangeFailure::Rejected(reason.to_owned()))),
            None => self,
        }
    }

    /// The session answers each change with `judge(change, how many came before it)`.
    pub fn judge(
        mut self,
        judge: impl Fn(&PreferencesChange, usize) -> Result<(), ChangeFailure> + 'static,
    ) -> Self {
        self.judge = Some(Box::new(judge));
        self
    }

    /// The model is changed by `edit` before the window opens.
    pub fn edit(mut self, edit: impl FnOnce(&mut PreferencesModel) + 'static) -> Self {
        self.edit = Some(Box::new(edit));
        self
    }

    /// The snapshot follows each accepted change through `follow`, as the application's does.
    pub fn follow(
        mut self,
        follow: impl Fn(&mut PreferencesModel, &PreferencesChange) + 'static,
    ) -> Self {
        self.follow = Some(Box::new(follow));
        self
    }

    /// Every snapshot is changed by `live` as it is taken: what the application reads at that
    /// moment (a listener state, say), not what an edit left.
    pub fn live(mut self, live: impl Fn(&mut PreferencesModel) + 'static) -> Self {
        self.live = Some(Box::new(live));
        self
    }

    /// The session lists `windows` as the open ones.
    pub fn windows(mut self, windows: OpenWindows) -> Self {
        self.windows = Some(windows);
        self
    }

    /// The session's click picker is `picker`.
    pub fn picker(self, picker: &Rc<ScriptedPicker>) -> Self {
        self.picker_opt(Some(picker))
    }

    /// `picker`, when the test has one.
    pub fn picker_opt(mut self, picker: Option<&Rc<ScriptedPicker>>) -> Self {
        self.picker = picker.map(Rc::clone);
        self
    }

    /// The application side alone, for tests that build a window state without Qt.
    pub fn session(self) -> Session {
        let locale = self.locale.unwrap_or("en");
        let localizer = match self.locale {
            Some(locale) => tessera_i18n::Localizer::with_locale(locale),
            None => tessera_i18n::Localizer::with_locale("en"),
        };
        // The default model reads a licence and offers sync and sessions, so every Pro, Sync and sessions page is in the window; a test of the
        // free or locked state sets its own access.
        let mut model = self.model.unwrap_or_else(|| {
            let mut model = UiModel::for_locale(locale).preferences;
            model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
                .into_iter()
                .collect();
            model
        });
        if let Some(edit) = self.edit {
            edit(&mut model);
        }
        let held = Rc::new(RefCell::new(model));
        let sent: Sent = Rc::default();
        let read = Rc::clone(&held);
        let live = self.live;
        let applied = Rc::clone(&held);
        let sink = Rc::clone(&sent);
        let (judge, follow) = (self.judge, self.follow);
        let windows = self.windows;
        let mut services = Services::new(
            self.drawn.unwrap_or(DrawnValues::DEFAULT),
            Rc::new(move || {
                let mut model = read.borrow().clone();
                if let Some(live) = &live {
                    live(&mut model);
                }
                model
            }),
            Rc::new(move |change| {
                let before = sink.borrow().len();
                let verdict = judge
                    .as_ref()
                    .map_or(Ok(()), |judge| judge(&change, before));
                if let (Ok(()), Some(follow)) = (&verdict, &follow) {
                    follow(&mut applied.borrow_mut(), &change);
                }
                sink.borrow_mut().push(change);
                verdict
            }),
        )
        .with_click_picker(self.picker.map(|picker| picker as Rc<dyn WindowPicker>))
        .with_sections(self.sections);
        if let Some(windows) = windows {
            services = services.with_open_windows(Rc::new(move || windows.clone()));
        }
        Session {
            services,
            sent,
            held,
            localizer,
        }
    }

    /// The window draws with the accent of the platform theme in force, as the application's
    /// runtime hands it (Qt must be running).
    fn themed(mut self) -> Self {
        self.drawn.get_or_insert_with(themed_drawn);
        self
    }

    /// The Preferences window, opened as the runtime does: state first, then the QML file, then
    /// `present`.
    pub fn open(self) -> OpenWindow {
        let session = self.themed().session();
        let state = session.state();
        session.register(&state);
        let root = load_preferences()
            .unwrap_or_else(|error| panic!("{PREFERENCES_URL} does not load: {error}"));
        super::track(Some(root));
        assert!(root.invoke("present"));
        super::settle();
        super::activated(root);
        OpenWindow::of(session, state, root)
    }

    /// The QML file `url` (a page, a panel or a probe) over the state, in place of the window.
    pub fn open_at(self, url: &str) -> OpenWindow {
        let session = self.themed().session();
        let state = session.state();
        session.register(&state);
        let root =
            super::load(url).unwrap_or_else(|| panic!("{url} does not load (Qt printed why)"));
        super::settle();
        OpenWindow::of(session, state, root)
    }
}

/// The callback a pick hands its answer to.
type PickDone = Box<dyn FnOnce(ClickPickOutcome)>;

/// A window picker the test scripts: it waits for the test to end it (`waiting`, then `finish`);
/// a cancel is counted and ends a waiting pick.
pub struct ScriptedPicker {
    done: RefCell<Option<PickDone>>,
    cancels: Cell<u32>,
}

impl ScriptedPicker {
    /// A picker that waits for a click that the test sends with `finish`, or never.
    pub fn waiting() -> Rc<Self> {
        Rc::new(Self {
            done: RefCell::default(),
            cancels: Cell::new(0),
        })
    }

    pub fn running(&self) -> bool {
        self.done.borrow().is_some()
    }

    /// Ends the pick the page started, as the session does when the reader clicks.
    pub fn finish(&self, outcome: ClickPickOutcome) {
        let done = self.done.borrow_mut().take().expect("a pick is running");
        done(outcome);
    }

    pub fn cancelled(&self) -> bool {
        self.cancels.get() > 0
    }
}

impl WindowPicker for ScriptedPicker {
    fn begin(
        &self,
        done: Box<dyn FnOnce(ClickPickOutcome)>,
    ) -> Result<(), tessera_ui::PickStartError> {
        *self.done.borrow_mut() = Some(done);
        Ok(())
    }

    fn cancel(&self) {
        self.cancels.set(self.cancels.get() + 1);
        let done = self.done.borrow_mut().take();
        if let Some(done) = done {
            done(ClickPickOutcome::Cancelled);
        }
    }
}

/// A QML file the test writes to a fresh directory, named by its `file://` URL. The directory
/// lives as long as the probe, so keep it while the page that loads the file is open.
pub struct QmlProbe {
    _dir: tempfile::TempDir,
    pub url: String,
}

impl QmlProbe {
    /// Writes `text` as `name` and percent-encodes the path into the URL.
    pub fn write_file(name: &str, text: &str) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let path = dir.path().join(name);
        std::fs::write(&path, text).expect("the probe is written");
        let mut url = String::from("file://");
        for byte in path.to_string_lossy().bytes() {
            match byte {
                b'/' | b'-' | b'.' | b'_' | b'~' => url.push(char::from(byte)),
                byte if byte.is_ascii_alphanumeric() => url.push(char::from(byte)),
                byte => url.push_str(&format!("%{byte:02X}")),
            }
        }
        Self { _dir: dir, url }
    }
}

/// The values a window draws its previews and diagrams from: the core's, with the accent of the
/// platform theme in force.
pub fn themed_drawn() -> DrawnValues {
    let (red, green, blue) = tessera_ui_qt::platform::shim::highlight();
    DrawnValues::DEFAULT.with_accent(tessera_ui::preview::PreviewColor(red, green, blue))
}

/// The platform theme's accent pinned to `rgb` for as long as the guard lives. The accent is
/// process-wide: a test that needs one of its own takes it here, so no other test reads it, and
/// the theme's returns when the guard drops.
pub struct PinnedAccent((u8, u8, u8));

impl PinnedAccent {
    pub fn new(rgb: (u8, u8, u8)) -> Self {
        let theme = shim::highlight();
        shim::set_highlight(rgb);
        super::settle();
        Self(theme)
    }
}

impl Drop for PinnedAccent {
    fn drop(&mut self) {
        shim::set_highlight(self.0);
    }
}

/// The roles of the platform theme pinned to one appearance (`scheme`) for as long as the
/// guard lives: the accent is kept and the window face and ink follow the scheme. The theme is
/// process-wide, so a test that needs one takes it here and the theme's returns when the guard
/// drops.
pub struct PinnedScheme {
    window: (u8, u8, u8),
    ink: (u8, u8, u8),
}

impl PinnedScheme {
    pub fn new(dark: bool) -> Self {
        let window = if dark {
            (0x1E, 0x1E, 0x1E)
        } else {
            (0xFC, 0xFC, 0xFC)
        };
        let ink = if dark {
            (0xFC, 0xFC, 0xFC)
        } else {
            (0x1E, 0x1E, 0x1E)
        };
        let previous = (shim::window_background(), shim::window_text());
        shim::set_window_background(window);
        shim::set_window_text(ink);
        super::settle();
        Self {
            window: previous.0,
            ink: previous.1,
        }
    }
}

impl Drop for PinnedScheme {
    fn drop(&mut self) {
        shim::set_window_background(self.window);
        shim::set_window_text(self.ink);
    }
}

/// The appearance a person chose, in force for as long as the guard lives: unlike in
/// [`PinnedScheme`], the window and the cards on it have surfaces of their own.
pub struct AppliedScheme(PinnedScheme);

impl AppliedScheme {
    pub fn new(dark: bool) -> Self {
        // From the other appearance, so the scheme is read again.
        let pinned = PinnedScheme::new(!dark);
        shim::apply_scheme(if dark {
            SchemeChoice::Dark
        } else {
            SchemeChoice::Light
        });
        super::settle();
        Self(pinned)
    }
}

impl Drop for AppliedScheme {
    fn drop(&mut self) {
        shim::apply_scheme(SchemeChoice::System);
    }
}

/// The colour (`#rrggbb`) `name` paints inside its upper edge, clear of its outline and its text.
pub fn painted(open: &OpenWindow, name: &str) -> String {
    let [_, _, width, _] = open
        .root
        .item_rect(name)
        .unwrap_or_else(|| panic!("{name} is not drawn"));
    let [alpha, red, green, blue] = open
        .root
        .item_pixel(name, width / 2.0, 4.0)
        .unwrap_or_else(|| panic!("{name} paints nothing"));
    assert_eq!(alpha, 255, "{name} is opaque");
    format!("#{red:02x}{green:02x}{blue:02x}")
}

/// `TESSERA_QML_SCREENSHOT_DIR` when set: where the window's pictures are kept as evidence.
pub fn kept_screenshot_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("TESSERA_QML_SCREENSHOT_DIR")?);
    std::fs::create_dir_all(&dir).expect("the screenshot directory exists");
    Some(dir)
}

/// Where the screenshots of the window go: the kept directory when set, else a fresh temporary
/// one that is removed with the returned guard.
pub fn screenshot_dir() -> (PathBuf, Option<tempfile::TempDir>) {
    if let Some(kept) = kept_screenshot_dir() {
        return (kept, None);
    }
    let scratch = tempfile::tempdir().expect("a temporary screenshot directory");
    (scratch.path().to_path_buf(), Some(scratch))
}

/// With `TESSERA_QML_SCREENSHOT_DIR` set, keeps the picture of `root` in both appearances:
/// `<name>-light.png` and `<name>-dark.png`.
pub fn keep_both_schemes(root: Root, name: &str) {
    let Some(dir) = kept_screenshot_dir() else {
        return;
    };
    for (dark, scheme) in [(false, "light"), (true, "dark")] {
        let _pinned = PinnedScheme::new(dark);
        // An inline message fades in: the picture is taken after it ends.
        shim::process_events(std::time::Duration::from_millis(600));
        let path = dir.join(format!("{name}-{scheme}.png"));
        assert!(root.grab_png(&path), "the window renders to {path:?}");
    }
}

unsafe extern "C" {
    fn dup(fd: i32) -> i32;
    fn dup2(from: i32, to: i32) -> i32;
    fn close(fd: i32) -> i32;
}

/// Runs `run` and returns what it wrote to stderr (where Qt logs its warnings) with its result.
pub fn logged_on_stderr<T>(run: impl FnOnce() -> T) -> (T, String) {
    capture_stderr(|| {
        let result = run();
        crate::support::settle();
        result
    })
}

pub(crate) fn capture_stderr<T>(run: impl FnOnce() -> T) -> (T, String) {
    use std::os::fd::AsRawFd;
    let file = tempfile::tempfile().expect("a temporary file");
    // SAFETY: fd 2 is put back before the file is read; the saved copy is closed after.
    let saved = unsafe { dup(2) };
    // SAFETY: `file` is open for the whole call; fd 2 is restored below.
    assert!(saved >= 0 && unsafe { dup2(file.as_raw_fd(), 2) } == 2);
    let result = run();
    // SAFETY: `saved` is the copy of fd 2 taken above, still open.
    assert!(unsafe { dup2(saved, 2) } == 2);
    // SAFETY: `saved` is owned here and not used again.
    unsafe { close(saved) };
    let mut text = String::new();
    std::io::Read::read_to_string(
        &mut std::fs::File::open(format!("/proc/self/fd/{}", file.as_raw_fd())).expect("the log"),
        &mut text,
    )
    .expect("the log is text");
    (result, text)
}
