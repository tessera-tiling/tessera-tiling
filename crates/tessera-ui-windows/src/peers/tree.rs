// SPDX-License-Identifier: GPL-3.0-or-later
//! Draws a neutral tree of the core as WinUI 3 controls: the kind of each node picks the
//! Fluent control of [`WinUiProfile`](crate::WinUiProfile), and what the reader
//! does to a control goes back to the page as the core's own [`Edit`]. Structure, text, state
//! and order come from the node; nothing here decides a row or a rule.

use crate::WinUiTranslation;
use crate::preferences::paint::{self, MonitorPaint, PlacedMonitor};
use crate::preferences::svg::{badge_label, diagram_svg, miniature_svg, preview_svg};
use crate::preferences::window::{Message, PreferencesWindow, dragged, order_arrow};
use std::cell::Cell;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::Design;
use tessera_ui::EnvironmentAppearance as _;
use tessera_ui::preferences::ModifierNames;
use tessera_ui::preferences::chord::ChordMods;
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::shortcuts::keycap_titles_on;
use tessera_ui::toolkit::app_glyph::AppGlyph;
use tessera_ui::toolkit::component::{
    GroupFrame, HeadingLevel, Level, Live, Look, NodeKind, NodeState, Symbol, TagTone, TreeNode,
};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::{DrawnValues, KeycapValues, TagValues};
use tessera_ui::toolkit::factory::described_in;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{
    Align, Axis, ChildHint, Compact, ContainerHint, LayoutSpec, SizeRule, Span, TranslationTable,
    Weight, WindowSpec, child_hints, container_hints, describes_row, flow_lines, shown,
};
use tessera_ui::toolkit::names::{Color as Role, ColorScheme, ControlSize, Measure, Spacing};
use tessera_ui_platform_windows::WindowsEnvironmentAppearance;
use tessera_ui_platform_windows::render::text;
use tessera_ui_tables::windows::Win32Translation;
use windows_reactor::{
    AutomationHeadingLevel, AutomationLiveSetting, Border, Button, ButtonStyle, CheckBox, Color,
    ColorPicker, ComboBox, CornerRadius, DataItem, DragDropAction, DragDropOperation,
    DragDropPolicy, DropDownButton, DroppedData, ElementRef, EncodedImage, Flyout, FlyoutExt,
    FlyoutPlacement, FontIcon, FontWeight, Grid, GridLength, HorizontalAlignment, HyperlinkButton,
    Image, InfoBar, InfoBarSeverity, InputModifiers, Key, KeyEventInfo, KeyedView, ListView,
    ListViewSelectionMode, Menu, MenuExt, MenuItem, NumberBox, NumberBoxSpinButtonPlacementMode,
    Orientation, RadioButton, ResourceOverrides, RoutedCallback, ScrollViewer, Slider, StackPanel,
    Stretch, TextAlignment, TextBlock, TextBox, TextTrimming, TextWrapping, ThemeBrush, Thickness,
    ToggleSwitch, VerticalAlignment, View, ViewContext,
};

mod bar;
mod controls;
mod groups;
mod labels;
mod monitors;
mod rows;
mod surfaces;
mod window_row;

mod look;
mod measure;
pub(crate) use look::*;
use measure::*;

fn exclusive_choice(node: &TreeNode, levels: bool) -> Option<bool> {
    (node.kind == NodeKind::Radio || (levels && node.kind == NodeKind::Chip))
        .then_some(matches!(node.state, NodeState::Checked(true)))
}

/// The UIA heading level the core's heading level maps to: what a screen reader navigates by.
fn automation_heading_level(level: HeadingLevel) -> AutomationHeadingLevel {
    match level {
        HeadingLevel::One => AutomationHeadingLevel::Level1,
        HeadingLevel::Two => AutomationHeadingLevel::Level2,
        HeadingLevel::Three => AutomationHeadingLevel::Level3,
    }
}

