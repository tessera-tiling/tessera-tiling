// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral model of the opt-in integration (whatever the application supplies): its states, the
//! consent that must precede every change, the work off the UI thread and the mapped
//! errors and outcomes.

use std::sync::atomic::Ordering;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::integration::{
    ANCHOR_INSTALL, ANCHOR_REMOVE, consent_prompt, error_text, outcome_text, present,
};
use tessera_ui::preferences::pages::integration;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::{
    FlowRefusal, IntegrationAction, IntegrationError, IntegrationFault, IntegrationFlow,
    IntegrationHandle, IntegrationKind, IntegrationOutcome, IntegrationState, IntegrationStatus,
};
use tessera_ui_test_support::test_support::FakeIntegration as Recorder;

#[test]
fn the_action_of_a_node_is_the_action_its_id_names() {
    let parent = NodeId::root(Surface::Preferences).child("content");

    for action in [IntegrationAction::Install, IntegrationAction::Remove] {
        let node = integration::action_id(&parent, action);
        assert_eq!(
            integration::action_of(&parent, &node),
            Some(action),
            "the id of the button names the action it asks for"
        );
    }

    let foreign = [
        parent.child("something"),
        integration::group_id(&parent),
        integration::group_id(&parent).child("title"),
        integration::group_id(&parent).child("action"),
        integration::group_id(&parent).keyed("action", "other"),
    ];
    for node in foreign {
        assert_eq!(
            integration::action_of(&parent, &node),
            None,
            "no button of the group: {node}"
        );
    }
}

fn wait_for(job: &tessera_ui::IntegrationJob) -> Result<IntegrationOutcome, IntegrationError> {
    job.wait(Duration::from_secs(5))
        .expect("the worker never answered")
}

#[test]
fn error_text_words_every_integration_fault_without_unresolved_arguments() {
    let localizer = Localizer::with_locale("en");
    for fault in [
        IntegrationFault::DataDirectoryUnknown,
        IntegrationFault::Files,
        IntegrationFault::Interrupted,
    ] {
        let error = IntegrationError {
            fault,
            detail: "distinctive detail".to_owned(),
        };
        let rendered = error_text(&error, &localizer);
        assert!(
            !rendered.contains(fault.message_id().as_str()),
            "{fault:?}: {rendered}"
        );
        assert!(!rendered.contains("$detail"), "{fault:?}: {rendered}");
        assert!(!rendered.contains("{ $detail }"), "{fault:?}: {rendered}");
        if fault == IntegrationFault::Files {
            assert!(rendered.contains("distinctive detail"), "{rendered}");
        }
    }
}

#[test]
fn each_state_offers_only_the_changes_that_make_sense() {
    use IntegrationAction::{Install, Remove};
    assert_eq!(IntegrationState::Absent.actions(), &[Install]);
    assert_eq!(IntegrationState::Installed.actions(), &[Remove]);
    assert_eq!(IntegrationState::Connected.actions(), &[Remove]);
    assert_eq!(IntegrationState::Outdated.actions(), &[Install, Remove]);
    assert_eq!(
        IntegrationState::Unreadable("denied".to_owned()).actions(),
        &[Install, Remove]
    );
}

#[test]
fn nothing_can_be_confirmed_before_the_person_was_asked() {
    let mut flow = IntegrationFlow::default();
    assert!(
        flow.confirm().is_none(),
        "a confirmation with no open prompt must not exist"
    );
    assert!(!flow.is_running());
}

#[test]
fn a_request_only_opens_the_prompt_and_declining_changes_nothing() {
    let provider = Recorder::new(IntegrationState::Absent);
    let handle = IntegrationHandle::new(provider.clone());
    let mut flow = IntegrationFlow::default();

    flow.request(IntegrationAction::Install, &handle.status().state)
        .expect("install is offered when absent");
    assert_eq!(flow.asking(), Some(IntegrationAction::Install));
    assert!(!flow.is_running(), "asking is not running");

    flow.cancel();
    assert_eq!(flow.asking(), None);
    assert!(
        flow.confirm().is_none(),
        "a declined prompt cannot be confirmed"
    );
    assert_eq!(provider.applied.load(Ordering::SeqCst), 0);
    assert_eq!(handle.refresh().state, IntegrationState::Absent);
}

#[test]
fn a_confirmed_change_runs_once_off_the_caller_and_the_state_is_reread() {
    let provider = Recorder::new(IntegrationState::Absent);
    let handle = IntegrationHandle::new(provider.clone());
    let mut flow = IntegrationFlow::default();

    flow.request(IntegrationAction::Install, &IntegrationState::Absent)
        .unwrap();
    let confirmed = flow.confirm().expect("the prompt was open");
    assert_eq!(confirmed.action(), IntegrationAction::Install);
    assert!(flow.is_running());

    let result = wait_for(&handle.spawn(confirmed));
    flow.finish();

    assert_eq!(
        result,
        Ok(IntegrationOutcome::Installed {
            enable_failure: None
        })
    );
    assert_eq!(provider.applied.load(Ordering::SeqCst), 1);
    assert!(!flow.is_running());
    assert_eq!(
        handle.refresh().state,
        IntegrationState::Installed,
        "the state is read again from the provider, not kept from the model"
    );
    assert_eq!(
        handle.status().state,
        IntegrationState::Absent,
        "the model's own copy is the state when it was built"
    );
}

