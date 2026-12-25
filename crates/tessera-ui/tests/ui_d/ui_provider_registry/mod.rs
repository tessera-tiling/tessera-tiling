// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI provider registry.
//!
//! Neutral: no GTK and no display. Every provider here is a fake injected
//! into the registry, so the tests prove the selection chain and the
//! provider contract, not a toolkit.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::hud::HudNotice;
use tessera_ui::preferences::{OpenWindows, WindowPicker};
use tessera_ui::provider::UiUnavailableReason;
use tessera_ui::{
    ActionBus, AppLifecycle, ApplicationHandle, Hud, HudHost, HudSurface, Platform,
    PreferencesChange, PreferencesHost, PreferencesModel, Timers, TrayHost, UiApplicationHold,
    UiProbe, UiProviderFactory, UiProviderId, UiRegistry, UiSessionFacts,
};

mod last_resort;
mod selection;

use crate::common::fake_provider::FakeProvider;

const LINUX: &[Platform] = &[Platform::Linux];

static RICH: FakeProvider = FakeProvider {
    id: "rich",
    priority: 100,
    platforms: LINUX,
    probe: Ok(()),
    open: Ok(()),
};
static PLAIN: FakeProvider = FakeProvider {
    id: "plain",
    priority: 50,
    platforms: LINUX,
    probe: Ok(()),
    open: Ok(()),
};
static MISSING: FakeProvider = FakeProvider {
    id: "missing",
    priority: 100,
    platforms: LINUX,
    probe: Err(|| UiUnavailableReason::NotCompiled),
    open: Ok(()),
};
static BROKEN: FakeProvider = FakeProvider {
    id: "broken",
    priority: 100,
    platforms: LINUX,
    probe: Ok(()),
    open: Err(|| UiUnavailableReason::NoDisplay),
};
static ELSEWHERE: FakeProvider = FakeProvider {
    id: "elsewhere",
    priority: 200,
    platforms: &[Platform::MacOs],
    probe: Ok(()),
    open: Ok(()),
};

fn facts() -> UiSessionFacts<'static> {
    UiSessionFacts::new(Platform::Linux)
        .with_desktop(Some("XFCE"))
        .with_session_type(Some("x11"))
        .with_display(Some(":97"))
}

// --- The HUD through a provider's runtime ---------------------------------

/// A toolkit that draws nothing: its HUD records the text it is asked to show.
#[derive(Clone, Default)]
struct FakeRuntime(Rc<RefCell<Vec<String>>>);

struct FakeHold;
impl UiApplicationHold for FakeHold {}

struct FakeHud(Rc<RefCell<Vec<String>>>);

impl HudSurface for FakeHud {
    fn place_within(&self, _area: tessera_core::geometry::Rect) {}
    fn show(&self, tree: &tessera_ui::toolkit::component::Tree) {
        let en = Localizer::with_locale("en");
        self.0.borrow_mut().extend(
            tessera_ui::hud::texts(tree, &en)
                .next()
                .map(|(_, text)| text),
        );
    }
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: Duration) {}
    fn placement(&self) -> tessera_ui::hud::HudPlacement {
        tessera_ui::hud::HudPlacement::Surface
    }
}

impl AppLifecycle for FakeRuntime {
    fn application_id(&self) -> Option<String> {
        Some(tessera_ui::APPLICATION_ID.to_owned())
    }
    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        Ok(())
    }
    fn is_remote(&self) -> bool {
        false
    }
    fn activate(&self) {}
    fn connect_activate(&self, _callback: Rc<dyn Fn()>) {}
    fn hold(&self) -> Box<dyn UiApplicationHold> {
        Box::new(FakeHold)
    }
    fn run(&self, _args: &[&str]) -> u8 {
        0
    }
    fn quit(&self) {}
}

impl ActionBus for FakeRuntime {
    fn activate_action(&self, _name: &str) {}
    fn add_action(&self, _name: &str, _callback: Rc<dyn Fn()>) {}
    fn has_action(&self, _name: &str) -> bool {
        false
    }
}

