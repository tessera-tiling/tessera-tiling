// SPDX-License-Identifier: GPL-3.0-or-later
//! The Custom layouts card of Layouts: the JS Studio row is titled and described, its segmented
//! control and its command line fill the card, the Open folder button ends its row (or starts
//! its own line in the compact form), and every
//! row title starts at one inset; in both looks, both widths and both appearances.
use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{find_widget, looks, new_pages, section_stack, settle_until};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

/// The farthest a filling child stops short of the card on each side: the row's own padding.
const ROW_PAD: f32 = 32.0;

fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("custom-card-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    force_scheme(&open.window, dark);
    let at = format!("{style} {width}px dark={dark}");
    let page = open.page(SectionId::Layouts);
    section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::Layouts.id());
    settle_until("the page to be allocated", || page.width() > 0);
    let label = |text: &str| {
        find_widget(&page, &|w| {
            w.downcast_ref::<gtk4::Label>()
                .is_some_and(|l| l.label() == text && l.is_mapped())
        })
        .unwrap_or_else(|| panic!("{at}: the label {text:?} on the Layouts page"))
    };
    // The nearest widget that holds both.
    let common = |a: &gtk4::Widget, b: &gtk4::Widget| {
        let mut up = a.parent();
        while let Some(widget) = up {
            if b.is_ancestor(&widget) {
                return widget;
            }
            up = widget.parent();
        }
        panic!("{at}: {a:?} and {b:?} share no parent")
    };
    let place = |w: &gtk4::Widget| {
        w.compute_bounds(&page)
            .unwrap_or_else(|| panic!("{at}: {w:?} is laid out"))
    };
    let folder = label("Layouts folder");
    let studio = label("JS Studio");
    label("Create, validate, and watch layout scripts from the terminal.");
    let new = label("New");
    let card = place(&common(&folder, &new));
    let (left, right) = (card.x(), card.x() + card.width());
    let fills = |what: &str, w: &gtk4::Widget| {
        let b = place(w);
        assert!(
            b.x() - left <= ROW_PAD && right - (b.x() + b.width()) <= ROW_PAD,
            "{at}: the {what} spans {}..{} px, the card {left}..{right} px",
            b.x(),
            b.x() + b.width()
        );
    };
    fills("segmented control", &common(&new, &label("Watch")));
    fills(
        "command line",
        &common(
            &label("tessera layout new my-layout"),
            &label("Copy command"),
        ),
    );
    // `.row` wraps in the compact form: the control takes its own line from the start.
    let button = label("Open folder")
        .ancestor(gtk4::Button::static_type())
        .unwrap_or_else(|| panic!("{at}: Open folder has a button"));
    let button = place(&button);
    let (folder_x, studio_x) = (place(&folder).x(), place(&studio).x());
    let hint = place(&label(
        "Layout scripts live in this folder and appear under \u{201c}Add layout\u{201d}.",
    ));
    if button.y() >= hint.y() + hint.height() {
        assert!(
            (button.x() - folder_x).abs() <= ROW_PAD,
            "{at}: under its text Open folder starts at {} px, the title at {folder_x} px",
            button.x()
        );
    } else {
        assert!(
            right - (button.x() + button.width()) <= ROW_PAD,
            "{at}: Open folder ends at {} px, the card at {right} px",
            button.x() + button.width()
        );
    }
    assert!(
        (folder_x - studio_x).abs() <= 1.0,
        "{at}: the Layouts folder title starts at {folder_x} px, the JS Studio title at {studio_x} px"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_custom_layouts_card_follows_the_prototype() {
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
