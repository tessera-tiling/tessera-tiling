// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editor of the Rules page: one dialog, declared once, that every provider
//! realizes. Which rows exist for a form (the title row, the hand-written pattern, the area
//! row, the click picker, the open windows, the error) is decided here from the form and the
//! state; a realizer creates and removes them by id, so a row that comes or goes never
//! rebuilds the page.
//!
//! Every space is a [`Spacing`] name. The three match options run in a row, a `Related` gap
//! apart, and flow onto a new line when the dialog is too narrow; a control and its help line
//! are `Tight`; the groups of the form are a `Section` apart; the dialog is padded by `Page`. The
//! lengths of what the form draws (`.editor`, `.reach`, `.actions`) are
//! [`DrawnValues::rules`].
//!
//! [`DrawnValues::rules`]: crate::toolkit::drawn::DrawnValues::rules
//!
//! The dialog node declares its size, a form sheet: [`Measure::FormDialogWidth`] wide and never
//! lower than [`Measure::FormDialogMinHeight`], which no form state can change.

use super::rules::{Commands, Field, Message, command};
use crate::preferences::pages::notices::banner;
use crate::preferences::rule_form::{RuleForm, RuleMatch, RuleSaveReason};
use crate::preferences::{OpenWindowRow, OpenWindows, RulesState};
use crate::toolkit::component::{
    ChoiceOption, HeadingLevel, Level, Live, Look, NodeKind, NodeState, Symbol, TagTone, TextArg,
    TextRef, TreeNode,
};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, LayoutSpec, Region, SizeRule, Weight};
use crate::toolkit::names::{Measure, Spacing, Text};

use super::dialogs;
use super::rules::{short_window_label, window_label};

mod matching;
mod reach;
use matching::*;
use reach::*;

/// What the editor shows besides the form: whether it edits a rule that exists, the apply
/// switch, why the last save failed and the mark of the list of reached windows.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EditorView {
    pub editing: bool,
    pub error: Option<TextRef>,
    /// The mark before each window the rule reaches (`DrawnValues::rules`).
    pub bullet: char,
    /// The readable name of the selected application, while its identity stays in the form.
    pub app_display: Option<String>,
}

/// The key of the editor dialog under the window.
const RULE_EDITOR_KEY: &str = "rule-editor";

/// The editor dialog under `window`.
pub fn dialog_id(window: &NodeId) -> NodeId {
    dialogs::dialog_id(window, RULE_EDITOR_KEY)
}

/// The match options: the key of each and the catalog id of its text, in display order.
pub(super) const MATCHES: [(RuleMatch, &str, tessera_i18n::Message); 3] = [
    (
        RuleMatch::App,
        "app",
        tessera_i18n::ids::UI_RULE_EDITOR_MATCH_APP,
    ),
    (
        RuleMatch::TitleContains,
        "contains",
        tessera_i18n::ids::UI_RULE_EDITOR_MATCH_CONTAINS,
    ),
    (
        RuleMatch::TitleExact,
        "exact",
        tessera_i18n::ids::UI_RULE_EDITOR_MATCH_EXACT,
    ),
];

fn node(id: NodeId, kind: NodeKind, text: tessera_i18n::Message) -> TreeNode {
    TreeNode::new(id, kind).with_text(TextRef::new(text))
}

fn group(id: NodeId, text: tessera_i18n::Message, gap: Spacing) -> TreeNode {
    node(id, NodeKind::Group, text)
        .with_look(Look::FormHeading)
        .with_layout(LayoutSpec {
            gap: Some(gap),
            // `.editor h4` starts at the edge of the fields under it.
            title_inset: None,
            ..LayoutSpec::of(NodeKind::Group)
        })
}

fn line(id: NodeId) -> TreeNode {
    TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
        axis: Axis::Horizontal,
        align: Align::Center,
        gap: Some(Spacing::Related),
        // The parts flow onto a new line when the card is too narrow to hold them side by side.
        wrap: true,
        ..LayoutSpec::of(NodeKind::Group)
    })
}

/// A control with its help line under it, `Tight` apart. Under a check box the line starts at
/// its text, past the box (`.check small`).
fn with_help(id: NodeId, mut control: TreeNode, help: TextRef) -> TreeNode {
    if control.look == Look::CaptionedCheckbox {
        control.layout.note_inset = Some(Measure::RadioTitleInset);
    }
    let note = id.child("help");
    let help = TreeNode::new(note.clone(), NodeKind::Note).with_text(help);
    TreeNode::new(id, NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Tight),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(control.with_described_by([note]))
        .with_child(help)
}

