// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page of the Preferences window: the cycle (a row per layout, with its
//! picture, and the row that adds one) beside the card of the layout shown, the "Where to use"
//! table with the two switches above it, the generic rows of the section and the behavior
//! groups, with the button that opens the folder of the reader's own layouts.
//!
//! Everything comes from [`CycleState`], [`PreferencesModel`] and the refusals the page
//! state keeps; this builder keeps nothing. Every text is a catalog id: a name the session
//! gave (an area, a monitor) travels as data in the sentence that carries it.

use crate::view_model::pages::layouts::{
    AreaRow, area_title, areas, cell_layout, monitors, option, use_place,
};
use tessera_core::layout::LayoutId;

use super::super::edit::{ControlId, slider_bounds};
use super::super::layout_cycle::{CycleState, SAMPLE_WINDOWS_MAX, SAMPLE_WINDOWS_MIN};
use super::super::navigation::SectionId;
use super::super::{
    ArrangementChoice, LAYOUT_ENTRIES, PreferencesChange, PreferencesModel, layout_entry,
    layout_message,
};
use super::rows::LINE_ROW;
use super::rows::refusal;

use super::{cards, previews};
use crate::toolkit::component::{
    ChoiceOption, HeadingLevel, Level, Look, NodeKind, NodeState, NumberState, PreviewSpacing,
    Symbol, TagTone, TextArg, TextRef, TreeNode,
};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{
    Align, Axis, Columns, Compact, LayoutSpec, SharedExtent, SizeRule, Span, Weight,
};
use crate::toolkit::names::{Color, Measure, Spacing, Text};
use crate::view_model::LAYOUTS_WHERE_TITLE;

mod behavior;
mod custom;
mod detail;
mod gallery;
mod ids;
mod table;
pub use behavior::*;
pub use custom::*;
use detail::*;
pub use gallery::*;
pub use ids::*;
pub use table::*;

/// The reason the last input was refused, under the part of the page it changed: the line
/// under the gallery (the cycle, the main pane), `error` under the page, the one in the row of the
/// number of main windows, `error` under that number, the one under the
/// table ("Where to use"), `error` under the `where` group, or the one under the folder button,
/// `error` under the `custom` group. Each is a failure feedback node that exists only while the
/// refusal stands.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Refusals {
    pub gallery: Option<TextRef>,
    pub count: Option<TextRef>,
    pub table: Option<TextRef>,
    pub folder: Option<TextRef>,
    pub cli_command: CustomCliCommand,
}

pub(super) fn custom_visible(model: &PreferencesModel) -> bool {
    crate::preferences::navigation::anchor_of_key(custom::FOLDER)
        .is_some_and(|anchor| model.features.shows(anchor.requires))
}

/// The structure of a field of the page: one value column wide ([`Measure::ValueWidth`]), the
/// choice that adds a layout and every column of the "Where to use" table. A library gives the
/// area name that leads each row of the table the same width, so the columns line up.
fn field(kind: NodeKind) -> LayoutSpec {
    if kind == NodeKind::Choice {
        // A choice is a value column wide at the least and keeps the width of its widest
        // option, up to a popup.
        return LayoutSpec {
            size: SizeRule::AtLeast(Measure::ValueWidth),
            max_width: Some(Measure::PopupMaxWidth),
            ..LayoutSpec::of(kind)
        };
    }
    LayoutSpec {
        size: SizeRule::Metric(Measure::ValueWidth),
        ..LayoutSpec::of(kind)
    }
}

/// The layouts a cell of the table "Where to use" offers: those of `cycle` and `current`, the
/// one it holds now, in gallery order, with `current` selected.
fn cell_layouts(cycle: &[LayoutId], current: LayoutId) -> (Vec<ChoiceOption>, Option<usize>) {
    let offered: Vec<LayoutId> = LAYOUT_ENTRIES
        .iter()
        .map(|entry| entry.id)
        .filter(|id| *id == current || cycle.contains(id))
        .collect();
    (
        offered.iter().map(|id| option(*id)).collect(),
        offered.iter().position(|id| *id == current),
    )
}

/// The page of the Layouts section under `content`.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SectionId::Layouts.id())
}

/// The page, a group under `content`: the cycle beside the card of the layout shown, each
/// refusal of the gallery under them, "Where to use", the `settings` the generic rows of the
/// section add ([`super::rows::rows`]), the output suggestions and the behavior: the open behavior groups, under no heading of
/// their own, each title outside its own list (the rows of new windows and of the limits, then
/// the folder of the reader's layouts).
pub fn page(
    content: &NodeId,
    state: &CycleState,
    model: &PreferencesModel,
    refusals: &Refusals,
    settings: Vec<TreeNode>,
) -> TreeNode {
    bound_page(
        content,
        state,
        model,
        refusals,
        settings,
        &mut Bindings::default(),
    )
}

#[derive(Clone, Copy)]
pub(super) enum Message {
    Show(usize),
    Sample,
    Add,
    Use,
    Remove,
    Move,
    Cell(usize, usize),
    Folder,
    Cli(CustomCliCommand),
    Copy,
    Control,
}

