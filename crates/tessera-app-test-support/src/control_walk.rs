// SPDX-License-Identifier: GPL-3.0-or-later
//! Drives the Preferences window over a running session, one control at a time: the reader's
//! input goes through the window controller and the change callback of the running app, and the
//! effect is read back from the page, from the windows of the fake desktop, from the page opened
//! again and from a second session started on the saved file.
//!
//! [`walk`] finds the controls in the trees of the pages, so a control that is added to a page is
//! walked with no change here.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use tessera_app::wiring::{App, Input, StartupEnv, preferences_model, preferences_on_change};
use tessera_app::{Extensions, LicenseState};
use tessera_backend::BackendRegistry;
use tessera_core::ApplicationIdentity;
use tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY;
use tessera_i18n::{LocaleEnv, Localizer};
use tessera_settings::NotificationStyle;
use tessera_ui::accent::{AccentPart, AccentUptake};
use tessera_ui::notification::Notifier;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::window_controller::{WindowCommand, WindowController, WindowInput};
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, SessionTerms, WindowSession};
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::{ArrangementChoice, ChangeFailure, Platform, PreferencesChange};

use crate::FakeCustomLayouts;
use crate::harness::{
    Factory, ManualClock, SCREEN_A, SCREEN_B, Shared, Silent, free, pro, rect, snapshot,
    start_shortcuts, window,
};

/// The look of the walk: the core decides every page, so it needs no native role.
struct Plain;

impl Profile for Plain {
    type Role = ();
    fn role(_kind: NodeKind) {}
    fn sidebar_role() {}
    fn accent_uptake(_part: AccentPart) -> AccentUptake {
        AccentUptake::SystemAccent
    }
}

/// The computer the walk runs on: a desktop of two monitors and five windows, each monitor saved
/// under a key that is not its name, as macOS saves its displays.
#[derive(Clone, Copy)]
pub struct Desk {
    /// The configuration file each session starts from.
    pub configuration: &'static str,
    pub platform: Platform,
    pub arrangement: ArrangementChoice,
    /// What the build adds to the core.
    pub extensions: fn() -> Extensions,
    pub access: fn() -> LicenseState,
}

impl Desk {
    /// The desk of the public build, with every Pro feature available.
    pub fn public(configuration: &'static str, platform: Platform) -> Self {
        Self {
            configuration,
            platform,
            arrangement: ArrangementChoice::Shared,
            extensions: || {
                let spiral = || FakeCustomLayouts::with_scripts(&[("spiral", "")]);
                Extensions::none()
                    .with_custom_layouts(move || Box::new(spiral()))
                    .with_license(crate::extension::FakeLicense(free()))
                    .with_mcp_tools(["list_windows", "select_layout"].map(|name| {
                        tessera_ui::preferences::McpToolRow {
                            name: name.to_owned(),
                            mutates: name == "select_layout",
                        }
                    }))
            },
            access: pro,
        }
    }

    fn set_up(self) -> Running {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("tessera.yml");
        std::fs::write(&config, self.configuration).unwrap();
        let shared = Arc::new(Shared::default());
        *shared.apply_frames.lock().unwrap() = true;
        let mut desktop = snapshot();
        for (id, output, x) in [(4, SCREEN_A, 100), (5, SCREEN_B, 1100)] {
            desktop
                .windows
                .push(window(id, output, rect(x, 100, 600, 600)));
        }
        *shared.inventory.lock().unwrap() = Some(desktop);
        *shared.storage_keys.lock().unwrap() = [
            (SCREEN_A, "11111111-AAAA-4AAA-8AAA-111111111111".to_owned()),
            (SCREEN_B, "22222222-BBBB-4BBB-8BBB-222222222222".to_owned()),
        ]
        .into();
        Running {
            desk: self,
            shared,
            config,
            _dir: dir,
        }
    }
}

/// A desk with its files and windows.
struct Running {
    desk: Desk,
    shared: Arc<Shared>,
    config: PathBuf,
    _dir: tempfile::TempDir,
}

impl Running {
    fn frames(&self) -> String {
        let inventory = self.shared.inventory.lock().unwrap();
        let windows = &inventory.as_ref().expect("the desk has windows").windows;
        format!(
            "{:?}",
            windows.iter().map(|one| one.frame).collect::<Vec<_>>()
        )
    }