/// The footer: why Save is off, Cancel and Save.
fn footer(bindings: &mut Commands, dialog: &NodeId, form: &RuleForm) -> TreeNode {
    let id = dialog.child(dialogs::FOOTER_KEY);
    let reason = form.save_reason().map(|reason| match reason {
        RuleSaveReason::Application => tessera_i18n::ids::UI_RULE_EDITOR_NEEDS_APP,
        RuleSaveReason::Title => tessera_i18n::ids::UI_RULE_EDITOR_NEEDS_TITLE,
        RuleSaveReason::Effect => tessera_i18n::ids::UI_RULE_EDITOR_NEEDS_EFFECT,
    });
    TreeNode::new(id.clone(), NodeKind::Footer)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Related),
            // The reason leads the line; Cancel and Save end it.
            buttons: Some(Align::End),
            ..LayoutSpec::of(NodeKind::Footer)
        })
        // The reason line is always there, empty when there is no reason: its text role
        // reserves the line, so the buttons never move when the reason comes or goes.
        .with_child(
            match reason {
                Some(text) => node(id.child("reason"), NodeKind::Note, text),
                None => TreeNode::new(id.child("reason"), NodeKind::Note),
            }
            // It takes what the buttons leave, so a sentence
            // does not wrap into a narrow column and grow the card.
            .with_layout(LayoutSpec {
                size: SizeRule::Fill,
                ..LayoutSpec::of(NodeKind::Note)
            }),
        )
        .with_child(command(
            bindings,
            Message::Close,
            id.child(dialogs::CANCEL_KEY),
            NodeKind::Button,
            tessera_i18n::ids::UI_RULE_EDITOR_CANCEL,
        ))
        .with_child(
            command(
                bindings,
                Message::Save,
                id.child(dialogs::SAVE_KEY),
                NodeKind::Button,
                tessera_i18n::ids::UI_RULE_EDITOR_SAVE,
            )
            .with_prominent()
            .with_enabled(form.can_save()),
        )
}

/// The editor of `form` under `window`; `view` says what else it shows. `state` answers what
/// the session offers and what the exception does.
pub fn dialog(window: &NodeId, form: &RuleForm, state: &RulesState, view: &EditorView) -> TreeNode {
    build(&mut Commands::default(), window, form, state, view)
}
pub(super) fn build(
    bindings: &mut Commands,
    window: &NodeId,
    form: &RuleForm,
    state: &RulesState,
    view: &EditorView,
) -> TreeNode {
    let id = dialog_id(window);
    let windows = state.open_windows();
    let title = if view.editing {
        tessera_i18n::ids::UI_RULES_EDIT
    } else {
        tessera_i18n::ids::UI_RULES_DIALOG_NEW
    };
    let apply = id.child("apply");
    let reached = reached_windows(form, state);
    let layout = LayoutSpec {
        region: Region::Overlay,
        pad: Some(Spacing::Page),
        gap: Some(Spacing::Section),
        // The title leads the dialog and its close button ends the title's line.
        title_gap: Some(Spacing::Heading),
        buttons: Some(Align::End),
        buttons_beside: true,
        size: SizeRule::Metric(Measure::FormDialogWidth),
        min_height: Some(Measure::FormDialogMinHeight),
        scrolls: true,
        ..LayoutSpec::of(NodeKind::Dialog)
    };
    let children = [
        bindings
            .control(
                id.child(dialogs::CLOSE_KEY),
                NodeKind::Button,
                Message::Close,
            )
            .with_symbol(Symbol::Clear)
            .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_BUTTON_CLOSE)),
        when(bindings, &id, form, state, view, &windows),
        then(bindings, &id, form, state),
        reach(&id, form, state, &reached, view.bullet),
        // Nothing to apply while no open window is reached or the rule has no effect.
        with_help(
            apply.clone(),
            command(
                bindings,
                Message::Field(Field::Apply),
                apply.child("switch"),
                NodeKind::Switch,
                tessera_i18n::ids::UI_RULE_EDITOR_APPLY_EXISTING,
            )
            .with_look(Look::CaptionedCheckbox)
            .with_state(NodeState::Checked(form.apply_existing))
            .with_enabled(!reached.is_empty() && form.effect().is_some()),
            TextRef::new(tessera_i18n::ids::UI_RULE_EDITOR_APPLY_HINT),
        ),
    ];
    dialogs::dialog(
        window,
        RULE_EDITOR_KEY,
        TextRef::new(title),
        layout,
        children
            .into_iter()
            .chain(
                view.error
                    .clone()
                    .map(|reason| banner(&id, "error", Level::Failure, [reason], None)),
            )
            .chain([footer(bindings, &id, form)]),
    )
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use tessera_i18n::Localizer;

    use super::*;
    use crate::preferences::PreferencesModel;
    use crate::toolkit::id::Surface;

    #[test]
    fn the_application_line_wraps_when_the_card_is_too_narrow() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let state = RulesState::new(
            PreferencesModel::new(&localizer),
            localizer,
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        );
        let window = NodeId::root(Surface::Preferences).child("window");
        let editor = dialog(
            &window,
            &RuleForm::default(),
            &state,
            &EditorView::default(),
        );
        let app = editor
            .children
            .iter()
            .find(|part| part.id == dialog_id(&window).child("when"))
            .and_then(|when| {
                when.children
                    .iter()
                    .find(|part| part.id == when.id.child("app"))
            })
            .expect("the When group holds the application line");
        assert_eq!(app.id, dialog_id(&window).child("when").child("app"));
        assert_eq!(app.layout.axis, Axis::Horizontal);
        assert!(app.layout.wrap, "the application line flows on when narrow");
    }
}

