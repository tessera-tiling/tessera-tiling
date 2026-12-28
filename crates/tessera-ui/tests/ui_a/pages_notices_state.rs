// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the window notices: the saved toast, the failure toast, the failure
//! band with its retry, and what the reader hears after a retry. The library keeps no rule of
//! its own: it reads the toast and the band here and runs the timer for `lifetime`.

use std::fmt::Write as _;
use std::time::Duration;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::notices::state::{NoticesRequest, NoticesState};
use tessera_ui::preferences::pages::notices::{
    TOAST_ACTION_LIFETIME, TOAST_LIFETIME, lifetime, toast,
};
use tessera_ui::preferences::{
    ChangeFailure, PreferencesChange, RuleSource, SessionTerms, ShortcutAction,
};
use tessera_ui::toolkit::component::{Level, TextArg, TextRef, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn content() -> NodeId {
    window().child("content")
}

fn action() -> NodeId {
    content().keyed("banner", "save-failed").child("action")
}

fn state() -> NoticesState {
    NoticesState::new(window(), content(), true, true)
}

fn tiling(on: bool) -> PreferencesChange {
    PreferencesChange::SetTilingEnabled(on)
}

fn hud() -> PreferencesChange {
    PreferencesChange::SetHudDuration(3000)
}

fn panes() -> PreferencesChange {
    PreferencesChange::SetMainPaneCount(2)
}

fn rule() -> PreferencesChange {
    PreferencesChange::SetRuleEnabled {
        source: RuleSource::Floating { index: 0 },
        enabled: true,
    }
}

fn saved(notices: &mut NoticesState, change: &PreferencesChange) {
    notices.record(change, &Ok(()), SessionTerms::default());
}

fn fail(notices: &mut NoticesState, change: &PreferencesChange, failure: ChangeFailure) {
    notices.record(change, &Err(failure), SessionTerms::default());
}

/// The session kept these edits and only the write failed.
fn blocked_settings() -> tessera_ui::preferences::PreferencesModel {
    let mut model = tessera_ui::preferences::PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.hud.duration_ms = 3000;
    model.main_pane_count = 2;
    model.debug.last_write_failure = Some("disk full".into());
    model
}

fn fail_kept_hud(notices: &mut NoticesState) {
    fail(notices, &hud(), not_saved("disk full"));
    let model = blocked_settings();
    notices.follow(&model, &model);
}

fn not_saved(message: &str) -> ChangeFailure {
    ChangeFailure::NotSaved {
        message: message.to_owned(),
        detail: "EACCES".to_owned(),
    }
}

fn id_of(text: Option<&TextRef>) -> Option<&str> {
    text.map(|text| text.id.as_str())
}

fn toast_id(notices: &NoticesState) -> Option<String> {
    notices.toast().map(|toast| toast.id.to_string())
}

fn toast_text(notices: &NoticesState) -> Option<String> {
    notices
        .toast()
        .and_then(|toast| toast.text.map(|text| text.id))
}

fn band_lines(notices: &NoticesState) -> Vec<String> {
    notices.band().map_or_else(Vec::new, |band| {
        band.children[0]
            .children
            .iter()
            .filter_map(|line| line.text.as_ref().map(|text| text.id.clone()))
            .collect()
    })
}

fn band_action(notices: &NoticesState) -> Option<String> {
    notices
        .band()?
        .children
        .into_iter()
        .find(|child| child.id == action())?
        .text
        .map(|text| text.id)
}

#[test]
fn a_saved_preference_floats_the_saved_toast_for_the_tiling_switch_in_both_states() {
    let mut notices = state();
    assert!(notices.toast().is_none() && notices.band().is_none());

    saved(&mut notices, &tiling(true));
    assert_eq!(toast_text(&notices).as_deref(), Some("ui-toast-tiling-on"));
    let first = toast_id(&notices);

    saved(&mut notices, &tiling(false));
    assert_eq!(toast_text(&notices).as_deref(), Some("ui-toast-tiling-off"));
    assert_ne!(toast_id(&notices), first);

    saved(&mut notices, &hud());
    assert_eq!(
        toast_text(&notices).as_deref(),
        Some("ui-feedback-retry-saved")
    );
    assert_eq!(notices.toast().unwrap().level, Level::Info);
    assert!(notices.band().is_none());
}

#[test]
fn a_window_without_the_saved_toast_floats_nothing_for_a_saved_preference() {
    let mut notices = NoticesState::new(window(), content(), false, true);
    saved(&mut notices, &tiling(true));
    saved(&mut notices, &hud());
    assert!(notices.toast().is_none());
}

#[test]
fn a_toast_replaces_changed_text_even_when_its_id_is_unchanged() {
    use tessera_ui::toolkit::peers::ToastChange;
    let first = Some((24, "Moved"));
    let revised = Some((24, "Moved to the left"));
    assert_eq!(ToastChange::between(None, first), ToastChange::Show);
    assert_eq!(ToastChange::between(first, revised), ToastChange::Show);
    assert_eq!(ToastChange::between(revised, revised), ToastChange::Keep);
    assert_eq!(
        ToastChange::between(revised, Some((25, "Moved to the left"))),
        ToastChange::Show
    );
    assert_eq!(ToastChange::between(revised, None), ToastChange::Dismiss);
    assert_eq!(
        ToastChange::between::<i32, &str>(None, None),
        ToastChange::Keep
    );
}

#[test]
fn narrow_toast_reserves_its_full_height_without_changing_wide_page_flow() {
    use tessera_ui::toolkit::peers::ToastWidth;
    let narrow = ToastWidth::new(true, 72);
    let wide = ToastWidth::new(false, 72);
    assert_eq!(narrow.room(320), 292);
    assert_eq!(wide.room(1000), 720);
    assert_eq!(narrow.reserved_height(|| 57), 57);
    assert_eq!(
        wide.reserved_height(|| panic!("wide notices do not measure a strip")),
        0
    );
}

#[test]
fn toast_priority_bounds_and_contrast_do_not_depend_on_the_native_widget() {
    use tessera_ui::toolkit::component::NodeKind;
    use tessera_ui::toolkit::peers::{
        ToastScheme, iced_toast_frames, toast_is_high_priority, toast_outline,
    };
    assert!(!toast_is_high_priority(false, false));
    assert!(toast_is_high_priority(true, false));
    assert!(toast_is_high_priority(false, true));
    assert_eq!(
        iced_toast_frames((640, 500), false),
        ((0, 448, 640, 48), None)
    );
    assert_eq!(
        iced_toast_frames((640, 500), true),
        ((0, 448, 520, 48), Some((524, 454, 112, 40)))
    );
    assert_eq!(ToastScheme::for_bar(NodeKind::Toast), ToastScheme::System);
    assert_eq!(ToastScheme::for_bar(NodeKind::Banner), ToastScheme::Window);
    assert_eq!(toast_outline(false), 0);
    assert_eq!(toast_outline(true), 1);
}

#[test]
fn a_command_that_writes_nothing_floats_nothing() {
    let mut notices = state();
    saved(&mut notices, &PreferencesChange::OpenCustomLayoutsFolder);
    assert!(notices.toast().is_none());
}

/// A move of a window has its own toast on the page: the window does not also say "Saved.",
/// which would stand over it.
#[test]
fn a_window_move_does_not_float_the_saved_toast() {
    let mut notices = state();
    saved(
        &mut notices,
        &PreferencesChange::MoveWindowToArea {
            window: tessera_core::layout::WindowId::new(1),
            area: 1,
        },
    );
    saved(
        &mut notices,
        &PreferencesChange::MoveWindowToMonitor {
            window: tessera_core::layout::WindowId::new(1),
            output: 1,
        },
    );
    assert!(notices.toast().is_none());
}

/// The removal of a rule has its own toast on the page, with Undo: the window says no "Saved."
/// over it.
#[test]
fn a_rule_removal_does_not_float_the_saved_toast() {
    let mut notices = state();
    saved(
        &mut notices,
        &PreferencesChange::RemoveFloatingRule { index: 0 },
    );
    assert!(notices.toast().is_none());
}

#[test]
fn a_second_toast_replaces_the_first_under_a_new_id() {
    let mut notices = state();
    saved(&mut notices, &hud());
    let first = toast_id(&notices).unwrap();
    saved(&mut notices, &hud());
    let second = toast_id(&notices).unwrap();
    assert_ne!(first, second);
    assert!(second.starts_with("preferences/window/toast:"));
}

#[test]
fn a_said_text_floats_and_goes_when_it_expires() {
    let mut notices = state();
    notices.say(Level::Info, TextRef::verbatim("window copied"));
    let toast = notices.toast().expect("the said text floats");
    assert_eq!(toast.level, Level::Info);
    let text = toast.text.expect("the said text is the text of the toast");
    assert_eq!(
        text.resolve(&Localizer::with_locale("en")),
        "window copied",
        "a said text rides as the words the library already has"
    );
    notices.expire();
    assert!(
        notices.toast().is_none(),
        "the said text went with its life"
    );
}

#[test]
fn a_toast_goes_when_its_lifetime_ends() {
    let mut notices = state();
    saved(&mut notices, &hud());
    notices.expire();
    assert!(notices.toast().is_none());
    notices.expire();
    assert!(notices.toast().is_none());
}

#[test]
fn a_new_failure_floats_once_and_a_repeat_does_not() {
    let mut notices = state();
    fail(&mut notices, &hud(), not_saved("disk full"));
    let first = toast_id(&notices);
    assert_eq!(
        toast_text(&notices).as_deref(),
        Some("ui-feedback-not-saved-toast")
    );
    assert_eq!(notices.toast().unwrap().level, Level::Failure);

    notices.expire();
    fail(&mut notices, &hud(), not_saved("disk full"));
    assert!(notices.toast().is_none(), "the same failure is not news");

    fail(&mut notices, &hud(), not_saved("read only"));
    assert!(
        notices
            .toast()
            .is_some_and(|toast| Some(toast.id.to_string()) != first)
    );

    notices.expire();
    fail(&mut notices, &rule(), not_saved("read only"));
    assert_eq!(
        toast_text(&notices).as_deref(),
        Some("ui-feedback-rule-not-saved-toast")
    );
}

#[test]
fn a_write_failure_shows_the_two_lines_and_the_retry_in_the_band() {
    let mut notices = state();
    fail(&mut notices, &hud(), not_saved("disk full"));
    assert_eq!(
        band_lines(&notices),
        ["ui-verbatim", "ui-feedback-not-saved-detail-hint"]
    );
    let first = notices.band().unwrap().children[0].children[0]
        .text
        .clone()
        .unwrap();
    assert!(
        first
            .resolve(&Localizer::with_locale("en"))
            .contains("disk full")
    );
    assert_eq!(band_action(&notices).as_deref(), Some("ui-feedback-retry"));
    assert_eq!(notices.band().unwrap().level, Level::Failure);
}

/// The band enters the page shown under its description, at the end of the head, and its
/// retry there asks for the same resend.
#[test]
fn the_band_sits_in_the_page_head_under_the_description() {
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::notices::with_band;
    use tessera_ui::preferences::pages::shell::{headed, page_head_id, page_head_line};
    use tessera_ui::toolkit::component::{NodeKind, Tree};

    let page = content().keyed("page", SectionId::Rules.id());
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let plain = Tree::new(headed(
        TreeNode::new(page.clone(), NodeKind::Group),
        SectionId::Rules,
        &model,
        None,
    ))
    .expect("the head is nested under the page");
    let mut notices = state();
    assert_eq!(with_band(&plain, &notices), plain, "no failure, no band");

    fail_kept_hud(&mut notices);
    let banded = with_band(&plain, &notices);
    let head = page_head_id(&page);
    let ids: Vec<&NodeId> = banded
        .get(&head)
        .expect("the head")
        .children
        .iter()
        .map(|child| &child.id)
        .collect();
    let title = head.child("title");
    let band = head.keyed("banner", "save-failed");
    assert_eq!(ids, [&title, &page_head_line(&page), &band]);
    assert_eq!(
        notices.on_event(&band.child("action"), Edit::Press),
        Some(NoticesRequest::Resend(vec![PreferencesChange::SaveNow]))
    );
}

/// The rest of the page stands a banner gap under the band, and a page-head gap under a head
/// with none.
#[test]
fn the_page_stands_a_banner_gap_under_the_band() {
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::notices::with_band;
    use tessera_ui::preferences::pages::shell::headed;
    use tessera_ui::toolkit::component::{NodeKind, Tree};
    use tessera_ui::toolkit::names::Spacing;

    let page = content().keyed("page", SectionId::Rules.id());
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let group = page.child("group");
    let plain = Tree::new(headed(
        TreeNode::new(page.clone(), NodeKind::Group)
            .with_child(TreeNode::new(group.clone(), NodeKind::Group)),
        SectionId::Rules,
        &model,
        None,
    ))
    .expect("the head is nested under the page");
    let lead = |tree: &Tree| tree.get(&group).expect("the group").layout.lead;
    let mut notices = state();
    assert_eq!(lead(&with_band(&plain, &notices)), Some(Spacing::Head));

    fail(&mut notices, &hud(), not_saved("disk full"));
    assert_eq!(lead(&with_band(&plain, &notices)), Some(Spacing::Banner));
}

#[test]
fn a_session_only_edit_keeps_the_failure_and_its_retry_and_an_edit_of_the_same_control_clears_them()
{
    let mut notices = state();
    fail_kept_hud(&mut notices);

    saved(&mut notices, &PreferencesChange::OpenCustomLayoutsFolder);
    saved(&mut notices, &panes());
    assert_eq!(band_lines(&notices).len(), 2);
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![PreferencesChange::SaveNow]))
    );

    saved(&mut notices, &hud());
    assert!(notices.band().is_none());
    assert_eq!(notices.on_event(&action(), Edit::Press), None);
}

