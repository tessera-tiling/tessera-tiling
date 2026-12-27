// SPDX-License-Identifier: GPL-3.0-or-later
//! The items a surface's resolved nodes draw as: their widget, style and backdrop, at the frames
//! the core solved.

use tessera_ui::toolkit::component::{Level, Look, NodeKind, NodeState, Symbol};
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::{TranslationTable as _, describes_row};
use tessera_ui::toolkit::names::{Color, Measure, Spacing};
use tessera_ui_tables::iced::IcedTable;

use super::{
    BODY, HEADING_ONE, HEADING_TWO, Item, Semantics, Style, TabIcon, Widget, pill, pill_text,
};
use crate::mirror::MirrorStore;
use crate::picture::Picture;

/// The surface a look draws behind its node, if any: a card, a field well, or the tint of a pill.
fn backdrop(node: &ResolvedNode) -> Option<Color> {
    use tessera_ui::toolkit::component::GroupFrame;
    match node.look {
        Look::StatusLine => None,
        Look::AreaCard
        | Look::WindowRow
        | Look::Boxed
        | Look::RowList
        | Look::Carded
        | Look::Identity
        | Look::Detail
        | Look::Tester
        | Look::Reach
        | Look::CatalogCard
        | Look::CycleRow
        | Look::MonitorScope
        | Look::StatusBanner => Some(Color::Card),
        Look::Code | Look::Command | Look::Report | Look::ListFilter | Look::Verdict => {
            Some(Color::Field)
        }
        Look::Tag(_) | Look::Here | Look::Effect => Some(Color::Selection),
        _ if node.kind == NodeKind::Group && node.frame == GroupFrame::Framed => Some(Color::Card),
        _ => None,
    }
}

/// The style of `node`, under nodes of the `above` kinds, nearest first: the caption of the
/// sidebar's list is the sidebar's caption, the shortcut hint of a search field its key cap.
fn style_of(node: &ResolvedNode, above: [Option<NodeKind>; 2]) -> Style {
    use tessera_ui::toolkit::component::HeadingLevel;
    let (size, bold) = match node.heading {
        Some(HeadingLevel::One) => (Some(HEADING_ONE), true),
        Some(_) => (Some(HEADING_TWO), true),
        None => (None, false),
    };
    let size = pill(node.look, &node.drawn).map(pill_text).or(size);
    Style {
        scrolls: tessera_ui::toolkit::layout::child_form(&node.layout, node.compact).scrolls,
        levels: (node.id.key("level").is_some() && node.kind == NodeKind::Chip)
            .then(|| (node.drawn.levels(), node.prominent)),
        outline: None,
        badge: if let Look::NavBadge(level) = node.look {
            Some((node.drawn.nav_badge, level))
        } else {
            None
        },
        ink: if node.dimmed {
            Some(Color::DisabledText)
        } else if matches!(backdrop(node), Some(Color::Selection)) {
            // A pill tinted with the selection fill reads in the ink laid over it.
            Some(Color::OnSelection)
        } else if let Look::NavBadge(level) = node.look {
            Some(tessera_ui::toolkit::drawn::NavBadgeValues::ink(level))
        } else {
            node.ink()
        },
        size,
        bold,
        monospace: node.look == Look::Command,
        placeholder: node
            .text
            .clone()
            .filter(|_| matches!(node.kind, NodeKind::Choice | NodeKind::Search)),
        flat: node.look == Look::Borderless,
        fill: node.prominent.then_some(Color::Accent),
        wrap_answer: false,
        stepper_button: node.drawn.layouts.stepper_button,
        keycap: None,
        contrast_ground: None,
    }
    .placed_in(node, above)
}

impl Style {
    fn placed_in(self, node: &ResolvedNode, above: [Option<NodeKind>; 2]) -> Self {
        let drawn = &node.drawn;
        match (node.kind, above) {
            (NodeKind::Info, [Some(NodeKind::List), Some(NodeKind::Sidebar)]) => Self {
                ink: Some(Color::SecondaryText),
                size: Some(BODY * drawn.sidebar_caption_percent as f32 / 100.0),
                bold: true,
                ..self
            },
            (NodeKind::Info, _) if node.look == Look::Keycap => Self {
                keycap: Some(drawn.keycap),
                ..self
            },
            (NodeKind::Info, [Some(NodeKind::Search), _]) if node.accelerator.is_some() => Self {
                keycap: Some(drawn.sidebar_keycap),
                ..self
            },
            _ => self,
        }
    }
}

/// The text glyph of an icon button's symbol; a symbol with no glyph of its own has none.
pub(crate) fn glyph(symbol: Option<Symbol>) -> Option<&'static str> {
    Some(match symbol? {
        Symbol::Section(section) => return section.glyph(),
        Symbol::Plus => "+",
        Symbol::Copy => "⧉",
        Symbol::MoveEarlier => "↑",
        Symbol::MoveLater => "↓",
        Symbol::Clear => "✕",
        Symbol::Edit => "✎",
        Symbol::Remove => "−",
        Symbol::Disclosure => "›",
        Symbol::Search => "⌕",
        _ => return None,
    })
}

fn tab_icon(symbol: Option<Symbol>) -> Option<TabIcon> {
    if let Some(text) = glyph(symbol) {
        return Some(TabIcon::Glyph(text));
    }
    let Symbol::Section(section) = symbol? else {
        return None;
    };
    let icon = tessera_ui::extension::registered_icons().icon(section.icon_name())?;
    Some(TabIcon::Svg(icon.svg))
}

