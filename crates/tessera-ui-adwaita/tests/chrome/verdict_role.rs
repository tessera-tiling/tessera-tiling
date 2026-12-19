// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules tester's success verdict takes the role the core gives it, in the light and in the
//! dark appearance.

use crate::appearance::{HEIGHT, force_scheme};
use crate::support::{find_widget, looks, new_pages, section_stack, settle_until};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

/// The Rules page's success verdict, opened at `width` in the given appearance, carries the
/// success role exactly when the core resolves it.
pub(crate) fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("verdict-role-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    let page = open.page(SectionId::Rules);
    section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::Rules.id());
    settle_until("the page to be allocated", || page.width() > 0);
    force_scheme(&open.window, dark);
    let scheme = if dark {
        DrawnValues::DEFAULT.dark
    } else {
        DrawnValues::DEFAULT.light
    };
    let verdict = find_widget(&page, &|w| w.has_css_class("tessera-verdict"))
        .unwrap_or_else(|| panic!("{style}: the verdict"));
    let core_soft = scheme.verdict_fill(Level::Success) == scheme.accent_soft;
    assert_eq!(
        verdict.has_css_class("tessera-verdict-success"),
        core_soft,
        "{style} {width}px dark={dark}: the verdict carries the role the core resolves for success"
    );
    assert!(
        core_soft,
        "{style} {width}px dark={dark}: the core fills a success accent-soft"
    );
    let (fill, texts) = painted_text_contrast(&verdict);
    let faint: Vec<_> = texts
        .iter()
        .filter(|(_, ratio)| *ratio < tessera_ui::wcag::AA_NORMAL_TEXT_RATIO)
        .collect();
    assert!(
        faint.is_empty(),
        "{style} {width}px dark={dark}: on the verdict fill {fill:?} these texts read under 4.5:1: {faint:?}"
    );
    drop(open);
}

/// The fill the verdict paints (its dominant pixel) and the contrast of each of its texts on it.
fn painted_text_contrast(verdict: &gtk4::Widget) -> ([f64; 3], Vec<(String, f64)>) {
    let bytes = tessera_ui_linux_test_support::gtk::behavior::painted_pixels(verdict);
    let mut counts = std::collections::HashMap::new();
    for px in bytes.as_chunks::<4>().0.iter().filter(|px| px[3] == 255) {
        *counts.entry(*px).or_insert(0_usize) += 1;
    }
    let ([blue, green, red, _], _) = counts
        .into_iter()
        .max_by_key(|&(_, n)| n)
        .expect("the verdict paints an opaque fill");
    let fill = [f64::from(red), f64::from(green), f64::from(blue)];
    let texts: Vec<_> = tessera_ui_linux_test_support::gtk::descendants(verdict)
        .into_iter()
        .filter_map(|w| w.downcast::<gtk4::Label>().ok())
        .filter(|label| label.is_mapped() && !label.text().is_empty())
        .map(|label| {
            let ink = label.color();
            let alpha = f64::from(ink.alpha());
            let over = |c: f32, base: f64| f64::from(c) * 255.0 * alpha + base * (1.0 - alpha);
            let ink = [
                over(ink.red(), fill[0]),
                over(ink.green(), fill[1]),
                over(ink.blue(), fill[2]),
            ];
            (
                format!("{} {:?}", label.text(), label.css_classes()),
                tessera_ui::wcag::contrast_ratio(ink, fill),
            )
        })
        .collect();
    assert!(!texts.is_empty(), "the verdict shows text");
    (fill, texts)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_success_verdict_is_realized_with_the_core_role_in_both_appearances() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            for dark in [false, true] {
                check(style, &look, 1120, dark);
            }
        }
    });
}
