// SPDX-License-Identifier: GPL-3.0-or-later
//! The custom layout card: the folder it reads, the sample it offers and the command that checks it.

use super::super::rows::LINE_ROW;
use super::*;
use crate::preferences::CustomLayoutStatus;

/// The key, under the head of the card shown, of the button that puts its layout in use.
pub(in crate::preferences::pages) const USE: &str = "use";

/// The key, under the card shown, of the stepper that sets how many sample windows the preview
/// draws.
pub(in crate::preferences::pages) const SAMPLE: &str = "sample-windows";

/// The control id of the row that opens the folder of the reader's own layouts (a search
/// anchor), and its place under the page.
pub(super) const FOLDER: &str = "layouts.custom-layouts-folder";

/// The button that opens the folder of the reader's own layouts, under the page `page`.
pub(in crate::preferences::pages) fn folder_button(page: &NodeId) -> NodeId {
    behavior_card(page)
        .child("custom")
        .child("card")
        .keyed("row", FOLDER)
        .child("control")
}

/// The "Open folder" recovery action button on the `custom-layout-error` banner.
pub(in crate::preferences::pages) fn custom_layout_error_action(page: &NodeId) -> NodeId {
    page.keyed("banner", "custom-layout-error").child("action")
}

/// One line for each script that fails, with its name and the reason; `None` while every script
/// is good or custom layouts are not available, when no script runs.
pub(super) fn failed_scripts(model: &PreferencesModel) -> Option<Vec<TextRef>> {
    let failures: Vec<_> = model
        .layouts
        .custom_layouts
        .iter()
        .filter_map(|script| {
            let CustomLayoutStatus::Fails(reason) = &script.status else {
                return None;
            };
            Some(TextRef::verbatim(format!("{}: {reason}", script.name)))
        })
        .collect();
    (model.custom_layouts == crate::extension::FeatureGate::Available && !failures.is_empty())
        .then_some(failures)
}

/// The copy button for the Custom JS Studio CLI helper.
pub(in crate::preferences::pages) fn cli_copy_button(page: &NodeId) -> NodeId {
    behavior_card(page)
        .child("custom")
        .child("card")
        .child("cli")
        .child("row")
        .child("copy")
}

/// The CLI subcommand selected in the Custom JS Studio helper.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum CustomCliCommand {
    #[default]
    New,
    Check,
    Watch,
}

impl CustomCliCommand {
    /// All CLI commands in display order.
    pub const ALL: [Self; 3] = [Self::New, Self::Check, Self::Watch];

    /// Stable node key for this segment.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Check => "check",
            Self::Watch => "watch",
        }
    }

    /// Parses a segment key back to a [`CustomCliCommand`].
    #[must_use]
    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "new" => Some(Self::New),
            "check" => Some(Self::Check),
            "watch" => Some(Self::Watch),
            _ => None,
        }
    }

    /// Fluent catalog id for this segment's label.
    #[must_use]
    pub const fn label_id(self) -> tessera_i18n::Message {
        match self {
            Self::New => tessera_i18n::ids::UI_LAYOUTS_CLI_NEW,
            Self::Check => tessera_i18n::ids::UI_LAYOUTS_CLI_CHECK,
            Self::Watch => tessera_i18n::ids::UI_LAYOUTS_CLI_WATCH,
        }
    }

    /// The exact CLI command string shown and copied.
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::New => "tessera layout new my-layout",
            Self::Check => "tessera layout check my-layout.js",
            Self::Watch => "tessera layout watch my-layout.js",
        }
    }
}

