// SPDX-License-Identifier: GPL-3.0-or-later
//! The XFCE look in a narrow window: the selector wears its "Section" caption above it, and the
//! title bar names the page and the application like the frame of xfwm4.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use support::{OpenPreferences, find_widget};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_narrow_xfce_selector_has_its_section_caption_above_it() {
    gtk4::test_synced(|| {
        let open = OpenPreferences::builder(Rc::new(PlainLook::xfce()))
            .id("xfceNarrowCaption")
            .size(430, 800)
            .open();
        let root = open.window.upcast_ref::<gtk4::Widget>();
        let shown = || {
            find_widget(root, &|w| w.widget_name() == "compact-section-selector")
                .filter(|w| w.is_mapped() && w.height() > 0)
        };
        support::settle_until("the compact selector", || shown().is_some());
        let selector = shown().expect("settled");
        let caption = find_widget(root, &|w| {
            w.downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text() == "Section")
        })
        .expect("the selector has a caption");
        assert!(
            caption.is_mapped() && caption.height() > 0,
            "the caption is shown"
        );
        let above = caption
            .compute_point(&selector, &gtk4::graphene::Point::zero())
            .expect("same toplevel");
        assert!(above.y() < 0.0, "the caption sits above the selector");
        let title = open.window.title().unwrap_or_default();
        assert!(
            title.ends_with(" — Tessera"),
            "the frame names page and application: {title}"
        );
        // Under xfwm4 the frame is the window manager's ("page — app") and chrome drops our
        // title bar rather than draw a second, client-side one over it. Where GTK still draws
        // the title bar (no xfwm4), its label reads the same frame.
        if let Some(bar) = open
            .window
            .titlebar()
            .and_downcast::<gtk4::HeaderBar>()
            .and_then(|bar| bar.title_widget())
            .and_downcast::<gtk4::Label>()
        {
            assert_eq!(bar.text(), title, "the title bar reads like the frame");
        }
    });
}