pub(super) type Bindings = super::state::Bindings<Message>;

pub(super) fn bound_page(
    content: &NodeId,
    state: &CycleState,
    model: &PreferencesModel,
    refusals: &Refusals,
    settings: Vec<TreeNode>,
    bindings: &mut Bindings,
) -> TreeNode {
    let id = page_id(content);
    let (mut grouped, mut rows): (Vec<_>, Vec<_>) = settings.into_iter().partition(|group| {
        BEHAVIOR_GROUPS
            .into_iter()
            .any(|key| group.id == id.keyed("group", key))
    });
    rows.iter_mut().for_each(behavior::number_fields);
    let main_pane = main_pane_step(&id, &mut grouped);
    let visible = custom_visible(model);
    let mut folder = visible.then(|| {
        custom(
            bindings,
            &id,
            model,
            refusals.folder.as_ref(),
            refusals.cli_command,
        )
    });
    let groups = behavior_groups(&id)
        .into_iter()
        .filter_map(|group_id| {
            let group = match group_id.key("group") {
                Some(key) => {
                    let at = grouped
                        .iter()
                        .position(|group| group.id == id.keyed("group", key))?;
                    grouped.remove(at)
                }
                None => folder.take()?,
            };
            Some(behavior_group(group, group_id))
        })
        .collect();
    let children = [
        failed_scripts(model).filter(|_| visible).map(|failures| {
            bindings
                .0
                .insert(custom_layout_error_action(&id), Message::Folder);
            let mut banner = super::notices::banner(
                &id,
                "custom-layout-error",
                Level::Failure,
                std::iter::once(TextRef::new(
                    tessera_i18n::ids::UI_LAYOUTS_CUSTOM_ERROR_TITLE,
                ))
                .chain(failures),
                Some(TextRef::new(
                    tessera_i18n::ids::UI_BUTTON_OPEN_CUSTOM_LAYOUTS_FOLDER,
                )),
            );
            super::notices::band_shape(&mut banner, true);
            if let Some(open) = banner.children.last_mut() {
                open.read_only = true;
            }
            banner
        }),
        Some(split(
            bindings,
            &id,
            state,
            model,
            refusals.count.as_ref(),
            main_pane,
        )),
        refusals.gallery.clone().map(|reason| refusal(&id, reason)),
        Some(where_to_use(
            bindings,
            &id,
            model,
            state.cycle(),
            refusals.table.as_ref(),
        )),
    ]
    .into_iter()
    .flatten()
    .chain(rows)
    .chain(suggestions(&id, model))
    .chain([behavior(&id, groups)]);
    let page = TreeNode::new(id.clone(), NodeKind::Group)
        .with_anchor("layouts.page")
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(children);
    super::shell::headed(page, SectionId::Layouts, model, None)
}

/// The "Monitors" group: a card with one row per connected output, its name over its width,
/// measured or estimated, and its shape as a tag when it is not a standard one. `None` without
/// an output to show.
fn suggestions(page: &NodeId, model: &PreferencesModel) -> Option<TreeNode> {
    use tessera_core::layout::OutputClass;
    if model.layout_suggestions.is_empty() {
        return None;
    }
    let id = page.child("suggestions");
    let card = id.child("card");
    let rows: Vec<TreeNode> = model
        .layout_suggestions
        .iter()
        .map(|row| {
            let row_id = card.keyed("output", row.output.clone());
            let copy = row_id.child("copy");
            let class = match row.class {
                OutputClass::Portrait => {
                    Some(tessera_i18n::ids::UI_LAYOUTS_SUGGESTION_CLASS_PORTRAIT)
                }
                OutputClass::Ultrawide => {
                    Some(tessera_i18n::ids::UI_LAYOUTS_SUGGESTION_CLASS_ULTRAWIDE)
                }
                OutputClass::SuperUltrawide => {
                    Some(tessera_i18n::ids::UI_LAYOUTS_SUGGESTION_CLASS_SUPER_ULTRAWIDE)
                }
                OutputClass::Large => Some(tessera_i18n::ids::UI_LAYOUTS_SUGGESTION_CLASS_LARGE),
                OutputClass::Standard => None,
            };
            let width = if row.measured {
                tessera_i18n::ids::UI_LAYOUTS_WIDTH_MEASURED
            } else {
                tessera_i18n::ids::UI_LAYOUTS_WIDTH_ESTIMATED
            };
            TreeNode::new(row_id.clone(), NodeKind::ListRow)
                .with_look(Look::FormRow)
                .with_layout(LINE_ROW)
                .with_child(
                    TreeNode::new(copy.clone(), NodeKind::Group)
                        .with_layout(LayoutSpec {
                            gap: Some(Spacing::RowDescription),
                            size: SizeRule::Fill,
                            ..LayoutSpec::of(NodeKind::Group)
                        })
                        .with_child(
                            TreeNode::new(copy.child("name"), NodeKind::Info)
                                .with_text(TextRef::verbatim(row.name.clone())),
                        )
                        .with_child(
                            TreeNode::new(copy.child("width"), NodeKind::Note)
                                .with_text(
                                    TextRef::new(width)
                                        .arg("mm", TextArg::Count(i64::from(row.width_mm))),
                                )
                                .with_look(Look::Help),
                        ),
                )
                .with_children(class.map(|class| {
                    TreeNode::new(row_id.child("class"), NodeKind::Info)
                        .with_text(TextRef::new(class))
                        .with_look(Look::Tag(TagTone::Muted))
                }))
        })
        .collect();
    Some(
        TreeNode::new(id, NodeKind::Group)
            .with_text(TextRef::new(tessera_i18n::ids::UI_SECTION_LAYOUTS_MONITORS))
            .with_heading(HeadingLevel::Two)
            .with_child(super::rows::card_at(card, rows).with_anchor("layouts.suggestion")),
    )
}