#[test]
fn a_refusal_adds_one_line_per_control_in_control_id_order_and_a_save_removes_it() {
    let mut notices = state();
    fail(
        &mut notices,
        &panes(),
        ChangeFailure::Rejected("Too many.".into()),
    );
    fail(
        &mut notices,
        &hud(),
        ChangeFailure::Rejected("Too short.".into()),
    );
    assert_eq!(
        band_lines(&notices),
        ["ui-preference-pending", "ui-preference-pending"]
    );
    let band = notices.band().unwrap();
    let first = band.children[0].children[0].text.as_ref().unwrap();
    assert_eq!(
        first.args,
        [
            (
                "control",
                TextArg::Text(TextRef::new(tessera_i18n::ids::UI_LABEL_HUD_DURATION))
            ),
            ("reason", TextArg::Data("Too short.".into())),
        ]
    );
    assert!(notices.toast().is_none(), "a refusal floats no toast");

    saved(&mut notices, &hud());
    assert_eq!(band_lines(&notices).len(), 1);
    saved(&mut notices, &panes());
    assert!(notices.band().is_none());
}

#[test]
fn a_refusal_that_waits_on_a_permission_changes_the_action_and_asks_to_open_the_page() {
    let mut notices = state();
    fail(
        &mut notices,
        &panes(),
        ChangeFailure::NeedsPermission("Grant access.".into()),
    );
    assert_eq!(
        band_action(&notices).as_deref(),
        Some("ui-feedback-open-permissions")
    );
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::AskPermission)
    );
    assert_eq!(notices.announcement(), None);

    // A write failure makes the retry useful again: the permission is not the only obstacle.
    fail_kept_hud(&mut notices);
    assert_eq!(band_action(&notices).as_deref(), Some("ui-feedback-retry"));
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![PreferencesChange::SaveNow]))
    );

    // A window without the permissions page keeps the retry.
    let mut notices = NoticesState::new(window(), content(), true, false);
    fail(
        &mut notices,
        &panes(),
        ChangeFailure::NeedsPermission("Grant access.".into()),
    );
    assert_eq!(band_action(&notices).as_deref(), Some("ui-feedback-retry"));
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![panes()]))
    );
}

