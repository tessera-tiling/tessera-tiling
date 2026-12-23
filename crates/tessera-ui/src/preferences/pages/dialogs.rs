// SPDX-License-Identifier: GPL-3.0-or-later
//! The secondary surfaces of the Preferences window: a question that asks before a
//! change, a sheet that holds a choice and a dialog that holds a form. Each is one node under
//! the window; the library realizes it as a native alert, sheet or dialog and removes it by id
//! when [`DialogsState`] says nothing is open.
//!
//! A [`NodeKind::Question`] has this rule, which every library follows and the snapshot pins:
//! its text is the title, then come its children in this order: the body, the `cancel` button
//! and the `confirm` button. The cancel button is the default one, so Enter never confirms;
//! Escape and closing the window answer cancel. A destructive question carries
//! [`Level::Failure`] and the library draws its confirm button as destructive. No size and no
//! colour is declared here, and every text is a catalog id with its arguments. The question
//! declares its spaces by name: [`Spacing::Page`] around its content and [`Spacing::Related`]
//! between the body and the buttons and between the two buttons. It
//! declares the rest as layout data too, and the library reads it from the node: the two
//! buttons share one line at the end ([`LayoutSpec::buttons`]), the body wraps at
//! [`Measure::DescriptionChars`] characters ([`LayoutSpec::wrap_at`]), and a question, a sheet
//! and a dialog sit at the centre of their owner window ([`LayoutSpec::anchor`]). A sheet holds
//! its children [`Spacing::Related`] apart under the close button.
//!
//! A [`NodeKind::Dialog`] is the page-level dialog of a form ([`dialog`]). The caller declares
//! its size by name in the [`LayoutSpec`] (`size`, `min_height`); the library reads it through
//! [`dialog_size`](crate::toolkit::layout::dialog_size) and converts the unit. The rule editor
//! is one.
//!
//! [`behavior`] declares how each of the three acts as a window: modal, not
//! resizable, what Escape sends and what its height rule is. A library realizes the answer
//! and decides none of it.

mod state;

pub use state::{
    CheatSheetEntry, DialogGeneration, DialogRefusal, DialogRequest, DialogResult, DialogsState,
};

use tessera_core::layout::LayoutId;

use super::{cards, previews};
use crate::integration::{IntegrationAction, IntegrationStatus, action_label_id};
use crate::preferences::{layout_entry, layout_message};
use crate::toolkit::component::{
    Level, Look, NodeKind, Symbol, TagTone, TextArg, TextRef, TreeNode,
};
use crate::toolkit::design_values::DesignValues;
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::{Axis, LayoutSpec, SizeRule, Weight};
use crate::toolkit::names::{Measure, Spacing};

/// The key of the layout-reset confirmation.
const RESET_KEY: &str = "reset-layouts";
/// The key of the consent question of an integration change.
const CONSENT_KEY: &str = "consent";
/// The key of the button that cancels a question.
pub const CANCEL_KEY: &str = "cancel";
/// The key of the button that confirms a question.
pub const CONFIRM_KEY: &str = "confirm";
/// The key of the button that closes a sheet or a dialog.
pub const CLOSE_KEY: &str = "close";
/// The key of the footer of the rule editor.
pub const FOOTER_KEY: &str = "footer";
/// The key of the button that saves the rule editor.
pub const SAVE_KEY: &str = "save";
/// The key of the sheet "Add to the cycle".
const ADD_KEY: &str = "add-to-cycle";
/// The key of the keyboard shortcuts cheat sheet.
const CHEAT_SHEET_KEY: &str = "shortcuts-cheat-sheet";

/// The window every secondary surface of Preferences sits under.
pub fn window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// The id of the question `key` under `window`.
pub fn question_id(window: &NodeId, key: &str) -> NodeId {
    window.keyed("question", key)
}
/// The id of the confirm button of `question`.
pub fn confirm_button_id(question: &NodeId) -> NodeId {
    question.child(CONFIRM_KEY)
}

