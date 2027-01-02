// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::{
    component::{Level, NodeKind, TextRef, TreeNode},
    drawn::DrawnValues,
    factory::{Position, ResolvedNode, ToolkitFactory},
    id::{NodeId, Surface},
    layout::Rect,
    peers::Peer,
};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

use crate::gtk::{badge_contrast, descendants, pump_for};

pub(super) fn check_under_control(sample: &gtk4::ApplicationWindow, app: &gtk4::Application) {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut factory = GtkFactory::new(app, localizer.clone(), Rc::new(|_| {}));
    let id = NodeId::root(Surface::Preferences).child("under-control-rejection");
    let node = TreeNode::new(id.clone(), NodeKind::Note)
        .with_level(Level::Failure)
        .with_text(TextRef::verbatim("This value is not available"));
    let resolved = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 320,
            height: 32,
        }),
        &localizer,
        Rc::new(DrawnValues::DEFAULT),
    );
    factory.note(&resolved).update(&resolved);
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    column.append(&gtk4::Entry::new());
    column.append(&factory.native(&id).expect("native under-control caption"));
    sample.set_child(Some(&column));
    pump_for(Duration::from_millis(300));
    check_notice_captions(sample, column.upcast_ref(), "under-control rejection");
}

pub(super) fn check_notice_captions(
    window: &gtk4::ApplicationWindow,
    strip: &gtk4::Widget,
    what: &str,
) {
    let root = window.upcast_ref();
    let mut found = false;
    for label in descendants(strip)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
    {
        if label.is_mapped() && label.width() > 0 && !label.text().is_empty() {
            found = true;
            let pair = badge_contrast::painted_pill_colors(root, &label);
            let contrast = pair.ratio();
            assert!(
                contrast >= 4.5,
                "{what}: {:?} reads at {contrast:.2}:1, {pair:?}, {:?}",
                label.text(),
                window.css_classes()
            );
        }
    }
    assert!(found, "{what}: no visible notice caption");
}