#[test]
fn a_retry_names_the_refused_change_when_no_write_failed() {
    let mut notices = state();
    fail(
        &mut notices,
        &panes(),
        ChangeFailure::Rejected("Too many.".into()),
    );
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![panes()]))
    );
}

#[test]
fn another_node_or_another_input_changes_nothing() {
    let mut notices = state();
    fail(&mut notices, &hud(), not_saved("disk full"));
    let before = notices.band();
    assert_eq!(
        notices.on_event(&content().child("other"), Edit::Press),
        None
    );
    assert_eq!(notices.on_event(&action(), Edit::Toggle(true)), None);
    assert_eq!(notices.on_event(&action(), Edit::Text("x".into())), None);
    assert_eq!(notices.band(), before);
    assert_eq!(notices.announcement(), None);
}

#[test]
fn a_resend_that_saves_or_fails_is_announced_until_the_next_record() {
    let mut notices = state();
    fail_kept_hud(&mut notices);
    assert_eq!(id_of(notices.announcement()), None);

    assert!(notices.on_event(&action(), Edit::Press).is_some());
    fail(
        &mut notices,
        &PreferencesChange::SaveNow,
        not_saved("disk full"),
    );
    assert_eq!(
        id_of(notices.announcement()),
        Some("ui-feedback-retry-failed")
    );

    saved(&mut notices, &panes());
    assert_eq!(id_of(notices.announcement()), None);

    assert!(notices.on_event(&action(), Edit::Press).is_some());
    saved(&mut notices, &PreferencesChange::SaveNow);
    assert_eq!(
        id_of(notices.announcement()),
        Some("ui-feedback-retry-saved")
    );

    saved(&mut notices, &PreferencesChange::SaveNow);
    assert_eq!(id_of(notices.announcement()), None);
}