/// The id of the sheet `key` under `window`.
pub fn sheet_id(window: &NodeId, key: &str) -> NodeId {
    window.keyed("sheet", key)
}

/// The kind segment of a dialog id.
const DIALOG_KIND: &str = "dialog";

/// The id of the dialog `key` under `window`.
pub fn dialog_id(window: &NodeId, key: &str) -> NodeId {
    window.keyed(DIALOG_KIND, key)
}

/// The button Enter presses on `surface`, declared here so no library picks one: a question
/// is cancel (Enter never confirms, whatever the question asks), a sheet is its close button
/// and the rule editor's form is Save. `None` for any other node.
pub fn default_button(surface: &TreeNode) -> Option<NodeId> {
    match surface.kind {
        NodeKind::Question => Some(surface.id.child(CANCEL_KEY)),
        NodeKind::Sheet => Some(surface.id.child(CLOSE_KEY)),
        NodeKind::Dialog if surface.id == super::rule_editor::dialog_id(&window_id()) => {
            Some(surface.id.child(FOOTER_KEY).child(SAVE_KEY))
        }
        _ => None,
    }
}

/// The control focused when a secondary surface first opens.
pub fn initial_focus(surface: &NodeId) -> Option<NodeId> {
    (surface == &super::rule_editor::dialog_id(&window_id()))
        .then(|| surface.child("when").child("app").child("entry"))
}

/// The footer held at the bottom of a secondary surface, if it has one.
pub fn anchored_footer(surface: &NodeId) -> Option<NodeId> {
    (surface == &super::rule_editor::dialog_id(&window_id())).then(|| surface.child(FOOTER_KEY))
}

/// How a secondary surface acts as a window. [`behavior`] declares it once and every library
/// realizes it: no library decides modality, resizing, Escape or the height on its own.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DialogBehavior {
    /// The surface blocks the window it sits over until it closes.
    pub modal: bool,
    /// The surface is attached to its owner rather than a separate floating window.
    pub attached_to_owner: bool,
    /// The user can resize the surface.
    pub resizable: bool,
    /// What Escape does: the library sends [`Edit::Press`](crate::preferences::edit::Edit) on
    /// this node of the surface, as if the user pressed its button, and closes nothing itself;
    /// [`DialogsState`] or the page state answers. `None` when the surface has no such button.
    pub escape: Option<NodeId>,
    /// The height the surface opens at.
    pub height: DialogHeight,
}

/// The surface behind a secondary window's content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DialogBackground {
    /// The same page colour as the preferences window.
    Page,
}

impl DialogBehavior {
    /// The background of every secondary surface.
    pub const fn background(&self) -> DialogBackground {
        DialogBackground::Page
    }
}

/// The height rule of a secondary surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DialogHeight {
    /// The content decides: no height is declared.
    Content,
    /// At least this measure, whatever the content takes ([`LayoutSpec::min_height`]).
    Least(Measure),
}

/// How `surface` acts as a window; `None` for any node that is not a question, a sheet or a
/// dialog. All three are modal and fixed in size. Escape answers what its cancel or close
/// button answers (the same node as the button Enter presses on a question and a sheet), and
/// the height is the `min_height` the node declares.
pub fn behavior(surface: &TreeNode) -> Option<DialogBehavior> {
    let button = match surface.kind {
        NodeKind::Question => CANCEL_KEY,
        NodeKind::Sheet | NodeKind::Dialog => CLOSE_KEY,
        _ => return None,
    };
    let button = surface.id.child(button);
    Some(DialogBehavior {
        modal: true,
        attached_to_owner: true,
        resizable: false,
        escape: surface
            .children
            .iter()
            .any(|child| child.id == button)
            .then_some(button),
        height: surface
            .layout
            .min_height
            .map_or(DialogHeight::Content, DialogHeight::Least),
    })
}

