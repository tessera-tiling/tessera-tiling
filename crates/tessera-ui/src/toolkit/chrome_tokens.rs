// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared chrome choices applied by native renderers.

use super::design_values::DesignValues;
use super::names::Color;

impl DesignValues {
    pub const ICED_TITLE_BAR_BACKGROUND: Color = Color::Sidebar;
    pub const ICED_TITLE_BAR_SEPARATOR: u16 = 1;

    pub const fn organization_status_ink(warning: bool) -> Color {
        if warning {
            Color::Warning
        } else {
            Color::SecondaryText
        }
    }

    pub fn tag_font_size(body_pixels: u32, percent: u32) -> f64 {
        f64::from(body_pixels) * f64::from(percent) / 100.0
    }
}

#[cfg(test)]
#[test]
fn chrome_keeps_the_separator_warning_and_tag_body_scale() {
    assert_eq!(DesignValues::ICED_TITLE_BAR_BACKGROUND, Color::Sidebar);
    assert_eq!(DesignValues::ICED_TITLE_BAR_SEPARATOR, 1);
    assert_eq!(DesignValues::organization_status_ink(true), Color::Warning);
    assert_eq!(
        DesignValues::organization_status_ink(false),
        Color::SecondaryText
    );
    assert_eq!(DesignValues::tag_font_size(14, 100), 14.0);
    assert_eq!(DesignValues::tag_font_size(14, 75), 10.5);
}
