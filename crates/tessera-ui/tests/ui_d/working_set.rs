// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::working_set::Card;

#[test]
fn working_set_fallback_is_partial_and_success_only_offers_close() {
    use tessera_core::saved_session::{RestoreOutcome as O, RestoreReport};
    let l = tessera_i18n::Localizer::with_locale("en");
    for outcome in [
        O::NotLaunchable,
        O::NotRunning,
        O::TimedOut,
        O::Failed {
            error: "lost".into(),
        },
        O::WorkspaceUnsupported,
        O::Canceled,
        O::OutputMissing { fallback: None },
        O::Placed,
    ] {
        let ok = outcome.is_placed();
        let card = Card::finished(
            &l,
            "desk",
            &["Mail".into()],
            &RestoreReport {
                outcomes: vec![outcome],
            },
        );
        assert_eq!(card.placed, usize::from(ok));
        assert_eq!(card.action.is_some(), !ok);
        assert!(card.close.is_some());
        assert_eq!(card.lines.last().unwrap().contains("Mail"), !ok);
    }
}

#[test]
fn working_set_partial_card_has_named_retry_and_close_buttons() {
    use tessera_ui::{tray::TrayAction, working_set::CardEvent};
    let card = Card {
        title: "desk".into(),
        placed: 0,
        total: 1,
        lines: vec![],
        action: Some("Retry".into()),
        close: Some("Close".into()),
        speak: true,
    };
    let tree = card.tree();
    let buttons: Vec<_> = tree
        .nodes()
        .filter(|node| node.kind == tessera_ui::toolkit::component::NodeKind::Button)
        .collect();
    assert_eq!(buttons.len(), 2);
    assert!(tree.root().action.is_none());
    for (label, event) in [("Retry", CardEvent::Retry), ("Close", CardEvent::Close)] {
        let button = buttons
            .iter()
            .find(|node| node.action == Some(TrayAction::SessionCard(event)))
            .unwrap();
        assert_eq!(button.accessible_name, button.text);
        assert_eq!(
            button
                .text
                .as_ref()
                .unwrap()
                .resolve(&tessera_i18n::Localizer::with_locale("en")),
            label
        );
    }
    assert!(tree.root().live.is_some());
    assert!(
        Card {
            speak: false,
            ..card
        }
        .tree()
        .root()
        .live
        .is_none()
    );
}

#[test]
fn working_set_speaks_only_the_first_and_last_presentation() {
    let mut card = Card {
        title: "Desk".into(),
        placed: 0,
        total: 3,
        lines: vec![],
        action: Some("Cancel".into()),
        close: None,
        speak: true,
    };
    assert!(card.presentation(None).root().live.is_some());
    for placed in 1..=2 {
        let previous = card.clone();
        card.placed = placed;
        assert!(card.presentation(Some(&previous)).root().live.is_none());
    }
    let previous = card.clone();
    card.close = Some("Close".into());
    assert!(card.presentation(Some(&previous)).root().live.is_some());
    assert!(previous.presentation(Some(&card)).root().live.is_some());
}
