// SPDX-License-Identifier: GPL-3.0-or-later
//! The still symbol of a node: its artwork, its cache key and its raster.

use super::node::ArtworkContext;
use super::{Artwork, Frame, Playback, PreviewColor};
use crate::Design;
use crate::toolkit::{
    component::{Level, Symbol},
    factory::ResolvedNode,
    id::Surface,
};

/// Appearance and physical scale of a still symbol.
#[derive(Debug, Clone, Copy)]
pub struct SymbolPictureContext {
    pub artwork: ArtworkContext,
    pub background: PreviewColor,
    pub scale: f64,
}
impl SymbolPictureContext {
    /// Resolves a node's declared appearance using the toolkit's palette and measures.
    #[allow(clippy::too_many_arguments)] // each input is a distinct part of the appearance
    pub fn of(
        node: &ResolvedNode,
        palette: &dyn crate::toolkit::names::ThemePalette,
        scheme: crate::toolkit::names::ColorScheme,
        high_contrast: bool,
        design: Design,
        rtl: bool,
        scale: f64,
        table: &dyn crate::toolkit::layout::TranslationTable,
    ) -> Self {
        use crate::toolkit::component::SymbolInk;
        use crate::toolkit::layout::SizeRule;
        use crate::toolkit::names::{Color, Measure};
        let color = |role| {
            let value = palette.color(role, scheme);
            PreviewColor(value.red, value.green, value.blue)
        };
        let base = node.surface_color.resolve_with(palette, scheme);
        let mut ground = [base.red, base.green, base.blue];
        for tint in &node.surface_tints {
            let top = palette.color(tint.color, scheme);
            let alpha = u32::from(tint.percent.min(100));
            for (channel, foreground) in ground.iter_mut().zip([top.red, top.green, top.blue]) {
                *channel =
                    ((u32::from(foreground) * alpha + u32::from(*channel) * (100 - alpha) + 50)
                        / 100) as u8;
            }
        }
        if node.kind == crate::toolkit::component::NodeKind::NavItem
            && node.state == crate::toolkit::component::NodeState::Checked(true)
            && node.surface_tints.is_empty()
        {
            let selection = node.drawn.sidebar_selection;
            let top = palette.color(selection.fill, scheme);
            let alpha = u32::from(if scheme.is_dark() {
                selection.fill_alpha_dark
            } else {
                selection.fill_alpha_light
            });
            for (channel, foreground) in ground.iter_mut().zip([top.red, top.green, top.blue]) {
                *channel =
                    ((u32::from(foreground) * alpha + u32::from(*channel) * (255 - alpha) + 127)
                        / 255) as u8;
            }
        }
        let background = PreviewColor(ground[0], ground[1], ground[2]);
        let fallback = if !node.enabled {
            Color::DisabledText
        } else if node.surface_tints.is_empty() && node.surface_color.mix.is_none() {
            match node.surface_color.role {
                Color::Accent => Color::OnAccent,
                Color::Selection => Color::OnSelection,
                _ => Color::Text,
            }
        } else {
            [
                Color::Text,
                Color::OnAccent,
                Color::OnSelection,
                Color::OnDanger,
            ]
            .into_iter()
            .max_by(|a, b| {
                let contrast = |role| {
                    let c = palette.color(role, scheme);
                    crate::wcag::contrast_ratio(
                        [c.red, c.green, c.blue].map(f64::from),
                        ground.map(f64::from),
                    )
                };
                contrast(*a).total_cmp(&contrast(*b))
            })
            .unwrap_or(Color::Text)
        };
        let ink = node.ink().unwrap_or(fallback);
        let foreground = match node.symbol_ink {
            Some(SymbolInk::Brand) => crate::brand::brand(scheme.is_dark()).brand,
            None => color(ink),
        };
        let side = if node.id.surface() == Surface::Hud
            && node.drawn_text == Some(crate::toolkit::names::DrawnText::HudTitle)
        {
            node.drawn.hud.sign
        } else if node.id.surface() == Surface::Hud && node.symbol == Some(Symbol::BrandMark) {
            crate::hud::BADGE.image
        } else if node.kind == crate::toolkit::component::NodeKind::NavItem {
            table.metric(Measure::NavIconSize)
        } else {
            match node.layout.size {
                SizeRule::Metric(
                    measure @ (Measure::IconSide
                    | Measure::NavIconSize
                    | Measure::BrandMarkSize
                    | Measure::StatusItemSide),
                ) => table.metric(measure),
                _ => table.metric(Measure::IconSide),
            }
        };
        let size = if node.symbol == Some(Symbol::Grip) {
            (12.0, 16.0)
        } else {
            (f64::from(side), f64::from(side))
        };
        Self {
            artwork: ArtworkContext {
                design,
                dark: scheme.is_dark(),
                high_contrast,
                rtl,
                foreground,
                size,
                playback: Playback::Still,
            },
            background,
            scale,
        }
    }
}