/// `block` announced as a heading at the level the core declared for `node`; a node the core does
/// not declare a heading stays plain text.
fn with_heading_level(block: TextBlock, node: &TreeNode) -> TextBlock {
    match node.heading {
        Some(level) => block.automation_heading_level(automation_heading_level(level)),
        None => block,
    }
}

/// Draws `node` and everything under it.
pub(crate) fn render(
    node: &TreeNode,
    localizer: &Localizer,
    context: &ViewContext<'_, PreferencesWindow>,
    compact: bool,
) -> View {
    render_focused(node, localizer, context, compact, None, None)
}

/// Like [`render`], and the text field `focus` names takes the keyboard focus once it is on
/// screen: the control a dialog opens on.
pub(crate) fn render_focused(
    node: &TreeNode,
    localizer: &Localizer,
    context: &ViewContext<'_, PreferencesWindow>,
    compact: bool,
    focus: Option<(NodeId, &ElementRef<TextBox>)>,
    button: Option<(NodeId, &ElementRef)>,
) -> View {
    let room = WinUiTranslation::default().metric(Measure::PageColumnMaxWidth);
    render_with_focus(node, localizer, context, (compact, room), focus, button)
}

pub(crate) fn focus_in_tree(root: &TreeNode, requested: Option<&NodeId>) -> Option<NodeId> {
    let node = crate::preferences::window::find_node(root, requested?)?;
    // A rule row is a panel. Give its Edit button the native focus instead.
    if node.look == Look::RuleRow {
        return node
            .nodes()
            .find(|child| {
                child.kind == NodeKind::Button
                    && child.symbol == Some(Symbol::Edit)
                    && child.enabled
            })
            .map(|edit| edit.id.clone());
    }
    Some(node.id.clone())
}

/// Draws `node` and everything under it with UI Automation IDs and spoken names exposed on
/// every node wrapper (used by live UI Automation conformance tests).
pub(crate) fn render_inspectable(
    node: &TreeNode,
    localizer: &Localizer,
    context: &ViewContext<'_, PreferencesWindow>,
    compact: bool,
) -> View {
    Painter {
        localizer,
        context,
        compact,
        table: WinUiTranslation::default(),
        in_card: Cell::new(false),
        in_area_card: Cell::new(false),
        on_card: Cell::new(false),
        segmented: Cell::new(false),
        levels: Cell::new(false),
        focus: None,
        focus_button: None,
        room: Cell::new(WinUiTranslation::default().metric(Measure::PageColumnMaxWidth)),
        expose_ids: true,
        shared: shared_minima(node, compact),
        root: node,
    }
    .node(node)
}

/// Like [`render`], allowing focus on either an initial dialog field or a returning opener button.
/// The form is whether the window is narrow and the width `node` is drawn in.
pub(crate) fn render_with_focus(
    node: &TreeNode,
    localizer: &Localizer,
    context: &ViewContext<'_, PreferencesWindow>,
    (compact, room): (bool, u32),
    focus: Option<(NodeId, &ElementRef<TextBox>)>,
    focus_button: Option<(NodeId, &ElementRef)>,
) -> View {
    Painter {
        localizer,
        context,
        compact,
        table: WinUiTranslation::default(),
        in_card: Cell::new(false),
        in_area_card: Cell::new(false),
        on_card: Cell::new(false),
        segmented: Cell::new(false),
        levels: Cell::new(false),
        focus,
        focus_button,
        room: Cell::new(room),
        expose_ids: false,
        shared: shared_minima(node, compact),
        root: node,
    }
    .node(node)
}

