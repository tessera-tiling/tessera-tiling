// SPDX-License-Identifier: GPL-3.0-or-later
//! The window of the shortcuts panel.

use super::*;

fn guide() -> GuideWindow {
    let l = tessera_i18n::Localizer::with_locale("en");
    let model = tessera_ui::PreferencesModel::new(&l);
    let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
    GuideWindow::new(
        window::Id::unique(),
        String::new(),
        panel.scene(&[]),
        HUD_CARD,
    )
}

/// Tab reaches the control of the guide, and only then a press works.
#[test]
fn the_keyboard_reaches_the_control_of_the_guide() {
    let mut g = guide();
    let press = GuideKey::of(&Key::Named(Named::Enter)).unwrap();
    assert_eq!(g.key(press, ()).units(), 0);
    let _ = g.key(GuideKey::of(&Key::Named(Named::Tab)).unwrap(), ());
    assert!(g.focused);
    assert_eq!(g.key(press, ()).units(), 1);
}

/// "The shortcuts panel SHALL be a dialog with a name", with each line whole.
#[test]
fn a_screen_reader_finds_a_dialog_with_the_name_of_each_line() {
    use accesskit::{Action, Role};
    let g = guide();
    let tree = a11y::guide("Shortcuts", &g.canvas, false);
    assert_eq!(tree.focus, a11y::ROOT);
    let (_, root) = &tree.nodes[0];
    assert_eq!(
        (root.role(), root.label()),
        (Role::Dialog, Some("Shortcuts"))
    );
    let lines: Vec<_> = root
        .children()
        .iter()
        .map(|child| {
            let (_, node) = tree
                .nodes
                .iter()
                .find(|(id, _)| id == child)
                .expect("the dialog points to a line in this tree");
            (node.role(), node.label())
        })
        .collect();
    let expected: Vec<_> = g
        .canvas
        .cells
        .iter()
        .filter(|cell| !cell.name.is_empty())
        .map(|cell| {
            let role = if cell.edit { Role::Button } else { Role::Label };
            (role, Some(cell.name.as_str()))
        })
        .collect();
    assert_eq!(lines, expected, "each named line in reading order");
    let pressed: Vec<_> = tree
        .nodes
        .iter()
        .filter(|(id, _)| a11y::guide_press(&g.canvas, *id, Action::Click))
        .map(|(_, node)| node.role())
        .collect();
    assert_eq!(pressed, [Role::Button]);
    let focus = a11y::guide("Shortcuts", &g.canvas, true).focus;
    assert!(a11y::guide_press(&g.canvas, focus, Action::Click));
}

/// The work area of a desktop at 200 % is twice as large as the units of its windows.
#[test]
#[cfg(not(target_os = "macos"))]
fn a_scaled_desktop_holds_the_whole_window() {
    let area = logical(Rect::new(3840, 0, 3840, 2160).unwrap(), 2.);
    assert_eq!(area, Rect::new(1920, 0, 1920, 1080));
}

#[test]
fn a_small_work_area_holds_the_whole_window() {
    let g = guide();
    let dimensions = (g.canvas.width, g.canvas.height);
    let (size, origin) = window_frame(dimensions, Rect::new(1920, 30, 1024, 640), &g.look).unwrap();
    let origin = origin.unwrap();
    assert!(size.width <= 1024. && size.height <= 640.);
    assert!(origin.x >= 1920. && origin.x + size.width <= 2944.);
    assert!(origin.y >= 30. && origin.y + size.height <= 670.);
}

#[test]
fn the_guide_does_not_open_when_the_work_area_has_no_room() {
    let l = tessera_i18n::Localizer::with_locale("en");
    let model = tessera_ui::PreferencesModel::new(&l);
    let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
    let mut state = State::default();
    let _ = apply_guide(
        &mut state,
        Some((panel, Rect::new(0, 0, 8, 8))),
        &Shared::new(),
    );
    if let Some(opened) = &state.guide {
        a11y::adapter::detach(opened.id);
    }
    assert!(
        state.guide.is_none(),
        "the guide would open outside the work area"
    );
}