impl Timers for FakeRuntime {
    fn every(&self, _interval: Duration, _callback: Box<dyn FnMut() -> bool>) {}
    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        Err(tessera_ui::UiRuntimeError::Unsupported)
    }
    fn once_after(&self, _delay: Duration, callback: Box<dyn FnOnce()>) {
        callback();
    }
}

impl HudHost for FakeRuntime {
    fn create_hud(
        &self,
        _timeout: Duration,
        _localizer: std::sync::Arc<tessera_i18n::Localizer>,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn HudSurface> {
        Box::new(FakeHud(Rc::clone(&self.0)))
    }
}

impl PreferencesHost for FakeRuntime {
    fn configure_preferences(
        &self,
        _model: PreferencesModel,
        _snapshot: Rc<dyn Fn() -> PreferencesModel>,
        _open_windows: Rc<dyn Fn() -> OpenWindows>,
        _click_picker: Option<Rc<dyn WindowPicker>>,
        _on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
    ) {
    }
}

impl TrayHost for FakeRuntime {
    fn create_tray(
        &self,
        icon: tessera_ui::tray::TrayIcon,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: std::sync::Arc<Localizer>,
        on_action: tessera_ui::tray::TrayActionCallback,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        use tessera_ui::tray::TrayProvider as _;
        tessera_ui::tray::UnsupportedTrayProvider::new("fake")
            .spawn(icon, tree, &_drawn, localizer, on_action)
    }
    fn create_notifier(
        &self,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn tessera_ui::NotificationStrategy> {
        Rc::new(tessera_ui::NativeNotificationProvider::default())
    }
}

/// `Hud::for_application` draws on the surface the application's runtime creates.
#[test]
fn a_hud_shows_its_text_on_the_surface_the_runtime_creates() {
    let runtime = FakeRuntime::default();
    let application = ApplicationHandle::from_runtime(runtime.clone());

    let hud = Hud::for_application(
        &application,
        tessera_ui::hud::HUD_TIMEOUT,
        std::sync::Arc::new(Localizer::with_locale("en")),
        tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
    );
    hud.show(&Hud::tree(&HudNotice::told(
        tessera_ui::toolkit::component::Level::Info,
        "Tall",
    )));

    assert_eq!(*runtime.0.borrow(), ["Tall"]);
}

static RICH_TWIN: FakeProvider = FakeProvider {
    id: "rich",
    priority: 10,
    platforms: LINUX,
    probe: Ok(()),
    open: Ok(()),
};

#[test]
fn a_second_provider_with_the_same_id_is_ignored() {
    let registry = UiRegistry::new().register(&RICH).register(&RICH_TWIN);

    assert_eq!(registry.ids(), vec![UiProviderId::new("rich")]);
}

/// A provider that names its toolkit and runtime version.
struct Versioned;

impl UiProviderFactory for Versioned {
    fn id(&self) -> UiProviderId {
        UiProviderId::new("versioned")
    }
    fn platforms(&self) -> &'static [Platform] {
        LINUX
    }
    fn priority(&self) -> u8 {
        10
    }
    fn probe(&self, _facts: &UiSessionFacts<'_>) -> UiProbe {
        UiProbe::Available
    }
    fn open(&self, _facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        Ok(ApplicationHandle::from_runtime(FakeRuntime::default()))
    }
    fn toolkit(&self) -> Option<String> {
        Some("Fake 1.2.3".to_owned())
    }
}

static VERSIONED: Versioned = Versioned;

#[test]
fn the_registry_answers_the_toolkit_a_provider_names_and_none_for_the_rest() {
    let registry = UiRegistry::new().register(&VERSIONED).register(&PLAIN);
    assert_eq!(
        registry.toolkit(UiProviderId::new("versioned")).as_deref(),
        Some("Fake 1.2.3")
    );
    assert_eq!(
        registry.toolkit(UiProviderId::new("plain")),
        None,
        "a provider that names no toolkit answers none"
    );
    assert_eq!(registry.toolkit(UiProviderId::new("absent")), None);
}
