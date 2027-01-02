// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
#[test]
fn integration_band_only_offers_a_change_when_unreachable() {
    let page = NodeId::root(crate::toolkit::id::Surface::Preferences);
    let status = IntegrationStatus {
        kind: crate::IntegrationKind::script(),
        state: IntegrationState::Absent,
        location: "/test".to_owned(),
    };
    let band = offer(&page, &status, false).unwrap();
    assert_eq!(
        band.children.last().unwrap().id,
        action_id(&page, IntegrationAction::Install)
    );
    assert!(offer(&page, &status, true).is_none());
}

#[test]
fn integration_band_explains_absent_old_off_and_waiting() {
    use crate::toolkit::layout::Compact;
    let page = NodeId::root(crate::toolkit::id::Surface::Preferences);
    for (state, detail, button) in [
        (
            IntegrationState::Absent,
            "ui-integration-missing-detail",
            "ui-integration-action-install",
        ),
        (
            IntegrationState::Outdated,
            "ui-integration-old-detail",
            "ui-integration-action-update",
        ),
        (
            IntegrationState::Installed,
            "ui-integration-off-detail",
            "ui-integration-action-enable",
        ),
        (IntegrationState::NextLogin, "", ""),
        (IntegrationState::Waiting, "", ""),
    ] {
        let status = IntegrationStatus {
            kind: crate::IntegrationKind::script(),
            state,
            location: String::new(),
        };
        assert!(offer(&page, &status, true).is_none());
        let band = offer(&page, &status, false).unwrap();
        assert_eq!(band.layout.compact, Compact::Stack);
        assert_eq!(
            band.children[0].children[0].text,
            Some(TextRef::new(status.reason()))
        );
        if button.is_empty() {
            assert_eq!(band.children.len(), 1);
        } else {
            assert_eq!(
                band.children[0].children[1]
                    .text
                    .as_ref()
                    .unwrap()
                    .id
                    .as_str(),
                detail
            );
            assert_eq!(band.children[1].text.as_ref().unwrap().id.as_str(), button);
        }
    }
}

#[test]
fn integration_band_keeps_feedback_below_the_heading_and_retries_only_on_press() {
    use crate::IntegrationOutcome as Outcome;
    use crate::toolkit::component::Level;
    let mut model = crate::view_model::UiModel::for_locale("en").preferences;
    let mut page = TreeNode::new(
        NodeId::root(crate::toolkit::id::Surface::Preferences),
        NodeKind::Group,
    );
    let mut heading = TreeNode::new(page.id.child("head"), NodeKind::Group);
    heading.layout.page_head = true;
    page.children.push(heading);
    let mut change = Change::default();
    change.start();
    feedback_band(&mut page, &model, &change);
    assert_eq!(page.children.len(), 1);
    crate::preferences::capture::missing_integration(&mut model);
    feedback_band(&mut page, &model, &change);
    assert!(!page.children[1].children[1].enabled);
    for (result, level, button) in [
        (
            Err(crate::IntegrationError {
                fault: crate::IntegrationFault::Files,
                detail: "denied".into(),
            }),
            Level::Failure,
            true,
        ),
        (
            Ok(Outcome::NotEnabled("refused".into())),
            Level::Warning,
            true,
        ),
        (Ok(Outcome::AllOff), Level::Warning, true),
        (Ok(Outcome::NextLogin), Level::Info, false),
        (Ok(Outcome::Enabled), Level::Success, true),
    ] {
        if level == Level::Success {
            model.debug.backend = None;
        }
        change.finish(IntegrationAction::Install, &result);
        feedback_band(&mut page, &model, &change);
        assert_eq!(page.children.len(), 2);
        let band = &page.children[1];
        assert_eq!(band.level, level);
        assert_eq!(band.children.len() > 1, button);
        if button {
            assert!(band.children[1].enabled);
        }
    }
}

#[test]
fn a_failed_change_leaves_no_retry_once_the_integration_answers_or_waits_for_the_login() {
    let mut model = crate::view_model::UiModel::for_locale("en").preferences;
    crate::preferences::capture::missing_integration(&mut model);
    let bands = |model: &crate::preferences::PreferencesModel| {
        let mut page = TreeNode::new(
            NodeId::root(crate::toolkit::id::Surface::Preferences),
            NodeKind::Group,
        );
        let mut change = Change::default();
        change.finish(
            IntegrationAction::Install,
            &Ok(crate::IntegrationOutcome::NotEnabled("late".into())),
        );
        feedback_band(&mut page, model, &change);
        page.children.len()
    };
    assert_eq!(bands(&model), 1);
    for state in [IntegrationState::Connected, IntegrationState::NextLogin] {
        let status = IntegrationStatus {
            state,
            ..model.debug.integration.as_ref().unwrap().status().clone()
        };
        model.debug.integration = Some(crate::IntegrationHandle::with_status(
            std::sync::Arc::new(crate::integration::wire::Detached {
                status: status.clone(),
            }),
            status,
        ));
        assert_eq!(bands(&model), 0);
    }
}
