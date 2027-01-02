// SPDX-License-Identifier: GPL-3.0-or-later
//! The JSON the QML window reads for a node: its texts, values, pictures, drawn values and palette, each read from the core.

use super::factory::QtFactory;
use tessera_ui::preferences::pages::dialogs;
use tessera_ui::preferences::pages::previews::picture_plan_settled;
use tessera_ui::preview::{
    Badge, PaletteRole, PicturePlan, PreviewPalette, RoundRect, extent, spacing_rects,
};
use tessera_ui::toolkit::component::{
    CardPosition, GroupFrame, HeadingLevel, Level, Look, Miniature, MiniaturePiece,
    MonitorTopologySelector, NodeKind as Kind, NodeState, PreviewSpacing, Symbol, TreeNode,
};
use tessera_ui::toolkit::drawn::{DrawnValues, NavBadgeValues};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{
    Align, Anchor, Axis, Compact, Gap, SizeRule, child_form, container_form, segments_share_line,
    stretches_across,
};
use tessera_ui::toolkit::names::{Color, ControlSize};

mod picture;
pub use picture::*;

/// The node `node` of a realized tree as JSON, the form QML draws from: what its peer in
/// `factory` kept (text, value, options, level, layout names) and its children, in tree
/// order. `id` is the whole node id; `name` and `key` are its last segment, split at the
/// colon of a keyed one. A node whose peer is gone is left out.
pub fn node_json(factory: &QtFactory, node: &TreeNode) -> Option<serde_json::Value> {
    fn collect(
        factory: &QtFactory,
        node: &TreeNode,
        localizer: &tessera_i18n::Localizer,
        sources: &mut std::collections::HashMap<
            String,
            tessera_ui::preview::artwork::PictureSource,
        >,
    ) {
        if let Some(record) = factory.record(&node.id)
            && let Some(source) =
                crate::preferences::pictures::sources::source_for(node, record.drawn, localizer)
        {
            sources.insert(node.id.to_string(), source);
        }
        for child in &node.children {
            collect(factory, child, localizer, sources);
        }
    }
    let mut sources = std::collections::HashMap::new();
    collect(
        factory,
        node,
        &tessera_i18n::Localizer::with_locale("en"),
        &mut sources,
    );
    factory.picture_scope.borrow_mut().replace(sources);
    node_json_inner(factory, node)
}

