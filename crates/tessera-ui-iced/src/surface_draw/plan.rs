// SPDX-License-Identifier: GPL-3.0-or-later
//! The items a surface's resolved nodes draw as: their widget, style and backdrop, at the frames
//! the core solved.

use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, Symbol};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::emphasis::{described_row_title, notice_icon, trailing_row_title};
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::{Rect, TranslationTable as _, describes_row, divider_frame};
use tessera_ui::toolkit::names::{Color, Measure, Spacing};
use tessera_ui_tables::iced::IcedTable;

use super::{
    BODY, HEADING_ONE, HEADING_TWO, Item, Semantics, Style, TabIcon, Widget, pill, pill_text,
};
use crate::mirror::MirrorStore;
use crate::picture::Picture;

/// The style of `node`, under nodes of the `above` kinds, nearest first: the caption of the
/// sidebar's list is the sidebar's caption, the shortcut hint of a search field its key cap.
fn style_of(
    node: &ResolvedNode,
    above: [Option<NodeKind>; 2],
    context: (tessera_ui::Design, bool),
) -> Style {
    use tessera_ui::toolkit::component::HeadingLevel;
    let (size, bold) = match node.heading {
        Some(HeadingLevel::One) => (Some(HEADING_ONE), true),
        Some(_) => (Some(HEADING_TWO), true),
        None => (None, false),
    };
    let size = pill(node.look, &node.drawn).map(pill_text).or(size);
    let (ink, monospace, fill) = tessera_ui::toolkit::component::iced_text_style(node);
    Style {
        scrolls: tessera_ui::toolkit::layout::child_form(&node.layout, node.compact).scrolls,
        symbol: (node.kind != NodeKind::Banner)
            .then(|| super::icon::NeutralSymbol::new(node, context.0, context.1))
            .flatten(),
        levels: (node.id.key("level").is_some() && node.kind == NodeKind::Chip)
            .then(|| (node.drawn.levels(), node.prominent)),
        outline: None,
        row_activation: None,
        row_outline: None,
        badge: if let Look::NavBadge(level) = node.look {
            Some((node.drawn.nav_badge, level))
        } else {
            None
        },
        failure_tag: (node.look == Look::Tag(tessera_ui::toolkit::component::TagTone::Failure))
            .then_some(node.drawn.areas.tag),
        ink,
        size,
        bold,
        monospace,
        placeholder: node
            .text
            .clone()
            .filter(|_| matches!(node.kind, NodeKind::Choice | NodeKind::Search)),
        flat: node.look == Look::Borderless,
        fill,
        wrap_answer: false,
        // A box alone has no buttons beside it.
        stepper_button: if node.box_only {
            0
        } else {
            node.drawn.layouts.stepper_button
        },
        keycap: None,
        contrast_ground: None,
        rtl: context.1,
    }
    .placed_in(node, above)
}

impl Style {
    fn placed_in(self, node: &ResolvedNode, above: [Option<NodeKind>; 2]) -> Self {
        let drawn = &node.drawn;
        use tessera_ui::toolkit::component::{IcedTextRole, iced_text_role};
        match iced_text_role(node, above) {
            IcedTextRole::SidebarCaption => Self {
                ink: Some(Color::SecondaryText),
                size: Some(BODY * drawn.sidebar_caption_percent as f32 / 100.0),
                bold: true,
                ..self
            },
            IcedTextRole::Keycap => Self {
                keycap: Some(drawn.keycap),
                ..self
            },
            IcedTextRole::SidebarKeycap => Self {
                keycap: Some(drawn.sidebar_keycap),
                ..self
            },
            IcedTextRole::Ordinary => self,
        }
    }
}

fn extension_glyph(symbol: Option<Symbol>) -> Option<&'static str> {
    match symbol {
        Some(Symbol::Section(section @ tessera_ui::SectionId::Contributed(_))) => section.glyph(),
        _ => None,
    }
}

