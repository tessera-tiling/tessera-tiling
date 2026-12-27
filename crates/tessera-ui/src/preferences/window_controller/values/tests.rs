// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn set_bindings_only_reverts_the_edited_shortcut() {
    use tessera_settings::shortcuts::CommandBinding;
    let old = Bindings::default();
    let mut sent = old.clone();
    let names: Vec<_> = old.commands.keys().take(2).cloned().collect();
    sent.commands
        .insert(names[0].clone(), CommandBinding::Disabled);
    let mut now = sent.clone();
    now.commands
        .insert(names[1].clone(), CommandBinding::Disabled);
    revert_bindings(&old, &sent, &mut now);
    assert_eq!(now.commands[&names[0]], old.commands[&names[0]]);
    assert_eq!(now.commands[&names[1]], CommandBinding::Disabled);
}

#[test]
fn undo_steps_rule_follows_content_and_never_recreates_a_removed_rule() {
    let mut m = Model::new(&tessera_i18n::Localizer::with_locale("en"));
    let row = p::WorkspaceAssignmentRow {
        id: "Mail".into(),
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(1),
        ),
        window_titles: vec![],
        enabled: true,
    };
    m.workspace_assignment_rows = vec![row.clone()];
    let old = C::SetRuleEnabled {
        source: RuleSource::Assignment { index: 0 },
        enabled: true,
    };
    let key = settings_of(&old, &m).remove(0);
    m.workspace_assignment_rows[0].enabled = false;
    let delta = Delta {
        after: key.value_of(&m).unwrap(),
        key,
        before: old,
    };
    m.workspace_assignment_rows.insert(
        0,
        p::WorkspaceAssignmentRow {
            id: "Chat".into(),
            ..row
        },
    );
    assert_eq!(
        delta.inverse(&m),
        Some(C::SetRuleEnabled {
            source: RuleSource::Assignment { index: 1 },
            enabled: true
        })
    );
    m.workspace_assignment_rows.pop();
    assert_eq!(delta.inverse(&m), None);
}
