// SPDX-License-Identifier: GPL-3.0-or-later
//! The tree of the desktop notification carries everything a library posts: the application
//! name, the body, the symbol of the application; the library never rebuilds them.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::APP_NAME;
use tessera_ui::hud::{HudMessage, hud_text};
use tessera_ui::toolkit::component::Symbol;
use tessera_ui::toolkit::tray::{notification, notification_text};

fn plain(text: &str) -> String {
    text.replace(['\u{2068}', '\u{2069}'], "")
}

#[test]
fn the_card_carries_the_symbol_of_the_application() {
    let tree = notification(HudMessage::LayoutChanged(LayoutId::Grid));
    assert_eq!(tree.root().symbol, Some(Symbol::BrandMark));
}

#[test]
fn the_title_and_the_body_resolve_from_the_tree_alone() {
    let localizer = Localizer::with_locale("en");
    let message = HudMessage::WindowCount(3);
    let tree = notification(message);
    let (title, body) = notification_text(&tree, &localizer).expect("a notification tree");
    assert_eq!(plain(&title), APP_NAME);
    assert_eq!(plain(&body), plain(&hud_text(message, &localizer)));
}

#[test]
fn a_tree_that_is_no_notification_has_no_text_to_post() {
    let tree = tessera_ui::toolkit::tray::tray_menu(&tessera_ui::tray::TrayMenuModel::new(
        true,
        LayoutId::Grid,
        vec![LayoutId::Grid],
    ));
    assert_eq!(
        notification_text(&tree, &Localizer::with_locale("en")),
        None
    );
}
