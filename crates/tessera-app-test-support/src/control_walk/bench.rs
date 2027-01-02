// SPDX-License-Identifier: GPL-3.0-or-later
//! A Preferences window over a running session, which answers the window as a provider does.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use tessera_app::wiring::{App, Input, StartupEnv, preferences_model, preferences_on_change};
use tessera_backend::BackendRegistry;
use tessera_core::ApplicationIdentity;
use tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY;
use tessera_i18n::{LocaleEnv, Localizer};
use tessera_settings::NotificationStyle;
use tessera_ui::accent::{AccentPart, AccentUptake};
use tessera_ui::notification::Notifier;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::window_controller::{WindowCommand, WindowController, WindowInput};
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, SessionTerms, WindowSession};
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::{ChangeFailure, PreferencesChange};

use super::desk::Running;
use super::inputs::shown;
use crate::harness::{Factory, ManualClock, Recorder, start_shortcuts};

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

/// A Preferences window over a session of the fake backend.
pub struct Bench {
    pub(super) app: Rc<RefCell<App>>,
    pub(super) clock: ManualClock,
    notices: Rc<Recorder>,
    pub license_answer: Result<tessera_app::LicenseState, ChangeFailure>,
    config: std::path::PathBuf,
    pub(super) window: WindowController,
    /// Every change the window sent and what the session answered.
    pub sent: Vec<(PreferencesChange, Result<(), ChangeFailure>)>,
    /// What the window asked its provider for, drawing and focus apart.
    pub(super) asked: Vec<WindowCommand>,
    pub(super) on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
}

/// Whether applying `change` would act on the computer that runs the test: the login items, the
/// file manager, the notification center.
pub(super) fn leaves_the_process(change: &PreferencesChange) -> bool {
    matches!(
        change,
        PreferencesChange::PressWelcome(_)
            | PreferencesChange::SetAutostart(_)
            | PreferencesChange::OpenAutostartSettings
            | PreferencesChange::OpenConfigFolder
            | PreferencesChange::OpenConfigFile
            | PreferencesChange::OpenLogFolder
            | PreferencesChange::SaveNow
            | PreferencesChange::ReevaluateWindows
            | PreferencesChange::ReloadConfiguration
            | PreferencesChange::RegisterShortcuts
            | PreferencesChange::OpenCustomLayoutsFolder
            | PreferencesChange::OpenNotificationSettings
            | PreferencesChange::TestNotification
    )
}

