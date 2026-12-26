// SPDX-License-Identifier: GPL-3.0-or-later
//! The sidebar's search bar is painted with the theme's light sidebar colour in the light
//! scheme, not as a dark block; measured on the painted pixels of the field.

use crate::support;

use gtk4::prelude::*;
use tessera_ui::wcag::relative_luminance;
use tessera_ui_adwaita::platform::color_scheme::ColorScheme;

use crate::support::session::{apply_and_check, style_session};
use crate::support::{settle_for, wait_until};

fn find(widget: &gtk4::Widget, found: &impl Fn(&gtk4::Widget) -> bool) -> Option<gtk4::Widget> {
    if found(widget) {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(hit) = find(&current, found) {
            return Some(hit);
        }
        child = current.next_sibling();
    }
    None
}

#[test]
#[ignore = "needs x11-bare: the search bar is painted on a GTK display"]
fn the_search_bar_is_light_in_the_light_scheme() {
    if !support::require_adwaita_display("the_search_bar_is_light_in_the_light_scheme") {
        return;
    }

    crate::support::synced(|| {
        let (adw, look, app) = style_session("AdwSearchLight", "Bar");
        apply_and_check(&adw, "Greybird", ColorScheme::Light);
        let window = support::open_preferences(&app, look).open();
        window.set_default_size(1000, 600);
        assert!(wait_until(|| window.is_mapped() && window.width() > 0));
        settle_for(20, std::time::Duration::from_millis(10));

        let entry = find(window.upcast_ref(), &|w| {
            w.widget_name() == "navigation-search"
        })
        .expect("the sidebar has the search field");
        let bar = std::iter::successors(entry.parent(), gtk4::Widget::parent)
            .find(|w| w.has_css_class("tessera-search-bar"))
            .expect("the search field sits in a search bar");
        let origin = bar
            .compute_point(&window, &gtk4::graphene::Point::zero())
            .expect("the bar is inside the window");

        let bytes = support::painted_pixels(window.upcast_ref());
        let frame = support::window_frame(&window).bounds;
        let stride = frame.width() as usize * 4;
        let luminance_at = |x: f32, y: f32| {
            let (x, y) = (x as usize, y as usize);
            let px = &bytes[y * stride + x * 4..][..4];
            let a = f64::from(px[3]).max(1.0);
            let un = |c: u8| (f64::from(c) * 255.0 / a).min(255.0);
            relative_luminance([un(px[2]), un(px[1]), un(px[0])])
        };
        // The field's lower edge, below the text: the surface the reader types on.
        let (x, y) = (
            origin.x() - frame.x() + bar.width() as f32 / 2.0,
            origin.y() - frame.y() + bar.height() as f32 - 4.0,
        );
        let luminance = luminance_at(x, y);
        assert!(
            luminance > 0.5,
            "the search field is dark (luminance {luminance:.3}) in the light scheme"
        );
        window.close();
    });
}