#[test]
fn a_second_request_waits_while_one_is_open_or_running_and_a_change_not_offered_is_refused() {
    let mut flow = IntegrationFlow::default();
    assert_eq!(
        flow.request(IntegrationAction::Remove, &IntegrationState::Absent),
        Err(FlowRefusal::NotOffered),
        "nothing to remove when absent"
    );
    flow.request(IntegrationAction::Install, &IntegrationState::Absent)
        .unwrap();
    assert_eq!(
        flow.request(IntegrationAction::Install, &IntegrationState::Absent),
        Err(FlowRefusal::Busy)
    );
    let _confirmed = flow.confirm().unwrap();
    assert_eq!(
        flow.request(IntegrationAction::Install, &IntegrationState::Absent),
        Err(FlowRefusal::Busy),
        "a running change blocks the next"
    );
    assert!(
        flow.confirm().is_none(),
        "one prompt yields one confirmation"
    );
}

#[test]
fn a_failed_change_reports_the_mapped_error_and_frees_the_flow() {
    let provider = Recorder::new(IntegrationState::Absent);
    *provider.fail.lock().unwrap() = Some(IntegrationError {
        fault: IntegrationFault::Files,
        detail: "permission denied".to_owned(),
    });
    let handle = IntegrationHandle::new(provider);
    let mut flow = IntegrationFlow::default();
    flow.request(IntegrationAction::Install, &IntegrationState::Absent)
        .unwrap();
    let result = wait_for(&handle.spawn(flow.confirm().unwrap()));
    flow.finish();

    let error = result.expect_err("the provider failed");
    let en = Localizer::with_locale("en");
    let text = error_text(&error, &en);
    assert!(text.contains("permission denied"), "{text}");
    assert!(
        flow.request(IntegrationAction::Install, &IntegrationState::Absent)
            .is_ok()
    );
}

#[test]
fn the_install_outcome_tells_the_person_to_log_out_and_back_in() {
    let en = Localizer::with_locale("en");
    let installed = outcome_text(
        &IntegrationOutcome::Installed {
            enable_failure: None,
        },
        &en,
    );
    assert!(installed.contains("Log out and back in"), "{installed}");
    let pt = Localizer::with_locale("pt-BR");
    let installed = outcome_text(
        &IntegrationOutcome::Installed {
            enable_failure: None,
        },
        &pt,
    );
    assert!(installed.contains("Saia e entre de novo"), "{installed}");
}

#[test]
fn the_row_names_the_state_and_offers_its_actions_with_stable_anchors() {
    let en = Localizer::with_locale("en");
    let status = |state| IntegrationStatus {
        kind: IntegrationKind::new(
            tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
            tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
            tessera_i18n::ids::UI_SECTION_INTEGRATION,
        ),
        state,
        location: "/x".to_owned(),
    };

    let absent = present(&status(IntegrationState::Absent), &en);
    assert_eq!(absent.title, "GNOME Shell extension");
    assert_eq!(absent.state, "Not installed.");
    assert_eq!(absent.actions.len(), 1);
    assert_eq!(absent.actions[0].anchor, ANCHOR_INSTALL);
    assert_eq!(absent.actions[0].label, "Install extension…");

    let outdated = present(&status(IntegrationState::Outdated), &en);
    assert_eq!(outdated.actions[0].label, "Update extension…");
    assert_eq!(outdated.actions[1].anchor, ANCHOR_REMOVE);

    let installed = present(&status(IntegrationState::Installed), &en);
    assert!(
        installed.state.contains("Log out and back in"),
        "{}",
        installed.state
    );

    let unreadable = present(
        &status(IntegrationState::Unreadable("EACCES".to_owned())),
        &en,
    );
    assert!(unreadable.state.contains("EACCES"), "{}", unreadable.state);
}

#[test]
fn the_consent_prompt_names_where_the_files_go() {
    let en = Localizer::with_locale("en");
    let status = IntegrationStatus {
        kind: IntegrationKind::new(
            tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
            tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
            tessera_i18n::ids::UI_SECTION_INTEGRATION,
        ),
        state: IntegrationState::Absent,
        location: "/home/me/.local/share/gnome-shell/extensions/tessera".to_owned(),
    };
    let install = consent_prompt(IntegrationAction::Install, &status, &en);
    assert!(
        install.body.contains("/home/me/.local/share"),
        "{}",
        install.body
    );
    assert_eq!(install.confirm, "Install");
    assert_eq!(install.cancel, "Cancel");
    let remove = consent_prompt(IntegrationAction::Remove, &status, &en);
    assert!(remove.body.contains("delete"), "{}", remove.body);
    assert_eq!(remove.confirm, "Remove");
}

#[test]
fn the_core_labels_any_integration_by_the_ids_its_kind_carries() {
    let en = Localizer::with_locale("en");
    let kind = IntegrationKind::new(
        tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
        tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
        tessera_i18n::ids::UI_SECTION_INTEGRATION,
    );
    assert_eq!(
        kind.title_id(),
        tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE
    );
    assert_eq!(
        kind.group_title_id(),
        tessera_i18n::ids::UI_SECTION_INTEGRATION
    );
    let other = IntegrationKind::new(
        tessera_i18n::ids::UI_TAB_ABOUT_DIAGNOSTICS,
        tessera_i18n::ids::UI_TAB_ABOUT_DIAGNOSTICS,
        tessera_i18n::ids::UI_SECTION_INTEGRATION,
    );
    let row = present(
        &IntegrationStatus {
            kind: other,
            state: IntegrationState::Absent,
            location: "/x".to_owned(),
        },
        &en,
    );
    assert_eq!(
        row.title,
        tessera_i18n::ids::UI_TAB_ABOUT_DIAGNOSTICS.text(&en)
    );
}