/// The words of a question. The cancel button is the default one whatever the question asks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuestionContent {
    pub title: TextRef,
    pub body: TextRef,
    pub confirm: TextRef,
    pub cancel: TextRef,
    /// Whether the confirm button deletes or turns something off: the node carries
    /// [`Level::Failure`] and the library draws the button as destructive.
    pub destructive: bool,
}

fn button(id: NodeId, text: TextRef) -> TreeNode {
    TreeNode::new(id, NodeKind::Button).with_text(text)
}

/// The question `key` under `window`: the title, the body, the `cancel` button, then the
/// `confirm` button.
pub fn question(window: &NodeId, key: &str, content: QuestionContent) -> TreeNode {
    question_wrapped(window, key, content, Some(Measure::DescriptionChars))
}

/// [`question`] whose body wraps at `wrap_at`, or not at all when `None`.
fn question_wrapped(
    window: &NodeId,
    key: &str,
    content: QuestionContent,
    wrap_at: Option<Measure>,
) -> TreeNode {
    let id = question_id(window, key);
    TreeNode::new(id.clone(), NodeKind::Question)
        .with_text(content.title)
        .with_level(if content.destructive {
            Level::Failure
        } else {
            Level::Info
        })
        .with_layout(LayoutSpec {
            title_gap: LayoutSpec::of(NodeKind::Question).title_gap,
            pad: LayoutSpec::of(NodeKind::Question).pad,
            buttons: LayoutSpec::of(NodeKind::Question).buttons,
            // A question uses the plain sheet width.
            size: SizeRule::Metric(Measure::FormDialogWidth),
            ..LayoutSpec::of(NodeKind::Dialog)
        })
        .with_child(
            TreeNode::new(id.child("body"), NodeKind::Note)
                .with_text(content.body)
                .with_layout(LayoutSpec {
                    wrap_at,
                    ..LayoutSpec::of(NodeKind::Note)
                }),
        )
        .with_child(button(id.child(CANCEL_KEY), content.cancel))
        .with_child(
            button(confirm_button_id(&id), content.confirm)
                .with_prominent()
                .with_layout(LayoutSpec {
                    lead: Some(Spacing::Related),
                    ..LayoutSpec::of(NodeKind::Button)
                }),
        )
}

/// The non-destructive question that restores layouts from configuration.
pub fn reset_layouts(window: &NodeId) -> TreeNode {
    question_wrapped(
        window,
        RESET_KEY,
        QuestionContent {
            title: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_TITLE),
            body: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_BODY),
            confirm: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM),
            cancel: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CANCEL),
            destructive: false,
        },
        None,
    )
}

/// The consent question of `action` on the integration `status` reports. Removing is
/// destructive, installing is not.
pub fn consent(window: &NodeId, action: IntegrationAction, status: &IntegrationStatus) -> TreeNode {
    let (title, body, confirm) = match action {
        IntegrationAction::Install => (
            action_label_id(action, &status.state),
            tessera_i18n::ids::UI_INTEGRATION_CONSENT_INSTALL,
            tessera_i18n::ids::UI_INTEGRATION_CONFIRM_INSTALL,
        ),
        IntegrationAction::Remove => (
            tessera_i18n::ids::UI_INTEGRATION_ACTION_REMOVE,
            tessera_i18n::ids::UI_INTEGRATION_CONSENT_REMOVE,
            tessera_i18n::ids::UI_INTEGRATION_CONFIRM_REMOVE,
        ),
    };
    question(
        window,
        CONSENT_KEY,
        QuestionContent {
            title: TextRef::new(title),
            body: TextRef::new(body).arg("path", TextArg::Data(status.location.clone())),
            confirm: TextRef::new(confirm),
            cancel: TextRef::new(tessera_i18n::ids::UI_INTEGRATION_CANCEL),
            destructive: action == IntegrationAction::Remove,
        },
    )
}