#[cfg(test)]
mod monitor_selector_tests {
    use std::rc::Rc;

    use tessera_i18n::Localizer;

    use super::*;
    use crate::preferences::PreferencesModel;
    use crate::toolkit::id::Surface;

    #[test]
    fn monitor_choice_follows_workspace_and_lists_any_first() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        model.rule_monitor_choices = vec![
            tessera_core::rules::StableMonitor::new("one", "Display one").unwrap(),
            tessera_core::rules::StableMonitor::new("two", "Display two").unwrap(),
        ];
        let form = RuleForm {
            area: Some(1),
            monitor: tessera_core::rules::DestinationMonitor::Any,
            monitor_choices: model.rule_monitor_choices.clone(),
            ..RuleForm::default()
        };
        let state = RulesState::new(
            model,
            Rc::clone(&localizer),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        );
        let window = NodeId::root(Surface::Preferences).child("window");
        let editor = dialog(&window, &form, &state, &EditorView::default());
        let then_id = dialog_id(&window).child("then");
        let then = editor
            .children
            .iter()
            .find(|part| part.id == then_id)
            .expect("the Then group exists");
        let workspace = then
            .children
            .iter()
            .position(|part| part.id == then_id.child("area"))
            .expect("workspace choice exists");
        let monitor = then
            .children
            .iter()
            .position(|part| part.id == then_id.child("monitor"))
            .expect("monitor choice exists below workspace choice");
        assert!(workspace < monitor);
        let choice = then.children[monitor]
            .children
            .iter()
            .find(|part| part.id == then_id.child("monitor").child("choice"))
            .expect("monitor choice control exists");
        assert_eq!(
            choice.options.first().map(|option| option.key.as_str()),
            Some("any")
        );
    }

    #[test]
    fn a_monitor_rule_says_why_no_workspace_can_be_named() {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut model = PreferencesModel::new(&localizer);
        let why = "No way to a workspace";
        model.general.workspace_assignments_unsupported = Some(why.to_owned());
        model.rule_monitor_choices = ["one", "two"]
            .map(|key| tessera_core::rules::StableMonitor::new(key, key).unwrap())
            .to_vec();
        let state = RulesState::new(
            model,
            Rc::clone(&localizer),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        );
        let window = NodeId::root(Surface::Preferences).child("window");
        let form = state.new_rule_form(None);
        let editor = dialog(&window, &form, &state, &EditorView::default());
        let then_id = dialog_id(&window).child("then");
        let then = editor.children.iter().find(|part| part.id == then_id);
        let parts = &then.expect("the Then group exists").children;
        assert!(parts.iter().any(|part| part.id == then_id.child("monitor")));
        let area = parts
            .iter()
            .find(|part| part.id == then_id.child("area"))
            .expect("the workspace line exists");
        assert!(
            area.children
                .iter()
                .all(|part| part.kind != NodeKind::Choice)
        );
        let said = |part: &TreeNode| part.text.as_ref().map(|text| text.resolve(&localizer));
        assert!(
            area.children
                .iter()
                .any(|part| said(part).as_deref() == Some(why)),
            "the editor gives the reason"
        );
    }
}