fn tab_icon(symbol: Option<Symbol>) -> Option<TabIcon> {
    if let Some(text) = extension_glyph(symbol) {
        return Some(TabIcon::Glyph(text));
    }
    let Symbol::Section(section) = symbol? else {
        return None;
    };
    let icon = tessera_ui::extension::registered_icons().icon(section.icon_name())?;
    Some(TabIcon::Svg(icon.svg))
}

fn widget_of(node: &ResolvedNode, context: (tessera_ui::Design, bool)) -> Widget {
    let text = node.text.clone().unwrap_or_default();
    let approved = super::icon::NeutralSymbol::new(node, context.0, context.1).is_some();
    if let NodeState::Number(number) = &node.state {
        if node.stepper || node.box_only {
            return Widget::Stepper {
                number: number.clone(),
                text: number.shown_text(),
            };
        }
        return Widget::Slider {
            value: number.value,
            low: number.low,
            high: number.high.max(number.low),
            step: number.step,
            spoken: node.value_text.clone(),
        };
    }
    if node.miniature.is_some() {
        return Widget::Picture(Box::new(Picture::new(node)));
    }
    if node.kind == NodeKind::Diagram
        && node.look != Look::IconTile
        && node.diagram.is_none()
        && let Some(symbol) = super::icon::NeutralSymbol::new(node, context.0, context.1)
    {
        return Widget::Symbol(Box::new(symbol));
    }
    // An icon with no text and no picture of its own: iced ships no icon font, so a text glyph.
    if node.text.is_none()
        && node.kind == NodeKind::Button
        && !approved
        && let Some(glyph) = extension_glyph(node.symbol)
    {
        return Widget::Button(glyph.to_owned());
    }
    if node.kind == NodeKind::Diagram && node.look == Look::IconTile && approved {
        return Widget::IconTile(TabIcon::Glyph(""), node.drawn.icon_tile());
    }
    if node.kind == NodeKind::Diagram
        && node.look == Look::IconTile
        && let Some(icon) = tab_icon(node.symbol)
    {
        return Widget::IconTile(icon, node.drawn.icon_tile());
    }
    if let Some(mark) = tessera_ui::toolkit::realize::application_monogram(node, &text) {
        return Widget::Label(mark);
    }
    match node.kind {
        NodeKind::Diagram if node.diagram.is_some() => {
            Widget::Picture(Box::new(Picture::new(node)))
        }
        NodeKind::Preview if node.preview.is_some() => {
            Widget::Picture(Box::new(Picture::new(node)))
        }
        // The board's cards are its children and draw at their own frames.
        NodeKind::AreaBoard => Widget::Container,
        NodeKind::Switch if matches!(node.look, Look::Checkbox | Look::CaptionedCheckbox) => {
            Widget::Check {
                checked: matches!(node.state, NodeState::Checked(true)),
                caption: (node.look == Look::CaptionedCheckbox).then_some(text),
            }
        }
        NodeKind::Switch => Widget::Switch(matches!(node.state, NodeState::Checked(true))),
        // A choice with no option of its own shows them as radio children and draws through them.
        NodeKind::Choice if node.options.is_empty() => Widget::Container,
        NodeKind::Choice | NodeKind::MenuButton => Widget::Choice {
            options: node
                .options
                .iter()
                .map(|option| option.text.clone())
                .collect(),
            selected: node.selected,
        },
        // A radio reports its own toggle, as the GTK peer does.
        NodeKind::Radio => Widget::Radio {
            label: text,
            selected: matches!(node.state, NodeState::Checked(true)),
        },
        NodeKind::Entry | NodeKind::TextField | NodeKind::Search | NodeKind::Color => {
            Widget::Entry {
                value: match &node.state {
                    NodeState::Text(typed) => typed.clone(),
                    _ if node.kind == NodeKind::Search => String::new(),
                    _ => text,
                },
                icon: (!approved)
                    .then(|| extension_glyph(node.symbol))
                    .flatten()
                    .map(|glyph| (glyph, node.drawn.sidebar_item.gap)),
            }
        }
        NodeKind::ShortcutRecorder
            if tessera_ui::toolkit::recorder::ShortcutCaptureMachine::shows_keys(
                node.recording,
                node.shortcut_action,
                !node.keycaps.is_empty(),
            ) =>
        {
            Widget::Button(node.keycaps.join(tessera_ui::preferences::KEY_JOIN))
        }
        NodeKind::Button
        | NodeKind::FieldButton
        | NodeKind::Link
        | NodeKind::Chip
        | NodeKind::Fold => Widget::Button(text),
        NodeKind::ShortcutRecorder => Widget::Button(if node.recording {
            node.shortcut_prompt.clone().unwrap_or(text)
        } else {
            node.off_text.clone().unwrap_or(text)
        }),
        NodeKind::NavItem => Widget::Tab {
            label: text,
            icon: (!approved).then(|| tab_icon(node.symbol)).flatten(),
            open: matches!(node.state, NodeState::Checked(true)),
            row: node.drawn.sidebar_item,
        },
        NodeKind::ListRow if node.look == Look::CycleRow => Widget::CycleRow(text),
        NodeKind::Header => Widget::TitleBar {
            title: text,
            inset: IcedTable.metric(Measure::SidebarInset),
        },
        // A row names itself with its own text.
        NodeKind::Group | NodeKind::ListRow => Widget::Group {
            title: text,
            at: None,
        },
        NodeKind::Card => Widget::Surface(Color::Card),
        NodeKind::Separator => Widget::Rule,
        NodeKind::Sidebar => Widget::Surface(Color::Sidebar),
        NodeKind::Window
        | NodeKind::Page
        | NodeKind::Footer
        | NodeKind::List
        | NodeKind::Table
        | NodeKind::Dialog
        | NodeKind::Question
        | NodeKind::Sheet
        | NodeKind::SecondarySurface => Widget::Container,
        NodeKind::Note if !approved && matches!(node.symbol, Some(Symbol::Level(_))) => {
            Widget::Reason {
                sign: notice_icon(node.symbol).0,
                text,
            }
        }
        NodeKind::Note
        | NodeKind::Info
        | NodeKind::Feedback
        | NodeKind::Banner
        | NodeKind::Toast
        | NodeKind::Notification => Widget::Label(text),
        other => Widget::Placeholder(format!("{other:?}: {text}")),
    }
}

