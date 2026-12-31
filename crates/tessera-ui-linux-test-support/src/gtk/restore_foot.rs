// SPDX-License-Identifier: GPL-3.0-or-later
//! The foot of a settings page: a line, and under it the help and the button that restores the
//! page.

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::TextRef;

/// The box of the foot of `page`, the wrapping box in it, and the button that restores the page.
fn foot_of(page: &gtk4::Widget, what: &str) -> (gtk4::Widget, gtk4::Widget, gtk4::Widget) {
    let text = TextRef::new(tessera_i18n::ids::UI_RESTORE_PAGE);
    let text = text.resolve(&Localizer::with_locale("en"));
    let button = super::find_widget(page, &|widget| {
        widget
            .downcast_ref::<gtk4::Button>()
            .is_some_and(|button| super::button_label(button).as_deref() == Some(text.as_str()))
    })
    .unwrap_or_else(|| panic!("{what}: the page has no button that restores it"));
    let parts = button
        .ancestor(gtk4::FlowBox::static_type())
        .expect("the parts of the foot stand in a wrapping box");
    let foot = parts.parent().expect("the foot holds its parts");
    (foot, parts, button)
}

/// Asserts that the foot of `page` keeps `room` px from its top edge to its parts, the line
/// included, and that the parts are as wide as the line. With `one_line`, the button ends where
/// the line ends.
pub fn assert_restore_foot(page: &gtk4::Widget, room: u32, one_line: bool, what: &str) {
    let (foot, parts, button) = foot_of(page, what);
    let bounds = |widget: &gtk4::Widget| widget.compute_bounds(&foot).expect("one window");
    let (edges, inside, button) = (bounds(&foot), bounds(&parts), bounds(&button));
    let above = inside.y() - edges.y();
    assert!(
        (above - room as f32).abs() < 0.5,
        "{what}: the parts stand {above} px under the top of the foot, the core declares {room}"
    );
    assert!(
        (inside.width() - edges.width()).abs() < 0.5,
        "{what}: the parts are {} px wide under a line of {} px",
        inside.width(),
        edges.width()
    );
    if one_line {
        let (end, line) = (button.x() + button.width(), edges.x() + edges.width());
        assert!(
            (end - line).abs() < 0.5,
            "{what}: the button ends at {end} px, the line at {line} px"
        );
    }
}

/// Resizes the compact `window` until the foot of `page` has the exact room of a help `least` px
/// wide, `gap` and the button, then one pixel less, and asserts that the button leaves the line of
/// the help only then.
pub fn assert_restore_foot_limit(
    window: &gtk4::ApplicationWindow,
    page: &gtk4::Widget,
    least: u32,
    gap: u32,
    what: &str,
) {
    let (_, parts, button) = foot_of(page, what);
    let natural = button.measure(gtk4::Orientation::Horizontal, -1).1;
    let fits = i32::try_from(least + gap).expect("a small width") + natural;
    for (room, one_line) in [(fits, true), (fits - 1, false)] {
        let width = window.width() + room - parts.width();
        tessera_ui_gtk_toolkit::preferences::hold_width(window, width);
        super::settle_until("the foot to get its room", || parts.width() == room);
        super::settle_layout();
        let place = |part: Option<gtk4::Widget>| {
            let part = part.expect("the foot holds the help and the button");
            part.compute_bounds(&parts).expect("one window")
        };
        let (help, last) = (place(parts.first_child()), place(parts.last_child()));
        assert_eq!(
            last.y() < help.y() + help.height(),
            one_line,
            "{what}: in {room} px the help is at {help:?} and the button at {last:?}"
        );
    }
}