fn node_json_inner(factory: &QtFactory, node: &TreeNode) -> Option<serde_json::Value> {
    use serde_json::json;

    let record = factory.record(&node.id)?;
    let id = node.id.to_string();
    let picture_key = factory.picture_scope.borrow().key(&id);
    let last = id.rsplit('/').next().unwrap_or_default();
    let (name, key) = match last.split_once(':') {
        Some((name, key)) => (name.to_owned(), Some(key.to_owned())),
        None => (last.to_owned(), None),
    };
    // The wide form: QML lays out the compact one itself from `stack`, `hide`, `only`, `indent`
    // and `spanCompact`.
    let container = container_form(&record.layout, node.look, false, &record.drawn);
    let child = child_form(&record.layout, false);
    // The children of a card or a list are its rows, each at a place in it ([`CardPosition`]).
    let held: Vec<NodeId> = if matches!(node.kind, Kind::Card | Kind::List) {
        node.children.iter().map(|child| child.id.clone()).collect()
    } else {
        Vec::new()
    };
    let word = |value: &dyn std::fmt::Debug| format!("{value:?}").to_lowercase();
    let miniature = node.miniature.as_ref().or(record.miniature.as_ref());
    let preview_frame = record.preview.as_ref().or(node.preview.as_ref());
    let settled_plan_json = preview_frame.and_then(|frame| {
        let (width, height) = extent(frame, &record.drawn);
        picture_plan_settled(frame, &record.drawn, width, height)
            .map(|plan| picture_plan_json(&plan))
    });
    let monitor_topology = monitor_topology_json(node);
    let columns_json_val = container.columns.map(|cols| {
        json!({
            "least": cols.least,
            "title": cols.title,
            "part": cols.part,
        })
    });
    let preview_json_val = record
        .miniature
        .as_ref()
        .map(|miniature| {
            json!({
                "width": record.drawn.hud.thumbnail_width,
                "height": record.drawn.hud.thumbnail_height(),
                "frames": crate::hud::miniature_frames_json(&record.drawn, miniature),
                "artwork": picture_key,
            })
        })
        .or_else(|| {
            record.preview.map(|frame| {
                json!({
                    "aspect": frame.aspect,
                    "capWidth": frame.cap_width,
                    "frames": frame
                        .layout
                        .map(|layout| crate::hud::layout_frames_json(&record.drawn, layout)),
                    "artwork": picture_key,
                    "spacing": frame.spacing.map(spacing_json),
                    "picturePlanSettled": settled_plan_json.clone(),
                })
            })
        });
    let mut json = json!({
        "id": id,
        // The button Enter presses on a dialog, question or sheet, as the core declares it.
        "defaultButton": dialogs::default_button(node)
            .map(|button| button.to_string()),
        "destructiveButton": dialogs::destructive_button(node)
            .map(|button| button.to_string()),
        // How the group is framed and how the surface acts as a window, as the core declares
        // them: QML realizes both and decides neither.
        "frame": match node.frame {
            GroupFrame::Framed => "framed",
            GroupFrame::Bare => "bare",
        },
        "dialog": dialogs::behavior(node).map(|dialog| json!({
            "modal": dialog.modal,
            "resizable": dialog.resizable,
            "escape": dialog.escape.map(|button| button.to_string()),
        })),
        "name": name,
        "key": key,
        // A row the core draws as one card of its own (`Look::Boxed`).
        "boxed": node.look == Look::Boxed,
        // A list the core draws as one card (`Look::RowList`).
        "rowList": node.look == Look::RowList,
        // A card whose rows stand in the columns of a form (`rows::is_form_list`).
        "formList": tessera_ui::preferences::pages::rows::is_form_list(node),
        "iconTile": (node.look == Look::IconTile).then(|| {
            let tile = record.drawn.icon_tile();
            json!({
                "side": tile.side, "radius": tile.radius, "edge": tile.edge,
                "cardShare": tile.fill.mix.map(|mix| mix.percent),
                "textShare": tile.ink.mix.map(|mix| mix.percent),
            })
        }),
        // A text the core draws as the key cap of a key it names (`Look::Keycap`).
        "keycap": node.look == Look::Keycap,
        "tag": match node.look {
            Look::Tag(tone) => {
                let mut tag = tag_json(&record.drawn);
                tag["brand"] = json!(tessera_ui::toolkit::component::draws_tag_pill(tone));
                tag["failure"] = json!(tone == tessera_ui::toolkit::component::TagTone::Failure);
                tag["textInk"] = json!(child.ink == Some(Color::Text));
                Some(tag)
            }
            _ => None,
        },
        "prominent": node.prominent,
        "kind": format!("{:?}", node.kind),
        // A number the core draws as minus, the box and plus.
        "stepper": node.stepper,
        "decorative": node.decorative,
        "text": record.text,
        // The command a note sets in monospace: the core states it, QML does not repeat it.
        "code": node.code,
        "shortcutAction": node.shortcut_action,
        // Whether the recorder listens now: the core holds it, QML and KDE's button follow it.
        "recording": node.recording,
        "accessibleName": record.accessible_name,
        "description": record.description,
        "checked": match record.state {
            NodeState::Checked(on) => Some(on),
            _ => None,
        },
        "value": match &record.state {
            NodeState::Text(text) => Some(text.clone()),
            _ => None,
        },
        "swatch": match &record.state {
            NodeState::Text(text) if node.kind == Kind::Color => tessera_ui::toolkit::component::color_swatch(text),
            _ => None,
        },
        "number": match &record.state {
            NodeState::Number(number) => Some(json!({
                "value": number.value,
                "low": number.low,
                "high": number.high,
                "step": number.step,
                "draft": number.draft,
                "spoken": record.value_text,
            })),
            _ => None,
        },
        "options": record
            .options
            .iter()
            .map(|option| json!({ "key": option.key, "text": option.text }))
            .collect::<Vec<_>>(),
        "selected": record.selected,
        "enabled": record.enabled,
        "readOnlyCommand": tessera_ui::toolkit::component::qt_read_only_command(node.kind, node.look, record.enabled),
        "visibleWide": tessera_ui::toolkit::layout::shown(node, false),
        "visibleCompact": tessera_ui::toolkit::layout::shown(node, true),
        "failure": record.level == Level::Failure,
        // The level the node reports (info, success, warning, failure): a card draws its mark and status in it.
        "level": word(&record.level),
        // The level's mark (glyph, border, status): the verdict fill itself is accent-soft.
        "levelColor": word(&DrawnValues::verdict_mark(record.level)),
        "healthColor": word(&DrawnValues::health_status_ink(record.level)),
        "axis": word(&container.axis),
        "align": word(&container.align),
        "gap": container.gap.map(|gap| word(&gap)),
        // The weight of the node's text, as the CSS number the core declares (`Weight::css`); a
        // heading takes the one the core resolves for its level.
        "weight": node
            .heading
            .map_or(child.weight, |level| {
                record.drawn.heading_weight(node.look, level as u8 + 1, child.weight)
            })
            .css(),
        // The colour role the core declares for the node's text; null leaves the ink of its kind.
        "ink": child.ink.map(|ink| format!("{ink:?}")),
        // The box the core draws this node's look in, in logical pixels (`DrawnValues::look_box`).
        "lookBox": record.drawn.look_box(node.look).map(|look| json!({ "gap": look.gap, "minHeight": look.min_height })),
        // The named space before this child, in place of the container gap.
        "lead": child.lead.map(|lead| word(&lead)),
        // The note a fold shows beside its title.
        "summary": record.summary,
        "flushButton": node.kind == Kind::Button && node.look == Look::Borderless && container.flush,
        "pad": container.pad_name.map(|pad| word(&pad)),
        // The measure the node names for its extent, and for the least height of a dialog
        // ([`LayoutSpec::size`], [`LayoutSpec::min_height`]): the name, so the QML maps it to
        // its native value (`Ui.measure`), as a look maps every measure of `toolkit/names.rs`.
        "size": measure_name(child.size),
        // Whether the segments are equal parts of their line in the compact form.
        "sharesLine": segments_share_line(&record.layout, node.look, true),
        "minHeight": child.min_height_name.map(|measure| word(&measure)),
        // Where an overlay sits over its window, the end the buttons of a question share one
        // line at and the measure its text wraps at: the core declares them, QML obeys.
        "anchor": child.anchor.map(|anchor| anchor_json(anchor, &record.drawn)),
        "buttons": container.buttons.map(|align| word(&align)),
        "wrapAt": child.wrap_at.map(|measure| word(&measure)),
        "compact": record.control_size == ControlSize::Compact,
        // A node the core says opens another page is a link; a button stays a button.
        "link": record.opens.is_some() && node.kind != Kind::Button,
        "actionLink": tessera_ui::toolkit::event::routing::settings_action_link(record.opens.is_some() && node.kind != Kind::Button, node.symbol, node.kind),
        // The picture a diagram node carries, as the JSON `RowDiagram.qml` strokes.
        "diagram": record
            .diagram
            .as_ref()
            .map(|geometry| crate::preferences::pictures::diagram::shapes_json(&record.drawn, geometry, Some(serde_json::to_value(&picture_key).expect("picture key")))),
        // What a preview draws: the miniature the core declared, else the tiles of its layout.
        "preview": preview_json_val,
        // A `Wrap` row also puts its last child on a line of its own in the compact form.
        "stack": matches!(
            child.compact,
            Compact::Stack | Compact::Wrap
        ),
        // Its parts still share a line when they fit; `Stack` never does.
        "flows": child.compact == Compact::Wrap,
        // Whether the core gives it the whole width of a row that stacks.
        "fillsStack": stretches_across(Align::Stretch, Axis::Vertical, node.kind, child.span),
        // A note whose text is a heading (the title a page opens with): QML draws it as one.
        "heading": child.text == Some(tessera_ui::toolkit::names::Text::Heading),
        // A text the core sets at the brand size (`Text::Brand`).
        "brand": child.text == Some(tessera_ui::toolkit::names::Text::Brand),
        // A text the core sets at the caption size (`Text::Caption`).
        "caption": child.text == Some(tessera_ui::toolkit::names::Text::Caption),
        // How a reader is told the text changed: a polite status or an assertive alert.
        "live": node.live.map(|live| match live {
            tessera_ui::toolkit::component::Live::Polite => "polite",
            tessera_ui::toolkit::component::Live::Assertive => "assertive",
        }),
        // The search key a search answer scrolls to and focuses.
        "searchAnchor": node.anchor.as_deref(),
        // The level the tree declares for a heading ([`HeadingLevel`]): the title of a group is
        // the second level and a heading inside a group the third. QML draws each level at
        // its own size (`Ui.heading`) and hands the number to its technology when it can.
        "headingLevel": node.heading.map(|level| match level {
            HeadingLevel::One => 1,
            HeadingLevel::Two => 2,
            HeadingLevel::Three => 3,
        }),
        // A rule that is off is drawn faded, at the opacity of the drawn values.
        "dimmed": node.dimmed,
        // The symbol a node shows beside its text: the name, for the QML to map to its own
        // glyph (`Ui.symbol`); a contributed section's own icon name, behind `icon:`.
        "symbol": node.symbol.map(symbol_word),
        "symbolArt": record.symbol_art,
        // Whether the text of the node is the user's own: they may select it and copy it.
        "selectable": node.selectable,
        "children": node
            .children
            .iter()
            .filter_map(|child| {
                let mut json = node_json_inner(factory, child)?;
                // FormControl renders muted text beside the copy through its Note label.
                // The Info nodes inside the copy keep their normal text delegates.
                let kind = tessera_ui::toolkit::layout::form_child_kind(node.look, child.look, child.kind);
                if kind != child.kind {
                    json["kind"] = format!("{kind:?}").into();
                }
                // Where the child sits in the card or list that holds it: only, first, middle
                // or last, empty for a child no card holds.
                json["position"] =
                    CardPosition::of(&held, &child.id).map_or("", CardPosition::as_str).into();
                Some(json)
            })
            .collect::<Vec<_>>(),
    });
    if node.look == Look::RowList {
        let children = json["children"].as_array().expect("serialized child array");
        let kind =
            |child: &serde_json::Value| (child["kind"] == "ListRow").then_some(Kind::ListRow);
        let edges = (0..children.len())
            .map(|at| {
                let (position, count) = DrawnValues::list_row_neighbors(children, at, kind);
                json!({ "position": position, "count": count })
            })
            .collect();
        json["rowListEdges"] = serde_json::Value::Array(edges);
    }
    json["monitorTopology"] = monitor_topology;
    json["reader"] = json!(
        record
            .reader
            .as_ref()
            .map(|read| json!({ "name": read.name, "description": read.description }))
    );
    json["maxWidth"] = json!(child.max_width_name.map(|measure| word(&measure)));
    json["lineGap"] = match container.line_gap {
        Some(Gap::Space(name)) => json!(word(&name)),
        Some(Gap::Drawn(value)) => json!(value),
        None => serde_json::Value::Null,
    };
    json["wrap"] = json!(container.wrap);
    // The line the core draws above the node, and the space between the two.
    json["divider"] = json!(child.ruled);
    json["dividerPad"] = json!(child.divider_pad.map(|pad| word(&pad)));
    json["grid"] = json!(
        container
            .grid
            .map(|(min, max)| json!({ "min": word(&min), "max": max }))
    );
    json["fill"] = json!(matches!(child.size, SizeRule::Fill));
    json["scrolls"] = json!(child.scrolls);
    json["sticky"] = json!(child.sticky);
    json["compactMaxHeight"] = json!(child.compact_max_height);
    json["maxHeight"] = json!(child.max_height);

    json["centered"] = json!(child.centered);
    json["beforeTitle"] = json!(child.before_title);
    json["columns"] = columns_json_val.unwrap_or(serde_json::Value::Null);
    json["spanCompact"] = json!(word(&child_form(&record.layout, true).form_span));
    json["miniature"] = miniature
        .map(miniature_json)
        .unwrap_or(serde_json::Value::Null);
    json["picture_plan_settled"] = settled_plan_json.unwrap_or(serde_json::Value::Null);
    json["hide"] = json!(child.compact == Compact::Hide);
    json["only"] = json!(child.compact == Compact::Only);
    json["indent"] = json!(child.compact == Compact::Indent);

    Some(json)
}