#[cfg(test)]
mod page_order_tests {
    use super::*;
    use crate::preferences::LayoutSuggestionRow;
    use crate::toolkit::id::Surface;
    use tessera_core::layout::OutputClass;

    /// The output suggestions follow the generic rows of the section ("On startup").
    #[test]
    fn suggestions_follow_the_generic_rows() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.layout_suggestions = vec![LayoutSuggestionRow {
            output: "DP-2".to_owned(),
            name: "DP-2".to_owned(),
            class: OutputClass::Portrait,
            width_mm: 340,
            measured: false,
            layout: None,
        }];
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let id = page_id(&content);
        let initial = id.keyed(
            "group",
            tessera_i18n::ids::UI_SECTION_LAYOUTS_INITIAL.as_str(),
        );
        let settings = vec![TreeNode::new(initial.clone(), NodeKind::Group)];
        let state = CycleState::new(&model, &localizer);
        let shown = page(&content, &state, &model, &Refusals::default(), settings);
        let page = std::iter::once(&shown)
            .chain(shown.children.iter())
            .find(|node| node.id == id)
            .expect("the page group");
        let at = |wanted: &NodeId| page.children.iter().position(|node| &node.id == wanted);
        let suggestions = at(&id.child("suggestions")).expect("the suggestions");
        let rows = at(&initial).expect("the generic rows");
        assert!(rows < suggestions, "the suggestions follow \"On startup\"");
    }

    /// The monitors stand as a titled group whose card holds one row per output: the name and
    /// width beside the shape, never loose lines under the rows above.
    #[test]
    fn the_suggestions_are_a_titled_card_of_monitor_rows() {
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.layout_suggestions = vec![LayoutSuggestionRow {
            output: "DP-2".to_owned(),
            name: "DP-2".to_owned(),
            class: OutputClass::Portrait,
            width_mm: 340,
            measured: false,
            layout: None,
        }];
        let page = page_id(&NodeId::root(Surface::Preferences).child("content"));
        let group = suggestions(&page, &model).expect("the monitors");
        assert_eq!(
            group.text,
            Some(TextRef::new(tessera_i18n::ids::UI_SECTION_LAYOUTS_MONITORS))
        );
        assert_eq!(group.heading, Some(HeadingLevel::Two));
        let [card] = group.children.as_slice() else {
            panic!("the group holds its card alone: {:?}", group.children);
        };
        assert_eq!(card.kind, NodeKind::Card);
        let [row] = card.children.as_slice() else {
            panic!("one row per output: {:?}", card.children);
        };
        assert_eq!((row.kind, &row.look), (NodeKind::ListRow, &Look::FormRow));
        let tag = row
            .children
            .iter()
            .find(|child| child.look == Look::Tag(TagTone::Muted))
            .expect("the shape is a tag");
        assert_eq!(
            tag.text,
            Some(TextRef::new(
                tessera_i18n::ids::UI_LAYOUTS_SUGGESTION_CLASS_PORTRAIT
            ))
        );
    }
}

#[cfg(test)]
mod gallery_order_tests {
    use super::{LayoutId, area_title, gallery_order};
    use crate::toolkit::component::{TextArg, TextRef};
    #[test]
    fn gallery_has_every_layout_once() {
        for layout in LayoutId::ALL {
            assert_eq!(gallery_order().filter(|&id| id == layout).count(), 1);
        }
        assert_eq!(gallery_order().count(), LayoutId::ALL.len());
    }

    #[test]
    fn area_title_keeps_catalog_text_and_verbatim_names() {
        let catalog =
            TextRef::new(tessera_i18n::ids::UI_WORKSPACE_NAME).arg("number", TextArg::Count(2));
        assert_eq!(area_title(&TextArg::Text(catalog.clone())), catalog);
        assert_eq!(
            area_title(&TextArg::Data("work".to_owned())),
            TextRef::verbatim("work")
        );
        assert_eq!(area_title(&TextArg::Count(3)), TextRef::verbatim("3"));
        assert_eq!(
            area_title(&TextArg::Shortcut("Super+1".to_owned())),
            TextRef::verbatim("Super+1")
        );
    }
}