#[test]
fn a_record_of_another_change_after_a_resend_is_not_the_retry() {
    let mut notices = state();
    fail(&mut notices, &hud(), not_saved("disk full"));
    assert!(notices.on_event(&action(), Edit::Press).is_some());
    saved(&mut notices, &panes());
    assert_eq!(id_of(notices.announcement()), None);
}

#[test]
fn a_record_of_another_change_between_the_resend_and_its_result_keeps_the_retry() {
    let mut notices = state();
    fail_kept_hud(&mut notices);
    assert!(notices.on_event(&action(), Edit::Press).is_some());

    saved(&mut notices, &panes());
    assert_eq!(id_of(notices.announcement()), None);

    saved(&mut notices, &PreferencesChange::SaveNow);
    assert_eq!(
        id_of(notices.announcement()),
        Some("ui-feedback-retry-saved")
    );
}

#[test]
fn the_toast_lifetime_is_five_seconds_and_nine_with_an_action() {
    assert_eq!(TOAST_LIFETIME, Duration::from_secs(5));
    assert_eq!(TOAST_ACTION_LIFETIME, Duration::from_secs(9));

    let mut notices = state();
    saved(&mut notices, &hud());
    assert_eq!(lifetime(&notices.toast().unwrap()), TOAST_LIFETIME);
    fail(&mut notices, &hud(), not_saved("disk full"));
    assert_eq!(lifetime(&notices.toast().unwrap()), TOAST_LIFETIME);

    let with_action = toast(
        &window(),
        "undo",
        Level::Info,
        TextRef::new(tessera_i18n::ids::UI_TOAST_TILING_OFF),
        Some(TextRef::new(tessera_i18n::ids::UI_TOAST_UNDO)),
    );
    assert_eq!(lifetime(&with_action), TOAST_ACTION_LIFETIME);
}

fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let text = node.text.as_ref().map_or_else(String::new, |text| {
        let args: Vec<String> = text
            .args
            .iter()
            .map(|(name, arg)| format!("{name}={arg:?}"))
            .collect();
        format!("{} [{}]", text.id, args.join(", "))
    });
    writeln!(
        out,
        "{}{} {:?} {:?} {:?} {text}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role,
        node.level
    )
    .unwrap();
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

fn outlined(nodes: &[TreeNode]) -> String {
    let mut out = String::new();
    for node in nodes {
        outline(node, 0, &mut out);
    }
    out
}

#[test]
fn the_toast_golden_covers_the_saved_and_the_failure_toast() {
    let mut notices = state();
    saved(&mut notices, &tiling(true));
    let mut nodes = vec![notices.toast().unwrap()];
    fail(&mut notices, &rule(), not_saved("disk full"));
    nodes.push(notices.toast().unwrap());
    insta::assert_snapshot!("toast", outlined(&nodes));
}

#[test]
fn every_state_text_is_in_every_shipped_catalog() {
    let mut notices = state();
    let mut texts: Vec<TextRef> = Vec::new();
    let mut collect = |notices: &NoticesState| {
        for node in notices.toast().into_iter().chain(notices.band()) {
            let mut stack = vec![node];
            while let Some(node) = stack.pop() {
                texts.extend(node.text);
                stack.extend(node.children);
            }
        }
        texts.extend(notices.announcement().cloned());
    };
    for change in [tiling(true), tiling(false), hud()] {
        saved(&mut notices, &change);
        collect(&notices);
    }
    fail(&mut notices, &rule(), not_saved("disk full"));
    collect(&notices);
    fail(&mut notices, &hud(), not_saved("disk full"));
    collect(&notices);
    fail(
        &mut notices,
        &panes(),
        ChangeFailure::Rejected("Too many.".into()),
    );
    fail(
        &mut notices,
        &panes(),
        ChangeFailure::NeedsPermission("Grant.".into()),
    );
    collect(&notices);
    notices.on_event(&action(), Edit::Press);
    fail(&mut notices, &hud(), not_saved("disk full"));
    collect(&notices);
    notices.on_event(&action(), Edit::Press);
    saved(&mut notices, &hud());
    collect(&notices);
    let mut permission = state();
    fail(
        &mut permission,
        &panes(),
        ChangeFailure::NeedsPermission("Grant.".into()),
    );
    collect(&permission);
    for id in [
        "ui-toast-tiling-on",
        "ui-toast-tiling-off",
        "ui-feedback-retry-saved",
        "ui-feedback-retry-failed",
        "ui-feedback-not-saved-toast",
        "ui-feedback-rule-not-saved-toast",
        "ui-verbatim",
        "ui-feedback-not-saved-detail-hint",
        "ui-feedback-retry",
        "ui-feedback-open-permissions",
        "ui-preference-pending",
    ] {
        assert!(
            texts.iter().any(|text| text.id == id),
            "the state never used {id}"
        );
    }

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for text in &texts {
            let shown = text.resolve(&localizer);
            assert!(
                !shown.is_empty() && shown != text.id,
                "{locale} lacks {}: {shown:?}",
                text.id
            );
        }
    }
}