/// The measure a size rule names, for the QML to map to its native value (`Ui.measure`).
/// `None` for a rule that names no measure: the node takes its content's extent or a share
/// of what its siblings leave.
pub(crate) fn measure_name(rule: SizeRule) -> Option<String> {
    match rule {
        SizeRule::AtLeast(measure) | SizeRule::AtMost(measure) | SizeRule::Metric(measure) => {
            Some(format!("{measure:?}").to_lowercase())
        }
        _ => None,
    }
}

/// The spacing a picture of the margins shows, as the core declares it: the gap between two
/// windows, the distance at each screen edge and the panel bar. The windows stand where the
/// core's own helper puts them, on the canvas of the preview area.
fn spacing_json(spacing: PreviewSpacing) -> serde_json::Value {
    use serde_json::json;

    let margins = spacing.margins;
    let windows = spacing_rects(spacing.gap, margins);
    json!({
        "gap": spacing.gap,
        "margins": {
            "top": margins.top,
            "right": margins.right,
            "bottom": margins.bottom,
            "left": margins.left,
        },
        "menuBar": spacing.menu_bar,
        "windows": windows
            .iter()
            .map(|window| json!({
                "x": window.x,
                "y": window.y,
                "width": window.width,
                "height": window.height,
            }))
            .collect::<Vec<_>>(),
    })
}

