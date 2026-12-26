// SPDX-License-Identifier: GPL-3.0-or-later
//! The stacking the app wiring applies for each surface: the Preferences
//! window stacks like any other window, and the HUD stays above the windows of
//! other applications.

#![allow(unused_imports)]

#[allow(unused_imports)]
use crate::common;
#[cfg(target_os = "linux")]
use crate::support;
#[cfg(target_os = "linux")]
use crate::x11;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tessera_app::wiring::SessionStacking;
use tessera_core::layout::WindowId;
use tessera_ui::stacking::{Stacking, StackingOutcome, WindowStacking};
use tessera_ui::toolkit::id::Surface;

/// The acceptance of the stacking wiring at the composition root, on the live xfwm4 of
/// the `x11` live session: a Preferences window opens on the normal layer — the wiring
/// answers applied without asking the session, and the mapped window carries no
/// `_NET_WM_STATE_ABOVE` — and the HUD above it — the provider names the HUD's own X window to
/// the composition root's `SessionStacking`, which asks the session's xfwm4 backend, and the
/// manager shows the window above. Without the wiring the HUD never rises.
#[cfg(target_os = "linux")]
mod live {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::Duration;

    use gtk4::prelude::*;
    use tessera_app::wiring::{App, SessionStacking};
    use tessera_config::AppConfig;
    use tessera_i18n::Localizer;
    use tessera_ui::hud::{Hud, HudNotice};
    use tessera_ui::stacking::{StackingOutcome, WindowStacking};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::Surface;
    use tessera_ui::{AppLifecycle, HudHost, PreferencesModel};
    use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;
    use tessera_ui_gtk_toolkit::preferences::PlainLook;
    use x11rb::protocol::xproto::AtomEnum;

    use super::{WindowId, support, x11};

    type Asks = Rc<RefCell<Vec<(Option<WindowId>, StackingOutcome)>>>;

    /// What the wiring asked of the session, in order, and what the session answered.
    struct Recording {
        inner: SessionStacking,
        asks: Asks,
        prepared: Cell<Option<WindowId>>,
    }

    impl WindowStacking for Recording {
        fn supports_above(&self) -> bool {
            self.inner.supports_above()
        }

        fn prepare_no_focus(&self, window: WindowId) {
            self.inner.prepare_no_focus(window);
            assert_eq!(self.prepared.replace(Some(window)), None);
        }

        fn keep_above(&self, window: Option<WindowId>) -> StackingOutcome {
            assert_eq!(
                self.prepared.take(),
                window,
                "prepare focus before stacking"
            );
            let outcome = self.inner.keep_above(window);
            self.asks.borrow_mut().push((window, outcome));
            outcome
        }
    }

    fn xid(window: &gtk4::Window) -> u32 {
        window
            .surface()
            .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
            .expect("the window sits on an X11 surface")
            .xid() as u32
    }

    /// The manager lists the window in `_NET_CLIENT_LIST` once it manages it.
    fn managed(server: &x11::Display, window: u32) -> bool {
        server
            .values(server.root, b"_NET_CLIENT_LIST", AtomEnum::WINDOW)
            .contains(&window)
    }

    /// Whether the manager shows the window above the others.
    fn above(server: &x11::Display, window: u32) -> bool {
        let above = server.atom(b"_NET_WM_STATE_ABOVE");
        server
            .values(window, b"_NET_WM_STATE", AtomEnum::ATOM)
            .contains(&above)
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_preferences_window_is_on_the_normal_layer_and_the_hud_above_it() {
        if !crate::common::test_env::require_profile("preferences_stacking", &["x11", "all"]) {
            return;
        }
        gtk4::init().expect("GTK display is available");
        let server = x11::Display::open();
        let app = support::application("app.tesseratiling.test.preferences_stacking");

        // The session the composition root wires: the live xfwm4 backend of the private display.
        let dir = tempfile::tempdir().expect("a scratch directory");
        let config = dir.path().join("tessera.yml");
        std::fs::write(&config, "layouts:\n  - tall\n  - wide\n").expect("the config is written");
        let (session, _) = App::load_with_registry(config, "en", &tessera_backend_x11::registry())
            .expect("a live xfwm4 session");
        let asks = Rc::new(RefCell::new(Vec::new()));
        let stacking = Recording {
            inner: SessionStacking::new(Rc::new(RefCell::new(session)), Rc::new(Cell::new("en"))),
            asks: Rc::clone(&asks),
            prepared: Cell::new(None),
        };

        // The Preferences window on the normal layer: the stacking it declares is applied
        // without a request — the session is never asked — and the manager leaves the window
        // where it put it.
        let model =
            PreferencesModel::from_config(&AppConfig::default(), &Localizer::with_locale("en"));
        let preferences =
            tessera_ui_gtk_toolkit::present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
        let preferences_id = xid(preferences.upcast_ref());
        assert!(
            support::wait_until(|| managed(&server, preferences_id)),
            "xfwm4 never managed the preferences window"
        );
        assert_eq!(
            stacking.apply(
                Surface::Preferences,
                Some(WindowId::new(u64::from(preferences_id)))
            ),
            StackingOutcome::Applied
        );
        assert!(
            asks.borrow().is_empty(),
            "the normal layer asked the session to keep the window above: {:?}",
            asks.borrow()
        );
        support::pump_for(Duration::from_millis(300));
        assert!(
            !above(&server, preferences_id),
            "the preferences window is kept above the others"
        );
        preferences.destroy();
        drop(app);

        // The HUD above it: the map names the HUD's own X window to the wiring, the wiring asks
        // the session's xfwm4 backend, and the manager shows the window above. The observed
        // state is the proof: a delivered request is not an applied change.
        let runtime = GtkRuntimeAdapter::new(Rc::new(PlainLook));
        runtime.register().expect("the application registers");
        runtime.set_window_stacking(Rc::new(stacking));
        let hud = runtime.create_hud(
            Duration::from_secs(60),
            Arc::new(Localizer::with_locale("en")),
            DrawnValues::DEFAULT,
        );
        // The root names the work area before any announcement; with none the HUD shows nothing.
        hud.place_within(tessera_core::geometry::Rect::new(0, 0, 3840, 2000).expect("a work area"));
        hud.show(&Hud::tree(&HudNotice::told(
            tessera_ui::toolkit::component::Level::Info,
            "Layout: columns",
        )));
        assert!(
            support::wait_until(|| !asks.borrow().is_empty()),
            "the map never asked the session to keep the HUD above"
        );
        let (asked, outcome) = asks.borrow()[0];
        let hud_id = asked.expect("the request names the HUD's X11 window").raw() as u32;
        assert!(
            support::wait_until(|| above(&server, hud_id)),
            "the HUD is not above the others (the request answered {outcome:?})"
        );
        assert_eq!(asks.borrow().len(), 1, "one layer request for the HUD map");
        hud.destroy();
    }
}
