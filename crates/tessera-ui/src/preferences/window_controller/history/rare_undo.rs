// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preferences::WorkspaceLayoutRow;
use crate::toolkit::id::Surface;
use tessera_core::layout::LayoutId;

struct Session(Rc<RefCell<Model>>);

impl PageOpener for Session {
    fn snapshot(&self) -> Option<Model> {
        Some(self.0.borrow().clone())
    }

    fn open(&self, _: SectionId) -> Result<Box<dyn PreferencesPage>, RowsError> {
        unreachable!("undo does not navigate")
    }

    fn set_localizer(&self, _: Rc<Localizer>) {}
}

fn window(edits: Vec<Delta>) -> (WindowController, Rc<RefCell<Model>>) {
    let words = Rc::new(Localizer::with_locale("en"));
    let mut model = Model::new(&words);
    model.per_workspace_layouts = true;
    model.active_workspace = 0;
    model.main_pane_ratio_percent = 50;
    model.main_pane_count = 1;
    model.selected_layout = LayoutId::Tall;
    model.workspace_layout_rows = ["Studio", "Mail"]
        .into_iter()
        .zip(0..2)
        .map(|(name, workspace)| WorkspaceLayoutRow {
            workspace,
            name: name.into(),
            layout: LayoutId::Tall,
        })
        .collect();
    let model = Rc::new(RefCell::new(model));
    let root = NodeId::root(Surface::Preferences).child("window");
    let mut w = WindowController::new(
        NoticesState::new(root.clone(), root.child("content"), true, false),
        SessionTerms::default(),
        words,
    );
    w.handle(WindowInput::Open { page: None }, &mut vec![]);
    let mut w = w.with_pages(Box::new(Session(model.clone())));
    w.history.steps.push(Step {
        page: SectionId::Layouts,
        area: 0,
        focus: None,
        restored: edits.len() > 1,
        edits,
    });
    (w, model)
}

fn ratio() -> Delta {
    Delta {
        key: Setting::Control(ControlId::MainPaneRatio),
        before: C::SetMainPaneRatio(70),
        after: C::SetMainPaneRatio(50),
    }
}

fn writes(host: Vec<WindowCommand>) -> Vec<C> {
    host.into_iter()
        .filter_map(|cmd| match cmd {
            WindowCommand::Submit(c) => Some(c),
            _ => None,
        })
        .collect()
}

#[test]
fn saved_inverse_finishes_even_when_arranging_fails() {
    let (mut w, model) = window(vec![ratio()]);
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(writes(host), [ratio().before]);
    model.borrow_mut().main_pane_ratio_percent = 70;
    w.handle(
        WindowInput::ChangeAnswered(
            ratio().before,
            Err(ChangeFailure::Rejected("arrangement failed".into())),
        ),
        &mut vec![],
    );
    assert!(!w.can_undo());
    assert!(w.history.retry.is_empty());
}

#[test]
fn switch_between_answers_defers_only_the_remaining_inverse() {
    let count = Delta {
        key: Setting::Control(ControlId::MainPaneCount),
        before: C::SetMainPaneCount(2),
        after: C::SetMainPaneCount(1),
    };
    let (mut w, model) = window(vec![ratio(), count.clone()]);
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(writes(host), [ratio().before]);
    model.borrow_mut().active_workspace = 1;
    let mut host = vec![];
    w.handle(
        WindowInput::ChangeAnswered(ratio().before, Ok(())),
        &mut host,
    );
    assert!(writes(host).is_empty());
    assert_eq!(
        w.history.steps.last().unwrap().edits,
        std::slice::from_ref(&count)
    );
    model.borrow_mut().active_workspace = 0;
    model.borrow_mut().main_pane_ratio_percent = 70;
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(writes(host), [count.before]);
}