/// The drawn values `factory` realized with, as the JSON the QML reads; null before it realized
/// any node.
pub fn drawn_of(factory: &QtFactory) -> serde_json::Value {
    factory
        .drawn()
        .map_or(serde_json::Value::Null, |drawn| drawn_json(&drawn))
}

/// The drawn values of the realization QML needs: the card and the chip.
pub fn drawn_json(drawn: &DrawnValues) -> serde_json::Value {
    use serde_json::json;

    let (card, chip) = (drawn.card, drawn.chip);
    json!({
        "notice": {
            "radius": drawn.banner.radius,
            "width": drawn.banner.border_width,
            "fill": f64::from(drawn.notice_fill_percent) / 100.0,
            "outline": f64::from(drawn.notice_outline_percent) / 100.0,
            "block": drawn.banner.padding_block,
            "inlinePad": drawn.banner.padding_inline,
            "gap": drawn.banner_icon_gap,
        },
        "card": {
            "radius": card.radius,
            "borderWidth": card.border_width,
            "paddingBlock": card.padding_block,
            "paddingInline": card.padding_inline,
            "innerMargin": card.margin,
        },
        // The card of the layout shown on the Layouts page (`.detail`).
        "detail": {
            "padding": drawn.layouts.detail_padding,
            "gap": drawn.layouts.detail_gap,
        },
        "chip": {
            "radius": chip.radius,
            "borderWidth": chip.border_width,
            "paddingBlock": chip.padding_block,
            "paddingInline": chip.padding_inline,
        },
        // A ratio preset of the layout card (`.chip-btn`), drawn as a pill.
        "pill": { "radius": drawn.pill.radius },
        // The card of the identity on the About page (`.about`).
        "identity": {
            "paddingBlock": drawn.identity.padding_block,
            "paddingInline": drawn.identity.padding_inline,
        },
        // The row of a shortcut (`.sc-row`) and its key caps (`kbd`).
        "shortcutRow": {
            "paddingBlock": drawn.shortcut_row.padding_block,
            "paddingInline": drawn.shortcut_row.padding_inline,
            "gap": drawn.shortcut_row.gap,
            "minHeight": drawn.shortcut_row.min_height,
        },
        // The row of a rule (`.rule-row`): its least height.
        "ruleRow": { "minHeight": drawn.rules.row_min_height },
        // The card of the test (`.tester`) and its verdict (`.verdict`).
        "tester": {
            "padding": drawn.rules.tester_padding,
            "gap": drawn.rules.tester_gap,
            "titleWeight": drawn.rules.tester_title_weight.css(),
        },
        "verdict": {
            "paddingBlock": drawn.rules.verdict_padding_block,
            "paddingInline": drawn.rules.verdict_padding_inline,
            "gap": drawn.rules.verdict_gap,
            "labelWeight": drawn.rules.verdict_label_weight.css(),
            "fillAlphaPercent": drawn.rules.verdict_fill_alpha_percent,
        },
        "keycap": {
            "join": tessera_ui::preferences::KEY_JOIN,
            "radius": drawn.keycap.shape.radius,
            "paddingBlock": drawn.keycap.shape.padding_block,
            "paddingInline": drawn.keycap.shape.padding_inline,
            "borderWidth": drawn.keycap.shape.border_width,
            "bottomBorderWidth": drawn.keycap.bottom_border_width,
            "textPercent": drawn.keycap.text_percent,
            "gap": drawn.keycap.gap,
        },
        // The opacity a node the tree marks as dimmed is drawn with.
        "dimmedOpacity": drawn.dimmed_opacity,
        // The opacity a disabled control is drawn with, and the least height of a choice.
        "disabledOpacity": drawn.disabled_opacity,
        "choiceRowMinHeight": drawn.choice_row_min_height,
        "button": {
            "paddingInline": drawn.button_padding_inline,
            "gap": drawn.button_gap,
            "iconSize": drawn.button_icon_size,
            "fontSize": drawn.button_font_size,
        },
        // The picture of the margins: the canvas the windows stand on and the panel strip.
        "preview": {
            "areaWidth": drawn.preview.area.width(),
            "areaHeight": drawn.preview.area.height(),
            "canvasRadius": drawn.preview.canvas_radius,
            "windowRadius": drawn.preview.window_radius,
            "windowStroke": drawn.preview.window_stroke,
            "barHeight": drawn.screen.bar_logical,
        },
        // The colors of the picture, one set per scheme.
        "palette": {
            "light": palette_json(&drawn.light.preview),
            "dark": palette_json(&drawn.dark.preview),
        },
    })
}

