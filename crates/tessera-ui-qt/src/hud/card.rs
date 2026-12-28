// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD card: the frames, colours and style the QML reads, the card content and the rectangle Qt measures for it.

use super::*;
use tessera_ui::preview::{TileDashing, layout_tile_dashed, miniature_paint_order};

/// The frames as the card's thumbnail draws them: the JSON array
/// `[{"x","y","w","h","main","float"}, ...]` in the card's own pixels; empty when there are none.
/// `main` is a highlighted window; a floating window is dashed.
///
/// The core declares the tiles in the preview area's coordinates; the card draws them at its own
/// thumbnail size, so the conversion happens here and the QML holds no measure of its own.
pub(super) fn frames_json(
    drawn: &DrawnValues,
    tiles: impl Iterator<Item = (PreviewRect, bool, bool)>,
) -> String {
    let area = drawn.preview.area;
    let card = drawn.hud;
    let scale_x = f64::from(card.thumbnail_width) / f64::from(area.width());
    let scale_y = f64::from(card.thumbnail_height()) / f64::from(area.height());
    let frames: Vec<FrameJson> = tiles
        .map(|(frame, main, floating)| FrameJson {
            x: frame.x * scale_x,
            y: frame.y * scale_y,
            w: frame.width * scale_x,
            h: frame.height * scale_y,
            main,
            floating,
        })
        .collect();
    if frames.is_empty() {
        return String::new();
    }
    serde_json::to_string(&frames).unwrap_or_default()
}

/// One window of the thumbnail, as the card draws it: its place, and the two marks that
/// say whether it is the highlighted one and whether it floats.
#[derive(serde::Serialize)]
pub(super) struct FrameJson {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) w: f64,
    pub(super) h: f64,
    pub(super) main: bool,
    #[serde(rename = "float")]
    pub(super) floating: bool,
}

/// The frames of the tiles of `layout`, for the page previews that draw a layout without a
/// miniature of the core's.
pub fn layout_frames_json(drawn: &DrawnValues, layout: LayoutId) -> String {
    let floating = layout_tile_dashed(layout);
    frames_json(
        drawn,
        hud_tiles(layout)
            .into_iter()
            .map(|(frame, main)| (frame, main, floating)),
    )
}

/// The frames of a card's miniature: the tiled windows, then the floating ones, which are
/// always dashed.
pub fn miniature_frames_json(drawn: &DrawnValues, miniature: &Miniature) -> String {
    frames_json(
        drawn,
        miniature_paint_order(miniature, TileDashing::Layout)
            .map(|(piece, dashed)| (piece.rect, piece.main, dashed)),
    )
}

/// `#aarrggbb`, the text Qt reads a translucent colour from.
pub fn qml_color(color: HudColor) -> String {
    let alpha = (f64::from(color.alpha_percent) * 2.55).round() as u8;
    format!(
        "#{alpha:02x}{:02x}{:02x}{:02x}",
        color.red, color.green, color.blue
    )
}

/// The QML properties that hold the size, the weight and the colour of a named text style.
pub(super) const fn text_properties(style: DrawnText) -> [&'static str; 3] {
    match style {
        DrawnText::HudTitle => ["titleSize", "titleWeight", "titleColor"],
        DrawnText::HudDetail => ["detailSize", "detailWeight", "detailColor"],
    }
}

/// The clear room the window keeps on each side of the card: the larger of the reach of the card's
/// shadow and of its badge.
pub fn card_room(card: &HudCard) -> u32 {
    card.symmetric_shadow_room()
}

/// The badge of a card at `at`, as `CardBadge.qml` reads it: the rectangle of its image and its
/// shadow. Empty when the card has no place for it.
pub(crate) fn badge_json(card: &HudCard, at: Rect, direction: TextDirection) -> String {
    card.badge(at, direction)
        .map(|image| {
            serde_json::json!({
                "x": image.x(),
                "y": image.y(),
                "size": image.width(),
                "side": BADGE.side,
                "radius": BADGE.radius,
                "shadowOffsetY": BADGE.shadow_offset_y,
                "shadowBlur": BADGE.shadow_blur,
                "shadowColor": qml_color(BADGE.shadow),
            })
            .to_string()
        })
        .unwrap_or_default()
}