/// The sheet `key` under `window`: the `close` button first, then `children`.
/// Its width is declared by [`Measure::FormDialogWidth`].
pub fn sheet(
    window: &NodeId,
    key: &str,
    title: TextRef,
    children: impl IntoIterator<Item = TreeNode>,
) -> TreeNode {
    let id = sheet_id(window, key);
    TreeNode::new(id.clone(), NodeKind::Sheet)
        .with_text(title)
        .with_layout(LayoutSpec {
            size: SizeRule::Metric(Measure::FormDialogWidth),
            title_gap: Some(Spacing::Heading),
            ..LayoutSpec::of(NodeKind::Sheet)
        })
        .with_child(
            TreeNode::new(id.child(CLOSE_KEY), NodeKind::Button)
                .with_symbol(Symbol::Clear)
                .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_BUTTON_CLOSE)),
        )
        .with_children(children)
}

/// The dialog `key` under `window`: its title, then `children`. `layout` declares its size by
/// name and its padding and gaps; nothing here or in the library holds a number.
pub fn dialog(
    window: &NodeId,
    key: &str,
    title: TextRef,
    layout: LayoutSpec,
    children: impl IntoIterator<Item = TreeNode>,
) -> TreeNode {
    TreeNode::new(dialog_id(window, key), NodeKind::Dialog)
        .with_text(title)
        .with_layout(layout)
        .with_children(children)
}

/// The key, under the sheet "Add to the cycle", of the grid of its cards.
pub const CATALOG_KEY: &str = "catalog";

/// Visual family grouping for the layout picker gallery.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum LayoutFamily {
    MainAndStack,
    GridAndColumns,
    FocusAndFull,
    SpiralAndFlow,
}

impl LayoutFamily {
    const ALL: [Self; 4] = [
        Self::MainAndStack,
        Self::GridAndColumns,
        Self::FocusAndFull,
        Self::SpiralAndFlow,
    ];

    /// Stable node key for this family group.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::MainAndStack => "main-stack",
            Self::GridAndColumns => "grid-columns",
            Self::FocusAndFull => "focus-full",
            Self::SpiralAndFlow => "spiral-flow",
        }
    }

    /// Fluent catalog ID for this family's section heading.
    #[must_use]
    pub const fn title_id(self) -> tessera_i18n::Message {
        match self {
            Self::MainAndStack => tessera_i18n::ids::UI_LAYOUTS_FAMILY_MAIN_STACK,
            Self::GridAndColumns => tessera_i18n::ids::UI_LAYOUTS_FAMILY_GRID_COLUMNS,
            Self::FocusAndFull => tessera_i18n::ids::UI_LAYOUTS_FAMILY_FOCUS_FULL,
            Self::SpiralAndFlow => tessera_i18n::ids::UI_LAYOUTS_FAMILY_SPIRAL_FLOW,
        }
    }
}

/// Maps a [`LayoutId`] to its gallery [`LayoutFamily`].
#[must_use]
pub const fn layout_family(layout: LayoutId) -> LayoutFamily {
    match layout {
        LayoutId::Tall
        | LayoutId::TallRight
        | LayoutId::Wide
        | LayoutId::TwoPane
        | LayoutId::TwoPaneRight
        | LayoutId::WidescreenTall
        | LayoutId::WidescreenTallRight => LayoutFamily::MainAndStack,
        LayoutId::ThreeColumnLeft
        | LayoutId::MiddleWide
        | LayoutId::ThreeColumnRight
        | LayoutId::FourColumnLeft
        | LayoutId::FourColumnRight
        | LayoutId::Column
        | LayoutId::Row
        | LayoutId::Grid
        | LayoutId::AdaptiveColumns => LayoutFamily::GridAndColumns,
        LayoutId::Maximized | LayoutId::Floating | LayoutId::Centered => LayoutFamily::FocusAndFull,
        LayoutId::Bsp => LayoutFamily::SpiralAndFlow,
    }
}

