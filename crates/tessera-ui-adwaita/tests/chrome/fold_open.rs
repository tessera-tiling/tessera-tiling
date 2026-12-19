// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening a fold shows its body directly under the header and leaves the header where it was,
//! at both widths and in both appearances.

use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{
    en, fold_toggle, looks, new_pages, section_stack, settle_layout, settle_until,
};
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_tables::gtk::GnomeHig;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;

/// The About page's report fold, opened at `width` in the given appearance, keeps its header at
/// the core's minimum row height and puts its body right below it.
pub(crate) fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("fold-open-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    let page = open.page(SectionId::About);
    section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::About.id());
    settle_until("the page to be allocated", || page.width() > 0);
    force_scheme(&open.window, dark);
    let toggle = fold_toggle(&page, &en("ui-section-debug-details"))
        .unwrap_or_else(|| panic!("{style}: the report fold"));
    let card = toggle.parent().expect("the fold card");
    let body = toggle.next_sibling().expect("the fold body");
    let place = |w: &gtk4::Widget| w.compute_bounds(&card).expect("bounds");
    assert!(!body.is_visible(), "{style}: the fold starts closed");
    let before = place(toggle.upcast_ref());
    toggle.emit_clicked();
    settle_until("the body to open", || {
        body.is_visible() && body.height() > 0
    });
    settle_layout();
    let (header, below) = (place(toggle.upcast_ref()), place(&body));
    let label = format!("{style} {width}px dark={dark}");
    // The header is one row high, open or closed: the core's minimum row height.
    let min_row = if style == "adwaita" {
        Libadwaita.metric(Measure::MinRowHeight)
    } else {
        GnomeHig.metric(Measure::MinRowHeight)
    };
    let row = f32::from(u16::try_from(min_row).expect("a row"));
    assert_eq!(
        (header.x(), header.y(), header.width(), header.height()),
        (before.x(), before.y(), before.width(), before.height()),
        "{label}: the header keeps its place and height when the fold opens"
    );
    assert_eq!(header.height(), row, "{label}: the header is one row high");
    assert!(
        (below.y() - (header.y() + header.height())).abs() < 1.0,
        "{label}: the body starts at {} under a header ending at {}",
        below.y(),
        header.y() + header.height()
    );
    drop(open);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_opened_fold_puts_its_body_right_below_an_unmoved_header() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            for width in WIDTHS {
                for dark in [false, true] {
                    check(style, &look, width, dark);
                }
            }
        }
    });
}
