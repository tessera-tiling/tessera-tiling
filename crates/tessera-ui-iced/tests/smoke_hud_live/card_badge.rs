// SPDX-License-Identifier: GPL-3.0-or-later
//! Native X11 captures of a German iced layout card and of the uncomposited shortcuts window.
use super::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::TextDirection;
use tessera_ui::hud::HUD_CARD;
use tessera_ui::panel::Panel;
use x11rb::connection::Connection as _;
use x11rb::protocol::shape::{ConnectionExt as _, SK};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, MapState, Window};
use x11rb::rust_connection::RustConnection;

/// The name the capture reports under.
pub(super) fn scenario() -> Option<&'static str> {
    match std::env::var("TESSERA_ICED_BADGE_CAPTURE").ok()?.as_str() {
        "guide" => Some("badge_guide"),
        _ => Some("badge_card"),
    }
}

pub(super) fn requested() -> Option<ExitCode> {
    let mode = std::env::var("TESSERA_ICED_BADGE_CAPTURE").ok()?;
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        super::finish_report(tessera_ui_test_support::report::Outcome::Unrun(
            "needs TESSERA_DISPOSABLE_DESKTOP=1",
        ));
    }
    tessera_ui_test_support::test_support::test_env::needs_disposable_desktop("iced card badge");
    let runtime = IcedRuntime::new(
        IcedRenderer::Software,
        HudPlacement::WindowManager(NativeWindow {
            id: 0,
            width: 0,
            height: 0,
        }),
    );
    let localizer = Arc::new(Localizer::with_locale("de"));
    let area = Rect::new(200, 160, 640, 320).unwrap();
    let name;
    let mut guide = None;
    let mut hud_surface = None;
    match mode.as_str() {
        "guide" => {
            let model = tessera_ui::PreferencesModel::new(&localizer);
            let panel = Panel::build(&model, &localizer, 2, 3, "tall", [10, 132, 255]);
            name = panel.title.clone();
            let mut surface = runtime.create_panel().expect("the guide");
            surface.place_within(area);
            let surface = Rc::new(std::cell::RefCell::new(surface));
            let opening = Rc::clone(&surface);
            runtime.once_after(
                Duration::from_millis(250),
                Box::new(move || opening.borrow_mut().show(&panel)),
            );
            guide = Some(surface);
        }
        "card" => {
            name = "Tessera HUD".into();
            let surface = runtime.create_hud(
                Duration::from_secs(30),
                Arc::clone(&localizer),
                DrawnValues::DEFAULT,
            );
            let notice =
                HudNotice::layout_card(LayoutId::Tall, Some("Arbeitsbereich"), Some(3), &localizer);
            surface.place_within(area);
            surface.show(&hud(&notice));
            hud_surface = Some(surface);
        }
        _ => panic!("TESSERA_ICED_BADGE_CAPTURE must be card or guide"),
    }
    runtime.once_after(
        Duration::from_secs(3),
        Box::new(move || {
            let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                if let Some(surface) = &guide {
                    assert!(
                        !matches!(
                            surface.borrow_mut().event(),
                            Some(tessera_ui::panel::PanelEvent::Closed)
                        ),
                        "guide stayed open until captured"
                    );
                }
                let _surface = &hud_surface;
                observed(&mode, &name, area);
            }));
            if let Err(panic) = checked {
                super::finish_report(tessera_ui_test_support::report::Outcome::Failed(
                    "the badge check panicked",
                ));
                std::panic::resume_unwind(panic);
            }
            super::finish_report(tessera_ui_test_support::report::Outcome::Passed);
            std::process::exit(0);
        }),
    );
    runtime.run(&[]);
    super::finish_report(tessera_ui_test_support::report::Outcome::Failed(
        "the daemon exited before the check ran",
    ));
    Some(ExitCode::FAILURE)
}

fn named(conn: &RustConnection, root: Window, title: &str) -> Option<Window> {
    let atom = conn
        .intern_atom(false, b"_NET_WM_NAME")
        .ok()?
        .reply()
        .ok()?
        .atom;
    let mut search = vec![root];
    while let Some(window) = search.pop() {
        let children = conn.query_tree(window).ok().and_then(|c| c.reply().ok());
        search.extend(children.into_iter().flat_map(|tree| tree.children));
        let name = conn
            .get_property(false, window, atom, AtomEnum::ANY, 0, 64)
            .ok()
            .and_then(|c| c.reply().ok());
        if name.is_some_and(|value| value.value == title.as_bytes()) {
            let map = conn
                .get_window_attributes(window)
                .ok()
                .and_then(|c| c.reply().ok());
            if map.is_some_and(|reply| reply.map_state == MapState::VIEWABLE) {
                return Some(window);
            }
        }
    }
    None
}

fn observed(mode: &str, title: &str, work: Rect) {
    let (conn, screen) = x11rb::connect(None).expect("real X11 desktop");
    let root = conn.setup().roots[screen].root;
    let window = named(&conn, root, title).expect("visible iced window");
    let measure = || {
        let at = conn
            .translate_coordinates(window, root, 0, 0)
            .unwrap()
            .reply()
            .unwrap();
        let size = conn.get_geometry(window).unwrap().reply().unwrap();
        Rect::new(
            i32::from(at.dst_x),
            i32::from(at.dst_y),
            u32::from(size.width),
            u32::from(size.height),
        )
        .unwrap()
    };
    let native = measure();
    assert_eq!(
        work.intersection(native),
        Some(native),
        "live window fits its work area"
    );
    if mode == "guide" {
        let region = |kind| {
            conn.shape_get_rectangles(window, kind)
                .unwrap()
                .reply()
                .unwrap()
                .rectangles
        };
        let inside = region(SK::INPUT);
        assert_eq!(inside.len(), 1, "only the panel takes clicks");
        let x = inside[0];
        let card = Rect::new(
            i32::from(x.x),
            i32::from(x.y),
            u32::from(x.width),
            u32::from(x.height),
        )
        .unwrap();
        let badge = HUD_CARD.badge(card, TextDirection::Ltr).unwrap();
        let middle = badge.x() + badge.width() as i32 / 2;
        let above = badge.y() + badge.height() as i32 / 4;
        let bounding = region(SK::BOUNDING);
        let has = |px, py| {
            bounding.iter().any(|b| {
                Rect::new(
                    i32::from(b.x),
                    i32::from(b.y),
                    u32::from(b.width),
                    u32::from(b.height),
                )
                .is_some_and(|r| r.contains_point(tessera_core::geometry::Point::new(px, py)))
            })
        };
        assert!(
            has(middle, above),
            "the badge outside the top edge is visible"
        );
        assert!(
            !has(card.x() + card.width() as i32 / 2, above),
            "the adjacent room is not visible"
        );
        let badge_point = tessera_core::geometry::Point::new(middle, above);
        assert!(
            !card.contains_point(badge_point),
            "the outer badge takes no input"
        );
        println!("PASS live X11 guide bounding and input shapes: {card:?}, badge={badge:?}");
    }
    let capture = format!("/tmp/tessera-iced-live-{mode}.png");
    let result = std::process::Command::new("import")
        .args(["-window", &window.to_string(), &capture])
        .status()
        .expect("ImageMagick import");
    assert!(result.success(), "the actual X11 window is captured");
    assert_eq!(measure(), native, "the live window keeps its place");
    println!("PASS iced {mode} fits and keeps its native position: {native:?}, png={capture}");
}