#[test]
fn checking_once_preserves_the_failed_new_version_switch_for_retry() {
    let mut notices = state();
    let choice = PreferencesChange::SetNotifyNewVersion(true);
    fail(&mut notices, &choice, not_saved("disk full"));
    saved(&mut notices, &PreferencesChange::CheckNewVersion);
    assert_eq!(band_action(&notices).as_deref(), Some("ui-feedback-retry"));
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![choice]))
    );
}
#[test]
fn the_failure_band_is_the_only_live_notice_for_a_refused_write() {
    use tessera_ui::toolkit::component::Live;
    let mut notices = state();
    for reason in ["Disk full", "Volume read only"] {
        fail(&mut notices, &panes(), not_saved(reason));
        assert_eq!(notices.band().unwrap().live, Some(Live::Assertive));
        assert_eq!(notices.toast().unwrap().live, None);
    }
    notices.say(Level::Failure, TextRef::verbatim("A separate failure"));
    assert_eq!(notices.toast().unwrap().live, Some(Live::Polite));
}

/// The page of `section` with the bands of `notices`, for a model with these faults.
fn banded(
    notices: &mut NoticesState,
    stopped: bool,
    broken: bool,
) -> tessera_ui::toolkit::component::Tree {
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::{notices::with_band, shell::headed};
    use tessera_ui::preferences::{ConfigurationFault, PreferencesModel};
    use tessera_ui::toolkit::component::{NodeKind, Tree};

    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.stopped = stopped;
    model.configuration_fault = broken.then(|| ConfigurationFault {
        title: "Line 14".to_owned(),
        code: None,
        reason: "Invalid input".to_owned(),
    });
    notices.follow_configuration(&model);
    let page = content().keyed("page", SectionId::Application.id());
    let page = TreeNode::new(page, NodeKind::Group);
    let plain = Tree::new(headed(page, SectionId::Application, &model, None)).unwrap();
    with_band(&plain, notices)
}

fn bands(tree: &tessera_ui::toolkit::component::Tree) -> Vec<&TreeNode> {
    use tessera_ui::toolkit::component::NodeKind;
    tree.nodes()
        .filter(|node| node.kind == NodeKind::Banner)
        .collect()
}

/// Settings can still be changed while Tessera is stopped, so a refused save keeps its band and
/// its retry, under the band that restarts Tessera.
#[test]
fn a_failed_save_stands_under_the_band_of_the_stop() {
    let mut notices = state();
    fail_kept_hud(&mut notices);
    let tree = banded(&mut notices, true, false);
    let shown = bands(&tree);
    let keys: Vec<_> = shown.iter().map(|band| band.id.key("banner")).collect();
    assert_eq!(keys, [Some("stopped"), Some("save-failed")]);
    let presses = shown.iter().map(|band| {
        let button = band.children.last().unwrap();
        assert!(button.enabled);
        notices.on_event(&button.id, Edit::Press)
    });
    let presses: Vec<_> = presses.collect();
    assert_eq!(
        presses,
        [PreferencesChange::Relaunch, PreferencesChange::SaveNow]
            .map(|change| Some(NoticesRequest::Resend(vec![change])))
    );
}

#[test]
fn concurrent_failures_show_each_line_and_action_once() {
    use tessera_ui::toolkit::component::NodeKind;
    let mut notices = state();
    fail(&mut notices, &hud(), not_saved("disk full"));
    let tree = banded(&mut notices, true, true);
    let shown = bands(&tree);
    assert_eq!(shown.len(), 3);
    let words = Localizer::with_locale("en");
    let mut seen = std::collections::BTreeSet::new();
    for (band, actions) in shown
        .iter()
        .zip([&["action", "retry"][..], &["action"], &["action"]])
    {
        let [copy, buttons @ ..] = band.children.as_slice() else {
            panic!("missing notice content")
        };
        assert_eq!(copy.kind, NodeKind::Group);
        assert_eq!(buttons.len(), actions.len());
        for (button, action) in buttons.iter().zip(actions) {
            assert_eq!(button.kind, NodeKind::Button);
            assert_eq!(button.id, band.id.child(action));
        }
        for line in &copy.children {
            let text = line.text.as_ref().unwrap().resolve(&words);
            assert!(seen.insert(text.clone()), "duplicate notice line {text}");
        }
    }
    assert!(seen.contains("disk full"));
    let toast = notices.toast().unwrap();
    assert!(toast.children.is_empty());
    assert!(seen.insert(toast.text.unwrap().resolve(&words)));
}

/// Nothing can be saved into a broken file, so the retry waits for the correction.
#[test]
fn the_retry_of_a_failed_save_is_off_while_the_file_is_broken() {
    let mut notices = state();
    fail(&mut notices, &hud(), not_saved("disk full"));
    let tree = banded(&mut notices, true, true);
    let shown = bands(&tree);
    let keys: Vec<_> = shown.iter().map(|band| band.id.key("banner")).collect();
    assert_eq!(
        keys,
        [Some("configuration"), Some("stopped"), Some("save-failed")]
    );
    let on = |band: usize| {
        shown[band].children[1..]
            .iter()
            .all(|button| button.enabled)
    };
    assert_eq!([on(0), on(1), on(2)], [true, true, false]);
}

