// SPDX-License-Identifier: GPL-3.0-or-later
//! A slider fills with the accent its window paints a checked switch in, in the light and in the
//! dark appearance; its knob is that accent or the toolkit's neutral knob, never another hue.

use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{find_widget, looks, new_pages, section_stack, settle_until};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

/// The opaque colour `widget` paints most.
fn dominant(widget: &gtk4::Widget) -> [i32; 3] {
    let bytes = tessera_ui_linux_test_support::gtk::behavior::painted_pixels(widget);
    let mut counts = std::collections::HashMap::new();
    for px in bytes.as_chunks::<4>().0.iter().filter(|px| px[3] == 255) {
        *counts.entry(*px).or_insert(0_usize) += 1;
    }
    let ([blue, green, red, _], _) = counts
        .into_iter()
        .max_by_key(|&(_, n)| n)
        .unwrap_or_else(|| panic!("{} paints an opaque fill", widget.css_name()));
    [i32::from(red), i32::from(green), i32::from(blue)]
}

fn near(a: [i32; 3], b: [i32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 2)
}

fn achromatic(c: [i32; 3]) -> bool {
    c.iter().max().unwrap() - c.iter().min().unwrap() <= 8
}

fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("slider-accent-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    force_scheme(&open.window, dark);
    let at = format!("{style} {width}px dark={dark}");
    let show = |section: SectionId| {
        let page = open.page(section);
        section_stack(open.window.upcast_ref()).set_visible_child_name(section.id());
        settle_until("the page to be allocated", || page.width() > 0);
        page
    };
    // The Layouts page holds a checked switch by default: the accent the window paints.
    let layouts = show(SectionId::Layouts);
    let switch = find_widget(&layouts, &|w| {
        w.downcast_ref::<gtk4::Switch>()
            .is_some_and(|s| s.is_active() && s.is_sensitive() && s.is_mapped())
    })
    .unwrap_or_else(|| panic!("{at}: a checked switch on the Layouts page"));
    let accent = dominant(&switch);
    // A slider at the bottom of its range has no fill to look at.
    let slider = |w: &gtk4::Widget| {
        w.downcast_ref::<gtk4::Scale>().is_some_and(|s| {
            s.is_sensitive() && s.is_mapped() && s.value() > s.adjustment().lower()
        })
    };
    let scale = [SectionId::Application, SectionId::Layouts]
        .into_iter()
        .find_map(|section| find_widget(&show(section), &slider))
        .unwrap_or_else(|| panic!("{at}: a slider above the bottom of its range"));
    let part = |name: &str| {
        find_widget(&scale, &|w| w.css_name() == name && w.width() > 0)
            .unwrap_or_else(|| panic!("{at}: the slider's {name}"))
    };
    let fill = dominant(&part("highlight"));
    let knob = dominant(&part("slider"));
    assert!(
        near(fill, accent),
        "{at}: the slider fills with {fill:?}, the checked switch with the accent {accent:?}"
    );
    assert!(
        near(knob, accent) || achromatic(knob),
        "{at}: the slider's knob is {knob:?}, neither the accent {accent:?} nor a neutral knob"
    );
    drop(open);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_slider_fills_with_the_accent_of_its_window_in_both_appearances() {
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