    /// What the engine holds: where the windows are and which keys are registered.
    fn engine(&self) -> (String, String) {
        let keys = self.shared.shortcut_registrations.lock().unwrap();
        (self.frames(), format!("{:?}", keys.last()))
    }
}

/// A Preferences window over a session of the fake backend.
struct Bench {
    app: Rc<RefCell<App>>,
    clock: ManualClock,
    window: WindowController,
    /// Every change the window sent and what the session answered.
    sent: Vec<(PreferencesChange, Result<(), ChangeFailure>)>,
    /// What the window asked its provider for, drawing and focus apart.
    asked: Vec<WindowCommand>,
    on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
}

/// Whether applying `change` would act on the computer that runs the test: the login items, the
/// file manager, the notification center.
fn leaves_the_process(change: &PreferencesChange) -> bool {
    matches!(
        change,
        PreferencesChange::SetAutostart(_)
            | PreferencesChange::OpenAutostartSettings
            | PreferencesChange::OpenConfigFolder
            | PreferencesChange::OpenCustomLayoutsFolder
            | PreferencesChange::OpenNotificationSettings
            | PreferencesChange::TestNotification
    )
}

impl Bench {
    /// A window on `section`, over a session that starts from the file of `running`.
    fn open(running: &Running, section: SectionId) -> Self {
        // Registries hold `'static` factories; leaking one tiny fake per test is
        // the documented shape of the compiled-in registry.
        let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&running.shared))));
        let registry = BackendRegistry::new().register(factory);
        let clock = ManualClock::new();
        let (mut app, _) = App::load_with_registry_and_env(
            running.config.clone(),
            "en",
            &registry,
            Box::new(clock.clone()),
            StartupEnv {
                platform: Some(running.desk.platform),
                extensions: (running.desk.extensions)(),
                ..StartupEnv::hermetic()
            },
        )
        .expect("the configuration loads");
        app.with_feature_access((running.desk.access)());
        let app = Rc::new(RefCell::new(app));
        let notifier =
            Notifier::with_strategies(NotificationStyle::Hud, Rc::new(Silent), Rc::new(Silent));
        let on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>> =
            Rc::new(preferences_on_change(
                Rc::clone(&app),
                Rc::new(RefCell::new(notifier)),
                Rc::new(Cell::new("en")),
                LocaleEnv::default(),
            ));
        // The file does not hold the arrangement, so each session is put in the one of the desk.
        on_change(PreferencesChange::SetArrangement(running.desk.arrangement))
            .expect("the arrangement is applied");
        let localizer = Rc::new(Localizer::with_locale("en"));
        let root = NodeId::root(Surface::Preferences).child("window");
        let content = root.child("content");
        let read = Rc::clone(&app);
        let session = WindowSession::new(
            Rc::clone(&localizer),
            Rc::clone(&on_change),
            Rc::new(move || preferences_model(&read.borrow())),
            NoticesState::new(root.clone(), content.clone(), false, false),
        )
        .with_open_windows(Rc::new(|| {
            OpenWindows::Listed(vec![OpenWindowRow {
                app: "org.example.Chat".to_owned(),
                app_name: Some("Chat".to_owned()),
                instance: String::new(),
                title: Some("Call".to_owned()),
                size: Some((600, 600)),
                placement: None,
                workspace: Some(0),
                identity: ApplicationIdentity::default(),
            }])
        }));
        let window =
            WindowController::sharing(session.shared_notices(), SessionTerms::default(), localizer)
                .with_pages(Box::new(PageSet::<Plain>::new(session, root, content)));
        start_shortcuts(&mut app.borrow_mut()).expect("the shortcuts are registered");
        let mut bench = Self {
            app,
            clock,
            window,
            sent: Vec::new(),
            asked: Vec::new(),
            on_change,
        };
        bench.tick();
        bench.input(WindowInput::Open { page: None });
        bench.input(WindowInput::SectionPicked(section));
        bench
    }

    /// Hands `input` to the window and answers every change it sends, as a provider does.
    fn input(&mut self, input: WindowInput) {
        let mut inputs = vec![input];
        while let Some(input) = inputs.pop() {
            let mut commands: Vec<WindowCommand> = Vec::new();
            self.window.handle(input, &mut commands);
            for command in commands {
                match command {
                    WindowCommand::Submit(change) => {
                        let answer = if leaves_the_process(&change) {
                            Ok(())
                        } else {
                            (self.on_change)(change.clone())
                        };
                        self.sent.push((change.clone(), answer.clone()));
                        inputs.push(WindowInput::ChangeAnswered(change, answer));
                    }
                    WindowCommand::Render
                    | WindowCommand::Refresh(_)
                    | WindowCommand::ArmTimer(..)
                    | WindowCommand::Show(_)
                    | WindowCommand::Present
                    | WindowCommand::Focus(_)
                    | WindowCommand::HideToast => {}
                    other => self.asked.push(other),
                }
            }
        }
    }

    fn tick(&mut self) {
        self.app
            .borrow_mut()
            .handle(Input::Tick)
            .result
            .expect("the session ticks");
    }

    /// The tree the reader can reach: the question that is open, else the sheet over the page,
    /// else the page.
    fn tree(&self) -> &Tree {
        let page = self.window.page().expect("the section has a page");
        self.window
            .question()
            .or_else(|| page.dialog())
            .unwrap_or_else(|| page.tree())
    }

    /// The nodes the reader can act on.
    fn enabled(&self) -> BTreeSet<NodeId> {
        let nodes = self.tree().nodes().filter(|node| node.enabled);
        nodes.map(|node| node.id.clone()).collect()
    }

    fn edit(&mut self, (node, edit): &Step) {
        self.input(WindowInput::Edit(node.clone(), edit.clone()));
    }

    fn shown(&self, id: &NodeId) -> Option<String> {
        shown(self.tree().get(id)?)
    }

    /// Lets the session write what it writes late, and see the windows where they went.
    fn settle(&mut self) {
        self.tick();
        self.clock
            .advance(REMEMBERED_LAYOUT_SAVE_DELAY + Duration::from_secs(1));
        self.tick();
    }
}

