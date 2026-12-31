// SPDX-License-Identifier: GPL-3.0-or-later
//! A session of the real macOS adapter over the mock Accessibility client, for a native test that
//! draws the tray menu, the window or a notice of that session and presses them. It holds the
//! steps the controller loop does between a press and the session.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use tessera_app::wiring::{
    App, Handled, Input, Reply, preferences_model, preferences_on_change, tray_model, tray_tree,
};
use tessera_backend::{BackendRegistry, WindowId};
use tessera_backend_macos::MacOsAxFactory;
use tessera_backend_macos::client::AxClient;
use tessera_backend_macos::mock::MockAxClient;
use tessera_core::backoff::BACKEND_FAILURE_LIMIT;
use tessera_core::geometry::Rect;
use tessera_ui::Notifier;
use tessera_ui::hud::HudNotice;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::tray::{TrayAction, TrayIcon};

use super::macos_ax::{rect, standard_window};
use crate::harness::{ManualClock, Silent};

const WINDOWS: [u64; 2] = [1, 2];
/// How many ticks, a second apart on the manual clock, the session gets to arrange.
const TICKS: usize = 20;

/// Two windows of two applications on one display, and the grant as the test gives it.
pub struct MacSession {
    app: Rc<RefCell<App>>,
    client: Arc<MockAxClient>,
    clock: ManualClock,
    _dir: tempfile::TempDir,
}

impl MacSession {
    /// A started session; without the grant (`trusted`) it arranges nothing.
    pub fn start(trusted: bool) -> Self {
        let client = Arc::new(MockAxClient::new());
        client.set_trusted(trusted);
        let dir = tempfile::tempdir().expect("a directory for the configuration");
        let config = dir.path().join("tessera.yml");
        std::fs::write(
            &config,
            "tiling-enabled: true\nfloat-small-windows: false\nlayouts:\n  - tall\n",
        )
        .expect("the configuration is written");
        // A registry holds `'static` factories: one small fake for each session of a test.
        let factory: &'static MacOsAxFactory<MockAxClient> =
            Box::leak(Box::new(MacOsAxFactory::new(Arc::clone(&client))));
        let registry = BackendRegistry::new().register(factory);
        let (mut app, _) =
            App::load_with_registry(config, "en", &registry).expect("the session loads");
        let clock = ManualClock::new();
        app.set_clock(Box::new(clock.clone()));
        let session = Self {
            app: Rc::new(RefCell::new(app)),
            client,
            clock,
            _dir: dir,
        };
        session.scatter();
        // Without the grant the first pass is refused, and the session goes on.
        let _ = session.app.borrow_mut().handle(Input::Start);
        let _ = session.tick();
        session
    }

    /// Puts both windows on one place, as a person who drags them does.
    pub fn scatter(&self) {
        for id in WINDOWS {
            let name = format!("app{id}");
            let app_id = format!("com.example.{name}");
            self.client.add_window(standard_window(
                id,
                id as u32,
                (&app_id, &name, &name),
                name.clone(),
                rect(100, 100, 800, 700),
                id == WINDOWS[0],
            ));
        }
    }

    /// The person gives the grant or takes it away.
    pub fn set_trusted(&self, trusted: bool) {
        self.client.set_trusted(trusted);
    }

    pub fn tick(&self) -> Handled {
        self.clock.advance(Duration::from_secs(1));
        self.app.borrow_mut().handle(Input::Tick)
    }

    /// The places of the windows, as the desktop has them.
    pub fn frames(&self) -> Vec<Rect> {
        WINDOWS
            .iter()
            .map(|id| {
                let window = self.client.window(WindowId::new(*id));
                window.expect("the window is open").frame
            })
            .collect()
    }

    /// How many orders to move or resize a window reached the desktop.
    pub fn orders(&self) -> usize {
        self.client.write_count()
    }

    /// Ticks until the windows lie side by side; whether they do.
    pub fn arranges(&self) -> bool {
        (0..TICKS).any(|_| {
            let _ = self.tick();
            let frames = self.frames();
            frames[0].intersection(frames[1]).is_none()
        })
    }

    /// The icon and the menu the tray shows now. The session reads the grant of the computer that
    /// runs the test; the menu gets the one of the mock.
    pub fn menu(&self) -> (TrayIcon, Tree) {
        let model = tray_model(&self.app.borrow());
        tray_tree(&model.with_permission_missing(!self.client.is_process_trusted()))
    }

    /// One activation of the tray or of a notice.
    pub fn press(&self, action: TrayAction) -> Reply {
        let handled = self.app.borrow_mut().handle(Input::Tray(action));
        handled.result.expect("the session takes the action")
    }

    /// Whether the session asks for the shortcut panel.
    pub fn panel_requested(&self) -> bool {
        self.app.borrow().panel_requested()
    }

    /// Whether the session asks to start Tessera again.
    pub fn relaunch_requested(&self) -> bool {
        self.app.borrow().relaunch_requested()
    }

    /// What the Preferences window reads.
    pub fn snapshot(&self) -> Rc<dyn Fn() -> PreferencesModel> {
        let app = Rc::clone(&self.app);
        Rc::new(move || preferences_model(&app.borrow()))
    }

    /// What the Preferences window calls with a change.
    pub fn on_change(&self) -> Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>> {
        let silent: Rc<dyn tessera_ui::NotificationStrategy> = Rc::new(Silent);
        let notifier = Notifier::with_strategies(
            tessera_settings::NotificationStyle::Hud,
            Rc::clone(&silent),
            silent,
        );
        Rc::new(preferences_on_change(
            Rc::clone(&self.app),
            Rc::default(),
            Rc::new(RefCell::new(notifier)),
            Rc::new(Cell::new("en")),
            tessera_i18n::LocaleEnv::new(Some("en"), &[]),
        ))
    }

    /// Makes every read of the windows fail until the controller gives up, and answers the notice
    /// it then shows.
    pub fn fail_until_stopped(&self) -> HudNotice {
        self.client.set_windows_failing(true);
        for failed in 1..=BACKEND_FAILURE_LIMIT {
            let failure = match self.tick().result {
                Ok(Reply::Ticked { inventory_failure }) => inventory_failure,
                Ok(other) => panic!("tick {failed} answered {other:?}"),
                Err(error) => Some(error),
            };
            assert!(failure.is_some(), "tick {failed} read the windows");
        }
        self.app.borrow_mut().stop_arranging()
    }
}