/// A button holds no value: its refusal is one sentence, and no control appears as unsaved. The
/// page itself answers "Try again".
#[test]
fn a_refused_button_says_the_reason_and_names_no_control() {
    for change in [
        PreferencesChange::CheckNewVersion,
        PreferencesChange::SaveNow,
        PreferencesChange::ReevaluateWindows,
        PreferencesChange::ReloadConfiguration,
        PreferencesChange::RegisterShortcuts,
        PreferencesChange::OpenLogFolder,
        PreferencesChange::ResetLayouts,
    ] {
        let mut notices = state();
        fail(
            &mut notices,
            &change,
            ChangeFailure::Rejected("the reason".to_owned()),
        );
        assert!(notices.band().is_none(), "{change:?}");
        let said = notices.toast().and_then(|toast| toast.text);
        let said = said.map(|text| text.resolve(&Localizer::with_locale("en")));
        let expected = (change != PreferencesChange::SaveNow).then(|| "the reason".to_owned());
        assert_eq!(said, expected, "{change:?}");
    }
}

#[test]
fn notices_show_the_pending_layout_and_explain_the_monitor() {
    use tessera_core::layout::{LayoutId, OutputClass};
    use tessera_ui::preferences::LayoutSuggestionRow;
    use tessera_ui::toolkit::component::{Look, NodeKind};
    let en = Localizer::with_locale("en");
    for (class, measured, reason, width) in [
        (
            OutputClass::Portrait,
            true,
            "The monitor is in portrait.",
            40.0,
        ),
        (
            OutputClass::Large,
            false,
            "The monitor is large (about 800 mm).",
            72.0,
        ),
        (
            OutputClass::Large,
            true,
            "The monitor is large (800 mm).",
            72.0,
        ),
    ] {
        let mut notices = state();
        let row = LayoutSuggestionRow {
            output: "DP-2".into(),
            name: "Vertical".into(),
            class,
            width_mm: 800,
            measured,
            layout: Some(LayoutId::Row),
        };
        for (button, change) in [
            (
                "action",
                PreferencesChange::ApplyLayoutSuggestion {
                    output: row.output.clone(),
                },
            ),
            (
                "dismiss",
                PreferencesChange::DismissLayoutSuggestion {
                    output: row.output.clone(),
                },
            ),
        ] {
            notices.offer_layout_suggestion(std::slice::from_ref(&row));
            let band = notices.layout_suggestion_band_under(&content()).unwrap();
            assert_eq!(band.look, Look::StatusBanner);
            assert_eq!(band.layout.bar, None);
            assert!(band.symbol.is_none());
            let [picture, lines, apply, close] = band.children.as_slice() else {
                panic!("expected picture, copy and two buttons")
            };
            assert_eq!(picture.kind, NodeKind::Preview);
            assert!(picture.decorative);
            assert_eq!(picture.preview.as_ref().unwrap().cap_width, Some(width));
            assert_eq!(
                picture.preview.as_ref().unwrap().aspect > 1.0,
                class == OutputClass::Portrait
            );
            let title = lines.children[0].text.as_ref().unwrap().resolve(&en);
            assert!(
                title.starts_with("Try ") && title.ends_with(" on Vertical"),
                "{title}"
            );
            assert_eq!(
                lines.children[1].text.as_ref().unwrap().resolve(&en),
                reason
            );
            assert_eq!(apply.text.as_ref().unwrap().resolve(&en), "Use");
            assert!(!apply.prominent && !close.prominent);
            assert_eq!(
                close.accessible_name.as_ref().unwrap().resolve(&en),
                "Dismiss"
            );
            assert_eq!(
                notices.on_event(&band.id.child(button), Edit::Press),
                Some(NoticesRequest::Resend(vec![change]))
            );
            assert!(notices.layout_suggestion_band_under(&content()).is_none());
        }
    }
}

#[test]
fn retry_saves_the_accepted_layout_without_applying_the_suggestion_twice() {
    use tessera_core::layout::{LayoutId, OutputClass};
    use tessera_ui::preferences::LayoutSuggestionRow;

    let mut notices = state();
    let mut before = blocked_settings();
    before.layout_suggestions = vec![LayoutSuggestionRow {
        output: "DP-2".into(),
        name: "Vertical".into(),
        class: OutputClass::Portrait,
        width_mm: 400,
        measured: true,
        layout: Some(LayoutId::Row),
    }];
    notices.offer_layout_suggestion(&before.layout_suggestions);
    let band = notices.layout_suggestion_band_under(&content()).unwrap();
    let apply = PreferencesChange::ApplyLayoutSuggestion {
        output: "DP-2".into(),
    };
    assert_eq!(
        notices.on_event(&band.id.child("action"), Edit::Press),
        Some(NoticesRequest::Resend(vec![apply.clone()]))
    );
    fail(&mut notices, &apply, not_saved("disk full"));
    let mut after = before.clone();
    after.layout_suggestions[0].layout = None;
    after.workspace_output_layouts.push((
        before.active_workspace,
        "Vertical".into(),
        LayoutId::Row,
    ));
    notices.follow(&before, &after);
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![PreferencesChange::SaveNow]))
    );
    saved(&mut notices, &PreferencesChange::SaveNow);
    assert!(notices.band().is_none());
    assert!(notices.layout_suggestion_band_under(&content()).is_none());
    assert_eq!(
        id_of(notices.announcement()),
        Some("ui-feedback-retry-saved")
    );
}