/// What the reader sees in the control `node`; `None` for a node that holds no value.
fn shown(node: &TreeNode) -> Option<String> {
    match &node.state {
        NodeState::Checked(on) => Some(on.to_string()),
        NodeState::Number(number) => Some(number.value.to_string()),
        NodeState::Text(text) => Some(text.clone()),
        NodeState::None => node.selected.map(|at| node.options[at].key.clone()),
    }
}

/// One thing the reader does.
type Step = (NodeId, Edit);

/// What the reader can do to `node` that asks for something else than it shows, with the value
/// it has to show then; `None` when it holds no value to show.
///
/// A long list is walked at its first, middle and last other option.
fn inputs(node: &TreeNode) -> Vec<(Edit, Option<String>)> {
    let on = || Some("true".to_owned());
    match (node.kind, &node.state) {
        (NodeKind::Switch, NodeState::Checked(on)) => {
            vec![(Edit::Toggle(!on), Some((!on).to_string()))]
        }
        (NodeKind::Radio, NodeState::Checked(false)) => vec![(Edit::Toggle(true), on())],
        (NodeKind::Radio, _) => Vec::new(),
        (NodeKind::Choice | NodeKind::MenuButton, _) => {
            let others: Vec<usize> = (0..node.options.len())
                .filter(|at| node.selected != Some(*at))
                .collect();
            let picks: BTreeSet<usize> = [0, others.len() / 2, others.len().saturating_sub(1)]
                .into_iter()
                .filter_map(|at| others.get(at).copied())
                .collect();
            let shows = |at: usize| {
                // A list that shows no choice of its own is a menu: it fills other controls.
                node.selected.map(|_| node.options[at].key.clone())
            };
            picks
                .into_iter()
                .map(|at| (Edit::Choice(at), shows(at)))
                .collect()
        }
        // The next value and both ends: a limit the engine does not share shows at an end.
        (_, NodeState::Number(number)) => BTreeSet::from([
            number.value.saturating_add(number.step).min(number.high),
            number.low,
            number.high,
        ])
        .into_iter()
        .filter(|value| *value != number.value)
        .map(|value| (Edit::Number(value), Some(value.to_string())))
        .collect(),
        (NodeKind::Entry | NodeKind::TextField, _) => {
            let text = "org.example.New".to_owned();
            vec![(Edit::Text(text.clone()), Some(text))]
        }
        (NodeKind::Color, _) => {
            let color = "#336699".to_owned();
            vec![(Edit::Text(color.clone()), Some(color))]
        }
        // The one of its group that is on already has nothing to do.
        (NodeKind::Chip, NodeState::Checked(true)) => Vec::new(),
        (NodeKind::Chip, NodeState::Checked(false)) => vec![(Edit::Press, on())],
        (
            NodeKind::Button
            | NodeKind::FieldButton
            | NodeKind::Link
            | NodeKind::Chip
            | NodeKind::Fold
            | NodeKind::Card
            | NodeKind::ListRow,
            _,
        ) => vec![(Edit::Press, None)],
        (NodeKind::ShortcutRecorder, _) => {
            let keys = "<Control><Alt><Shift>F9".to_owned();
            vec![(Edit::Text(keys.clone()), Some(keys))]
        }
        _ => Vec::new(),
    }
}