/// The pill of a fact the core draws as a tag (`.tag`): its shape and text from the core's
/// drawn values.
pub(crate) fn tag_json(drawn: &DrawnValues) -> serde_json::Value {
    let tag = drawn.areas.tag;
    serde_json::json!({
        "radius": tag.radius,
        "paddingBlock": tag.padding_block,
        "paddingInline": tag.padding_inline,
        "borderWidth": tag.border_width,
        "textPercent": tag.text_percent,
        "weight": tag.text_weight.css(),
    })
}

/// The pill at the end of a sidebar row (`.nav-badge`) of `level`: its shape and text, the colour
/// role of its text and fill (`NavBadgeValues::ink`) and the opacity of its fill, in percent.
pub(crate) fn nav_badge_json(drawn: &DrawnValues, level: Level) -> serde_json::Value {
    let badge = drawn.nav_badge;
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02x}{g:02x}{b:02x}");
    let own_ink = |dark| hex(badge.colors(level, dark).1);
    serde_json::json!({
        "radius": badge.pill.radius,
        "paddingBlock": badge.pill.padding_block,
        "paddingInline": badge.pill.padding_inline,
        "borderWidth": badge.pill.border_width,
        "outlineWidth": badge.outline(level).unwrap_or(0),
        "outlineInk": format!("{:?}", drawn.badge_outline_ink(false)).to_lowercase(),
        "textPercent": badge.pill.text_percent,
        "weight": badge.pill.text_weight.css(),
        "ink": format!("{:?}", NavBadgeValues::ink(level)).to_lowercase(),
        // The core's own ink per scheme, in place of the theme's; null for the levels without one.
        "inkLight": own_ink(false),
        "inkDark": own_ink(true),
        "fillLight":hex(badge.colors(level,false).0),"fillDark":hex(badge.colors(level,true).0),"fillAlphaPercent": badge.fill(level).alpha,
    })
}