/// The id of the catalog card of `layout` in the add sheet `sheet`, under the grid of its
/// [`LayoutFamily`]: the one id the sheet's tree and its press handling share.
pub(super) fn catalog_card_id(sheet: &NodeId, layout: LayoutId) -> NodeId {
    let grid = sheet.child(CATALOG_KEY);
    let cards_grid = family_id(&grid, layout_family(layout)).child("cards");
    cards::card_id(&cards_grid, layout_entry(layout).action)
}

fn family_id(grid: &NodeId, family: LayoutFamily) -> NodeId {
    grid.keyed("family", family.key())
}

/// The sheet "Add to the cycle": categorized by [`LayoutFamily`] into grids of 16:10 cards
/// (`.catalog`), one per layout of `outside`, each the picture of the layout over its name and
/// keyed by the layout's action name. Pressing a card adds that layout. With no layout left, the
/// sheet says so.
pub fn add_to_cycle(window: &NodeId, outside: &[LayoutId], drawn: &DrawnValues) -> TreeNode {
    gallery(window, outside, drawn, false)
}

fn gallery(window: &NodeId, outside: &[LayoutId], drawn: &DrawnValues, custom: bool) -> TreeNode {
    let id = sheet_id(window, ADD_KEY);
    let grid = id.child(CATALOG_KEY);
    let make_card = |layout: LayoutId| {
        let name = TextRef::new(layout_message(layout));
        let card = catalog_card_id(&id, layout);
        TreeNode::new(card.clone(), NodeKind::Card)
            .with_text(name.clone())
            .with_look(Look::CatalogCard)
            .with_layout(LayoutSpec {
                size: SizeRule::AtLeast(Measure::GalleryCardMinWidth),
                flush: true,
                ..LayoutSpec::of(NodeKind::Card)
            })
            .with_child(previews::layout_preview(&card, layout.key(), layout, drawn))
            .with_child(
                TreeNode::new(card.child("name"), NodeKind::Info)
                    .with_text(name)
                    .with_layout(LayoutSpec {
                        weight: Weight::Semibold,
                        ..LayoutSpec::of(NodeKind::Info)
                    }),
            )
    };
    let family_groups: Vec<TreeNode> = LayoutFamily::ALL
        .into_iter()
        .filter_map(|family| {
            let members: Vec<LayoutId> = outside
                .iter()
                .copied()
                .filter(|&layout| layout_family(layout) == family)
                .collect();
            if members.is_empty() {
                return None;
            }
            let family_id = family_id(&grid, family);
            let cards_grid = family_id.child("cards");
            let cards: Vec<TreeNode> = members.into_iter().map(make_card).collect();
            Some(
                TreeNode::new(family_id.clone(), NodeKind::Group)
                    .with_layout(LayoutSpec {
                        gap: Some(Spacing::Tight),
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_child(
                        TreeNode::new(family_id.child("heading"), NodeKind::Info)
                            .with_text(TextRef::new(family.title_id()))
                            .with_layout(LayoutSpec {
                                weight: Weight::Semibold,
                                ..LayoutSpec::of(NodeKind::Info)
                            }),
                    )
                    .with_child(
                        TreeNode::new(cards_grid, NodeKind::Group)
                            .with_layout(LayoutSpec {
                                axis: Axis::Horizontal,
                                gap: Some(Spacing::Related),
                                wrap: true,
                                grid: Some((
                                    Measure::GalleryCardMinWidth,
                                    DesignValues::GALLERY_COLUMNS,
                                )),
                                ..LayoutSpec::of(NodeKind::Group)
                            })
                            .with_children(cards),
                    ),
            )
        })
        .collect();
    let catalog = (!family_groups.is_empty()).then(|| {
        TreeNode::new(grid.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                gap: Some(Spacing::Section),
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_children(family_groups)
    });
    let none = outside.is_empty().then(|| {
        TreeNode::new(id.child("none"), NodeKind::Note)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ALL_IN_CYCLE))
    });
    let count = (!outside.is_empty()).then(|| {
        TreeNode::new(id.child("count"), NodeKind::Note).with_text(
            TextRef::new(if custom {
                tessera_i18n::ids::UI_LAYOUTS_GALLERY_COUNT_CUSTOM
            } else {
                tessera_i18n::ids::UI_LAYOUTS_GALLERY_COUNT
            })
            .arg("available", TextArg::Count(outside.len() as i64))
            .arg("total", TextArg::Count(LayoutId::ALL.len() as i64)),
        )
    });
    let mut gallery = sheet(
        window,
        ADD_KEY,
        TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ADD_TITLE),
        catalog.into_iter().chain(none).chain(count),
    );
    gallery.layout.size = SizeRule::Metric(Measure::WideDialogWidth);
    gallery.layout.buttons_beside = true;
    gallery.layout.scrolls = true;
    gallery
}

