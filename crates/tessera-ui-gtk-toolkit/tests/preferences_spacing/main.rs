// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Spacing page, realized from the core's tree at each swept width.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk-toolkit --test preferences_spacing -- --ignored --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;

use gtk4::prelude::*;
use support::conformance::{Shown, application};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::profile::GtkProfile;
use tessera_ui_test_support::conformance::sweep;

/// The screen picture of the Spacing page keeps its aspect (the prototype draws 402 x 274) at
/// every swept width, not the height of the room the page leaves under it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_spacing_picture_is_no_taller_than_its_aspect() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = application();
        let mut taller = Vec::new();
        let mut seen = 0;
        for page in sweep::<GtkProfile>(tessera_ui::Platform::Linux)
            .filter(|page| page.section == SectionId::Spacing)
        {
            let shown = Shown::at(
                &app,
                &page.tree,
                &DrawnValues::DEFAULT,
                page.viewport,
                page.scheme,
            );
            let picture = shown
                .windows
                .iter()
                .find_map(|window| find(window.upcast_ref(), "spacing-preview"))
                .expect("the Spacing page shows its screen picture");
            seen += 1;
            let (width, height) = (picture.width(), picture.height());
            if width <= 0 || f64::from(height) > f64::from(width) * 0.8 {
                taller.push(format!(
                    "{} px wide window: picture {width}x{height}",
                    page.viewport.size.width
                ));
            }
            shown.windows.iter().for_each(gtk4::Window::destroy);
        }
        assert!(seen > 0, "the sweep holds the Spacing page");
        assert!(taller.is_empty(), "taller than its aspect: {taller:?}");
    });
}

fn find(widget: &gtk4::Widget, class: &str) -> Option<gtk4::Widget> {
    if widget.has_css_class(class) {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        if let Some(found) = find(&current, class) {
            return Some(found);
        }
        child = current.next_sibling();
    }
    None
}
