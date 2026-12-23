// SPDX-License-Identifier: GPL-3.0-or-later
//! The folds of the About page: their keys, ids and the fold node.

use super::*;

/// The folds of the Help group of the About page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FoldKey {
    Report,
    Recovery,
    Advanced,
    License,
}

impl FoldKey {
    /// The name of the fold in the tree.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Report => "report",
            Self::Recovery => "recovery",
            Self::Advanced => "advanced",
            Self::License => "license",
        }
    }

    /// The title of the header of the fold.
    pub(super) const fn title(self) -> tessera_i18n::Message {
        match self {
            Self::Report => tessera_i18n::ids::UI_SECTION_DEBUG_DETAILS,
            Self::Recovery => tessera_i18n::ids::UI_SECTION_DEBUG_RECOVERY,
            Self::Advanced => tessera_i18n::ids::UI_SECTION_DEBUG_ADVANCED,
            Self::License => tessera_i18n::ids::UI_LABEL_ABOUT_LICENSE,
        }
    }

    /// Whether the fold shows its body until the reader says otherwise.
    pub(super) const fn open(self) -> bool {
        false
    }
}

/// The folds of the Help group of the About page, in page order.
pub(super) const FOLD_KEYS: [FoldKey; 4] = [
    FoldKey::Report,
    FoldKey::Recovery,
    FoldKey::Advanced,
    FoldKey::License,
];

/// Everything the page lets the reader do: the report to share and the button that copies it,
/// the recovery actions side by side under the line that says what they keep, the advanced log
/// switch and the license with the button that opens its whole text. The four folds are the
/// rows of one card under the Help heading, in page order.
pub(super) fn help(
    bindings: &mut Commands,
    page: &NodeId,
    state: &AboutState,
    model: &PreferencesModel,
) -> TreeNode {
    let id = help_id(page);
    use crate::preferences::problems::label;
    let log = model.debug.log_folder.as_ref().map(|folder| {
        diagnostics::Warning {
            detail: Some(folder.clone()),
            button: Some((Action::OpenLog, label("ui-problem-open"))),
            ..diagnostics::Warning::title("log", label("ui-problem-log"))
        }
        .node(bindings, page, &id.child("card"))
    });
    let folds = FOLD_KEYS
        .into_iter()
        .map(|key| fold_node(bindings, key, page, state, model));
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_text(TextRef::new(tessera_i18n::ids::UI_SECTION_ABOUT_HELP))
        .with_heading(HeadingLevel::Two)
        .with_child(ruled_card(&id, log.into_iter().chain(folds)))
}

/// The id of the Help group under the page `page`.
pub(super) fn help_id(page: &NodeId) -> NodeId {
    page.child("help")
}

/// The id of the Warnings group under the page `page`.
pub(super) fn warnings_id(page: &NodeId) -> NodeId {
    page.keyed("group", "warnings")
}

/// The id of the row of the shortcut conflicts of the Warnings card under the page `page`.
pub(super) fn conflicts_row(page: &NodeId) -> NodeId {
    warnings_id(page).child("card").keyed("row", "conflicts")
}

/// The id of the Session group under the page `page`.
pub(super) fn session_id(page: &NodeId) -> NodeId {
    page.keyed("group", "session")
}

/// The id of the fold `fold` of the Help group under the page `page`.
pub(super) fn fold_id(page: &NodeId, fold: &'static str) -> NodeId {
    help_id(page).child("card").child(fold)
}

/// The fold of the page `page` that the node `node` names, `None` for any other node.
pub(super) fn fold_at(page: &NodeId, node: &NodeId) -> Option<FoldKey> {
    FOLD_KEYS
        .into_iter()
        .find(|key| &fold_id(page, key.name()) == node)
}

/// The fold `node` of the page `page` was pressed: it opens or closes. `false` when the node
/// names no fold of the page.
pub fn toggle_fold(folds: &mut FoldState, page: &NodeId, node: &NodeId) -> bool {
    let Some(key) = fold_at(page, node) else {
        return false;
    };
    let id = fold_id(page, key.name());
    folds.toggle(&id, key.open());
    true
}