/// The badge stands whole on the top edge of the guide, which keeps its place; it does not
/// scroll with the guide.
#[test]
fn the_badge_stands_on_the_edge_of_the_guide() {
    use iced::advanced::{layout, renderer::Headless as _, widget::Tree};
    let mut g = guide();
    g.badge = platform::OWN_BADGE.then(window::Id::unique);
    let area = Rect::new(1920, 30, 1024, 640);
    let dimensions = (g.canvas.width, g.canvas.height);
    let (panel, at) = frame(dimensions, area, &g.look).unwrap();
    let (size, window) = window_frame(dimensions, area, &g.look).unwrap();
    let renderer = iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia lays out without a display");
    let mut view = guide_view(&g, ());
    let mut tree = Tree::new(&view);
    let node = view.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(iced::Size::ZERO, size),
    );
    let layout = iced::advanced::Layout::new(&node);
    let mut parts = hud_draw::Parts::default();
    view.as_widget_mut()
        .operate(&mut tree, layout, &renderer, &mut parts);
    let scroll = parts.scroll.expect("the guide scrolls");
    assert_eq!(scroll.size(), panel);
    assert_eq!(
        window.unwrap() + (scroll.position() - iced::Point::ORIGIN),
        at.unwrap()
    );
    let room = room(&g.look);
    if g.badge.is_some() {
        assert_eq!(parts.of(hud_draw::MARK), None, "one badge");
        let mut view: Element<'_, ()> = badge_view(&g);
        let mut tree = Tree::new(&view);
        let limits = layout::Limits::new(iced::Size::ZERO, panel.expand(room));
        let node = view.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let layout = iced::advanced::Layout::new(&node);
        view.as_widget_mut()
            .operate(&mut tree, layout, &renderer, &mut parts);
    }
    let mark = parts.of(hud_draw::MARK).expect("the badge");
    let top = room.top as i32;
    let edge = Rect::new(0, top, panel.width as u32, panel.height as u32).unwrap();
    assert_eq!(Some(mark), HUD_CARD.badge(edge, TextDirection::Ltr));
    assert!(mark.y() >= 0, "the window does not cut it: {mark:?}");
}

#[test]
#[cfg(target_os = "linux")]
fn the_guide_keeps_its_badge_outside_without_a_compositor() {
    let l = tessera_i18n::Localizer::with_locale("en");
    let model = tessera_ui::PreferencesModel::new(&l);
    let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
    let (look, canvas, shaped) = appearance(&panel, false);
    let area = Rect::new(0, 0, 350, 90);
    let (size, origin) = window_frame((canvas.width, canvas.height), area, &look).unwrap();
    let origin = origin.unwrap();
    assert!(origin.y >= 0.0 && origin.y + size.height <= 90.0);
    assert!(shaped);
    let edge = Rect::new(0, look.badge_room() as i32, size.width as u32, 1).unwrap();
    let badge = look.badge(edge, TextDirection::Ltr).unwrap();
    assert!(badge.y() < edge.y() && badge.y() + badge.height() as i32 > edge.y());
    assert_eq!(
        canvas.cells[1].y,
        panel.scene(&[]).cells[1].y,
        "title is not moved under an inside badge"
    );
}

#[test]
fn opening_the_guide_registers_its_dialog_before_paint() {
    let l = tessera_i18n::Localizer::with_locale("en");
    let model = tessera_ui::PreferencesModel::new(&l);
    let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
    let mut state = State::default();
    let _ = apply_guide(&mut state, Some((panel, None)), &Shared::new());
    let guide = state.guide.unwrap();
    let tree = a11y::adapter::initial_tree(guide.id).expect("missing guide accessibility tree");
    a11y::adapter::detach(guide.id);
    let root = &tree.nodes[0].1;
    assert_eq!(root.role(), accesskit::Role::Dialog);
    assert_eq!(root.label(), Some(guide.title.as_str()));
}

/// AT-SPI takes logical places at every scale; the other systems take device pixels.
#[test]
fn a_new_scale_of_the_open_guide_reaches_its_accessibility_tree() {
    let l = tessera_i18n::Localizer::with_locale("en");
    let model = tessera_ui::PreferencesModel::new(&l);
    let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
    let mut state = State::default();
    let shared = Shared::new();
    let _ = apply_guide(&mut state, Some((panel, None)), &shared);
    let id = state.guide.as_ref().unwrap().id;
    let before = a11y::adapter::initial_tree(id).unwrap();
    let _ = super::super::update(&mut state, Message::Rescaled(id, 2.), &shared);
    let after = a11y::adapter::initial_tree(id).unwrap();
    a11y::adapter::detach(id);
    let scale = (!cfg!(target_os = "linux")).then_some(accesskit::Affine::scale(2.));
    assert_eq!(after.nodes[0].1.transform().copied(), scale);
    assert_eq!(after.nodes[1..], before.nodes[1..]);
}

#[test]
fn the_guide_closes_on_focus_loss_only_after_receiving_focus() {
    let mut state = State {
        guide: Some(guide()),
        ..State::default()
    };
    let id = state.guide.as_ref().unwrap().id;
    let shared = Shared::new();
    let _ = super::super::update(&mut state, Message::Blur(id), &shared);
    assert!(state.guide.is_some(), "a new window starts unfocused");
    let _ = super::super::update(&mut state, Message::Focused(id), &shared);
    let _ = super::super::update(&mut state, Message::Blur(id), &shared);
    assert!(
        state.guide.is_none(),
        "a shown guide closes when focus leaves it"
    );
}
