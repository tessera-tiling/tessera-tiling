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
        O::MovedByUser,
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

#[test]
fn working_set_tree_announces_progress_and_only_cancel_while_opening() {
    use tessera_core::{
        model::{ApplicationIdentity, IdentityField, OutputKey},
        saved_session::{
            AppKey, OpenWindow, RestoreOutcome, RestoreRun, SessionEntry, SlotPlacement,
            WindowStateFlags,
        },
    };
    use tessera_ui::{tray::TrayAction, working_set::CardEvent};
    let l = tessera_i18n::Localizer::with_locale("en");
    let entry = |app: &str| SessionEntry {
        app: AppKey {
            field: IdentityField::WmClass,
            value: app.into(),
        },
        output: OutputKey::new("primary"),
        title_pattern: None,
        workspace: None,
        slot: SlotPlacement::Tiled { order: 0 },
        state: WindowStateFlags::default(),
    };
    let mut run = RestoreRun::new(vec![entry("Mail"), entry("Editor")]);
    run.claim(&[OpenWindow {
        id: tessera_core::layout::WindowId::new(1),
        stacking: 0,
        identity: ApplicationIdentity::default().with_wm_class("Mail"),
        title: None,
    }]);
    let first = Card::running(&l, "Desk", &run, false);
    run.confirm(0, RestoreOutcome::Placed);
    let next = Card::running(&l, "Desk", &run, true);
    for (card, count, activity) in [
        (&first, 0, "Moving Mail"),
        (&next, 1, "Opening Editor"),
        (
            &Card::running(&l, "Desk", &run, false),
            1,
            "Checking what is missing",
        ),
    ] {
        let tree = card.tree();
        assert_eq!((card.placed, card.total), (count, 2));
        let speech = tree.root().text.as_ref().unwrap().resolve(&l);
        assert_eq!(
            speech.replace(['\u{2068}', '\u{2069}'], ""),
            format!("Desk — {count} of 2 in place\n{activity}")
        );
        let actions: Vec<_> = tree.nodes().filter_map(|n| n.action.clone()).collect();
        assert_eq!(actions, [TrayAction::SessionCard(CardEvent::Cancel)]);
    }
    assert!(first.presentation(None).root().live.is_some());
    assert!(next.presentation(Some(&first)).root().live.is_none());
}

#[test]
fn working_set_tree_names_each_reason_and_announces_completion() {
    use tessera_core::{
        model::OutputKey,
        saved_session::{RestoreOutcome as O, RestoreReport},
    };
    use tessera_i18n::ids;
    use tessera_ui::{tray::TrayAction, working_set::CardEvent};
    let l = tessera_i18n::Localizer::with_locale("en");
    for (outcome, reason) in [
        (
            O::OutputMissing {
                fallback: Some(OutputKey::new("primary")),
            },
            ids::UI_WORKING_MONITOR,
        ),
        (O::NotRunning, ids::UI_WORKING_CLOSED),
        (O::NotLaunchable, ids::UI_WORKING_MISSING),
        (O::TimedOut, ids::UI_WORKING_TIMEOUT),
        (O::WorkspaceUnsupported, ids::UI_WORKING_WORKSPACE),
        (O::Unmanaged, ids::UI_WORKING_FAILED),
        (
            O::Failed {
                error: "lost".into(),
            },
            ids::UI_WORKING_FAILED,
        ),
        (O::Canceled, ids::UI_WORKING_CANCELED),
        (O::MovedByUser, ids::UI_WORKING_MOVED_BY_USER),
    ] {
        let card = Card::finished(
            &l,
            "Desk",
            &["Mail".into()],
            &RestoreReport {
                outcomes: vec![outcome],
            },
        );
        assert_eq!((card.placed, card.total), (0, 1));
        let tree = card.tree();
        let speech = tree.root().text.as_ref().unwrap().resolve(&l);
        assert!(
            speech.ends_with(&format!("Mail — {}", l.text(reason))),
            "{speech}"
        );
        assert!(tree.root().live.is_some());
        assert!(
            tree.nodes()
                .any(|n| n.action == Some(TrayAction::SessionCard(CardEvent::Retry)))
        );
    }
    let card = Card::finished(
        &l,
        "Desk",
        &["Mail".into(), "Editor".into(), "Chat".into()],
        &RestoreReport {
            outcomes: vec![O::Placed, O::AlreadyPlaced, O::LaunchedAndPlaced],
        },
    );
    let tree = card.tree();
    assert_eq!((card.placed, card.total), (3, 3));
    assert_eq!(card.lines, [l.text(ids::UI_WORKING_DONE)]);
    assert!(
        tree.root()
            .text
            .as_ref()
            .unwrap()
            .resolve(&l)
            .ends_with(&l.text(ids::UI_WORKING_DONE))
    );
    assert_eq!(
        tree.nodes()
            .filter_map(|n| n.action.clone())
            .collect::<Vec<_>>(),
        [TrayAction::SessionCard(CardEvent::Close)]
    );
}

#[test]
fn working_set_progress_bar_tracks_only_windows_in_place() {
    use tessera_ui::toolkit::hud::HudParts;

    for placed in 0..=2 {
        let card = Card {
            title: "Desk".into(),
            placed,
            total: 2,
            lines: vec![],
            action: None,
            close: Some("Close".into()),
            speak: true,
        };
        let tree = card.tree();
        let bar = HudParts::of(&tree)
            .unwrap()
            .thumbnail
            .expect("progress bar");
        let pieces = &bar.miniature.as_ref().unwrap().tiled;
        let width: f64 = pieces.iter().map(|p| p.rect.width).sum();
        let filled: f64 = pieces.iter().filter(|p| p.main).map(|p| p.rect.width).sum();
        assert!(width > 0.0);
        assert!((filled / width - placed as f64 / 2.0).abs() < f64::EPSILON);
        assert_eq!(pieces.len(), if placed == 1 { 2 } else { 1 });
    }
}
