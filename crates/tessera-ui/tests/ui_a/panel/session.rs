// SPDX-License-Identifier: GPL-3.0-or-later
//! The panel follows the session: its monitors, its workspaces and the keys held now.
use super::panel;
use std::{cell::RefCell, rc::Rc};
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::hud::NativeWindow;
use tessera_ui::panel::{Controller, Held, Panel, PanelEvent, PanelSurface, Scene};
use tessera_ui_test_support::conformance::GuidePeer;

fn commands(panel: &Panel, prefix: &str) -> Vec<String> {
    let mut found: Vec<_> = panel
        .bands
        .iter()
        .flat_map(|b| b.columns.iter().flatten())
        .flat_map(|i| i.commands.clone())
        .filter(|c| {
            c.strip_prefix(prefix)
                .is_some_and(|n| n.parse::<usize>().is_ok())
        })
        .collect();
    found.sort();
    found
}

/// The default shortcuts reach five monitors and ten workspaces.
#[test]
fn only_the_monitors_and_workspaces_of_the_session_are_listed() {
    let l = Localizer::with_locale("en");
    let panel = Panel::build(&PreferencesModel::new(&l), &l, 2, 3, "tall", [10, 132, 255]);
    assert_eq!(
        commands(&panel, "focus-screen-"),
        ["focus-screen-1", "focus-screen-2"]
    );
    assert_eq!(
        commands(&panel, "throw-screen-"),
        ["throw-screen-1", "throw-screen-2"]
    );
    assert_eq!(
        commands(&panel, "throw-space-"),
        ["throw-space-1", "throw-space-2", "throw-space-3"]
    );
}

/// What the desktop reports as held reaches the scene the peer draws, and goes with the keys.
#[test]
fn the_keys_the_desktop_reports_as_held_light_their_band() {
    let idle = panel("en");
    let chord = idle.bands[0].chord;
    assert_ne!(chord, Held::default());
    let lit = {
        let mut lit = idle.clone();
        lit.held = chord;
        lit.scene(&[])
    };
    assert_ne!(lit, idle.scene(&[]));

    let peer = GuidePeer::default();
    let mut controller = Controller::default();
    let mut shown = |event: Option<PanelEvent>| -> Scene {
        peer.events.borrow_mut().extend(event);
        controller.update(
            true,
            || Some(Box::new(peer.clone()) as Box<dyn PanelSurface>),
            || idle.clone(),
            |_| Box::new(|| {}),
        );
        peer.scenes.borrow().last().unwrap().clone()
    };
    assert_eq!(shown(None), idle.scene(&[]));
    assert_eq!(shown(Some(PanelEvent::Held(chord))), lit);
    assert_eq!(
        shown(Some(PanelEvent::Held(Held::default()))),
        idle.scene(&[])
    );
}

/// The accent can change while the panel is open, in the system or in Tessera.
#[test]
fn an_open_panel_follows_the_accent_that_its_toolkit_paints_with() {
    let (orange, green) = ([255, 149, 0], [52, 199, 89]);
    let peer = GuidePeer::default();
    let mut controller = Controller::default();
    let model = panel("en");
    let mut accent = || {
        controller.update(
            true,
            || Some(Box::new(peer.clone()) as Box<dyn PanelSurface>),
            || model.clone(),
            |_| Box::new(|| {}),
        );
        peer.panels.borrow().last().unwrap().clone()
    };
    assert_eq!(
        accent().accent,
        model.accent,
        "no toolkit names an accent yet"
    );
    for wanted in [orange, green] {
        tessera_ui::accent::report_system_accent(wanted);
        assert_eq!(accent().accent, wanted);
    }
    {
        let scenes = peer.scenes.borrow();
        assert_eq!(scenes.len(), 3);
        assert!(scenes[2].recolors(&scenes[1]), "the widgets stay");
    }
    tessera_ui::accent::report_system_accent([0; 3]);
    let panel = accent();
    let ground = panel.scene(&[]).cells[0].fill.expect("panel ground");
    let ratio = tessera_ui::wcag::contrast_ratio(panel.fill.map(f64::from), ground.map(f64::from));
    assert!(
        ratio >= 3.0,
        "dark held-key face must remain visible: {ratio:.2}"
    );
}

/// "The panel stays inside the area": centred, with room on each side.
#[test]
fn the_panel_stands_inside_the_work_area() {
    let scene = panel("en").scene(&[]);
    let small = scene
        .within(Rect::new(1920, 30, 1024, 640).unwrap())
        .unwrap();
    assert_eq!(small, Rect::new(1936, 46, 992, 608).unwrap());
    let large = scene.within(Rect::new(0, 0, 2560, 1440).unwrap()).unwrap();
    assert_eq!(
        (large.width() as i32, large.height() as i32),
        (scene.width, scene.height)
    );
    assert_eq!(large.x(), (2560 - scene.width) / 2);
}