/// The items of `surface` in tree order, at the frames the draw pass stored. A node with no
/// frame (a container-placed node) is skipped: this painter places only by frame.
pub(crate) fn plan(store: &MirrorStore, surface: Surface) -> Vec<Item> {
    let nodes = store.nodes();
    let framed = |node: &ResolvedNode| match node.position {
        Position::Frame(frame) => Some(frame),
        Position::Container(_) => None,
    };
    nodes
        .iter()
        .filter(|node| node.id.surface() == surface)
        .filter_map(|node| framed(node).map(|frame| (node, frame)))
        .flat_map(|(node, frame)| {
            let up = |node: Option<&ResolvedNode>| {
                let parent = node?.parent.as_ref()?;
                nodes.iter().find(|other| other.id == *parent)
            };
            let parent = up(Some(node));
            let above = [
                parent.map(|node| node.kind),
                up(parent).map(|node| node.kind),
            ];
            let mut widget = widget_of(node, store.context());
            let solved = frame;
            let mut frame = (frame.x, frame.y, frame.width, frame.height);
            let mut style = style_of(node, above, store.context());
            style.row_activation =
                tessera_ui::toolkit::event::routing::row_keyboard_activation(node.kind, node.look);
            style.row_outline = tessera_ui::toolkit::focus_ring::row_outline(node.kind, node.look);
            if DrawnValues::iced_on_accent(node, parent.map(|group| group.look)) {
                style.ink = Some(Color::OnAccent);
            }
            let one_line = crate::preferences::on_one_line(&node.layout);
            match &mut widget {
                // The bar is as high as the title bar the table names, whatever its row holds.
                Widget::TitleBar { .. } => frame.3 = IcedTable.metric(Measure::TitlebarHeight),
                // The core places a row's description under its title, one column with it: the
                // title stands one title line and the gap above it.
                // A row without one holds its title in the middle of its height, wrapped
                // before the row's first control.
                Widget::Group { title, at } if !title.is_empty() => {
                    let line = |room: u32| {
                        let room = if one_line { f32::INFINITY } else { room as f32 };
                        crate::preferences::shaped(title, room, BODY, false)
                            .height
                            .ceil() as u32
                    };
                    let children = || {
                        nodes
                            .iter()
                            .filter(|other| other.parent.as_ref() == Some(&node.id))
                    };
                    let row = Rect {
                        x: frame.0,
                        y: frame.1,
                        width: frame.2,
                        height: frame.3,
                    };
                    *at = children()
                        .find(|other| describes_row(&node.id, &other.id, other.kind))
                        .and_then(framed)
                        .map(|under| {
                            described_row_title(
                                row,
                                under,
                                IcedTable.spacing(Spacing::RowDescription),
                                line,
                            )
                        })
                        .or_else(|| {
                            (node.kind == NodeKind::ListRow || hint(node).trail).then(|| {
                                let parts = children()
                                    .filter_map(framed)
                                    .map(|child| {
                                        (
                                            child.x.saturating_sub(frame.0),
                                            child.y.saturating_sub(frame.1),
                                        )
                                    })
                                    .reduce(|(x, y), part| (x.min(part.0), y.min(part.1)));
                                let gap = hint(node).gap.map_or(0, |gap| IcedTable.spacing(gap));
                                trailing_row_title(row, parts, row_padding(node), gap, line)
                            })
                        });
                }
                _ => {}
            }
            // A text the core keeps on one line ends in an ellipsis; its semantics keep it whole.
            if one_line {
                let (text, room) = match &mut widget {
                    Widget::Label(text) => (Some(text), frame.2),
                    Widget::Group { title, at } => (Some(title), at.map_or(frame.2, |at| at.2)),
                    _ => (None, 0),
                };
                if let Some(text) = text {
                    let size = style.size.unwrap_or(BODY);
                    *text = crate::preferences::one_line(text, room as f32, size, style.bold);
                }
            }
            let behind = DrawnValues::iced_backdrop(node).map(|fill| Item {
                id: node.id.child("backdrop"),
                frame,
                widget: Widget::Surface(fill),
                enabled: true,
                style: Style::default(),
                semantics: Semantics::default(),
            });
            // The solver reserves the leading glyph separately from the text group.
            let icon = (node.kind == NodeKind::Banner && node.symbol.is_some()).then(|| {
                let (mark, ink) = notice_icon(node.symbol);
                let side = IcedTable.metric(Measure::IconSide);
                let inset = node
                    .drawn
                    .look_box(node.look)
                    .map_or(0, |values| values.padding_inline);
                let icon_frame = tessera_ui::toolkit::emphasis::banner_icon_frame(
                    Rect {
                        x: frame.0,
                        y: frame.1,
                        width: frame.2,
                        height: frame.3,
                    },
                    inset,
                    side,
                );
                Item {
                    id: node.id.child("icon"),
                    frame: (
                        icon_frame.x,
                        icon_frame.y,
                        icon_frame.width,
                        icon_frame.height,
                    ),
                    widget: super::icon::NeutralSymbol::new(
                        node,
                        store.context().0,
                        store.context().1,
                    )
                    .map_or_else(
                        || Widget::Label(mark.to_owned()),
                        |symbol| Widget::Symbol(Box::new(symbol)),
                    ),
                    enabled: true,
                    style: Style {
                        ink: Some(ink),
                        contrast_ground: Some(
                            DrawnValues::iced_backdrop(node).unwrap_or(Color::WindowBackground),
                        ),
                        size: Some(side as f32),
                        ..Style::default()
                    },
                    semantics: Semantics::default(),
                }
            });
            let mut item = Item {
                widget,
                frame,
                enabled: node.enabled,
                id: node.id.clone(),
                style,
                semantics: Semantics::of(node),
            };
            // The outline lies outside the pill of the selected row.
            if let (Look::NavBadge(level), Some(NodeState::Checked(true))) =
                (node.look, parent.map(|row| &row.state))
                && let Some(width) = node.drawn.nav_badge.outline(level)
            {
                let (x, y, w, h) = item.frame;
                item.frame = (
                    x.saturating_sub(width),
                    y.saturating_sub(width),
                    w + 2 * width,
                    h + 2 * width,
                );
                item.style.outline = Some((width, node.drawn.badge_outline_ink(false)));
            }
            // The row is read with the core's words for its badge.
            if node.kind == NodeKind::NavItem {
                item.semantics.description = nodes
                    .iter()
                    .find(|badge| {
                        badge.parent.as_ref() == Some(&node.id)
                            && matches!(badge.look, Look::NavBadge(_))
                    })
                    .and_then(|badge| badge.accessible_name.clone());
            }
            let above = parent.is_some_and(|parent| parent.kind == NodeKind::Fold)
                || nodes
                    .iter()
                    .filter(|other| node.parent.is_some() && other.parent == node.parent)
                    .filter(|other| other.id != node.id)
                    .filter_map(framed)
                    .any(|other| other.y + other.height <= solved.y);
            let look = (&node.layout, node.look);
            let line = divider_frame(look, solved, above, &IcedTable, &node.drawn).map(|line| {
                let frame = (line.x, line.y, line.width, line.height);
                Item {
                    id: node.id.child("divider"),
                    frame,
                    widget: Widget::Rule,
                    enabled: true,
                    style: Style::default(),
                    semantics: Semantics::default(),
                }
            });
            let under = behind.into_iter().chain(icon).chain(line);
            under.chain(std::iter::once(item))
        })
        .collect()
}

