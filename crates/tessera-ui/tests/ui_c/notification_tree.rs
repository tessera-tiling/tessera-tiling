// SPDX-License-Identifier: GPL-3.0-or-later
//! The tree of the desktop notification carries everything a library posts: the application
//! name, the body, the symbol of the application; the library never rebuilds them.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::APP_NAME;
use tessera_ui::hud::{HudMessage, hud_text};
use tessera_ui::toolkit::component::Level;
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

#[test]
fn notice_buttons_are_ordered_and_only_the_first_is_on_the_card() {
    use tessera_ui::{
        hud::{Hud, HudNotice, NoticeAction},
        toolkit::{
            component::TextRef,
            tray::{notification_actions, notification_of},
        },
        tray::TrayAction::*,
    };
    let en = Localizer::with_locale("en");
    let plain = HudNotice::told(Level::Info, "Done");
    let button = |label: &str, action| NoticeAction {
        label: TextRef::verbatim(label),
        action,
    };
    for count in 0..=2 {
        let notice = if count == 0 {
            plain.clone()
        } else {
            plain.clone().with_actions(
                button("Open", OpenPreferences),
                (count == 2).then(|| button("Copy", CopyReport)),
                &en,
            )
        };
        let tree = notification_of("App", &notice);
        assert_eq!(
            notification_text(&tree, &en),
            Some(("App".into(), "Done".into()))
        );
        assert_eq!(
            notification_actions(&tree, &en),
            [
                ("Open".to_string(), OpenPreferences),
                ("Copy".to_string(), CopyReport)
            ][..count]
        );
        let card = Hud::tree(&notice);
        assert_eq!(
            card.nodes()
                .filter_map(|node| node.action.clone())
                .collect::<Vec<_>>(),
            [OpenPreferences, CopyReport][..count]
        );
        if count == 0 {
            assert_eq!(tree.root().children.len(), 1);
        }
    }
}

/// Without buttons only the text can name the page or the entry of the tray; what has no place of
/// its own to name adds nothing.
#[test]
fn a_notification_without_buttons_says_where_to_find_them() {
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::toolkit::tray::{notification_of, notification_text_without_buttons};
    use tessera_ui::{
        hud::{HudNotice, NoticeAction},
        toolkit::component::TextRef,
        tray::TrayAction::*,
    };
    let en = Localizer::with_locale("en");
    for (action, place) in [
        (OpenPage(SectionId::About), Some(HudMessage::SeeDiagnostics)),
        (ArrangeAgain, Some(HudMessage::ArrangeTray)),
        (CopyReport, None),
    ] {
        let button = NoticeAction {
            label: TextRef::verbatim("Press"),
            action,
        };
        let notice = HudNotice::told(Level::Info, "Done").with_actions(button, None, &en);
        let tree = notification_of("App", &notice);
        let (title, body) = notification_text_without_buttons(&tree, &en).unwrap();
        let place = place.map_or_else(String::new, |place| {
            format!("\n{}", plain(&hud_text(place, &en)))
        });
        assert_eq!(
            (title.as_str(), plain(&body)),
            ("App", format!("Done{place}"))
        );
    }
}

#[test]
fn problem_notice_opens_about() {
    use tessera_ui::preferences::{
        PreferencesModel,
        navigation::SectionId,
        problems::{Problem, notice},
    };
    let l = tessera_i18n::Localizer::with_locale("en");
    let model = PreferencesModel::new(&l);
    let problem = notice(&model, &[Problem::Save], false, false, false, true, &l);
    let (button, second) = problem.actions.unwrap();
    assert!(second.is_none());
    assert_eq!(
        button.action,
        tessera_ui::tray::TrayAction::OpenPage(SectionId::About)
    );
    assert_eq!(button.label.resolve(&l), "View issues");
}