/// The measures of the card the core declares, by the name of the QML property that holds each:
/// the card's own, then the size and weight of each of its text styles.
pub(super) fn card_numbers(drawn: &DrawnValues) -> Vec<(&'static str, f64)> {
    let card = drawn.hud;
    let mut numbers = vec![
        ("cardRadius", f64::from(card.radius)),
        ("borderWidth", f64::from(card.border_width)),
        ("paddingTop", f64::from(card.padding_top)),
        ("paddingRight", f64::from(card.padding_right)),
        ("paddingBottom", f64::from(card.padding_bottom)),
        ("paddingLeft", f64::from(card.padding_left)),
        ("spacing", f64::from(card.spacing)),
        ("lineGap", f64::from(card.line_gap)),
        ("shadowOffsetY", f64::from(card.shadow_offset_y)),
        ("shadowBlur", f64::from(card.shadow_blur)),
        ("thumbnailWidth", f64::from(card.thumbnail_width)),
        ("thumbnailHeight", f64::from(card.thumbnail_height())),
        ("thumbnailRadius", f64::from(card.thumbnail_radius)),
        ("room", f64::from(card_room(&card))),
        ("signSize", f64::from(card.sign)),
        ("signGap", f64::from(card.sign_gap)),
        ("tileBorderWidth", f64::from(card.tile_border_width)),
        ("tileRadius", f64::from(card.tile_radius)),
        ("tileDash", f64::from(card.floating_tile_dash.0)),
        ("tileDashGap", f64::from(card.floating_tile_dash.1)),
        ("buttonHeight", f64::from(HUD_BUTTON.height)),
        ("buttonPadding", f64::from(HUD_BUTTON.padding)),
        ("buttonRadius", f64::from(HUD_BUTTON.radius)),
        ("buttonTextSize", f64::from(HUD_BUTTON.font_size)),
        ("buttonTextWeight", f64::from(HUD_BUTTON.font_weight.css())),
    ];
    for style in DrawnText::ALL {
        let [size, weight, _] = text_properties(*style);
        let text = drawn.text(*style);
        numbers.push((size, f64::from(text.size)));
        numbers.push((weight, f64::from(text.weight.css())));
    }
    numbers
}

pub(super) fn tile_colors(card: tessera_ui::hud::HudCard) -> [(&'static str, HudColor); 3] {
    let resolve = |spec| {
        crate::palette::resolve(
            spec,
            tessera_ui::hud::HUD_SCHEME == tessera_ui::ColorScheme::Dark,
        )
    };
    [
        ("tileBorder", resolve(card.tile_border)),
        ("tileFill", resolve(card.tile_fill)),
        ("mainTile", resolve(card.main_tile)),
    ]
}

/// The colours of the card the core declares, by the name of the QML property that holds each:
/// the card's own, then the colour of each of its text styles.
pub(super) fn card_colors(drawn: &DrawnValues) -> Vec<(&'static str, HudColor)> {
    let card = drawn.hud;
    let resolve = |spec: ColorSpec| {
        crate::palette::resolve(
            spec,
            tessera_ui::hud::HUD_SCHEME == tessera_ui::ColorScheme::Dark,
        )
    };
    let mut colors = vec![
        ("background", resolve(card.background)),
        ("borderColor", resolve(card.border_ink())),
        ("shadowColor", card.shadow),
        ("thumbnailBackground", resolve(card.thumbnail_background)),
        ("buttonFill", resolve(HUD_BUTTON.fill)),
        ("buttonHover", resolve(HUD_BUTTON.hover)),
        ("buttonText", resolve(HUD_BUTTON.text)),
    ];
    colors.extend(tile_colors(card));
    for style in DrawnText::ALL {
        let [_, _, color] = text_properties(*style);
        colors.push((color, resolve(drawn.text(*style).color)));
    }
    colors
}

/// The card the core declares as the JSON object `HudCard.qml` is dressed with, for a card the
/// preferences window draws (the HUD window takes the same values one property at a time,
/// `load`).
pub fn card_style_json(drawn: &DrawnValues) -> String {
    let mut style = serde_json::Map::new();
    for (property, value) in card_numbers(drawn) {
        style.insert(property.to_owned(), value.into());
    }
    for (property, color) in card_colors(drawn) {
        style.insert(property.to_owned(), qml_color(color).into());
    }
    serde_json::Value::Object(style).to_string()
}

/// What the card shows for the tree of a notice, as the strings its QML properties hold.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardContent {
    /// The line in bold: the node drawn as [`DrawnText::HudTitle`].
    pub title: String,
    /// The smaller line under it; empty when the notice has none.
    pub detail: String,
    /// The whole announcement on one line, what a screen reader hears: the text of the root.
    pub summary: String,
    /// The frames the thumbnail draws ([`miniature_frames_json`]); empty draws none.
    pub frames: String,
    /// The neutral thumbnail frames for each color scheme.
    pub artwork: Option<serde_json::Value>,
    /// The calls of the core that paint the sign before the title, as JSON; empty draws none.
    pub sign: String,
}

