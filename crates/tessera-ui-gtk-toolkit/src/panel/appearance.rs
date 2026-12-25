// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspect the guide's GTK children, including rows below the viewport.
use super::*;

fn ink(widget: &gtk::Widget) -> [u8; 3] {
    let color = widget.color();
    [color.red(), color.green(), color.blue()].map(|c| (c * 255.).round() as u8)
}

#[test]
#[ignore = "live session: needs a GTK display"]
fn the_guide_distinguishes_actions_and_aligns_their_labels() {
    if !crate::preferences::display_available(
        "the_guide_distinguishes_actions_and_aligns_their_labels",
    ) {
        return;
    }
    gtk::init().unwrap();
    let app = gtk::Application::new(None::<&str>, gtk::gio::ApplicationFlags::NON_UNIQUE);
    app.register(gtk::gio::Cancellable::NONE).unwrap();
    let l = tessera_i18n::Localizer::with_locale("en");
    let mut panel = Panel::build(
        &tessera_ui::PreferencesModel::new(&l),
        &l,
        2,
        3,
        "tall",
        [10, 132, 255],
    );
    let card = panel
        .bands
        .iter()
        .flat_map(|b| &b.cards)
        .find(|c| c.active)
        .unwrap()
        .clone();
    panel.bands.truncate(2);
    for band in &mut panel.bands {
        band.cards.clear();
        band.columns = Default::default();
    }
    panel.bands[0].cards.push(card.clone());
    for (name, keys) in [("Short", vec!["J"]), ("Pair", vec!["K", "L"])] {
        let mut row = card.clone();
        row.keys = keys.into_iter().map(String::from).collect();
        row.label = name.into();
        panel.bands[1].columns[0].push(row);
    }
    let mut guide = Guide::new(&app);
    guide.show(&panel);
    let scene = &guide.shown.as_ref().unwrap().0;
    let scroll = guide
        .window
        .child()
        .and_downcast::<gtk::Overlay>()
        .unwrap()
        .child()
        .and_downcast::<gtk::ScrolledWindow>()
        .unwrap();
    let canvas = scroll
        .child()
        .and_downcast::<gtk::Viewport>()
        .unwrap()
        .child()
        .unwrap();
    canvas.allocate(scene.width, scene.height, -1, None);
    let widgets: Vec<_> = canvas
        .observe_children()
        .into_iter()
        .map(|w| w.unwrap().downcast::<gtk::Widget>().unwrap())
        .collect();
    assert_eq!(widgets.len(), scene.cells.len());
    let index = |text: &str| scene.cells.iter().rposition(|c| c.text == text).unwrap();
    let bounds = |i: usize| widgets[i].compute_bounds(&canvas).unwrap();
    let short = bounds(index("Short"));
    let pair = bounds(index("Pair"));
    assert_eq!(short.x(), pair.x());
    for (key, label) in [("J", short), ("K", pair)] {
        let cap = bounds(index(key));
        assert_eq!(cap.y() + cap.height() / 2., label.y() + label.height() / 2.);
        assert_eq!(scene.cells[index(key)].fill, scene.cells[index("Esc")].fill);
    }
    let first = index(&panel.bands[0].modifiers[0]);
    let held = scene
        .cells
        .iter()
        .position(|c| c.text == scene.cells[first].text && c.y > scene.cells[index(&panel.title)].y)
        .unwrap();
    assert_eq!(scene.cells[held].fill, Some(panel.fill));
    assert_eq!(ink(&widgets[held]), panel.ink);
    let frame = scene
        .cells
        .iter()
        .position(|c| {
            c.text.is_empty() && c.fill == Some(panel.accent) && c.radius > 0 && c.height > 100
        })
        .unwrap();
    assert!(bounds(frame).width() > bounds(frame + 1).width());
    assert_eq!(
        scene
            .cells
            .iter()
            .filter(|c| c.height == 1 && c.width > scene.width / 2 && c.fill.is_some())
            .count(),
        1
    );
    let change = &widgets[index(&panel.change)];
    assert_eq!(change.accessible_role(), gtk::AccessibleRole::Link);
    assert_eq!(ink(change), scene.cells[index(&panel.change)].ink);
    assert_eq!(scene.cells[index(&panel.change)].fill, None);
    change.downcast_ref::<gtk::Button>().unwrap().emit_clicked();
    assert!(matches!(guide.event(), Some(PanelEvent::Change)));
    guide.close();
}