/// The folder of the reader's own layouts: the row that names it, its line under the title and
/// the button that opens it at the end (`row('layouts-folder', 'Pasta de layouts', …)`),
/// discovered custom JS scripts with `Valid`/`Error` tags, a segmented CLI helper
/// (`New` | `Check` | `Watch`), and while the session refused to open it, the reason.
pub(super) fn custom(
    bindings: &mut Bindings,
    page: &NodeId,
    model: &PreferencesModel,
    refused: Option<&TextRef>,
    cli_command: CustomCliCommand,
) -> TreeNode {
    let id = behavior_card(page).child("custom");
    let list = id.child("card");
    let row = list.keyed("row", FOLDER);
    let description = row.child("description");
    let locked = model.custom_layouts == crate::extension::FeatureGate::Locked;
    let requires_pro = || TextRef::new(tessera_i18n::ids::UI_FEATURE_GATE_REQUIRES_PRO);
    // While locked the layouts stay listed but none can be used: one row says so and opens Pro.
    let pro_row = locked
        .then(|| SectionId::by_slug("pro"))
        .flatten()
        .map(|pro| {
            let pro_id = list.child("pro");
            TreeNode::new(pro_id.clone(), NodeKind::ListRow)
                .with_layout(LINE_ROW)
                .with_text(requires_pro())
                .with_child(
                    TreeNode::new(pro_id.child("open"), NodeKind::Link)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_FEATURE_GATE_OPEN_PRO))
                        .with_opens(pro),
                )
        });
    let script_rows: Vec<_> = model
        .layouts
        .custom_layouts
        .iter()
        .map(|script| {
            let script_id = list.keyed("script", &script.id);
            let tag = TreeNode::new(script_id.child("status"), NodeKind::Info);
            let status = match &script.status {
                CustomLayoutStatus::Unknown => vec![],
                CustomLayoutStatus::Loads => vec![
                    tag.with_look(Look::Tag(TagTone::Brand))
                        .with_text(TextRef::new(
                            tessera_i18n::ids::UI_LAYOUTS_CUSTOM_STATUS_VALID,
                        )),
                ],
                CustomLayoutStatus::Fails(reason) => vec![
                    TreeNode::new(script_id.child("error"), NodeKind::Note)
                        .with_look(Look::Help)
                        .with_text(TextRef::verbatim(reason)),
                    tag.with_level(Level::Failure)
                        .with_look(Look::Tag(TagTone::Muted))
                        .with_text(TextRef::new(
                            tessera_i18n::ids::UI_LAYOUTS_CUSTOM_STATUS_ERROR,
                        )),
                ],
            };
            TreeNode::new(script_id, NodeKind::ListRow)
                .with_layout(LINE_ROW)
                .with_text(TextRef::verbatim(&script.name))
                .with_enabled(!locked)
                .with_disabled_reason(locked.then(requires_pro))
                .with_children(status)
        })
        .collect();
    let cli_id = list.child("cli");
    let tabs_id = cli_id.child("tabs");
    let tabs = TreeNode::new(tabs_id.clone(), NodeKind::Group)
        .with_look(Look::Segmented)
        // `.cli-studio { display: grid }`: the tabs take the line and share it.
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            lead: Some(Spacing::Stacked),
            span: Span::Full,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(CustomCliCommand::ALL.into_iter().map(|cmd| {
            bindings
                .control(
                    tabs_id.keyed("cli", cmd.key()),
                    NodeKind::Chip,
                    Message::Cli(cmd),
                )
                .with_layout(LayoutSpec {
                    size: SizeRule::Fill,
                    ..LayoutSpec::of(NodeKind::Chip)
                })
                .with_text(TextRef::new(cmd.label_id()))
                .with_state(NodeState::Checked(cmd == cli_command))
        }));
    let cli_row_id = cli_id.child("row");
    let command_row = TreeNode::new(cli_row_id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            // `.codeline { gap: 8px }`: the command keeps the room for its one line.
            gap: Some(Spacing::Tight),
            // `.cli-studio { gap: 8px }`: nearer to the tabs than the tabs are to the text.
            lead: Some(Spacing::OptionColumn),
            wrap: true,
            // `.codeline`: the command takes the line the copy button leaves.
            span: Span::Full,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(cli_row_id.child("command"), NodeKind::Info)
                .with_layout(LayoutSpec {
                    // `.codeline code { min-width: 160px }`: past it the command wraps.
                    size: SizeRule::AtLeast(Measure::AgentCommandMinWidth),
                    wrap: true,
                    ..LayoutSpec::of(NodeKind::Info)
                })
                .with_look(Look::Command)
                .with_selectable(true)
                .with_text(TextRef::verbatim(cli_command.command())),
        )
        .with_child(
            bindings
                .control(cli_copy_button(page), NodeKind::Button, Message::Copy)
                .with_symbol(Symbol::Copy)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CLI_COPY))
                .with_read_only(),
        );
    // `.row.stack`: the title and its line, then the tabs and the command under them.
    let cli_group = TreeNode::new(cli_id.clone(), NodeKind::ListRow)
        .with_layout(LayoutSpec {
            axis: Axis::Vertical,
            align: Align::Stretch,
            title_gap: Some(Spacing::Help),
            gap: Some(Spacing::Stacked),
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CLI_TITLE))
        .with_child(
            TreeNode::new(cli_id.child("description"), NodeKind::Note)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CLI_DESCRIPTION))
                .with_look(Look::Help)
                .with_layout(LayoutSpec {
                    wrap_at: Some(Measure::RowDescriptionChars),
                    ..LayoutSpec::of(NodeKind::Note)
                }),
        )
        .with_child(tabs)
        .with_child(command_row);
    let folder_row = TreeNode::new(row, NodeKind::ListRow)
        .with_layout(LINE_ROW)
        .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_FOLDER_LABEL))
        // `.copy>p { max-width: 64ch }`, as the line of every row of settings.
        .with_child(
            TreeNode::new(description.clone(), NodeKind::Note)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_FOLDER_HINT))
                .with_look(Look::Help)
                .with_layout(LayoutSpec {
                    wrap_at: Some(Measure::RowDescriptionChars),
                    ..LayoutSpec::of(NodeKind::Note)
                }),
        )
        .with_child(
            bindings
                .control(folder_button(page), NodeKind::Button, Message::Folder)
                .with_text(TextRef::new(
                    tessera_i18n::ids::UI_BUTTON_OPEN_CUSTOM_LAYOUTS_FOLDER,
                ))
                .with_accessible_name(TextRef::new(
                    tessera_i18n::ids::UI_LABEL_OPEN_CUSTOM_LAYOUTS_FOLDER,
                ))
                .with_described_by([description])
                .with_anchor(FOLDER)
                .with_read_only(),
        );
    // The scripts, then where they live and how to make one (`scriptRows + row(...)`).
    let rows = super::super::rows::card_at(
        list,
        pro_row
            .into_iter()
            .chain(script_rows)
            .chain([folder_row, cli_group])
            .collect(),
    );
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_text(TextRef::new(tessera_i18n::ids::UI_SECTION_LAYOUTS_CUSTOM))
        .with_heading(HeadingLevel::Two)
        .with_child(rows)
        .with_children(refused.map(|reason| refusal(&id, reason.clone())))
}