#[test]
fn other_workspace_names_the_target_and_keeps_the_step() {
    let (mut w, model) = window(vec![Delta {
        key: Setting::Control(ControlId::TilingLayout),
        before: C::SelectLayout(LayoutId::Wide),
        after: C::SelectLayout(LayoutId::Tall),
    }]);
    let wanted = w.history.steps[0].edits[0].before.clone();
    model.borrow_mut().active_workspace = 1;
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert!(writes(host).is_empty());
    assert!(w.can_undo());
    let text = w
        .notices()
        .toast()
        .unwrap()
        .text
        .unwrap()
        .resolve(&w.localizer);
    assert!(text.contains("Studio"), "{text}");
    model.borrow_mut().active_workspace = 0;
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(writes(host), [wanted]);
}

#[test]
fn missing_workspace_never_borrows_the_active_layout() {
    let (mut w, model) = window(vec![Delta {
        key: Setting::Area(1, None),
        before: C::SetWorkspaceLayout {
            workspace: 1,
            layout: LayoutId::Wide,
        },
        after: C::SetWorkspaceLayout {
            workspace: 1,
            layout: LayoutId::Tall,
        },
    }]);
    model.borrow_mut().workspace_layout_rows.pop();
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert!(writes(host).is_empty());
    assert!(
        Setting::Area(1, Some("DP".into()))
            .value_of(&model.borrow())
            .is_none()
    );
}

fn add_layout_step(w: &mut WindowController, area: u32) {
    w.history.steps.push(Step {
        page: SectionId::Layouts,
        area,
        focus: None,
        restored: false,
        edits: vec![Delta {
            key: Setting::Control(ControlId::TilingLayout),
            before: C::SelectLayout(LayoutId::Wide),
            after: C::SelectLayout(LayoutId::Tall),
        }],
    });
}

#[test]
fn removed_workspace_does_not_block_an_older_step() {
    let (mut w, model) = window(vec![ratio()]);
    add_layout_step(&mut w, 1);
    model.borrow_mut().workspace_layout_rows.pop();
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(writes(host), [ratio().before]);
    assert!(w.history.steps.is_empty());
}

#[test]
fn one_undo_skips_two_removed_workspaces() {
    let (mut w, model) = window(vec![ratio()]);
    add_layout_step(&mut w, 1);
    add_layout_step(&mut w, 2);
    model.borrow_mut().workspace_layout_rows.pop();
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(writes(host), [ratio().before]);
    assert!(w.history.steps.is_empty());
}

#[test]
fn reused_workspace_number_does_not_revive_a_discarded_step() {
    let (mut w, model) = window(vec![ratio()]);
    w.history.steps.clear();
    add_layout_step(&mut w, 1);
    let mut row = model.borrow_mut().workspace_layout_rows.pop().unwrap();
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert!(writes(host).is_empty());

    row.name = "New workspace".into();
    model.borrow_mut().workspace_layout_rows.push(row);
    model.borrow_mut().active_workspace = 1;
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert!(writes(host).is_empty());
    assert!(!w.can_undo());
}

#[test]
fn removal_between_answers_discards_only_the_remaining_step() {
    let count = Delta {
        key: Setting::Control(ControlId::MainPaneCount),
        before: C::SetMainPaneCount(2),
        after: C::SetMainPaneCount(1),
    };
    let (mut w, model) = window(vec![ratio(), count]);
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(writes(host), [ratio().before]);
    model.borrow_mut().active_workspace = 1;
    model.borrow_mut().workspace_layout_rows.remove(0);
    let mut host = vec![];
    w.handle(
        WindowInput::ChangeAnswered(ratio().before, Ok(())),
        &mut host,
    );
    assert!(writes(host).is_empty());
    assert!(!w.can_undo());
}

#[test]
fn unknown_workspaces_keep_the_inactive_step_until_the_list_returns() {
    let (mut w, model) = window(vec![ratio()]);
    add_layout_step(&mut w, 1);
    let rows = std::mem::take(&mut model.borrow_mut().workspace_layout_rows);
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert!(writes(host).is_empty());
    assert_eq!(w.history.steps.len(), 2);
    model.borrow_mut().workspace_layout_rows = rows;
    model.borrow_mut().active_workspace = 1;
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(writes(host), [C::SelectLayout(LayoutId::Wide)]);
}