/// The container instruction the core resolves for `node`.
fn hint(node: &ResolvedNode) -> tessera_ui::toolkit::layout::ContainerHint {
    use tessera_ui::toolkit::component::TreeNode;
    let row = TreeNode::new(node.id.clone(), node.kind)
        .with_look(node.look)
        .with_layout(node.layout);
    tessera_ui::toolkit::layout::container_hints(&row, node.compact, &node.drawn)
}

/// The inline and block padding the core gives the row `node`, which its title starts after.
fn row_padding(node: &ResolvedNode) -> (u32, u32) {
    use tessera_ui::toolkit::layout::Inset;
    let even = |by| (by, by);
    match hint(node).pad {
        Some(Inset::Drawn { inline, block, .. }) => (inline, block),
        Some(Inset::Space(name)) => even(IcedTable.spacing(name)),
        Some(Inset::Start(name)) => (IcedTable.spacing(name), 0),
        Some(Inset::Metric(name)) => even(IcedTable.metric(name)),
        None => (0, 0),
    }
}

#[test]
fn broken_configuration_only_the_source_line_uses_a_fixed_pitch_font() {
    use std::rc::Rc;
    use tessera_ui::toolkit::{drawn::DrawnValues, layout::Rect};
    let tree = tessera_ui_test_support::conformance::broken_configuration_tree();
    let localizer = tessera_i18n::Localizer::with_locale("en");
    for (index, line) in tree.root().children[0].children.iter().enumerate() {
        let resolved = ResolvedNode::of(
            line,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 400,
                height: 22,
            }),
            &localizer,
            Rc::new(DrawnValues::DEFAULT),
        );
        assert_eq!(
            style_of(&resolved, [None, None], (tessera_ui::Design::Gnome, false)).monospace,
            index == 3
        );
    }
}
