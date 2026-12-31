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
        DrawnText::HudName => ["nameSize", "nameWeight", "nameColor"],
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

#[derive(Clone, Debug, PartialEq)]
pub struct CardComparison {
    pub now: Miniature,
    pub suggested: Miniature,
    pub now_caption: String,
    pub suggested_caption: String,
    pub now_name: String,
    pub suggested_name: String,
    pub now_description: String,
    pub suggested_description: String,
}

/// Keeps the picture source available while a card is presented.
#[derive(Clone)]
pub struct PictureLease(Rc<RefCell<crate::preferences::pictures::sources::PictureScope>>);

impl std::fmt::Debug for PictureLease {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PictureLease")
    }
}

impl PartialEq for PictureLease {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// What the card shows for the tree of a notice, as the strings its QML properties hold.
#[derive(Clone, Debug, Default, PartialEq)]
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
    /// The mark of Tessera on the edge of the card.
    pub mark: Option<crate::symbols::SymbolArt>,
    pub comparison: Option<CardComparison>,
    #[doc(hidden)]
    pub picture_lease: Option<PictureLease>,
    #[doc(hidden)]
    pub sign_lease: Option<crate::symbols::SymbolArt>,
}

impl CardContent {
    /// The JSON object `HudWindow.present` takes: `message` is the title.
    pub fn json(&self) -> String {
        self.value().to_string()
    }

    fn value(&self) -> serde_json::Value {
        serde_json::json!({
            "message": self.title,
            "detail": self.detail,
            "summary": self.summary,
            "frames": self.frames,
            "artwork": self.artwork,
            "sign": self.sign,
            "mark": self.mark,
        })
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
    let picture = parts.thumbnail.filter(|_| parts.comparison.is_none());
    let mut sources = std::collections::HashMap::new();
    let id = picture.and_then(|node| {
        let source =
            crate::preferences::pictures::sources::source_for(node, Rc::new(*drawn), localizer)?;
        let id = node.id.to_string();
        sources.insert(id.clone(), source);
        Some(id)
    });
    let artwork = {
        let mut scope = factory.picture_scope.borrow_mut();
        scope.replace(sources);
        id.map(|id| serde_json::to_value(scope.key(&id)).expect("picture key"))
    };
    let picture_lease = artwork
        .as_ref()
        .map(|_| PictureLease(Rc::clone(&factory.picture_scope)));
    let record = |node: &tessera_ui::toolkit::component::TreeNode| factory.record(&node.id);
    let text = |node: &tessera_ui::toolkit::component::TreeNode| {
        record(node).and_then(|peer| peer.text).unwrap_or_default()
    };
    let sign_lease = parts.sign().and_then(|_| record(parts.title)?.symbol_art);
    CardContent {
        title: text(parts.title),
        detail: parts.detail.map(text).unwrap_or_default(),
        summary: text(tree.root()),
        comparison: parts.comparison.and_then(|parts| {
            Some(CardComparison {
                now: parts.now.miniature.clone()?,
                suggested: parts.suggested.miniature.clone()?,
                now_caption: text(parts.now_caption),
                suggested_caption: text(parts.suggested_caption),
                now_name: text(parts.now_name),
                suggested_name: text(parts.suggested_name),
                now_description: parts
                    .now
                    .accessible_name
                    .as_ref()
                    .map(|name| name.resolve(localizer))
                    .unwrap_or_default(),
                suggested_description: parts
                    .suggested
                    .accessible_name
                    .as_ref()
                    .map(|name| name.resolve(localizer))
                    .unwrap_or_default(),
            })
        }),
        artwork,
        picture_lease,
        frames: parts
            .thumbnail
            .filter(|_| parts.comparison.is_none())
            .and_then(record)
            .and_then(|peer| peer.miniature)
            .map(|miniature| miniature_frames_json(drawn, &miniature))
            .unwrap_or_default(),
        sign: sign_lease
            .as_ref()
            .map(|art| serde_json::json!(art).to_string())
            .unwrap_or_default(),
        sign_lease,
        mark: parts.mark.and_then(record).and_then(|peer| peer.symbol_art),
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

mod comparison;
pub use comparison::{ComparisonWorker, show_card};
#[cfg(feature = "probe")]
pub use comparison::{
    advance_comparison, gate_comparison_preparation, pin_comparison_size,
    take_comparison_preparation_threads,
};
pub(super) use comparison::{forget_comparison, set_card_number, set_comparison_base};
pub(crate) use comparison::{forget_comparison_key, refresh_comparison};