#[test]
fn explicit_layout_follows_two_missed_removals_even_before_the_answer() {
    let (mut w, model) = window(vec![ratio()]);
    w.history.steps.clear();
    let mut row = model.borrow().workspace_layout_rows[0].clone();
    row.workspace = 2;
    model.borrow_mut().workspace_layout_rows.push(row);
    model.borrow_mut().workspace_identities = [(0, 10), (1, 11), (2, 12)].into();
    let edit = C::SetWorkspaceLayout {
        workspace: 2,
        layout: LayoutId::Wide,
    };
    w.handle(WindowInput::Submit(edit.clone()), &mut vec![]);
    {
        let mut m = model.borrow_mut();
        m.workspace_layout_rows.truncate(1);
        m.workspace_layout_rows[0].layout = LayoutId::Wide;
        m.workspace_identities = [(0, 12)].into();
    }
    w.handle(WindowInput::ChangeAnswered(edit, Ok(())), &mut vec![]);
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(
        writes(host),
        [C::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Tall
        }]
    );
}

#[test]
fn a_batch_never_continues_on_a_replacement_with_the_same_number() {
    let (mut w, model) = window(vec![]);
    w.history.steps.clear();
    model.borrow_mut().workspace_identities = [(0, 10), (1, 11)].into();
    let count = Delta {
        key: Setting::Control(ControlId::MainPaneCount),
        before: C::SetMainPaneCount(2),
        after: C::SetMainPaneCount(1),
    };
    w.history.preview = vec![ratio(), count];
    w.begin_restore(&mut vec![]);
    model.borrow_mut().workspace_layout_rows.pop();
    model.borrow_mut().workspace_identities = [(0, 11)].into();
    let mut host = vec![];
    w.handle(
        WindowInput::ChangeAnswered(ratio().before, Ok(())),
        &mut host,
    );
    assert!(writes(host).is_empty());
    assert!(!w.can_undo());
}

#[test]
fn retry_after_removal_cannot_submit_the_old_inverse() {
    let (mut w, model) = window(vec![ratio()]);
    model.borrow_mut().workspace_identities = [(0, 10), (1, 11)].into();
    w.handle(WindowInput::Undo, &mut vec![]);
    w.handle(
        WindowInput::ChangeAnswered(ratio().before, Err(ChangeFailure::Rejected("busy".into()))),
        &mut vec![],
    );
    assert!(w.can_undo());
    model.borrow_mut().workspace_layout_rows.pop();
    model.borrow_mut().workspace_identities = [(0, 11)].into();
    let mut host = vec![];
    w.retry_history(ratio().before, &mut host);
    assert!(writes(host).is_empty());
    assert!(!w.can_undo());
}

/// A rule keeps the number it was written with, also when the workspaces change.
#[test]
fn undo_brings_a_workspace_rule_back_after_a_workspace_is_removed() {
    let row = crate::preferences::WorkspaceAssignmentRow {
        id: "Mail".into(),
        destination: tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(2),
        ),
        window_titles: vec![],
        enabled: false,
    };
    let switch = |enabled| C::SetRuleEnabled {
        source: crate::preferences::RuleSource::Assignment { index: 0 },
        enabled,
    };
    let (mut w, model) = window(vec![Delta {
        key: Setting::Assignment(row.clone()),
        before: switch(true),
        after: switch(false),
    }]);
    model.borrow_mut().workspace_assignment_rows = vec![row];
    model.borrow_mut().workspace_identities = [(0, 10), (1, 11), (2, 12)].into();
    w.history.follow(&model.borrow().clone());
    model.borrow_mut().workspace_identities = [(0, 10), (1, 12)].into();
    let mut host = vec![];
    w.handle(WindowInput::Undo, &mut host);
    assert_eq!(writes(host), [switch(true)]);
}