/// How a control fails the reader.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Fault {
    /// The input asks the session for nothing, changes nothing on the page and says nothing.
    Dead,
    /// The page does not show the value the reader just gave.
    NotShown,
    /// The page opened again does not show it.
    NotShownAgain,
    /// A session started from the saved file does not show it.
    NotSaved,
    /// A session started from the saved file puts the windows elsewhere, or follows another
    /// policy, than the session the reader changed.
    NotInForce,
    /// The control moves windows in the shared arrangement and none with one per monitor.
    IdlePerMonitor,
    /// The session refused the change and the window does not say so.
    RefusedInSilence,
}

/// What the walk of the pages came to.
#[derive(Default)]
pub struct Walk {
    /// Each fault with the path of its control; `per monitor:` marks those that only the
    /// arrangement with one layout per monitor has.
    pub faults: BTreeSet<(String, Fault)>,
    /// Each setting the walk found a row for.
    pub settings: BTreeSet<&'static str>,
    /// Each control that sent a change, and whether one of its changes moved a window.
    moved: BTreeMap<String, bool>,
}

/// Walks every page of `desk`, in the shared arrangement and in the one per monitor.
pub fn walk(desk: Desk) -> Walk {
    std::thread::scope(|threads| {
        let pages: Vec<_> = SectionId::all()
            .iter()
            .map(|section| threads.spawn(|| walk_page(desk, *section)))
            .collect();
        let mut all = Walk::default();
        for page in pages {
            let page = page.join().expect("the page is walked");
            all.faults.extend(page.faults);
            all.settings.extend(page.settings);
        }
        all
    })
}

fn walk_page(desk: Desk, section: SectionId) -> Walk {
    let per_monitor = Desk {
        arrangement: ArrangementChoice::IndependentPerOutput,
        ..desk
    };
    let (mut shared, per_monitor) = std::thread::scope(|threads| {
        let other = threads.spawn(|| walk_arranged(per_monitor, section));
        (
            walk_arranged(desk, section),
            other.join().expect("the page is walked"),
        )
    });
    let idle = shared
        .moved
        .iter()
        .filter(|(control, moved)| **moved && per_monitor.moved.get(*control) == Some(&false))
        .map(|(control, _)| (control.clone(), Fault::IdlePerMonitor));
    let only_per_monitor = per_monitor
        .faults
        .difference(&shared.faults)
        .map(|(control, fault)| (format!("per monitor: {control}"), *fault));
    let more: Vec<_> = idle.chain(only_per_monitor).collect();
    shared.faults.extend(more);
    shared.settings.extend(per_monitor.settings);
    shared
}

/// The control `id` as the faults name it.
fn path(id: &NodeId) -> String {
    let id = id.to_string();
    id.rsplit_once("/content/")
        .map_or(id.clone(), |(_, under)| under.to_owned())
}

