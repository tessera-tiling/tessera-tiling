// SPDX-License-Identifier: GPL-3.0-or-later
//! On X11 the HUD sits inside the work area and never under the panel: handed the whole screen,
//! as a core that did not subtract the panel would, the window still ends in the area the
//! window manager reports, and no dock window overlaps it.
//!
//! Needs a desktop with a panel (an XFCE session):
//! `cargo test -p tessera-ui-gtk --test hud hud_workarea:: -- --test-threads=1` (the xfce
//! session reports `x11` to the guard; the `x11-panel` harness maps an xfce4-panel dock).

use crate::support;
use crate::test_env;

use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudPlacement, HudSurface, centered_origin};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::GtkHud;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConfigureWindowAux, ConnectionExt};
use x11rb::rust_connection::RustConnection;

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("a rect")
}

/// The first desktop's `_NET_WORKAREA`.
fn net_workarea(conn: &RustConnection, root: u32) -> Rect {
    let atom = conn
        .intern_atom(false, b"_NET_WORKAREA")
        .unwrap()
        .reply()
        .unwrap()
        .atom;
    let value: Vec<u32> = conn
        .get_property(false, root, atom, AtomEnum::CARDINAL, 0, 4)
        .unwrap()
        .reply()
        .unwrap()
        .value32()
        .expect("the manager publishes _NET_WORKAREA")
        .collect();
    rect(value[0] as i32, value[1] as i32, value[2], value[3])
}

/// Every mapped window of the dock type, as a root rect.
fn docks(conn: &RustConnection, root: u32) -> Vec<Rect> {
    let intern = |name: &[u8]| conn.intern_atom(false, name).unwrap().reply().unwrap().atom;
    let (kind, dock) = (
        intern(b"_NET_WM_WINDOW_TYPE"),
        intern(b"_NET_WM_WINDOW_TYPE_DOCK"),
    );
    conn.query_tree(root)
        .unwrap()
        .reply()
        .unwrap()
        .children
        .into_iter()
        .flat_map(|top| {
            // A panel is a child of the root or of a frame the manager made for it.
            let mut candidates = vec![top];
            candidates.extend(conn.query_tree(top).unwrap().reply().unwrap().children);
            candidates
        })
        .filter(|&window| {
            conn.get_property(false, window, kind, AtomEnum::ATOM, 0, 16)
                .unwrap()
                .reply()
                .unwrap()
                .value32()
                .is_some_and(|mut types| types.any(|t| t == dock))
        })
        .filter_map(|window| {
            let geometry = conn.get_geometry(window).unwrap().reply().ok()?;
            let at = conn
                .translate_coordinates(window, root, 0, 0)
                .unwrap()
                .reply()
                .ok()?;
            Rect::new(
                i32::from(at.dst_x),
                i32::from(at.dst_y),
                u32::from(geometry.width),
                u32::from(geometry.height),
            )
        })
        .collect()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_hud_stays_out_of_the_panel() {
    if !test_env::require_profile("hud_workarea", &["x11", "x11-panel"]) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let (conn, screen) = RustConnection::connect(None).expect("the X display");
        let root = conn.setup().roots[screen].root;
        let work = net_workarea(&conn, root);
        let panels = docks(&conn, root);
        let whole = rect(
            0,
            0,
            u32::from(conn.get_geometry(root).unwrap().reply().unwrap().width),
            u32::from(conn.get_geometry(root).unwrap().reply().unwrap().height),
        );
        if panels.is_empty() {
            test_env::unrun(
                "hud_workarea",
                "xfce4-panel",
                "no dock window on the display",
            );
            return;
        }

        let app = support::application("app.tesseratiling.test.hud_workarea");
        let hud = GtkHud::with_options(
            &app,
            DrawnValues::DEFAULT,
            Duration::from_secs(60),
            &Localizer::with_locale("en"),
        );
        // The core hands the whole screen: the work area the window manager reports is the
        // library's to honour.
        hud.place_within(whole);
        support::show_text(&hud, "Layout: Tall");
        support::settle_for(60, Duration::from_millis(10));

        let HudPlacement::WindowManager(window) = HudSurface::placement(&hud) else {
            panic!("an X11 HUD names its window");
        };
        assert!(
            window.width <= work.width() && window.height <= work.height(),
            "the HUD is {}x{}, the work area {work:?}",
            window.width,
            window.height
        );
        // The root moves it by the core's rule, applied to the work area.
        let origin = centered_origin(&[work], centre(work), window.width, window.height)
            .expect("the card fits the work area");
        conn.configure_window(
            window.id as u32,
            &ConfigureWindowAux::new().x(origin.x).y(origin.y),
        )
        .unwrap();
        conn.flush().unwrap();
        support::settle_for(30, Duration::from_millis(10));

        let at = conn
            .translate_coordinates(window.id as u32, root, 0, 0)
            .unwrap()
            .reply()
            .unwrap();
        let card = rect(
            i32::from(at.dst_x),
            i32::from(at.dst_y),
            window.width,
            window.height,
        );
        for panel in &panels {
            assert!(
                card.intersection(*panel).is_none(),
                "the HUD {card:?} crosses the panel {panel:?}"
            );
        }
        // A capture of the card beside the panel keeps it up: `TESSERA_HUD_HOLD_SECS=<n>`.
        if let Some(secs) = std::env::var("TESSERA_HUD_HOLD_SECS")
            .ok()
            .and_then(|value| value.parse::<u64>().ok())
        {
            support::pump_for(Duration::from_secs(secs));
        }
        hud.destroy();
    });
}

fn centre(area: Rect) -> tessera_core::geometry::Point {
    tessera_core::geometry::Point::new(
        area.x() + (area.width() / 2) as i32,
        area.y() + (area.height() / 2) as i32,
    )
}