/// A thread-safe snapshot of the data needed to resolve a symbol.
#[derive(Clone, Debug)]
pub struct SymbolPictureSource {
    node: crate::toolkit::component::TreeNode,
    drawn: crate::toolkit::drawn::DrawnValues,
    surface_color: crate::toolkit::names::ColorSpec,
    surface_tints: Vec<crate::toolkit::names::Tint>,
}

impl SymbolPictureSource {
    pub fn of(node: &ResolvedNode) -> Self {
        let mut tree = crate::toolkit::component::TreeNode::new(node.id.clone(), node.kind);
        tree.symbol = node.symbol;
        tree.symbol_ink = node.symbol_ink;
        tree.layout = node.layout;
        tree.look = node.look;
        tree.enabled = node.enabled;
        tree.state = node.state.clone();
        tree.drawn_text = node.drawn_text;
        Self {
            node: tree,
            drawn: *node.drawn,
            surface_color: node.surface_color,
            surface_tints: node.surface_tints.clone(),
        }
    }

    #[allow(clippy::too_many_arguments)] // each input is a distinct part of the appearance
    pub fn picture(
        &self,
        palette: &dyn crate::toolkit::names::ThemePalette,
        scheme: crate::toolkit::names::ColorScheme,
        high_contrast: bool,
        design: Design,
        rtl: bool,
        scale: f64,
        table: &dyn crate::toolkit::layout::TranslationTable,
    ) -> Option<SymbolPicture> {
        use crate::toolkit::factory::Position;
        use crate::toolkit::layout::Rect;
        let mut node = ResolvedNode::of(
            &self.node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            }),
            &tessera_i18n::Localizer::with_locale("en"),
            self.drawn.into(),
        );
        node.layout = self.node.layout;
        node.surface_color = self.surface_color;
        node.surface_tints.clone_from(&self.surface_tints);
        let context = SymbolPictureContext::of(
            &node,
            palette,
            scheme,
            high_contrast,
            design,
            rtl,
            scale,
            table,
        );
        node.symbol_picture(context)
    }
}

/// Inputs that identify a symbol raster across toolkit image caches.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct SymbolPictureKey {
    symbol: Symbol,
    surface: Surface,
    /// Whether the node is an open fold, which turns its arrow.
    open: bool,
    design: Design,
    dark: bool,
    high_contrast: bool,
    rtl: bool,
    foreground: [u8; 3],
    background: [u8; 3],
    size: (u64, u64),
    scale: u64,
}

/// A still image whose key can be checked before rasterization.
#[derive(Clone, Debug)]
pub struct SymbolPicture {
    pub key: SymbolPictureKey,
    artwork: Artwork,
    context: SymbolPictureContext,
    pixels: Option<(u32, u32)>,
}

impl SymbolPicture {
    /// The logical width and height the symbol takes.
    pub const fn size(&self) -> (f64, f64) {
        self.context.artwork.size
    }

    pub fn raster(&self) -> Option<crate::thumbnail::Thumbnail> {
        let (width, height) = self.pixels?;
        let mut frame = symbol_frame(self.artwork, self.context.artwork)?;
        if self.context.artwork.high_contrast
            && matches!(
                self.key.symbol,
                Symbol::StatusUnknown
                    | Symbol::StatusGranted
                    | Symbol::StatusDenied
                    | Symbol::StatusRevoked
                    | Symbol::Warning
                    | Symbol::Level(_)
            )
        {
            let svg = frame.svg();
            let color = svg.split_once("color=\"#")?.1.get(..6)?;
            let original = crate::accent::parse_hex_rgb(&format!("#{color}"))?;
            let background = self.context.background;
            let ground = [background.0, background.1, background.2];
            let light = crate::accent::on_accent(ground) == [255; 3];
            let adjusted = crate::wcag::adjust(original, &[ground], 3.0, light);
            let fill = PreviewColor(adjusted[0], adjusted[1], adjusted[2]).hex();
            let text = crate::accent::on_accent(adjusted);
            let text = PreviewColor(text[0], text[1], text[2]).hex();
            let svg = svg
                .replace(&format!("#{color}"), &fill)
                .replace(
                    "color=\"#202124\" stroke=\"#202124\"",
                    &format!("color=\"{text}\" stroke=\"{text}\""),
                )
                .replace(
                    "color=\"#ffffff\" stroke=\"#ffffff\"",
                    &format!("color=\"{text}\" stroke=\"{text}\""),
                );
            frame = Frame::still(svg.into());
        }
        frame.raster(width, height)
    }
}