fn walk_arranged(desk: Desk, section: SectionId) -> Walk {
    let mut found = Walk::default();
    let mut walked = BTreeSet::new();
    // Each place is what the reader did to get there: a sheet opened, a row selected.
    let mut places: Vec<Vec<Step>> = vec![Vec::new()];
    while let Some(place) = places.pop() {
        let running = desk.set_up();
        let mut at_place = Bench::open(&running, section);
        place.iter().for_each(|step| at_place.edit(step));
        for node in at_place.tree().nodes() {
            let setting = node.id.key("row").and_then(ControlId::parse);
            found.settings.extend(setting.map(ControlId::id));
            if !node.enabled || !walked.insert(node.id.clone()) {
                continue;
            }
            for (edit, wanted) in inputs(node) {
                let step = (node.id.clone(), edit);
                let led_on = try_control(desk, section, &place, node, &step, wanted, &mut found);
                if led_on && place.len() < 3 {
                    places.push([place.clone(), vec![step]].concat());
                }
            }
        }
    }
    found
}

/// Does `step` at `place` and records in `found` what is wrong with it. Answers whether the
/// reader can now act on a control that was not there, or was disabled, before.
fn try_control(
    desk: Desk,
    section: SectionId,
    place: &[Step],
    node: &TreeNode,
    step: &Step,
    wanted: Option<String>,
    found: &mut Walk,
) -> bool {
    let running = desk.set_up();
    let mut bench = Bench::open(&running, section);
    bench.sent.clear();
    let mut repeats = true;
    for step in place {
        let sent = bench.sent.len();
        bench.edit(step);
        repeats &= step.1 != Edit::Press || bench.sent.len() == sent;
    }
    bench.settle();
    let control = path(&node.id);
    let before = (bench.tree().clone(), bench.enabled(), running.frames());
    bench.sent.clear();
    bench.asked.clear();

    bench.edit(step);
    let redrawn = *bench.tree() != before.0;
    // The other arrangement has a walk of its own.
    let rearranged = matches!(
        bench.sent[..],
        [(PreferencesChange::SetArrangement(_), _), ..]
    );
    let led_on =
        !rearranged && bench.window.shown() == section && !bench.enabled().is_subset(&before.1);
    let told = redrawn || !bench.asked.is_empty() || bench.window.notices().band().is_some();
    let refused = bench.sent.iter().any(|(_, answer)| answer.is_err());
    let sent = !bench.sent.is_empty();
    let away = bench
        .sent
        .iter()
        .any(|(change, _)| leaves_the_process(change));
    // A row or a card is a control only when it holds a value or opens something.
    let pressable = !matches!(node.kind, NodeKind::Card | NodeKind::ListRow);
    let mut fault = |fault| {
        found.faults.insert((control.clone(), fault));
    };
    let unmoved = wanted.is_some() && bench.shown(&node.id) == shown(node);
    if refused || (!sent && told && unmoved) {
        if !told {
            fault(Fault::RefusedInSilence);
        }
        return false;
    }
    if !sent && !told {
        if pressable {
            fault(Fault::Dead);
        }
        return false;
    }
    if away {
        return false;
    }
    let setting = node.id.key("row").and_then(ControlId::parse).is_some();
    if !sent && setting && wanted.is_some() {
        fault(Fault::NotSaved);
    }
    // A value of the page itself (a search, a filter, a draft) lasts as long as the page.
    let checks = wanted.is_some() && bench.tree().get(&node.id).is_some();
    if checks && bench.shown(&node.id) != wanted {
        fault(Fault::NotShown);
    }
    if !sent {
        return led_on;
    }
    // A place reached by a removal cannot be reached twice: its values are not read again.
    let checks = checks && repeats;
    bench.settle();
    let elsewhere = if section == SectionId::About {
        SectionId::Mouse
    } else {
        SectionId::About
    };
    bench.input(WindowInput::SectionPicked(elsewhere));
    bench.input(WindowInput::SectionPicked(section));
    place.iter().for_each(|step| bench.edit(step));
    if checks && bench.shown(&node.id) != wanted {
        fault(Fault::NotShownAgain);
    }
    let changed = running.engine();
    let policy = Arc::clone(&bench.app.borrow().state().policy);
    drop(bench);

    let mut later = Bench::open(&running, section);
    later.settle();
    if running.engine() != changed || later.app.borrow().state().policy != policy {
        fault(Fault::NotInForce);
    }
    place.iter().for_each(|step| later.edit(step));
    if checks && later.shown(&node.id) != wanted {
        fault(Fault::NotSaved);
    }
    *found.moved.entry(control).or_default() |= changed.0 != before.2;
    led_on
}
