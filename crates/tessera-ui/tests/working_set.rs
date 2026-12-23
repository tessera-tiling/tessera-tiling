// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::working_set::Card;

#[test]
fn card_actions_are_distinct() {
    use tessera_ui::working_set::CardEvent;
    assert_ne!(CardEvent::Cancel, CardEvent::Close);
}

#[test]
fn working_set_announces_boundaries_and_only_tenths() {
    assert!(Card::announce(None, 0, 50, false));
    assert!(!Card::announce(Some(1), 2, 50, false));
    assert!(Card::announce(Some(4), 5, 50, false));
    assert!(Card::announce(Some(5), 5, 50, true));
}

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
fn working_set_partial_card_dispatches_retry_or_close_once() {
    use tessera_ui::{hud::HudInput, tray::TrayAction, working_set::CardEvent};
    let card = Card {
        title: "desk".into(),
        placed: 0,
        total: 1,
        lines: vec![],
        action: Some("Retry".into()),
        close: Some("Close".into()),
        speak: true,
    };
    let input = HudInput::default();
    let (tx, rx) = std::sync::mpsc::channel();
    input.bind(std::sync::Arc::new(move |action| tx.send(action).unwrap()));
    for (right, event) in [(false, CardEvent::Retry), (true, CardEvent::Close)] {
        let press = input.arm(&card.tree());
        assert!(press.activate_side(right));
        assert!(!press.activate());
        assert_eq!(rx.try_recv(), Ok(TrayAction::SessionCard(event)));
    }
}
