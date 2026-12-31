// SPDX-License-Identifier: GPL-3.0-or-later
//! The foot of a settings page: a line, and under it the help and the button that restores the
//! page.

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::TextRef;

/// Asserts that the foot of `page` keeps `room` px from its top edge to its parts, the line
/// included, and that the parts are as wide as the line. With `one_line`, the button ends where
/// the line ends.
pub fn assert_restore_foot(page: &gtk4::Widget, room: u32, one_line: bool, what: &str) {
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
