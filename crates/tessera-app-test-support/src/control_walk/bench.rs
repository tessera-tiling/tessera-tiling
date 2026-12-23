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
use super::inputs::{Step, shown};
use crate::harness::{Factory, ManualClock, Silent, start_shortcuts};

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
pub(super) struct Bench {
    pub(super) app: Rc<RefCell<App>>,
    pub(super) clock: ManualClock,
    pub(super) window: WindowController,
    /// Every change the window sent and what the session answered.
    pub(super) sent: Vec<(PreferencesChange, Result<(), ChangeFailure>)>,
    /// What the window asked its provider for, drawing and focus apart.
    pub(super) asked: Vec<WindowCommand>,
    on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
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
                Rc::default(),
                Rc::new(RefCell::new(notifier)),
                Rc::new(Cell::new("en")),
                LocaleEnv::default(),
            ));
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
    pub(super) fn input(&mut self, input: WindowInput) {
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
                        if matches!(change, PreferencesChange::ShowShortcuts) {
                            assert!(self.app.borrow().panel_requested());
                        }
                        self.sent.push((change.clone(), answer.clone()));
                        inputs.push(WindowInput::ChangeAnswered(change, answer));
                    }
                    WindowCommand::Copy(text) => {
                        assert!(!text.is_empty());
                        self.asked.push(WindowCommand::Copy(text));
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
    pub(super) fn tree(&self) -> Tree {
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

    pub(super) fn edit(&mut self, (node, edit): &Step) {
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