impl CardContent {
    /// The JSON object `HudWindow.present` takes: `message` is the title.
    pub fn json(&self) -> String {
        serde_json::json!({
            "message": self.title,
            "detail": self.detail,
            "summary": self.summary,
            "frames": self.frames,
            "artwork": self.artwork,
            "sign": self.sign,
        })
        .to_string()
    }
}

/// The content of the card for `tree`, its text worded by `localizer`: each line goes to the
/// property its drawn text style names, the thumbnail draws the miniature the core declared.
pub fn card_content(tree: &Tree, localizer: &Localizer, drawn: &DrawnValues) -> CardContent {
    let mut realizer = Realizer::new(QtFactory::new(Rc::new(|_| {})));
    if realizer
        .realize(tree, drawn, localizer, Placement::Containers)
        .is_err()
    {
        return CardContent::default();
    }
    card_content_of(realizer.factory(), tree, drawn, localizer)
}

/// The content of the card, as the peers the factory made hold it: the text of the three parts
/// the core names ([`HudParts`]), the root's text (what a screen reader hears), the frames
/// of the miniature the core declared, and the sign.
pub(super) fn card_content_of(
    factory: &QtFactory,
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: &Localizer,
) -> CardContent {
    let Some(parts) = HudParts::of(tree) else {
        return CardContent::default();
    };
    let record = |node: &tessera_ui::toolkit::component::TreeNode| factory.record(&node.id);
    let text = |node: &tessera_ui::toolkit::component::TreeNode| {
        record(node).and_then(|peer| peer.text).unwrap_or_default()
    };
    CardContent {
        title: text(parts.title),
        detail: parts.detail.map(text).unwrap_or_default(),
        summary: text(tree.root()),
        artwork: parts.thumbnail.and_then(|node| {
            use tessera_ui::preview::artwork::PictureContext;
            use tessera_ui::toolkit::factory::{Position, ResolvedNode};
            let resolved = ResolvedNode::of(
                node,
                None,
                0,
                Position::Frame(tessera_ui::toolkit::layout::Rect {
                    x: 0,
                    y: 0,
                    width: drawn.hud.thumbnail_width,
                    height: drawn.hud.thumbnail_height(),
                }),
                localizer,
                Rc::new(*drawn),
            );
            crate::preferences::pictures::artwork_json(|dark, playback| {
                resolved.picture_artwork(PictureContext {
                    dark,
                    high_contrast: false,
                    size: (
                        f64::from(drawn.hud.thumbnail_width),
                        f64::from(drawn.hud.thumbnail_height()),
                    ),
                    playback,
                })
            })
        }),
        frames: parts
            .thumbnail
            .and_then(record)
            .and_then(|peer| peer.miniature)
            .map(|miniature| miniature_frames_json(drawn, &miniature))
            .unwrap_or_default(),
        sign: parts
            .sign()
            .map(|level| sign_json(&drawn.hud, level))
            .unwrap_or_default(),
    }
}

/// The card's dimensions come from the core only when its fit result has a rectangle.
/// Otherwise, the card stays at the size of its wrapped text.
pub(super) fn set_fitted(root: Root, fitted: bool) {
    root.set_text(
        CARD_OBJECT_NAME,
        "fitted",
        if fitted { "true" } else { "false" },
    );
}

/// The size of the text block the card holds, as the core takes it: the widest line, the
/// lines stacked. Qt lays the lines out and this only reads what it made.
pub(super) fn measured_text(root: Root, has_detail: bool) -> (u32, u32) {
    let read = |object: &str, property: &str| read_number(root, object, property);
    // The content width leaves out the room of the sign before the first line.
    let mut widest = read("message", "contentWidth").max(read("message", "firstLineEnd"));
    if has_detail {
        widest = widest.max(read("detail", "contentWidth"));
    }
    widest = widest.max(read("actions", "implicitWidth"));
    // The stack holds the gaps between its lines and its buttons too.
    let stacked = read("lines", "implicitHeight");
    (widest.ceil() as u32, stacked.ceil() as u32)
}