#[test]
fn one_save_retries_two_settings_and_only_the_rolled_back_rule_is_repeated() {
    let mut notices = state();
    for change in [hud(), panes(), rule()] {
        fail(&mut notices, &change, not_saved("disk full"));
    }
    let blocked = blocked_settings();
    notices.follow(&blocked, &blocked);
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![
            PreferencesChange::SaveNow,
            rule()
        ]))
    );
    saved(&mut notices, &PreferencesChange::SaveNow);
    assert!(notices.band().is_some());
    saved(&mut notices, &rule());
    assert!(notices.band().is_none());
}

/// The session keeps all shortcuts in one table, and the edit names one of them.
#[rstest::rstest]
#[case::action(PreferencesChange::SetShortcut {
    shortcut: ShortcutAction::CycleLayoutForward,
    accelerator: "Ctrl+Alt+F9".into(),
})]
#[case::command(PreferencesChange::SetCommandShortcut {
    command: "focus-main".into(),
    accelerator: "Ctrl+Alt+F9".into(),
})]
#[case::group(PreferencesChange::SetModifierGroup {
    group: 1,
    modifiers: vec!["command".into()],
})]
fn a_shortcut_that_is_not_saved_stays_in_the_retry(#[case] change: PreferencesChange) {
    use tessera_ui::preferences::{PreferencesModel, capture};

    let before = PreferencesModel::new(&Localizer::with_locale("en"));
    let mut kept = before.clone();
    capture::keep(&mut kept, &change);
    kept.debug.last_write_failure = Some("disk full".into());
    for (now, asked) in [
        (&kept, PreferencesChange::SaveNow),
        (&before, change.clone()),
    ] {
        let mut notices = state();
        fail(&mut notices, &change, not_saved("disk full"));
        notices.follow(&before, now);
        assert_eq!(
            notices.on_event(&action(), Edit::Press),
            Some(NoticesRequest::Resend(vec![asked]))
        );
    }
}

#[test]
fn restoring_the_old_setting_leaves_no_save_to_retry() {
    let mut notices = state();
    fail(&mut notices, &tiling(false), not_saved("disk full"));
    saved(&mut notices, &tiling(true));
    assert_eq!(notices.on_event(&action(), Edit::Press), None);
}

#[test]
fn a_background_save_clears_all_in_force_failures_without_another_edit() {
    for changes in [vec![hud()], vec![hud(), panes()]] {
        let mut notices = state();
        let blocked = blocked_settings();
        for change in changes {
            fail(&mut notices, &change, not_saved("disk full"));
        }
        notices.follow(&blocked, &blocked);
        assert!(notices.band().is_some());

        let mut written = blocked.clone();
        written.debug.last_write_failure = None;
        notices.follow(&blocked, &written);
        assert!(notices.band().is_none());
        assert_eq!(notices.on_event(&action(), Edit::Press), None);
    }
}

#[test]
fn a_background_save_leaves_a_refused_control_and_its_retry() {
    let mut notices = state();
    fail(
        &mut notices,
        &panes(),
        ChangeFailure::Rejected("Too many.".into()),
    );
    fail(&mut notices, &hud(), not_saved("disk full"));
    let blocked = blocked_settings();
    let mut written = blocked.clone();
    written.debug.last_write_failure = None;
    notices.follow(&blocked, &written);
    assert_eq!(band_lines(&notices), ["ui-preference-pending"]);
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![panes()]))
    );
}

#[test]
fn a_failed_look_waits_for_the_file_even_if_another_setting_fails() {
    use tessera_ui::preferences::PreferencesModel;

    for other in [false, true] {
        let mut notices = state();
        let original = PreferencesModel::new(&Localizer::with_locale("en"));
        let mut blocked = original.clone();
        blocked.general.hud.duration_ms = 3000;
        blocked.general.ui_style = tessera_settings::UiStyle::new("gtk");
        blocked.debug.last_write_failure = Some("disk full".into());
        let look = PreferencesChange::SetUiStyle(blocked.general.ui_style.clone());
        fail(&mut notices, &look, not_saved("disk full"));
        notices.follow(&original, &blocked);
        if other {
            fail(&mut notices, &hud(), not_saved("disk full"));
            notices.follow(&blocked, &blocked);
        }
        assert!(!notices.restart_pending());
        assert!(notices.band().is_some());

        let mut written = blocked.clone();
        written.debug.last_write_failure = None;
        if other {
            saved(&mut notices, &PreferencesChange::SaveNow);
        }
        notices.follow(&blocked, &written);
        assert!(notices.restart_pending());
        assert!(notices.band().is_none());
    }
}

#[test]
fn returning_to_the_original_look_before_recovery_needs_no_restart() {
    use tessera_ui::preferences::PreferencesModel;

    for immediate in [false, true] {
        let mut notices = state();
        let original = PreferencesModel::new(&Localizer::with_locale("en"));
        let mut blocked = original.clone();
        blocked.general.ui_style = tessera_settings::UiStyle::new("gtk");
        blocked.debug.last_write_failure = Some("disk full".into());
        let look = PreferencesChange::SetUiStyle(blocked.general.ui_style.clone());
        fail(&mut notices, &look, not_saved("disk full"));
        notices.follow(&original, &blocked);

        let restore = PreferencesChange::SetUiStyle(original.general.ui_style.clone());
        if immediate {
            saved(&mut notices, &restore);
        } else {
            fail(&mut notices, &restore, not_saved("disk full"));
            let mut restored = original.clone();
            restored.debug.last_write_failure = blocked.debug.last_write_failure.clone();
            notices.follow(&blocked, &restored);
            blocked = restored;
        }
        notices.follow(&blocked, &original);
        assert!(!notices.restart_pending());
        assert!(notices.band().is_none());
    }
}

