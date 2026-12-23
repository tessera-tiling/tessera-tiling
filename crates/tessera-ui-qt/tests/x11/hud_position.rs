// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{support, x11};
use tessera_core::geometry::{Point, Rect};
use tessera_ui::hud::centered_origin;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::hud::{CardContent, layout_frames_json, load_window};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConfigureWindowAux, ConnectionExt};
use x11rb::rust_connection::RustConnection;

/// What `present` takes: the card of the tall layout with a one-line title.
fn card_json() -> String {
    CardContent {
        title: "Layout: columns".to_owned(),
        detail: "Main on the left, three on the right".to_owned(),
        frames: layout_frames_json(&DrawnValues::DEFAULT, tessera_core::layout::LayoutId::Tall),
        ..CardContent::default()
    }
    .json()
}

/// The area the card is centred in: a 1920 x 1080 output.
const AREA: (u32, u32) = (1920, 1080);

fn atom(conn: &RustConnection, name: &[u8]) -> u32 {
    conn.intern_atom(false, name).unwrap().reply().unwrap().atom
}

/// The first desktop's `_NET_WORKAREA`.
fn net_workarea(conn: &RustConnection, root: u32) -> Rect {
    let value: Vec<u32> = conn
        .get_property(
            false,
            root,
            atom(conn, b"_NET_WORKAREA"),
            AtomEnum::CARDINAL,
            0,
            4,
        )
        .unwrap()
        .reply()
        .unwrap()
        .value32()
        .expect("the manager publishes _NET_WORKAREA")
        .collect();
    Rect::new(value[0] as i32, value[1] as i32, value[2], value[3]).expect("a work area")
}

/// Every mapped dock window (a panel), as a root rect; a panel may sit in a frame of the manager.
fn docks(conn: &RustConnection, root: u32) -> Vec<Rect> {
    let (kind, dock) = (
        atom(conn, b"_NET_WM_WINDOW_TYPE"),
        atom(conn, b"_NET_WM_WINDOW_TYPE_DOCK"),
    );
    let mut found = Vec::new();
    for top in conn.query_tree(root).unwrap().reply().unwrap().children {
        let mut candidates = vec![top];
        candidates.extend(conn.query_tree(top).unwrap().reply().unwrap().children);
        for window in candidates {
            let is_dock = conn
                .get_property(false, window, kind, AtomEnum::ATOM, 0, 16)
                .unwrap()
                .reply()
                .unwrap()
                .value32()
                .is_some_and(|mut types| types.any(|t| t == dock));
            let (Ok(geometry), Ok(at)) = (
                conn.get_geometry(window).unwrap().reply(),
                conn.translate_coordinates(window, root, 0, 0)
                    .unwrap()
                    .reply(),
            ) else {
                continue;
            };
            if let (true, Some(rect)) = (
                is_dock,
                Rect::new(
                    i32::from(at.dst_x),
                    i32::from(at.dst_y),
                    u32::from(geometry.width),
                    u32::from(geometry.height),
                ),
            ) {
                found.push(rect);
            }
        }
    }
    found
}

crate::support::qt_tests! {
    fn the_card_placed_in_the_work_area_stays_out_of_the_panel() {
        let (conn, screen) = RustConnection::connect(None).expect("the X display");
        let root_window = conn.setup().roots[screen].root;
        let panels = docks(&conn, root_window);
        if panels.is_empty() {
            support::unrun::Unrun::Tool("no dock window (panel) on the display".to_owned())
                .skip("hud_workarea");
            return;
        }
        let work = net_workarea(&conn, root_window);
        let root = support::track(load_window(&DrawnValues::DEFAULT)).expect("the HUD window loads");
        assert!(root.invoke_text("present", &card_json(), 5000));
        support::settle();
        let size = |property: &str| {
            root.text_of("hud", property)
                .and_then(|text| text.parse::<f64>().ok())
                .map_or(0, |value| value.round() as u32)
        };
        let (width, height) = (size("pixelWidth"), size("pixelHeight"));
        let centre = Point::new(
            work.x() + (work.width() / 2) as i32,
            work.y() + (work.height() / 2) as i32,
        );
        let origin = centered_origin(&[work], centre, width, height).expect("the card fits");
        conn.configure_window(
            u32::try_from(root.window_id()).unwrap(),
            &ConfigureWindowAux::new().x(origin.x).y(origin.y),
        )
        .unwrap();
        conn.flush().unwrap();
        support::settle();
        let at = conn
            .translate_coordinates(u32::try_from(root.window_id()).unwrap(), root_window, 0, 0)
            .unwrap()
            .reply()
            .unwrap();
        let card = Rect::new(i32::from(at.dst_x), i32::from(at.dst_y), width, height).unwrap();
        for panel in &panels {
            assert!(
                card.intersection(*panel).is_none(),
                "the HUD {card:?} crosses the panel {panel:?}"
            );
        }
        root.invoke("dismiss");
    }

    fn the_hud_window_centre_is_the_area_centre() {
        let root = support::track(load_window(&DrawnValues::DEFAULT)).expect("the HUD window loads");
        assert!(root.invoke_text("present", &card_json(), 5000));
        let reported: u32 = root
            .text_of("hud", "pixelWidth")
            .and_then(|text| text.parse::<f64>().ok())
            .map_or(0, |value| value.round() as u32);
        let height: u32 = root
            .text_of("hud", "pixelHeight")
            .and_then(|text| text.parse::<f64>().ok())
            .map_or(0, |value| value.round() as u32);
        let area = Rect::new(0, 0, AREA.0, AREA.1).expect("area");
        let origin = centered_origin(&[area], Point::new(960, 540), reported, height)
            .expect("the card fits");
        support::settle();
        let width = x11::geometry(root.window_id()).0;
        let centre = origin.x + i32::try_from(width / 2).unwrap();
        assert!(
            (centre - 960).abs() <= 1,
            "card centre {centre} != 960 (placed by {reported}, window is {width} wide)"
        );
        root.invoke("dismiss");
    }
}