fn read_number(root: Root, object: &str, property: &str) -> f64 {
    root.text_of(object, property)
        .and_then(|text| text.parse().ok())
        .unwrap_or_default()
}

/// Makes each button of the card as wide as the core says for the label Qt measured.
fn size_buttons(root: Root, room: u32) {
    for index in 0.. {
        let button = format!("hudButton{index}");
        let Some(label) = root.text_of(&format!("{button}Label"), "implicitWidth") else {
            return;
        };
        let label = label.parse::<f64>().unwrap_or_default().ceil() as u32;
        root.set_text(&button, "width", &HUD_BUTTON.width(label, room).to_string());
    }
}

/// Shows `content` on a card the core fits: the text wraps in the room [`fit_card`] leaves in
/// the work area, then the card takes the rectangle the core fits around the text Qt laid out
/// and the window is put where that rectangle sits, its room around it. `area` is the work
/// area the composition root handed over ([`HudSurface::place_within`]); without one nothing is
/// shown, as no screen is picked here and the card has no size or place of its own. The badge
/// stands on the leading side of `direction`, and only the card takes the mouse.
pub fn show_card(
    root: Root,
    content: &CardContent,
    drawn: &DrawnValues,
    direction: TextDirection,
    area: Option<Rect>,
    milliseconds: i32,
) {
    let Some(work) = area else {
        root.invoke("dismiss");
        return;
    };
    let screens = screens(root);
    let thumbnail = !content.frames.is_empty();
    let text_room = fit_card(&drawn.hud, work, thumbnail, None).text_room;
    set_card_number(root, "textRoom", f64::from(text_room));
    size_buttons(root, text_room);
    root.invoke_text("present", &content.json(), milliseconds);
    let text = measured_text(root, !content.detail.is_empty());
    let line = read_number(root, "message", "firstLineHeight");
    set_card_number(root, "signTop", drawn.hud.sign_top(line));
    // A card the work area cannot hold stays at the size of its wrapped text.
    let Some(card) = fit_card(&drawn.hud, work, thumbnail, Some(text)).card else {
        set_fitted(root, false);
        let side = |property| read_number(root, CARD_OBJECT_NAME, property).ceil() as u32;
        finish_card(root, &drawn.hud, direction, (side("width"), side("height")));
        return;
    };
    // The lines keep the width Qt measured, so the wrap does not move.
    set_fitted(root, true);
    set_card_number(root, "textRoom", f64::from(text.0));
    set_card_number(root, "fittedWidth", f64::from(card.width()));
    set_card_number(root, "fittedHeight", f64::from(card.height()));
    finish_card(root, &drawn.hud, direction, (card.width(), card.height()));
    let centre = Point::new(
        work.x().saturating_add_unsigned(work.width() / 2),
        work.y().saturating_add_unsigned(work.height() / 2),
    );
    let index = screens
        .iter()
        .position(|screen| screen.contains_point(centre));
    let origin = index.map_or(work, |index| screens[index]);
    let room = i64::from(card_room(&drawn.hud));
    let offset = |card: i32, origin: i32| (i64::from(card) - i64::from(origin) - room).to_string();
    root.set_text(OBJECT_NAME, "screenIndex", &index.unwrap_or(0).to_string());
    root.set_text(OBJECT_NAME, "placeLeft", &offset(card.x(), origin.x()));
    root.set_text(OBJECT_NAME, "placeTop", &offset(card.y(), origin.y()));
}

/// Puts the badge on a card of `size` and leaves the mouse to the card alone.
fn finish_card(root: Root, card: &HudCard, direction: TextDirection, size: (u32, u32)) {
    let badge = Rect::new(0, 0, size.0, size.1).map(|at| badge_json(card, at, direction));
    root.set_text(CARD_OBJECT_NAME, "badge", &badge.unwrap_or_default());
    let room = i32::try_from(card_room(card)).unwrap_or_default();
    if let Some(area) = Rect::new(room, room, size.0, size.1) {
        root.set_input_area(area);
    }
}

pub(super) fn set_card_number(root: Root, property: &str, value: f64) {
    root.set_text(CARD_OBJECT_NAME, property, &value.to_string());
}