/// The colors of one scheme's picture, one per role the core names: the screen behind the
/// windows and its outline, the body, outline and title bar of a plain window and of the one
/// the layout puts first.
pub(crate) fn palette_json(palette: &PreviewPalette) -> serde_json::Value {
    use serde_json::json;

    let hex = |role| palette.color(role).hex();
    json!({
        "canvas": hex(PaletteRole::Canvas),
        "ink": hex(PaletteRole::Ink),
        "canvasStroke": hex(PaletteRole::CanvasStroke),
        "window": hex(PaletteRole::WindowFill),
        "windowStroke": hex(PaletteRole::WindowStroke),
        "windowDots": hex(PaletteRole::WindowDots),
        "accent": hex(PaletteRole::AccentFill),
        "accentStroke": hex(PaletteRole::AccentStroke),
        "accentDots": hex(PaletteRole::AccentDots),
    })
}

/// The word `Ui.symbol` maps to a glyph: `icon:<icon>` for a contributed section, whose icon
/// its extension registered, else the symbol's own word.
pub(crate) fn symbol_word(symbol: Symbol) -> String {
    match symbol {
        Symbol::Section(section @ tessera_ui::SectionId::Contributed(_)) => {
            format!("icon:{}", crate::preferences::shell::section_icon(section))
        }
        other => format!("{other:?}").to_lowercase(),
    }
}