/// The "Copy Markdown" button id on the shortcuts cheat sheet.
pub fn cheat_sheet_copy_button(window: &NodeId) -> NodeId {
    sheet_id(window, CHEAT_SHEET_KEY).child("copy-markdown")
}

/// The keyboard shortcuts cheat sheet grouped by section with keycaps and a "Copy Markdown" button.
pub fn shortcuts_cheat_sheet(window: &NodeId, entries: &[CheatSheetEntry]) -> TreeNode {
    let id = sheet_id(window, CHEAT_SHEET_KEY);
    let mut section_order: Vec<tessera_i18n::Message> = Vec::new();
    for entry in entries {
        if !section_order.contains(&entry.section) {
            section_order.push(entry.section);
        }
    }
    let groups: Vec<TreeNode> = section_order
        .into_iter()
        .map(|section| {
            let group_id = id.keyed("section", section.as_str());
            let rows: Vec<TreeNode> = entries
                .iter()
                .filter(|entry| entry.section == section)
                .enumerate()
                .map(|(index, entry)| {
                    let row_id = group_id.keyed("row", index.to_string());
                    let caps = TreeNode::new(row_id.child("keycaps"), NodeKind::Group)
                        .with_layout(LayoutSpec {
                            axis: Axis::Horizontal,
                            gap: Some(Spacing::Tight),
                            ..LayoutSpec::of(NodeKind::Group)
                        })
                        .with_children(entry.keycaps.iter().enumerate().map(|(cap_idx, cap)| {
                            TreeNode::new(
                                row_id.child("keycaps").keyed("cap", cap_idx.to_string()),
                                NodeKind::Info,
                            )
                            .with_look(Look::Tag(TagTone::Muted))
                            .with_text(TextRef::verbatim(cap))
                        }));
                    TreeNode::new(row_id, NodeKind::ListRow)
                        .with_look(Look::ShortcutRow)
                        .with_layout(LayoutSpec {
                            divider: index > 0,
                            ..LayoutSpec::of(NodeKind::ListRow)
                        })
                        .with_text(TextRef::verbatim(&entry.label))
                        .with_child(caps)
                })
                .collect();
            TreeNode::new(group_id.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    gap: Some(Spacing::Tight),
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(group_id.child("heading"), NodeKind::Info)
                        .with_text(TextRef::new(section))
                        .with_layout(LayoutSpec {
                            weight: Weight::Semibold,
                            ..LayoutSpec::of(NodeKind::Info)
                        }),
                )
                .with_children(rows)
        })
        .collect();
    let copy_button = TreeNode::new(cheat_sheet_copy_button(window), NodeKind::Button)
        .with_symbol(Symbol::Copy)
        .with_text(TextRef::new(
            tessera_i18n::ids::UI_SHORTCUTS_CHEAT_SHEET_COPY,
        ))
        .with_prominent();
    let mut s = sheet(
        window,
        CHEAT_SHEET_KEY,
        TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_CHEAT_SHEET_TITLE),
        groups.into_iter().chain(std::iter::once(copy_button)),
    );
    s.layout.size = SizeRule::Metric(Measure::WideDialogWidth);
    s.layout.scrolls = true;
    s
}