impl ResolvedNode {
    /// Resolves a still symbol and a cache key without preparing an animation.
    pub fn symbol_picture(&self, context: SymbolPictureContext) -> Option<SymbolPicture> {
        let SymbolPictureContext {
            mut artwork,
            background,
            scale,
        } = context;
        let (width, height) = artwork.size;
        let valid = width.is_finite()
            && height.is_finite()
            && scale.is_finite()
            && width > 0.0
            && height > 0.0
            && scale > 0.0
            && width * scale <= f64::from(u32::MAX)
            && height * scale <= f64::from(u32::MAX);
        let pixels = valid.then(|| {
            (
                (width * scale).round().max(1.0) as u32,
                (height * scale).round().max(1.0) as u32,
            )
        });
        artwork.playback = Playback::Still;
        let symbol = self.symbol?;
        let selected = self.symbol_selection(artwork)?;
        Some(SymbolPicture {
            key: SymbolPictureKey {
                symbol,
                surface: self.id.surface(),
                open: self.is_open_fold(),
                design: artwork.design,
                dark: artwork.dark,
                high_contrast: artwork.high_contrast,
                rtl: artwork.rtl,
                foreground: [
                    artwork.foreground.0,
                    artwork.foreground.1,
                    artwork.foreground.2,
                ],
                background: [background.0, background.1, background.2],
                size: (width.to_bits(), height.to_bits()),
                scale: scale.to_bits(),
            },
            artwork: selected,
            context: SymbolPictureContext {
                artwork,
                background,
                scale,
            },
            pixels,
        })
    }

    fn is_open_fold(&self) -> bool {
        self.kind == crate::toolkit::component::NodeKind::Fold
            && self.state == crate::toolkit::component::NodeState::Checked(true)
    }

    pub(super) fn symbol_selection(&self, context: ArtworkContext) -> Option<Artwork> {
        let ArtworkContext { design, size, .. } = context;
        let surface = self.id.surface();
        let symbol = self.symbol?;
        if matches!(symbol, Symbol::Section(crate::SectionId::Contributed(_))) {
            return None;
        }
        Some(match (surface, design, symbol) {
            (Surface::Hud, _, Symbol::Level(Level::Warning) | Symbol::Warning) => {
                Artwork::Status("hud-warning")
            }
            (Surface::Hud, _, Symbol::Level(Level::Failure)) => Artwork::Status("hud-error"),
            (_, Design::Kde, Symbol::Level(Level::Failure)) => Artwork::Status("emblem-error"),
            (_, Design::Kde, Symbol::Level(Level::Warning) | Symbol::Warning) => {
                Artwork::Status("emblem-warning")
            }
            (_, Design::Kde, Symbol::Level(Level::Info)) => Artwork::Status("emblem-information"),
            (_, _, Symbol::OwnApplication | Symbol::BrandMark) => Artwork::Brand {
                size: size.0.round() as u32,
                active: true,
            },
            (_, _, Symbol::Disclosure) if self.is_open_fold() => Artwork::Icon("down"),
            _ => Artwork::symbol(symbol, matches!(design, Design::Gnome | Design::Xfce))?,
        })
    }
}

pub(super) fn symbol_frame(art: Artwork, context: ArtworkContext) -> Option<Frame> {
    let mut frame = art.frame(
        context.dark,
        None,
        Some(context.foreground),
        context.playback,
    )?;
    if context.rtl && matches!(art, Artwork::Icon("right" | "arrow")) {
        let (head, rest) = frame.svg().split_once('>')?;
        let (body, _) = rest.rsplit_once("</svg>")?;
        frame = Frame::still(
            format!(r#"{head}><g transform="translate(16 0) scale(-1 1)">{body}</g></svg>"#).into(),
        );
    }
    Some(frame)
}