fn widget_of(node: &ResolvedNode) -> Widget {
    let text = node.text.clone().unwrap_or_default();
    if let NodeState::Number(number) = &node.state {
        if node.stepper {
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
    if let Some(miniature) = &node.miniature {
        return Widget::Picture(
            Picture::Miniature(miniature.clone()),
            std::sync::Arc::new(*node.drawn),
        );
    }
    // An icon with no text and no picture of its own: iced ships no icon font, so a text glyph.
    if node.text.is_none()
        && node.kind == NodeKind::Button
        && let Some(glyph) = glyph(node.symbol)
    {
        return Widget::Button(glyph.to_owned());
    }
    if node.kind == NodeKind::Diagram
        && node.look == Look::IconTile
        && let Some(icon) = tab_icon(node.symbol)
    {
        return Widget::IconTile(icon, node.drawn.icon_tile());
    }
    if node.kind == NodeKind::Diagram
        && node.diagram.is_none()
        && matches!(node.symbol, Some(Symbol::Application(_)))
    {
        return Widget::Label(
            text.chars()
                .next()
                .map(char::to_uppercase)
                .map_or_else(String::new, String::from_iter),
        );
    }
    match node.kind {
        NodeKind::Diagram => node.diagram.clone().map_or(Widget::Container, |geometry| {
            Widget::Picture(Picture::Diagram(geometry), std::sync::Arc::new(*node.drawn))
        }),
        NodeKind::Preview => node.preview.map_or(Widget::Container, |frame| {
            Widget::Picture(Picture::Preview(frame), std::sync::Arc::new(*node.drawn))
        }),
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
        NodeKind::Entry | NodeKind::TextField | NodeKind::Search => Widget::Entry {
            value: match &node.state {
                NodeState::Text(typed) => typed.clone(),
                _ if node.kind == NodeKind::Search => String::new(),
                _ => text,
            },
            icon: glyph(node.symbol).map(|glyph| (glyph, node.drawn.sidebar_item.gap)),
        },
        NodeKind::ShortcutRecorder
            if tessera_ui::toolkit::recorder::ShortcutCaptureMachine::shows_keys(
                node.recording,
                node.shortcut_action,
                !node.keycaps.is_empty(),
            ) =>
        {
            Widget::Button(node.keycaps.join("+"))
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
            icon: tab_icon(node.symbol),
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
        NodeKind::Note if matches!(node.symbol, Some(Symbol::Level(_))) => Widget::Reason {
            sign: notice_icon(node.symbol).0,
            text,
        },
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
            let mut widget = widget_of(node);
            let mut frame = (frame.x, frame.y, frame.width, frame.height);
            let mut style = style_of(node, above);
            if (node.kind == NodeKind::Button && node.prominent)
                || (node.kind == NodeKind::Chip
                    && matches!(node.state, NodeState::Checked(true))
                    && parent.is_some_and(|group| group.look == Look::Segmented))
            {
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
                    *at = children()
                        .find(|other| describes_row(&node.id, &other.id, other.kind))
                        .and_then(framed)
                        .map(|under| {
                            let above =
                                line(under.width) + IcedTable.spacing(Spacing::RowDescription);
                            (
                                under.x.saturating_sub(frame.0),
                                under.y.saturating_sub(frame.1 + above),
                                under.width,
                            )
                        })
                        .or_else(|| {
                            (node.kind == NodeKind::ListRow || hint(node).trail).then(|| {
                                let inset = row_inset(node);
                                let end = children()
                                    .filter_map(framed)
                                    .map(|child| child.x.saturating_sub(frame.0))
                                    .min()
                                    .unwrap_or(frame.2);
                                let gap = hint(node).gap.map_or(0, |gap| IcedTable.spacing(gap));
                                let room = end.saturating_sub((2 * inset).max(gap));
                                (inset, frame.3.saturating_sub(line(room)) / 2, room)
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
            let behind = backdrop(node).map(|fill| Item {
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
                Item {
                    id: node.id.child("icon"),
                    frame: (
                        frame.0 + inset,
                        frame.1 + frame.3.saturating_sub(side) / 2,
                        side,
                        side,
                    ),
                    widget: Widget::Label(mark.to_owned()),
                    enabled: true,
                    style: Style {
                        ink: Some(ink),
                        contrast_ground: Some(backdrop(node).unwrap_or(Color::WindowBackground)),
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
            behind.into_iter().chain(icon).chain(std::iter::once(item))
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

/// The inline padding the core gives the row `node`, which its title starts after.
fn row_inset(node: &ResolvedNode) -> u32 {
    use tessera_ui::toolkit::layout::Inset;
    match hint(node).pad {
        Some(Inset::Drawn { inline, .. }) => inline,
        Some(Inset::Space(name) | Inset::Start(name)) => IcedTable.spacing(name),
        Some(Inset::Metric(name)) => IcedTable.metric(name),
        None => 0,
    }
}

fn notice_icon(symbol: Option<Symbol>) -> (&'static str, Color) {
    match symbol {
        Some(Symbol::Level(Level::Info)) => ("ℹ", Color::Accent),
        Some(Symbol::Level(Level::Failure)) => ("!", Color::Danger),
        Some(Symbol::Level(Level::Warning)) => ("⚠", Color::Warning),
        Some(Symbol::Level(Level::Success)) => ("✓", Color::Success),
        Some(Symbol::StatusDenied) => ("⊘", Color::DisabledText),
        _ => ("ℹ", Color::Text),
    }
}

#[test]
fn information_icon_uses_the_theme_accent() {
    assert_eq!(
        notice_icon(Some(Symbol::Level(Level::Info))).1,
        Color::Accent
    );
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
        assert_eq!(style_of(&resolved, [None, None]).monospace, index == 3);
    }
}