/// A key held or let go keeps the widgets, and with them the scroll and the focus.
#[test]
fn held_keys_change_only_colours() {
    let idle = panel("en");
    let mut held = idle.clone();
    held.held = idle.bands[0].chord;
    let plain = idle.scene(&[]);
    let lit = held.scene(&[]);
    assert_ne!(lit, plain, "the held band must light up");
    assert!(lit.recolors(&plain));
    assert!(plain.recolors(&lit), "release must also keep the widgets");
    let mut renamed = lit.clone();
    renamed.cells[0].name.push('!');
    assert!(!renamed.recolors(&lit), "the accessible name changed");
    let mut other = idle.clone();
    other.bands.pop();
    assert!(!other.scene(&[]).recolors(&idle.scene(&[])));
}

/// The panel hid itself with this event, so the session must hear of it.
#[test]
fn a_key_let_go_never_hides_the_end_of_the_panel() {
    let held = || PanelEvent::Held(Held::default());
    for end in [|| PanelEvent::Closed, || PanelEvent::Change] {
        let kept = held().after(Some(end()));
        assert_eq!(
            std::mem::discriminant(&kept),
            std::mem::discriminant(&end())
        );
    }
    assert!(matches!(
        PanelEvent::Closed.after(Some(held())),
        PanelEvent::Closed
    ));
}

#[test]
fn guide_stays_open_during_handoff_then_closes_after_activation() {
    use tessera_ui::panel::{GUIDE_FOREGROUND_POLL, GuideForeground, GuideForegroundStep};
    let mut guide = GuideForeground::new(Some(7));
    let check = |guide: &mut GuideForeground<_>, front, held| guide.check(Some(8), front, || held);
    assert_eq!(GUIDE_FOREGROUND_POLL.as_millis(), 32);
    assert_eq!(check(&mut guide, None, false), GuideForegroundStep::Wait);
    assert_eq!(check(&mut guide, Some(7), true), GuideForegroundStep::Wait);
    for _ in 0..8 {
        assert_eq!(
            check(&mut guide, Some(7), false),
            GuideForegroundStep::Request
        );
    }
    assert_eq!(check(&mut guide, Some(7), false), GuideForegroundStep::Wait);
    assert_eq!(
        check(&mut guide, Some(8), false),
        GuideForegroundStep::Activated(0)
    );
    assert_eq!(check(&mut guide, None, false), GuideForegroundStep::Wait);
    assert_eq!(
        check(&mut guide, Some(7), false),
        GuideForegroundStep::Close
    );
    let mut lost_before_first_activation = GuideForeground::new(Some(7));
    assert_eq!(
        check(&mut lost_before_first_activation, Some(9), false),
        GuideForegroundStep::Close
    );
}

#[test]
fn guide_scroll_and_edit_follow_the_viewport_and_focus() {
    use tessera_ui::panel::{GuideScroll, GuideViewport};
    assert_eq!(
        GuideViewport::AppKit.fallback_size((500., 400.), (280., 240.)),
        (248., 208.)
    );
    assert_eq!(
        GuideViewport::Qt.fallback_size((500., 400.), (280., 240.)),
        (248., 176.)
    );
    assert_eq!(GuideScroll::Line.distance(170., 585.), 40.);
    assert_eq!(GuideScroll::Page.distance(170., 585.), 170.);
    assert_eq!(
        GuideScroll::Page.distance(GuideScroll::ICED_PAGE, 585.),
        400.
    );
    assert_eq!(GuideScroll::Document.distance(170., 585.), 585.);
    assert!(matches!(
        PanelEvent::edit_activation(true),
        Some(PanelEvent::Change)
    ));
    assert!(PanelEvent::edit_activation(false).is_none());
    assert!(PanelEvent::deactivated(false, false).is_none());
    assert!(PanelEvent::deactivated(true, true).is_none());
    assert!(matches!(
        PanelEvent::deactivated(true, false),
        Some(PanelEvent::Closed)
    ));
    assert!(matches!(
        PanelEvent::Closed.after(PanelEvent::edit_activation(true)),
        PanelEvent::Change
    ));
}

/// A window manager puts a new window where it likes: the session centres the panel, once per
/// size, and leaves it alone while keys are held.
#[test]
fn a_panel_its_toolkit_cannot_place_is_placed_when_it_opens_and_when_its_size_changes() {
    let window = |width| NativeWindow {
        id: 7,
        width,
        height: 600,
    };
    let (small, large) = (window(900), window(1100));
    let peer = GuidePeer::default();
    let placed = Rc::new(RefCell::new(Vec::new()));
    let mut controller = Controller::default();
    let mut model = panel("en");
    let mut tick = |open: bool, model: &Panel| {
        let placed = Rc::clone(&placed);
        controller.update(
            open,
            || Some(Box::new(peer.clone()) as Box<dyn PanelSurface>),
            || model.clone(),
            move |window| Box::new(move || placed.borrow_mut().push(window)),
        );
    };
    tick(true, &model);
    assert_eq!(*placed.borrow(), [], "this toolkit places its own panel");
    tick(false, &model);

    peer.window.set(Some(small));
    tick(true, &model);
    peer.events
        .borrow_mut()
        .push_back(PanelEvent::Held(model.bands[0].chord));
    tick(true, &model);
    assert_eq!(*placed.borrow(), [small]);
    peer.window.set(Some(large));
    model.title.push('!');
    tick(true, &model);
    assert_eq!(*placed.borrow(), [small, large]);
    tick(false, &model);
    tick(true, &model);
    assert_eq!(*placed.borrow(), [small, large, large], "it opens anew");
}
