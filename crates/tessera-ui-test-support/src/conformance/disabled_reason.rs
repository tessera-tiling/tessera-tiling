// SPDX-License-Identifier: GPL-3.0-or-later
//! A control that is off says why: the line its page draws and the native description a screen
//! reader hears are the core's, and both go away when the control is on again.

use tessera_i18n::Localizer;

use crate::Platform;
use crate::preferences::edit::ControlId;
use crate::preferences::navigation::SectionId;
use crate::preferences::pages::rules;
use crate::preferences::{PreferencesModel, WorkspaceAssignmentRow};
use crate::toolkit::component::Tree;
use crate::toolkit::factory::described_text;
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::profile::Profile;

use super::sweep::{SessionState, session, window_tree};

/// A row whose control turns off: the note that says why and the control it speaks for.
#[derive(Clone, Debug)]
pub struct ReasonRow {
    pub line: NodeId,
    pub control: NodeId,
}

/// One page to show over the page of the step before it, in the same native window.
#[derive(Clone, Debug)]
pub struct ReasonStep {
    pub section: SectionId,
    /// The session `tree` is built from.
    pub model: PreferencesModel,
    pub tree: Tree,
    pub rows: Vec<ReasonRow>,
}

/// What a provider shows of a [`ReasonRow`].
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShownReason {
    /// The text of the line; `None` while the page draws none.
    pub line: Option<String>,
    /// The native description of the control, empty when it has none.
    pub description: String,
}

/// The session on `platform` whose controls are `off`: no gaps, small windows not
/// floated, two area rules and one window in the main pane. Otherwise each of them can act.
pub(super) fn controls(platform: Platform, off: bool) -> PreferencesModel {
    let mut model = session(platform);
    model.general.window_margins = !off;
    model.floating.float_small_windows = !off;
    model.main_pane_count = if off { 1 } else { 2 };
    model.workspace_assignment_rows = ["slack", "code", "gimp"][..if off { 2 } else { 3 }]
        .iter()
        .map(|id| WorkspaceAssignmentRow {
            enabled: true,
            id: (*id).to_owned(),
            window_titles: Vec::new(),
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0),
            ),
        })
        .collect();
    model
}

/// The rows of `section` whose control turns off, found in `tree`, the page while they are off.
fn rows(section: SectionId, tree: &Tree) -> Vec<ReasonRow> {
    let row = |line: NodeId, control: NodeId| ReasonRow { line, control };
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    match section {
        SectionId::Spacing => [ControlId::TilingGap, ControlId::SmartMargins]
            .into_iter()
            .map(|control| {
                let found = tree
                    .nodes()
                    .find(|node| {
                        node.id.name() == Some("row") && node.id.key("row") == Some(control.id())
                    })
                    .unwrap_or_else(|| panic!("the Spacing page has the row {}", control.id()));
                row(found.id.child("description"), found.id.child("control"))
            })
            .collect(),
        SectionId::Rules => {
            let (_, limit) = rules::small_windows_controls(&content);
            let small = rules::page_id(&content)
                .child("others")
                .child("card")
                .child("small-windows");
            let mut rows = vec![row(small.child("reason"), limit)];
            // A system without areas has no rules to put in order.
            let last = tree
                .nodes()
                .filter(|node| node.id.name() == Some("move-later"))
                .last();
            rows.extend(last.map(|last| row(last.described_by[0].clone(), last.id.clone())));
            rows
        }
        _ => {
            let count = tree
                .nodes()
                .find(|node| {
                    node.kind == tessera_ui::toolkit::component::NodeKind::Number
                        && node.id.key("row") == Some(ControlId::MainPaneCount.id())
                })
                .expect("the Layouts page has the count of the main pane");
            vec![row(count.described_by[0].clone(), count.id.clone())]
        }
    }
}

/// The Spacing, Rules and Layouts pages with their controls off, on and off again.
fn steps<P: Profile>(platform: Platform) -> Vec<ReasonStep> {
    let mut steps = Vec::new();
    for section in [SectionId::Spacing, SectionId::Rules, SectionId::Layouts] {
        let page = |off: bool| {
            let (state, model) = if off {
                (SessionState::ControlsOff, controls(platform, true))
            } else {
                (SessionState::Fresh, controls(platform, false))
            };
            let tree = window_tree::<P>(section, state, (model.clone(), Vec::new()));
            (model, tree)
        };
        let rows = rows(section, &page(true).1);
        steps.extend([true, false, true].map(|off| {
            let (model, tree) = page(off);
            ReasonStep {
                section,
                model,
                tree,
                rows: rows.clone(),
            }
        }));
    }
    steps
}

/// Shows each step with `show`, which realizes the tree of the step over the one before it and
/// reads its rows back in order, and compares them with the core.
pub fn assert_disabled_reason_conforms<P: Profile>(
    platform: Platform,
    mut show: impl FnMut(&ReasonStep) -> Vec<ShownReason>,
) {
    let localizer = Localizer::with_locale("en");
    let mut wrong = Vec::new();
    for (index, step) in steps::<P>(platform).iter().enumerate() {
        let shown = show(step);
        crate::assert_eq!(shown.len(), step.rows.len(), "one answer per row");
        for (row, shown) in step.rows.iter().zip(shown) {
            let control = step.tree.get(&row.control).expect("the control stays");
            let expected = ShownReason {
                line: step
                    .tree
                    .get(&row.line)
                    .and_then(|line| Some(line.text.as_ref()?.resolve(&localizer))),
                description: described_text(&step.tree, control, &localizer).unwrap_or_default(),
            };
            if shown != expected {
                wrong.push(format!(
                    "step {index}, {}: shows {shown:?}, the core says {expected:?}",
                    row.control
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
