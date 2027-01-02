// SPDX-License-Identifier: GPL-3.0-or-later
//! The same late-answer scenario for native Preferences providers.

use std::{cell::RefCell, rc::Rc};

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::WorkspaceAssignmentRow;
use tessera_ui::{PreferencesChange, PreferencesModel, SectionId};

pub const LAYOUTS: [LayoutId; 3] = [LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized];
pub const RULES: [&str; 3] = [
    "org.example.Alpha",
    "org.example.Bravo",
    "org.example.Charlie",
];

#[derive(Clone, Copy, Debug)]
pub enum MoveInput {
    Key,
    Button,
}

pub fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.per_workspace_layouts = false;
    model.layouts.active_cycle = LAYOUTS.to_vec();
    model.selected_layout = LAYOUTS[0];
    model.general.workspace_assignments_unsupported = None;
    model.workspace_assignment_rows = RULES
        .iter()
        .zip(0..)
        .map(|(id, workspace)| WorkspaceAssignmentRow {
            id: (*id).into(),
            window_titles: Vec::new(),
            destination: tessera_core::RuleDestination::named(tessera_core::WorkspaceId::new(
                workspace,
            )),
            enabled: true,
        })
        .collect();
    model
}

pub fn advance(model: &mut PreferencesModel, change: &PreferencesChange) {
    match change {
        PreferencesChange::MoveWorkspaceAssignment { index, to } => {
            model.workspace_assignment_rows.swap(*index, *to)
        }
        PreferencesChange::SetLayoutCycle(cycle) => model.layouts.active_cycle.clone_from(cycle),
        _ => {}
    }
}

/// The first save uses `before_answer` to deliver the second native input before it replies.
#[derive(Default)]
pub struct HoldFirst(RefCell<Option<Box<dyn FnOnce()>>>);

impl HoldFirst {
    pub fn before_answer(&self) {
        let repeat = self.0.borrow_mut().take();
        if let Some(repeat) = repeat {
            repeat();
        }
    }

    pub fn press_twice(&self, press: impl Fn() + 'static) {
        let press = Rc::new(press);
        let repeat = Rc::clone(&press);
        self.0.replace(Some(Box::new(move || repeat())));
        press();
    }
}

pub fn assert_native_move(
    section: SectionId,
    input: MoveInput,
    sent: &[PreferencesChange],
    order: [usize; 3],
    moved_has_focus: bool,
) {
    let expected = match section {
        SectionId::Rules => [
            PreferencesChange::MoveWorkspaceAssignment { index: 0, to: 1 },
            PreferencesChange::MoveWorkspaceAssignment { index: 1, to: 2 },
        ],
        SectionId::Layouts => [
            PreferencesChange::SetLayoutCycle([LAYOUTS[1], LAYOUTS[0], LAYOUTS[2]].to_vec()),
            PreferencesChange::SetLayoutCycle([LAYOUTS[1], LAYOUTS[2], LAYOUTS[0]].to_vec()),
        ],
        _ => panic!("no move case for {section:?}"),
    };
    assert_eq!(
        sent, expected,
        "{section:?} {input:?}: the second save uses the confirmed position"
    );
    assert_eq!(order, [1, 2, 0], "{section:?} {input:?}: native order");
    assert!(
        moved_has_focus,
        "{section:?} {input:?}: native focus did not follow the moved item"
    );
}
