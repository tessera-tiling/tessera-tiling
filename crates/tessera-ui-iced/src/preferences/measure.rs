// SPDX-License-Identifier: GPL-3.0-or-later
//! How big the iced widgets of a node draw, for the solver to place them before iced lays out.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Look, NodeKind, TreeNode};
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{Size, TranslationTable as _, child_form};
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::iced::IcedTable;

use crate::surface_draw;

/// The size iced's font gives `content` in a room `width` wide, wrapping at words as the
/// painter's text does.
pub(crate) fn shaped(content: &str, width: f32, size: f32, bold: bool) -> iced::Size {
    let weight = if bold {
        iced::font::Weight::Bold
    } else {
        surface_draw::FONT.weight
    };
    let font = iced::Font {
        weight,
        ..surface_draw::FONT
    };
    shaped_in(font, content, width, size)
}

/// The same in `font`.
pub(crate) fn shaped_in(font: iced::Font, content: &str, width: f32, size: f32) -> iced::Size {
    use iced::advanced::text::{Paragraph as _, Text};
    iced_graphics::text::Paragraph::with_text(Text {
        content,
        bounds: iced::Size::new(width, f32::INFINITY),
        size: iced::Pixels(size),
        line_height: iced::widget::text::LineHeight::default(),
        font,
        align_x: iced::widget::text::Alignment::Default,
        align_y: iced::alignment::Vertical::Top,
        shaping: iced::widget::text::Shaping::Advanced,
        wrapping: iced::widget::text::Wrapping::WordOrGlyph,
    })
    .min_bounds()
}

/// `content` on one line `width` wide, cut at its tail with an ellipsis where it runs past.
pub(crate) fn one_line(content: &str, width: f32, size: f32, bold: bool) -> String {
    let fits = |text: &str| shaped(text, f32::INFINITY, size, bold).width <= width;
    if fits(content) {
        return content.to_owned();
    }
    let cut = |end: usize| format!("{}…", content[..end].trim_end());
    let ends: Vec<usize> = content.char_indices().map(|(at, _)| at).collect();
    let fitting = ends.partition_point(|end| fits(&cut(*end)));
    cut(ends[fitting.saturating_sub(1)])
}

/// Whether the core keeps the text of a node with `layout` on one line.
pub(crate) fn on_one_line(layout: &tessera_ui::toolkit::layout::LayoutSpec) -> bool {
    child_form(layout, false).one_line
}

