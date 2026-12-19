// SPDX-License-Identifier: GPL-3.0-or-later
//! The page margins and the cards have the same geometry in the light and in the dark
//! libadwaita scheme, at the compact width and at the default one. Each scheme opens
//! its own window; the allocation of every card and boxed list of the page is measured in
//! window coordinates, so only a layout difference (not a colour) can fail it.
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test narrow_width dark_page_margins::`.

use crate::fixture::open_at;
use crate::support::{self, DISPLAY_PROFILES, NoPortal};
use crate::test_env;

use gtk4::prelude::*;
use tessera_ui_adwaita::runtime::start;

const HEIGHT: i32 = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.height() as i32;
const WIDTHS: [i32; 2] = [
    tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width() as i32,
    tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width() as i32,
];
/// The inset of a card from the page edge at the compact width: the prototype's `.page` padding.
const MIN_INSET: i32 = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.page_padding_compact as i32;
/// `(name of the first class that matched, x, y, width, height)` in window coordinates.
type Box4 = (String, i32, i32, i32, i32);

fn cards(window: &gtk4::ApplicationWindow) -> Vec<Box4> {
    let mut found = Vec::new();
    let mut stack = vec![window.clone().upcast::<gtk4::Widget>()];
    while let Some(widget) = stack.pop() {
        let mut child = widget.first_child();
        while let Some(node) = child {
            child = node.next_sibling();
            stack.push(node);
        }
        let class = ["boxed-list", "card"]
            .into_iter()
            .find(|class| widget.has_css_class(class));
        if let (Some(class), true) = (class, widget.is_mapped())
            && let Some(bounds) = widget.compute_bounds(window)
        {
            found.push((
                class.to_owned(),
                bounds.x().round() as i32,
                bounds.y().round() as i32,
                bounds.width().round() as i32,
                bounds.height().round() as i32,
            ));
        }
    }
    found.sort();
    found
}

/// The measured cards of the first page of `scheme_theme` at `width`.
fn measure(name: &str, scheme_theme: &'static str, width: i32) -> Vec<Box4> {
    gtk4::init().expect("GTK display is available");
    let look = tessera_ui_linux_test_support::adwaita::widget_suite_look()
        .expect("libadwaita look is available");
    start(
        &look.adw(),
        tessera_ui::color_scheme::SchemeChoice::System,
        &NoPortal(scheme_theme),
    )
    .expect("libadwaita starts");
    let opened = open_at(&format!("AdwDarkMargins.{name}"), "en", width, HEIGHT);
    support::settle_for(60, std::time::Duration::from_millis(10));
    let cards = cards(&opened.window);
    for card in &cards {
        eprintln!("MEASURE {name} {width} {card:?}");
    }
    opened.window.destroy();
    support::settle();
    cards
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_dark_page_has_the_margins_and_cards_of_the_light_one() {
    if !test_env::require_profile(
        "the_dark_page_has_the_margins_and_cards_of_the_light_one",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("the_dark_page_has_the_margins_and_cards_of_the_light_one") {
        return;
    }
    gtk4::test_synced(|| {
        for width in WIDTHS {
            let light = measure(&format!("Light{width}"), "Greybird", width);
            let dark = measure(&format!("Dark{width}"), "Greybird-dark", width);
            assert!(!light.is_empty(), "{width} px: the light page has cards");
            assert_eq!(light, dark, "{width} px: card geometry, light vs dark");
            for (class, x, _, w, _) in &dark {
                assert!(
                    *x >= MIN_INSET && x + w <= width - MIN_INSET,
                    "{width} px: a dark {class} at x={x} w={w} touches the window edge"
                );
            }
        }
    });
}
