// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt in with `--ignored app_start`. The application starts for the preferences: it connects the
//! activation and makes the status item before the loop runs, and the first turn opens the window.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::application::ICED_PANE_TITLE;
use tessera_ui::preferences::OpenWindows;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayError, TrayHandle, TrayMenuModel};
use tessera_ui::{
    ActionBus, AppLifecycle, PREFERENCES_ACTION, PreferencesHost, PreferencesModel, TrayHost,
};
use tessera_ui_iced::IcedRuntime;

use super::{Check, Outcome, check, session, verdict};

/// How long the window gets to open and draw.
pub(super) const OPEN: Duration = Duration::from_secs(10);

pub(super) type Tray = Result<Box<dyn TrayHandle>, TrayError>;

/// What the application does before it runs the loop; `None` when the run did not ask for it.
pub(super) fn requested(runtime: &Rc<IcedRuntime>) -> Option<Tray> {
    if !std::env::args().skip(1).eq(["--ignored", "app_start"]) {
        return None;
    }
    let activated = Rc::clone(runtime);
    runtime.connect_activate(Rc::new(move || {
        activated.activate_action(PREFERENCES_ACTION);
    }));
    let menu = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide]);
    let words = Arc::new(Localizer::with_locale("en"));
    let tray = runtime.create_tray(
        menu.icon(),
        &tray_menu(&menu),
        Arc::clone(&words),
        Arc::new(|_| {}),
        DrawnValues::DEFAULT,
    );
    let model = PreferencesModel::new(&words);
    let shown = model.clone();
    runtime.configure_preferences(
        model,
        Rc::new(move || shown.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    Some(tray)
}

/// What the process owns once the loop ran for [`OPEN`].
pub(super) fn checks(tray: Tray) -> Vec<Check> {
    let mtm = MainThreadMarker::new().expect("the loop runs on the main thread");
    let window = NSApplication::sharedApplication(mtm)
        .windows()
        .iter()
        .any(|window| window.title().to_string() == ICED_PANE_TITLE && window.isVisible());
    let mut checks = vec![check(
        verdict(window),
        "preferences at the start",
        "AppKit lists a visible window of the preferences",
    )];
    checks.push(match tray {
        Ok(handle) => {
            let listed = session::tray_registered() == Some(true);
            let _ = handle.shutdown();
            check(
                verdict(listed),
                "status item at the start",
                "AppKit lists the item made before the loop",
            )
        }
        Err(error) => check(
            Outcome::Fail,
            "status item at the start",
            format!("the runtime refused: {error:?}"),
        ),
    });
    checks
}
