// SPDX-License-Identifier: GPL-3.0-or-later
//! What a retained GTK banner draws: its one leading image and its label.

use gtk4::prelude::*;

/// Read the one leading image and the label from the retained GTK banner.
pub fn notice_parts(
    band: gtk4::Widget,
    level: tessera_ui::toolkit::component::Level,
) -> ((gtk4::Widget, gtk4::DrawingArea), String) {
    use tessera_ui::toolkit::component::Level;
    use tessera_ui_tables::gtk::FAILURE_CLASS;
    let class = match level {
        Level::Info => "tessera-banner-info",
        Level::Warning => "tessera-banner-warning",
        Level::Failure => FAILURE_CLASS,
        Level::Success => "tessera-banner-success",
    };
    for role in [
        "tessera-banner-info",
        "tessera-banner-warning",
        FAILURE_CLASS,
        "tessera-banner-success",
    ] {
        assert_eq!(
            band.has_css_class(role),
            role == class,
            "{role} at {level:?}"
        );
    }
    assert_eq!(
        band.has_css_class("tessera-status-line"),
        matches!(level, Level::Info | Level::Success)
    );
    let mut icons = std::iter::successors(band.first_child(), |child| child.next_sibling())
        .filter(|child| child.has_css_class("tessera-notice-icon"));
    let image = icons
        .next()
        .expect("leading glyph")
        .downcast::<gtk4::DrawingArea>()
        .expect("neutral symbol");
    assert!(icons.next().is_none());
    assert!(image.content_width() > 0 && image.content_height() > 0);
    let name = super::accessible_property_text(&band, gtk4::AccessibleProperty::Label)
        .expect("notice label");
    ((band, image), name)
}