/// Takes the toasts out of `node` and its descendants: an overlay floats over the window, so
/// the page that holds it does not draw it in its flow.
pub(crate) fn take_toasts(node: &mut TreeNode) -> Vec<TreeNode> {
    let (toasts, rest) = std::mem::take(&mut node.children)
        .into_iter()
        .partition(|child| {
            child.kind == NodeKind::Toast
                && child_hints(
                    child,
                    false,
                    &WinUiTranslation::default(),
                    &DrawnValues::for_design(Design::Windows),
                )
                .overlay
        });
    node.children = rest;
    let mut toasts: Vec<TreeNode> = toasts;
    for child in &mut node.children {
        toasts.extend(take_toasts(child));
    }
    toasts
}

/// The size of the node's own text, in device pixels: its role's share of the page body font
/// (`Win32Translation::FONT_PIXELS`), the body size itself when the node names no role.
fn text_size(node: &TreeNode) -> f64 {
    let base = f64::from(Win32Translation::FONT_PIXELS);
    child_hints(
        node,
        false,
        &WinUiTranslation::default(),
        &DrawnValues::for_design(Design::Windows),
    )
    .text
    .map_or(base, |role| base * f64::from(role.em_permille()) / 1000.0)
}

#[derive(Clone)]
struct Painter<'a, 'ctx> {
    localizer: &'a Localizer,
    context: &'a ViewContext<'ctx, PreferencesWindow>,
    /// The window is narrow: a row that stacks puts its controls under its title, and a group
    /// that wraps breaks into lines.
    compact: bool,
    table: WinUiTranslation,
    /// Set while a card draws its content: the card is the frame, so a titled group inside
    /// it draws no second one.
    in_card: Cell<bool>,
    /// Set while an area card ([`Look::AreaCard`]) draws its parts.
    in_area_card: Cell<bool>,
    /// Whether a card is being drawn around the content: a card on it paints no second face.
    on_card: Cell<bool>,
    /// Whether the content is a [`Look::Segmented`] group: its chips keep the control radius.
    segmented: Cell<bool>,
    levels: Cell<bool>,
    /// The text field a dialog focuses when it opens, and the reference that reaches it.
    focus: Option<(NodeId, &'a ElementRef<TextBox>)>,
    /// The opener button that regains focus when an in-window dialog or sheet closes.
    focus_button: Option<(NodeId, &'a ElementRef)>,
    /// The width the node being drawn has, for a flow that breaks its lines by measured text.
    room: Cell<u32>,
    /// When set, every rendered node wrapper exposes its core `NodeId` and spoken name to UIA.
    expose_ids: bool,
    /// Minimum height per member of a shared set.
    shared: std::collections::HashMap<NodeId, u32>,
    /// The node the drawing starts at: the notes that describe a control are under it.
    root: &'a TreeNode,
}

impl Painter<'_, '_> {
    /// The container the core resolves for `node` in the form the window is in.
    fn container_hint(&self, node: &TreeNode) -> ContainerHint {
        container_hints(
            node,
            self.compact,
            &DrawnValues::for_design(Design::Windows),
        )
    }

    /// How the core places `node` among its siblings in the form the window is in.
    fn child_hint(&self, node: &TreeNode) -> ChildHint {
        child_hints(
            node,
            self.compact,
            &self.table,
            &DrawnValues::for_design(Design::Windows),
        )
    }

    fn gap(&self, node: &TreeNode) -> f64 {
        spacing(&self.table, self.container_hint(node).gap)
    }

    fn padding(&self, node: &TreeNode) -> f64 {
        spacing(&self.table, self.container_hint(node).pad_name)
    }

    fn min_width(&self, node: &TreeNode) -> f64 {
        f64::from(self.child_hint(node).min_width.unwrap_or(0))
    }

    /// The words a node draws: a fact that carries a value (a line, a tag) draws the value, as
    /// the core's `ResolvedNode::of` does; its own text then only names it.
    fn text(&self, node: &TreeNode) -> String {
        if let (NodeKind::Info | NodeKind::Note | NodeKind::Chip, NodeState::Text(value)) =
            (&node.kind, &node.state)
        {
            return value.clone();
        }
        node.text
            .as_ref()
            .map(|text| self.resolve(text))
            .unwrap_or_default()
    }

    fn resolve(&self, text: &tessera_ui::toolkit::component::TextRef) -> String {
        text_on_windows(text, self.localizer)
    }

    fn send(&self, id: &NodeId, edit: Edit) -> Message {
        Message::Control(id.clone(), edit)
    }

    fn unit(&self, id: &NodeId, edit: Edit) -> windows_reactor::Callback<()> {
        let id = id.clone();
        self.context
            .callback(move |()| Message::Control(id.clone(), edit.clone()))
    }

    /// The element of `node`; under a test paint it is named for UI Automation: the id is
    /// the node id the conformance test reads back, and the name is what a reader hears on
    /// every node. The product names only its controls, as before. Layout comes from the
    /// inner view; this border adds none.
    fn node(&self, node: &TreeNode) -> View {
        let mut view = if node.kind == NodeKind::ListRow
            && matches!(
                node.look,
                Look::FormRow | Look::WindowRow | Look::ShortcutRow | Look::RuleRow
            ) {
            self.responsive_row(node)
        } else {
            self.inner(node)
        };
        // A form row pads itself inside the card, which leaves its rows flush (`.list.form`).
        if node.kind == NodeKind::ListRow
            && matches!(node.look, Look::FormRow)
            && self.in_card.get()
            && let Some(inset) = DrawnValues::for_design(Design::Windows).look_box(Look::FormRow)
        {
            view = Border::new()
                .padding(Thickness::xy(
                    f64::from(inset.padding_inline),
                    f64::from(inset.padding_block),
                ))
                .content(view)
                .into();
        }
        if let Some(&height) = self.shared.get(&node.id)
            && height > 0
        {
            view = Border::new()
                .min_height(f64::from(height))
                .content(view)
                .into();
        }
        self.named(node, view)
    }

    /// `view` of `node`, named for UI Automation when `expose_ids` is set (see [`Self::node`]).
    fn named(&self, node: &TreeNode, view: View) -> View {
        if self.expose_ids {
            // Layout peers without a core name are omitted by UI Automation.
            let border = Border::new().automation_id(node.id.to_string());
            let name = self.spoken(node);
            return if name.is_empty() {
                border.content(view).into()
            } else {
                border.automation_name(name).content(view).into()
            };
        }
        view
    }

    fn inner(&self, node: &TreeNode) -> View {
        if let Some(view) = self.standalone(node) {
            return view;
        }
        match node.kind {
            NodeKind::Switch
            | NodeKind::Choice
            | NodeKind::Entry
            | NodeKind::TextField
            | NodeKind::Number
            | NodeKind::Color => self.row(node),
            NodeKind::Info if node.look == Look::Keycap => self.keycap(node),
            NodeKind::Note | NodeKind::Info | NodeKind::Chip
                if matches!(
                    node.look,
                    Look::Tag(_) | Look::Here | Look::Effect | Look::NavBadge(_)
                ) =>
            {
                self.tag(node)
            }
            NodeKind::Button if matches!(node.look, Look::AddRow) => self.add_row(node),
            NodeKind::ListRow if matches!(node.look, Look::CycleRow) => self.cycle_row(node),
            NodeKind::ListRow if matches!(node.look, Look::WindowRow) => self.window_row(node),
            NodeKind::Button | NodeKind::Chip | NodeKind::FieldButton => self.button(node),
            NodeKind::ShortcutRecorder => self.recorder(node),
            NodeKind::MenuButton => self.menu(node),
            NodeKind::Link => self.link(node),
            NodeKind::Note | NodeKind::Info => self.note(node),
            NodeKind::Header => self.header(node),
            NodeKind::Footer => self.footer(node),
            NodeKind::Banner | NodeKind::Feedback | NodeKind::Toast => self.bar(node),
            NodeKind::Fold => self.fold(node),
            NodeKind::Dialog => self.dialog(node),
            NodeKind::Card | NodeKind::Question => self.card(node),
            NodeKind::Sheet => self.sheet(node),
            NodeKind::Group if matches!(node.look, Look::Verdict) => {
                verdict_frame(node.level, is_dark())
                    .content(self.group(node))
                    .into()
            }
            NodeKind::List if node.reorderable => self.reorderable_list(node),
            // `.list.boxed`: the list carries the border its heading stands over.
            NodeKind::List if matches!(node.look, Look::Boxed) => {
                let items: Vec<KeyedView> = node
                    .children
                    .iter()
                    .filter(|child| {
                        shown(child, self.compact)
                            && !paint::is_consumed_description(child, &node.children)
                    })
                    .enumerate()
                    .map(|(index, child)| {
                        let item = Border::new().content(self.member(child, &node.children));
                        let item = if index == 0 {
                            item
                        } else {
                            item.border_thickness(Thickness::new(0.0, 1.0, 0.0, 0.0))
                                .border_brush(ThemeBrush::CardStroke)
                        };
                        KeyedView::new(child.id.to_string(), self.chrome(item, false))
                    })
                    .collect();
                self.card_frame(Border::new())
                    .content(StackPanel::new().keyed_children(items))
                    .into()
            }
            // A boxed list row: the core's card look draws the row as a card of its own.
            // The card carries the row id with `#card`, so a reader of the live tree tells
            // a boxed body from a plain one without knowing the core's anchors.
            NodeKind::ListRow if matches!(node.look, Look::Boxed) => {
                let frame = Border::new().automation_id(format!("{}#card", node.id));
                let frame = if self.expose_ids {
                    frame.automation_name("card")
                } else {
                    frame
                };
                self.card_frame(frame).content(self.list_row(node)).into()
            }
            NodeKind::ListRow if self.compact && node.look == Look::MatrixRow => {
                self.compact_matrix_row(node)
            }
            // A titled list row: the core's compact form chooses its native layout.
            NodeKind::ListRow if node.text.is_some() => {
                let row = self.list_row(node);
                match picked_fill(node) {
                    Some(fill) => Border::new().background(fill).content(row).into(),
                    None => row,
                }
            }
            NodeKind::Group if matches!(node.look, Look::Segmented | Look::Levels) => {
                let outer = self.segmented.replace(true);
                let levels = self.levels.replace(node.look == Look::Levels);
                let view = self.group(node);
                self.levels.set(levels);
                self.segmented.set(outer);
                view
            }
            // The row is a card already: a group of options in it brings no second frame.
            NodeKind::ListRow => self.in_card_group(node),
            NodeKind::Diagram if node.look == Look::IconTile => monitors::icon_tile(node.symbol),
            NodeKind::Diagram if matches!(node.symbol, Some(Symbol::Application(_))) => {
                self.application_tile(node)
            }
            // The About mark is the icon the executable embeds, in the size the core names.
            NodeKind::Diagram if matches!(node.symbol, Some(Symbol::OwnApplication)) => {
                self.brand_mark(node)
            }
            NodeKind::Preview | NodeKind::Diagram => {
                picture(node, &self.spoken(node), self.expose_ids)
                    .unwrap_or_else(|| self.group(node))
            }
            _ => self.group(node),
        }
    }

    /// The children of `node`, each under the key its id names. A note that explains a
    /// sibling chip is drawn under that chip, not beside it.
    fn children(&self, node: &TreeNode) -> Vec<KeyedView> {
        node.children
            .iter()
            .filter(|child| {
                shown(child, self.compact) && !paint::is_consumed_description(child, &node.children)
            })
            .map(|child| KeyedView::new(child.id.to_string(), self.member(child, &node.children)))
            .collect()
    }

    /// The children of `node`, each aligned across `axis` as the core's layout asks.
    fn aligned_children(&self, node: &TreeNode, axis: Axis, align: Align) -> Vec<KeyedView> {
        let gap = self.gap(node);
        node.children
            .iter()
            .filter(|child| {
                shown(child, self.compact) && !paint::is_consumed_description(child, &node.children)
            })
            .enumerate()
            .map(|(index, child)| {
                let view = self.member(child, &node.children);
                let hint = self.child_hint(child);
                let aligned: View = match axis {
                    Axis::Horizontal => wrapped_cell(view, align, hint.form_span),
                    Axis::Vertical => vertical_cell(
                        cross_horizontal(align, hint.form_span),
                        index,
                        hint.lead,
                        gap,
                    )
                    .content(view)
                    .into(),
                };
                KeyedView::new(child.id.to_string(), aligned)
            })
            .collect()
    }

    fn member(&self, child: &TreeNode, siblings: &[TreeNode]) -> View {
        if let Some(note) = paint::description_note(child, siblings) {
            self.described_chip(child, note)
        } else {
            self.node(child)
        }
    }
}

/// The words of `text` with the name that Windows has for the Super key. What the window shows and
/// what a screen reader says both come from here.
pub(crate) fn text_on_windows(
    text: &tessera_ui::toolkit::component::TextRef,
    localizer: &Localizer,
) -> String {
    use tessera_core::actions::keys::BaseModifier;
    use tessera_ui::preferences::modifier_label;

    let line = text.resolve(localizer);
    // Both recorder pages use this catalog sentence with the generic key embedded.
    if text.id == tessera_i18n::ids::UI_SHORTCUT_NEEDS_MODIFIER.as_str() {
        let name = |names| modifier_label(BaseModifier::Super.name(), names, localizer);
        line.replacen(&name(ModifierNames::Super), &name(ModifierNames::Win), 1)
    } else {
        line
    }
}

fn level_segment(text: String, checked: bool) -> Border {
    let drawn = DrawnValues::for_design(Design::Windows);
    crate::preferences::WinUiThemePalette::level_label(text, checked)
        .padding(Thickness::xy(
            f64::from(drawn.chip.padding_inline),
            f64::from(drawn.chip.padding_block),
        ))
        .corner_radius(f64::from(drawn.control_radius))
}

fn verdict_frame(level: Level, dark: bool) -> Border {
    let rules = DrawnValues::for_design(Design::Windows).rules;
    Border::new()
        .background(rgb(verdict_fill(level, dark)))
        .padding(Thickness::xy(
            f64::from(rules.verdict_padding_inline),
            f64::from(rules.verdict_padding_block),
        ))
}

fn wrapped_cell(view: View, align: Align, span: Span) -> View {
    Border::new()
        .vertical_alignment(cross_vertical(align, span))
        .content(view)
        .into()
}

fn vertical_cell(
    align: HorizontalAlignment,
    index: usize,
    lead: Option<Spacing>,
    gap: f64,
) -> Border {
    let cell = Border::new().horizontal_alignment(align);
    if index > 0
        && let Some(lead) = lead
    {
        // StackPanel already inserts its gap between visible children.
        let top = f64::from(WinUiTranslation::default().spacing(lead)) - gap;
        cell.margin(Thickness::new(0.0, top, 0.0, 0.0))
    } else {
        cell
    }
}

fn swatch_rgb(
    state: &NodeState,
    fallback: impl FnOnce() -> tessera_ui::preview::PreviewColor,
) -> [u8; 3] {
    if let NodeState::Text(text) = state
        && let Some(rgb) = tessera_ui::accent::parse_hex_rgb(text)
    {
        return rgb;
    }
    // The core leaves the swatch empty until the system accent is reported.
    let tessera_ui::preview::PreviewColor(red, green, blue) = fallback();
    [red, green, blue]
}

#[cfg(test)]
mod appearance;
#[cfg(test)]
mod tests;