pub(crate) fn measure(node: &TreeNode, room: u32, localizer: &Localizer) -> Size {
    let width = room;
    use tessera_ui::preferences::pages::shortcuts::keycap_titles;
    use tessera_ui::toolkit::component::NodeState;
    use tessera_ui::toolkit::recorder::ShortcutCaptureMachine;
    let text = if node.kind == NodeKind::ShortcutRecorder
        && let NodeState::Text(keys) = &node.state
        && ShortcutCaptureMachine::shows_keys(
            node.recording,
            node.shortcut_action,
            !keys.is_empty(),
        ) {
        keycap_titles(keys, localizer).join(tessera_ui::preferences::KEY_JOIN)
    } else {
        node.text
            .as_ref()
            .map(|text| text.resolve(localizer))
            // A button with no text draws the glyph of its symbol.
            .or_else(|| {
                let symbol = node.symbol.filter(|_| node.kind == NodeKind::Button);
                DesignValues::iced_action_glyph(symbol).map(str::to_owned)
            })
            .unwrap_or_default()
    };
    // iced's own font shapes the text: no per-character guess, so a wrapped line is as tall as
    // the painter draws it.
    let (size, bold) = match node.heading {
        Some(tessera_ui::toolkit::component::HeadingLevel::One) => {
            (surface_draw::HEADING_ONE, true)
        }
        Some(_) => (surface_draw::HEADING_TWO, true),
        None => (surface_draw::BODY, false),
    };
    let pill = surface_draw::pill(node.look, &DrawnValues::DEFAULT);
    let size = pill.map_or(size, surface_draw::pill_text);
    let line = if on_one_line(&node.layout) {
        f32::INFINITY
    } else {
        width as f32
    };
    // A caption starts after its check box or circle, and wraps in what is left of the room.
    let box_width = if node.look == Look::CaptionedCheckbox {
        surface_draw::CHECK_SIDE + surface_draw::CHECK_GAP
    } else if node.kind == NodeKind::Radio {
        surface_draw::RADIO_SIDE + surface_draw::RADIO_GAP
    } else {
        0
    };
    let shaped_size = shaped(&text, line - box_width as f32, size, bold);
    let (text_width, height) = (
        (shaped_size.width.ceil() as u32).min(width),
        shaped_size
            .height
            .ceil()
            .max(DesignValues::ICED_MIN_LINE_PX) as u32,
    );
    // An application's icon is a square of the icon side, whatever its name says.
    if node.kind == NodeKind::Diagram && node.diagram.is_none() && node.symbol.is_some() {
        let side = if node.look == Look::IconTile {
            DrawnValues::DEFAULT.icon_tile().side
        } else {
            IcedTable.metric(Measure::IconSide)
        };
        return Size {
            width: side,
            height: side,
        };
    }
    if let Some(values) = pill {
        return Size {
            width: text_width + (values.padding_inline + values.border_width) * 2,
            height: height + (values.padding_block + values.border_width) * 2,
        };
    }
    if node.look == tessera_ui::toolkit::component::Look::Keycap {
        let cap = DrawnValues::DEFAULT.keycap;
        let shaped_size = shaped(
            &text,
            width as f32,
            surface_draw::BODY * cap.text_percent as f32 / 100.0,
            false,
        );
        return Size {
            width: shaped_size.width.ceil() as u32
                + (cap.shape.padding_inline + cap.shape.border_width) * 2,
            height: shaped_size.height.ceil() as u32
                + (cap.shape.padding_block + cap.shape.border_width) * 2,
        };
    }
    if let (NodeKind::Preview, Some(frame)) = (node.kind, node.preview) {
        // A picture is sized by the core: the aspect of a fluid one, the extent of a capped one.
        if frame.cap_width.is_none() && frame.spacing.is_none() {
            return Size {
                width,
                height: (f64::from(width) * frame.aspect).round() as u32,
            };
        }
        let (picture_width, picture_height) =
            tessera_ui::preview::extent(&frame, &DrawnValues::DEFAULT);
        return Size {
            width: (picture_width.round() as u32).min(width),
            height: picture_height.round() as u32,
        };
    }
    // A control needs room for its own chrome: the least size iced's widgets draw in.
    // A slider's row holds the track and its value box whatever kind carries it.
    let kind_is_slider = matches!(node.state, NodeState::Number(_));
    let (least_width, least_height, padding) = match node.kind {
        _ if kind_is_slider && node.stepper => (
            2 * DrawnValues::DEFAULT.layouts.stepper_button + IcedTable.metric(Measure::ValueWidth),
            CONTROL_HEIGHT,
            0,
        ),
        _ if kind_is_slider => (CONTROL_WIDTH, CONTROL_HEIGHT, 0),
        NodeKind::Choice | NodeKind::MenuButton => {
            // iced draws an arrow as wide as the text is tall, one padding after it.
            let padding = iced::widget::button::DEFAULT_PADDING;
            let arrow = surface_draw::BODY + padding.left;
            (
                CONTROL_WIDTH,
                CONTROL_HEIGHT,
                (padding.left + padding.right + arrow) as u32,
            )
        }
        NodeKind::Radio => (0, 0, box_width),
        NodeKind::Entry | NodeKind::TextField | NodeKind::Search | NodeKind::Number => {
            (CONTROL_WIDTH, CONTROL_HEIGHT, 0)
        }
        NodeKind::Button
        | NodeKind::FieldButton
        | NodeKind::Link
        | NodeKind::Chip
        | NodeKind::ShortcutRecorder => {
            let padding = iced::widget::button::DEFAULT_PADDING;
            (0, CONTROL_HEIGHT, (padding.left + padding.right) as u32)
        }
        NodeKind::NavItem => (0, IcedTable.metric(Measure::NavRowHeight), 0),
        NodeKind::Switch if node.look == Look::Checkbox => (CHECK_WIDTH, CONTROL_HEIGHT, 0),
        NodeKind::Switch if node.look == Look::CaptionedCheckbox => (0, CONTROL_HEIGHT, box_width),
        NodeKind::Switch => (SWITCH_WIDTH, CONTROL_HEIGHT, 0),
        _ => (0, 0, 0),
    };
    // The text of a switch without a caption is its row's title, drawn by the row: the control is
    // only the toggler.
    let text_width = if node.kind == NodeKind::Switch && box_width == 0 {
        0
    } else {
        text_width
    };
    Size {
        width: (text_width + padding).max(least_width),
        height: height.max(least_height),
    }
}

/// The least size of a pick list, a field or a button in iced's stock style.
const CONTROL_WIDTH: u32 = DesignValues::ICED_FIELD_MIN_WIDTH;
/// A switch is as wide as iced's toggler draws; it sits at the right edge of the control column.
const SWITCH_WIDTH: u32 = DesignValues::ICED_SWITCH_WIDTH;
/// A check box is as wide as iced's box draws.
const CHECK_WIDTH: u32 = DesignValues::ICED_CHECK_WIDTH;
const CONTROL_HEIGHT: u32 = DesignValues::ICED_CONTROL_MIN_HEIGHT;