#[test]
fn a_successful_write_clears_only_the_value_held_by_the_session() {
    use tessera_ui::preferences::PreferencesModel;

    let mut notices = state();
    let mut blocked = PreferencesModel::new(&Localizer::with_locale("en"));
    blocked.general.hud.duration_ms = 3000;
    blocked.main_pane_count = 1;
    blocked.debug.last_write_failure = Some("disk full".into());
    for change in [hud(), panes()] {
        fail(&mut notices, &change, not_saved("disk full"));
        notices.follow(&blocked, &blocked);
    }
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![
            PreferencesChange::SaveNow,
            panes()
        ]))
    );
    saved(&mut notices, &PreferencesChange::SaveNow);
    let mut written = blocked.clone();
    written.debug.last_write_failure = None;
    notices.follow(&blocked, &written);
    assert!(notices.band().is_some());
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![panes()]))
    );
}

#[test]
fn a_reload_that_replaces_the_hud_duration_drops_the_save_retry() {
    let mut notices = state();
    fail_kept_hud(&mut notices);
    let held = blocked_settings();
    let mut reloaded = held.clone();
    reloaded.general.hud.duration_ms = 1500;
    notices.follow(&held, &reloaded);

    assert!(notices.band().is_none());
    assert!(notices.on_event(&action(), Edit::Press).is_none());
}

#[test]
fn a_reload_that_keeps_the_hud_duration_preserves_the_save_retry() {
    let mut notices = state();
    let held = blocked_settings();
    let mut before = held.clone();
    before.general.hud.duration_ms = 1500;
    fail(&mut notices, &hud(), not_saved("disk full"));
    notices.follow(&before, &held);

    let mut reloaded = held.clone();
    reloaded.main_pane_count = 1;
    notices.follow(&held, &reloaded);

    assert!(notices.band().is_some());
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![PreferencesChange::SaveNow]))
    );
}

#[test]
fn retry_saves_the_dismissal_without_resending_the_missing_suggestion() {
    use tessera_core::layout::{LayoutId, OutputClass};
    use tessera_ui::preferences::LayoutSuggestionRow;
    let mut notices = state();
    let mut before = blocked_settings();
    before.layout_suggestions = vec![LayoutSuggestionRow {
        output: "DP-2".into(),
        name: "Vertical".into(),
        class: OutputClass::Portrait,
        width_mm: 400,
        measured: true,
        layout: Some(LayoutId::Row),
    }];
    let dismiss = PreferencesChange::DismissLayoutSuggestion {
        output: "DP-2".into(),
    };
    fail(&mut notices, &dismiss, not_saved("disk full"));
    let mut after = before.clone();
    after.layout_suggestions[0].layout = None;
    notices.follow(&before, &after);
    assert_eq!(
        notices.on_event(&action(), Edit::Press),
        Some(NoticesRequest::Resend(vec![PreferencesChange::SaveNow]))
    );
    saved(&mut notices, &PreferencesChange::SaveNow);
    assert!(notices.band().is_none());
}

fn broken_page() -> tessera_ui::toolkit::component::Tree {
    use tessera_ui::preferences::pages::{notices::with_band, shell::headed};
    use tessera_ui::preferences::{ConfigurationFault, PreferencesModel, navigation::SectionId};
    use tessera_ui::toolkit::component::{NodeKind, Tree};
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.configuration_fault = Some(ConfigurationFault {
        title: "Line 14".into(),
        code: Some("14 x: ]".into()),
        reason: "Missing value".into(),
    });
    let mut notices = state();
    notices.follow_configuration(&model);
    let page = content().keyed("page", SectionId::Rules.id());
    let root = headed(
        TreeNode::new(page, NodeKind::Group),
        SectionId::Rules,
        &model,
        None,
    );
    with_band(&Tree::new(root).unwrap(), &notices)
}

#[test]
fn configuration_precedes_the_description_and_keeps_open_first() {
    let tree = broken_page();
    let head = &tree.root().children[0];
    let band = head.id.keyed("banner", "configuration");
    let ids = |node: &TreeNode| {
        node.children
            .iter()
            .map(|c| c.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(head),
        [head.id.child("title"), band.clone(), head.id.child("line")]
    );
    assert_eq!(
        ids(tree.get(&band).unwrap()),
        [
            band.child("text"),
            band.child("action"),
            band.child("retry")
        ]
    );
}

#[test]
fn configuration_has_the_same_layout_and_actions_for_every_toolkit() {
    use std::rc::Rc;
    use tessera_ui::provider::Design;
    use tessera_ui::toolkit::{
        component::Look,
        drawn::DrawnValues,
        factory::{Position, ResolvedNode},
        layout::{Axis, Rect},
    };
    let tree = broken_page();
    let band = tree
        .nodes()
        .find(|n| n.id.key("banner") == Some("configuration"))
        .unwrap();
    let en = Localizer::with_locale("en");
    for drawn in [
        Design::MacOs,
        Design::Gnome,
        Design::Xfce,
        Design::Kde,
        Design::Windows,
    ]
    .map(DrawnValues::for_design)
    .into_iter()
    .chain([DrawnValues::DEFAULT])
    {
        let drawn = Rc::new(drawn);
        let resolve = |node: &TreeNode| {
            ResolvedNode::of(
                node,
                None,
                0,
                Position::Frame(Rect {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                }),
                &en,
                Rc::clone(&drawn),
            )
        };
        assert_eq!(resolve(band).layout.axis, Axis::Vertical);
        let code = resolve(&band.children[0].children[3]);
        assert_eq!(code.look, Look::Command);
        assert_eq!(code.text.as_deref(), Some("14 x: ]"));
        let open = resolve(&band.children[1]);
        assert_eq!(open.text.as_deref(), Some("Open the file"));
        assert!(open.prominent);
        assert!(!resolve(&band.children[2]).prominent);
    }
}