impl Bench {
    /// A window on `section`, over a session that starts from the file of `running`.
    pub(super) fn open(running: &Running, section: SectionId) -> Self {
        // Registries hold `'static` factories; leaking one tiny fake per test is
        // the documented shape of the compiled-in registry.
        let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&running.shared))));
        let registry = BackendRegistry::new().register(factory);
        let clock = ManualClock::new();
        let extensions = (running.desk.extensions)();
        let sections = extensions.section_pages().to_vec();
        let profiles = extensions
            .context_profiles(Err(tessera_app::runtime::wakeup::WakeUnavailable::Missing));
        let mut listener =
            extensions.mcp_listener(Err(tessera_app::runtime::wakeup::WakeUnavailable::Missing));
        let present = running.desk.present;
        let mut env = StartupEnv::hermetic();
        if !sections.is_empty() {
            env.sync_state = Some(running.config.with_file_name("sync-state"));
            env.sessions_dir = Some(running.config.with_file_name("sessions"));
        }
        if running.desk.approval_required {
            env.autostart = AutostartState::Unavailable {
                reason: AutostartError::ApprovalRequired,
            };
        }
        env.host.autostart = Rc::new(|_| Ok(Box::new(Login(CellState::new(false)))));
        env.host.open_notification_settings = || {
            OPENED.set(Some("notifications"));
            Ok(())
        };
        let (mut app, _) = App::load_with_registry_and_env(
            running.config.clone(),
            "en",
            &registry,
            Box::new(clock.clone()),
            StartupEnv {
                releases: Some(Arc::new(|_| Some((200, b"[]".to_vec())))),
                platform: Some(running.desk.platform),
                extensions,
                ..env
            },
        )
        .expect("the configuration loads");
        if !sections.is_empty() {
            app.install_context_profiles(profiles);
        }
        app.with_feature_access((running.desk.access)());
        let app = Rc::new(RefCell::new(app));
        let notices = Rc::new(Recorder::default());
        let notifier =
            Notifier::with_strategies(NotificationStyle::Hud, notices.clone(), notices.clone());
        let on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>> =
            Rc::new(preferences_on_change(
                Rc::clone(&app),
                Rc::default(),
                Rc::new(RefCell::new(notifier)),
                Rc::new(Cell::new("en")),
                LocaleEnv::default(),
            ));
        let localizer = Rc::new(Localizer::with_locale("en"));
        if !sections.is_empty() {
            listener.follow(
                &app,
                &RefCell::new(tessera_app::control::PendingOps::default()),
                &localizer,
                &mut vec![],
            );
        }
        let root = NodeId::root(Surface::Preferences).child("window");
        let content = root.child("content");
        let read = Rc::clone(&app);
        let session = WindowSession::new(
            Rc::clone(&localizer),
            Rc::clone(&on_change),
            Rc::new(move || {
                use tessera_ui::UiProviderId;
                use tessera_ui::preferences::{DecorationsSupport, edit::ControlId};
                let mut model = preferences_model(&read.borrow());
                let general = &mut model.general;
                general.decorations_support = DecorationsSupport::Supported { refusals: vec![] };
                general.unavailable.remove(ControlId::IgnoreMenuBar.id());
                general.unavailable.remove(ControlId::DisablePadding.id());
                general.notification_access = tessera_ui::NotificationAccess::Denied;
                general.ui_styles = tessera_ui::view_model::ui_style_choices_for(&[
                    UiProviderId::GTK,
                    UiProviderId::QT,
                ]);
                present(&mut model);
                model
            }),
            NoticesState::new(root.clone(), content.clone(), false, false),
        )
        .with_sections(sections)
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
            notices,
            config: running.config.clone(),
            license_answer: Err(ChangeFailure::Rejected("refused".into())),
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

    /// Follow a direct link and report the section the window actually opened.
    pub fn open_page(&mut self, section: SectionId) -> SectionId {
        self.input(WindowInput::Open {
            page: Some(section.id().into()),
        });
        self.window.shown()
    }

    /// Hands `input` to the window and answers every change it sends, as a provider does.
    pub(super) fn input(&mut self, input: WindowInput) {
        let mut inputs = vec![input];
        while let Some(input) = inputs.pop() {
            let mut commands: Vec<WindowCommand> = Vec::new();
            self.window.handle(input, &mut commands);
            for command in commands {
                match command {
                    WindowCommand::Submit(change) => {
                        use PreferencesChange as C;
                        OPENED.set(None);
                        self.notices.0.borrow_mut().clear();
                        let answer = if matches!(
                            change,
                            C::ActivateLicense(_) | C::RemoveLicense | C::DeactivateSeat
                        ) {
                            self.license_answer
                                .clone()
                                .map(|access| self.app.borrow_mut().with_feature_access(access))
                        } else if leaves_the_process(&change)
                            && !matches!(
                                change,
                                C::SetAutostart(_)
                                    | C::OpenAutostartSettings
                                    | C::OpenNotificationSettings
                                    | C::TestNotification
                            )
                        {
                            // Only these four reach a fake; the others would open a program.
                            Ok(())
                        } else {
                            (self.on_change)(change.clone())
                        };
                        if matches!(change, PreferencesChange::ShowShortcuts) {
                            assert!(self.app.borrow().panel_requested());
                        }
                        if leaves_the_process(&change) {
                            assert!(answer.is_ok(), "{change:?}: {answer:?}");
                            match &change {
                                C::SetAutostart(on) => assert_eq!(
                                    matches!(
                                        preferences_model(&self.app.borrow()).application.autostart,
                                        AutostartState::Enabled
                                    ),
                                    *on,
                                    "start at login"
                                ),
                                C::OpenNotificationSettings => {
                                    assert_eq!(OPENED.get(), Some("notifications"))
                                }
                                C::OpenAutostartSettings => assert_eq!(OPENED.get(), Some("login")),
                                C::TestNotification => assert!(
                                    !self.notices.0.borrow().is_empty(),
                                    "test notification"
                                ),
                                _ => {}
                            }
                        }
                        self.sent.push((change.clone(), answer.clone()));
                        inputs.push(WindowInput::ChangeAnswered(change, answer));
                    }
                    WindowCommand::Copy(text) => {
                        assert!(!text.is_empty());
                        self.asked.push(WindowCommand::Copy(text));
                    }
                    WindowCommand::ChooseFolder(id, _) => {
                        let own = self.config.parent().unwrap();
                        let folder = own.with_file_name("walk-sync");
                        std::fs::create_dir_all(&folder).unwrap();
                        inputs.push(WindowInput::FolderChosen(
                            id,
                            tessera_ui::preferences::window_controller::FolderChoice::Selected(
                                folder,
                            ),
                        ));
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

    /// Feed a provider observation into the session and refresh the open page.
    pub fn observe(&mut self, update: impl FnOnce(&mut App)) {
        update(&mut self.app.borrow_mut());
        self.settle();
        self.input(WindowInput::ModelChanged);
    }

    /// The fake host consumes a copy request without accessing a clipboard.
    pub fn take_copy(&mut self) -> String {
        match self.asked.pop() {
            Some(WindowCommand::Copy(text)) => {
                self.input(WindowInput::Copied(Ok(())));
                text
            }
            _ => panic!("no copy request"),
        }
    }

    pub fn model(&self) -> tessera_ui::PreferencesModel {
        preferences_model(&self.app.borrow())
    }

    pub fn saved(&self) -> Vec<u8> {
        std::fs::read(&self.config).unwrap()
    }

    /// Block replacement while keeping the last saved file for a restart.
    pub fn with_blocked_saves(&mut self, run: impl FnOnce(&mut Self)) {
        let original = self.config.with_extension("saved");
        std::fs::rename(&self.config, &original).unwrap();
        std::fs::create_dir(&self.config).unwrap();
        run(self);
        std::fs::remove_dir(&self.config).unwrap();
        std::fs::rename(original, &self.config).unwrap();
    }

    /// A change made outside of the window, which the window keeps no step of.
    pub(super) fn pick_elsewhere(&mut self, change: PreferencesChange) {
        (self.on_change)(change).expect("the session takes the change");
        self.settle();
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
    pub fn tree(&self) -> Tree {
        let page = self.window.page().expect("the section has a page");
        match self.window.question().or_else(|| page.dialog()) {
            Some(over) => over.clone(),
            None => self.window.finished_page().expect("the page is open"),
        }
    }

    /// The nodes the reader can act on.
    pub(super) fn enabled(&self) -> BTreeSet<NodeId> {
        let tree = self.tree();
        let nodes = tree.nodes().filter(|node| node.enabled);
        nodes.map(|node| node.id.clone()).collect()
    }

    pub fn edit(&mut self, (node, edit): &(NodeId, tessera_ui::preferences::edit::Edit)) {
        self.input(WindowInput::Edit(node.clone(), edit.clone()));
    }

    pub(super) fn shown(&self, id: &NodeId) -> Option<String> {
        shown(self.tree().get(id)?)
    }

    /// Lets the session write what it writes late, and see the windows where they went.
    pub(super) fn settle(&mut self) {
        self.tick();
        self.clock
            .advance(REMEMBERED_LAYOUT_SAVE_DELAY + Duration::from_secs(1));
        self.tick();
    }
}

use tessera_ui::autostart::{AutostartError, AutostartProvider, AutostartState};

thread_local! {
    static OPENED: Cell<Option<&'static str>> = const { Cell::new(None) };
}

struct Login(CellState);
type CellState = std::sync::atomic::AtomicBool;
impl AutostartProvider for Login {
    fn state(&self) -> AutostartState {
        if self.0.load(std::sync::atomic::Ordering::Relaxed) {
            AutostartState::Enabled
        } else {
            AutostartState::Disabled
        }
    }
    fn try_enable(&self) -> Result<AutostartState, AutostartError> {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
        Ok(self.state())
    }
    fn try_disable(&self) -> Result<AutostartState, AutostartError> {
        self.0.store(false, std::sync::atomic::Ordering::Relaxed);
        Ok(self.state())
    }
    fn open_settings(&self) -> Result<(), AutostartError> {
        OPENED.set(Some("login"));
        Ok(())
    }
}

impl Bench {
    pub fn has_tray_entries(&self) -> bool {
        !tessera_app::wiring::tray_model(&self.app.borrow())
            .entries
            .is_empty()
    }
}

impl Bench {
    /// Submit a persistent setting through the shared window. Tiling only dispatches a runtime command.
    pub fn check_window_states(&mut self) {
        use tessera_ui::preferences::pages::dialogs::DialogRequest;
        let section = self.window.shown();
        let wanted = !self.model().general.new_windows_to_main;
        crate::harness::block_saves(&self.config);
        self.input(WindowInput::Submit(PreferencesChange::SetNewWindowsToMain(
            wanted,
        )));
        assert!(
            self.sent
                .last()
                .is_some_and(|(_, answer)| answer.as_ref().is_err_and(ChangeFailure::is_not_saved)),
            "{section:?}: {:?}",
            self.sent
        );
        assert!(self.window.notices().band().is_some());
        assert!(
            self.tree()
                .nodes()
                .any(|n| n.id.key("banner") == Some("save-failed")),
            "{section:?}"
        );
        let count = self.sent.len();
        self.input(WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: None,
        });
        assert!(self.window.question().is_some());
        self.input(WindowInput::Escape);
        assert!(self.window.question().is_none());
        assert_eq!(self.sent.len(), count);
        assert_eq!(self.window.shown(), section);
        assert!(self.window.notices().band().is_some());
    }
}