/// The fold `key` of the Help group: its header, with the note beside the title that says what
/// it holds, over the body it keeps.
pub(super) fn fold_node(
    bindings: &mut Commands,
    key: FoldKey,
    page: &NodeId,
    state: &AboutState,
    model: &PreferencesModel,
) -> TreeNode {
    let fold_id = fold_id(page, key.name());
    let id = fold_id.child("body");
    let (summary, body) = match key {
        // The fold of the report to share: the technical report of the session and the
        // button that copies it.
        FoldKey::Report => (
            TextRef::new(tessera_i18n::ids::UI_ABOUT_FOLD_REPORT_NOTE),
            vec![
                TreeNode::new(id.child("text"), NodeKind::Info)
                    .with_state(NodeState::Text(state.report()))
                    .with_selectable(true)
                    .with_look(Look::Report)
                    .with_layout(LayoutSpec {
                        text: Some(Text::Mono),
                        pad: Some(Spacing::ControlPadH),
                        ..LayoutSpec::of(NodeKind::Info)
                    }),
                TreeNode::new(id.child("actions"), NodeKind::Group)
                    .with_layout(LayoutSpec {
                        align: Align::Start,
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_child(
                        action_button(
                            bindings,
                            page,
                            Action::CopyReport,
                            TextRef::new(tessera_i18n::ids::UI_BUTTON_COPY_DEBUG_INFO),
                        )
                        .with_symbol(Symbol::Copy),
                    ),
            ],
        ),
        // The fold of the recovery: the three actions the tray's Help submenu offers, side
        // by side under the line that says what they keep.
        FoldKey::Recovery => (
            TextRef::new(tessera_i18n::ids::UI_ABOUT_FOLD_RECOVERY_NOTE),
            vec![
                TreeNode::new(id.child("hint"), NodeKind::Note)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_DEBUG_RECOVERY_HINT)),
                TreeNode::new(id.child("buttons"), NodeKind::Group)
                    .with_layout(LayoutSpec {
                        axis: Axis::Horizontal,
                        gap: Some(Spacing::Related),
                        wrap: true,
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_children(
                        [
                            (
                                Action::ResetLayouts,
                                tessera_i18n::ids::UI_BUTTON_RESET_LAYOUTS,
                            ),
                            (Action::Relaunch, tessera_i18n::ids::UI_TRAY_RELAUNCH),
                            (Action::Quit, tessera_i18n::ids::UI_TRAY_QUIT),
                        ]
                        .map(|(action, text)| {
                            action_button(bindings, page, action, TextRef::new(text))
                        }),
                    ),
            ],
        ),
        // The fold of the advanced log: the switch that says what the session prints, and the
        // note that says what it is for. The switch carries the control id of the setting, so
        // the peer sends the change the setting stands for.
        FoldKey::Advanced => (
            TextRef::new(tessera_i18n::ids::UI_ABOUT_FOLD_LOG_NOTE),
            vec![debug_info_row(bindings, &id, model)],
        ),
        // The fold of the license: the line that names it, the summary of what it grants and
        // the buttons that open its whole text on the site and the notices of the third-party code.
        FoldKey::License => (
            license_note(state),
            vec![
                TreeNode::new(id.child("text"), NodeKind::Note)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_ABOUT_LICENSE_SUMMARY))
                    .with_layout(LayoutSpec {
                        min_height: Some(Measure::LicenseSummaryMinHeight),
                        ..LayoutSpec::of(NodeKind::Note)
                    }),
                TreeNode::new(id.child("actions"), NodeKind::Group)
                    .with_layout(LayoutSpec {
                        axis: Axis::Horizontal,
                        gap: Some(Spacing::Related),
                        wrap: true,
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_children(
                        [
                            (
                                Action::ViewLicense,
                                tessera_i18n::ids::UI_BUTTON_ABOUT_VIEW_LICENSE,
                            ),
                            (
                                Action::ThirdPartyLicenses,
                                tessera_i18n::ids::UI_BUTTON_ABOUT_THIRD_PARTY_LICENSES,
                            ),
                        ]
                        .map(|(action, text)| {
                            action_button(bindings, page, action, TextRef::new(text))
                        }),
                    ),
            ],
        ),
    };
    let mut body = TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            pad: Some(Spacing::ControlPadH),
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(body);
    if key == FoldKey::License
        && let Some(failure) = &state.license_failure
    {
        body = body.with_child(
            TreeNode::new(id.child("open-failure"), NodeKind::Note)
                .with_text(failure.clone())
                .with_level(Level::Failure)
                .with_live(Live::Polite),
        );
    }
    bindings
        .0
        .insert(fold_id.clone(), Message::Fold(key.open()));
    let fold = Fold::new(fold_id, TextRef::new(key.title()), summary, key.open());
    // Once the window turns compact the note of the header stands under the title and wraps, as
    // a row of the page stacks its parts.
    let node = fold.node(&state.folds, vec![body]).with_layout(LayoutSpec {
        compact: Compact::Stack,
        ..LayoutSpec::of(NodeKind::Fold)
    });
    match key {
        // The search names the license by the fold that holds it.
        FoldKey::License => node.with_anchor("about.license"),
        _ => node,
    }
}
