// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::preview_palette;
use super::{Artwork, Diagram, Frame, Playback, PreviewColor};
use crate::Design;
use crate::toolkit::{
    component::{Level, Symbol},
    factory::ResolvedNode,
    id::Surface,
};

/// The toolkit reports its appearance and the space available. The node decides the file.
#[derive(Debug, Clone, Copy)]
pub struct ArtworkContext {
    pub design: Design,
    pub dark: bool,
    pub high_contrast: bool,
    pub rtl: bool,
    pub foreground: PreviewColor,
    pub size: (f64, f64),
    pub playback: Playback,
}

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

/// Appearance and allocation supplied by a toolkit; the node selects the content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureContext {
    pub dark: bool,
    pub high_contrast: bool,
    pub size: (f64, f64),
    pub playback: Playback,
}

/// A thread-safe snapshot of the picture data of a resolved node.
#[derive(Clone, Debug, PartialEq)]
pub struct PictureSource {
    id: crate::toolkit::id::NodeId,
    drawn: crate::toolkit::drawn::DrawnValues,
    preview: Option<crate::toolkit::component::PreviewFrame>,
    miniature: Option<crate::toolkit::component::Miniature>,
    diagram: Option<crate::preferences::diagram::DiagramGeometry>,
    monitor_topology: Option<crate::toolkit::component::MonitorTopology>,
    compact: bool,
}

impl PictureSource {
    /// Captures the picture data for use on another thread.
    pub fn of(node: &ResolvedNode) -> Self {
        Self {
            id: node.id.clone(),
            drawn: *node.drawn,
            preview: node.preview,
            miniature: node.miniature.clone(),
            diagram: node.diagram.clone(),
            monitor_topology: node.monitor_topology.clone(),
            compact: node.compact,
        }
    }
    pub(super) fn has_picture(&self) -> bool {
        self.monitor_topology.is_some()
            || self.miniature.is_some()
            || self
                .preview
                .as_ref()
                .map_or(self.diagram.is_some(), |frame| {
                    frame.layout.is_some() || frame.spacing.is_some()
                })
    }

    pub(super) fn same_subject(&self, other: &Self) -> bool {
        self.id == other.id
            && self.preview == other.preview
            && self.miniature == other.miniature
            && self.diagram == other.diagram
            && self.monitor_topology == other.monitor_topology
    }

    pub(super) fn id(&self) -> &crate::toolkit::id::NodeId {
        &self.id
    }

    /// Resolves the picture for the supplied appearance and size.
    pub fn artwork(&self, context: PictureContext) -> Option<Frame> {
        PictureParts {
            id: &self.id,
            drawn: &self.drawn,
            preview: self.preview.as_ref(),
            miniature: self.miniature.as_ref(),
            diagram: self.diagram.as_ref(),
            monitor_topology: self.monitor_topology.as_ref(),
            compact: self.compact,
        }
        .artwork(context)
    }
}

struct PictureParts<'a> {
    id: &'a crate::toolkit::id::NodeId,
    drawn: &'a crate::toolkit::drawn::DrawnValues,
    preview: Option<&'a crate::toolkit::component::PreviewFrame>,
    miniature: Option<&'a crate::toolkit::component::Miniature>,
    diagram: Option<&'a crate::preferences::diagram::DiagramGeometry>,
    monitor_topology: Option<&'a crate::toolkit::component::MonitorTopology>,
    compact: bool,
}

impl ResolvedNode {
    /// Prepares paired node artwork. Miniature windows must have unique, matching identities.
    pub fn prepared_swap(
        &self,
        after: &Self,
        context: PictureContext,
        pixels: (u32, u32),
        reduced_motion: bool,
    ) -> Option<super::PreparedSwap> {
        let (width, height) = context.size;
        if width <= 0. || height <= 0. || self.drawn != after.drawn {
            return None;
        }
        let (before_plan, after_plan) = match (&self.miniature, &after.miniature) {
            (Some(before), Some(after)) => {
                let ids = |mini: &crate::toolkit::component::Miniature| -> Option<Vec<_>> {
                    let mut seen = std::collections::HashSet::new();
                    mini.tiled
                        .iter()
                        .chain(&mini.floating)
                        .map(|piece| piece.window.filter(|id| seen.insert(*id)))
                        .collect()
                };
                if ids(before)? != ids(after)? {
                    return None;
                }
                let plan = |mini: &crate::toolkit::component::Miniature| {
                    crate::preview::thumbnail_plan(
                        &crate::preview::miniature_cells(mini),
                        mini.hidden,
                        &self.drawn,
                        width,
                        height,
                        mini.picture_aspect,
                    )
                };
                (plan(before)?, plan(after)?)
            }
            (None, None) => {
                let plan = |node: &Self| {
                    crate::preferences::pages::previews::picture_plan_settled(
                        node.preview.as_ref()?,
                        &node.drawn,
                        width,
                        height,
                    )
                };
                (plan(self)?, plan(after)?)
            }
            _ => return None,
        };
        super::PreparedSwap::new(
            &before_plan,
            &after_plan,
            preview_palette(&self.drawn, context.dark),
            pixels,
            reduced_motion,
        )
    }

    /// `None` leaves native controls, actual application icons and extension symbols alone.
    pub fn picture_artwork(&self, context: PictureContext) -> Option<Frame> {
        PictureParts {
            id: &self.id,
            drawn: &self.drawn,
            preview: self.preview.as_ref(),
            miniature: self.miniature.as_ref(),
            diagram: self.diagram.as_ref(),
            monitor_topology: self.monitor_topology.as_ref(),
            compact: self.compact,
        }
        .artwork(context)
    }

    /// `None` leaves native controls, actual application icons and extension symbols alone.
    pub fn artwork(&self, context: ArtworkContext) -> Option<Frame> {
        if self.monitor_topology.is_some()
            || self.miniature.is_some()
            || self.preview.is_some()
            || self.diagram.is_some()
        {
            return self.picture_artwork(PictureContext {
                dark: context.dark,
                high_contrast: context.high_contrast,
                size: context.size,
                playback: context.playback,
            });
        }
        symbol_frame(self.symbol_selection(context)?, context)
    }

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

    fn symbol_selection(&self, context: ArtworkContext) -> Option<Artwork> {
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

    fn diagram_fallback(
        geometry: &crate::preferences::diagram::DiagramGeometry,
        drawn: &crate::toolkit::drawn::DrawnValues,
        dark: bool,
        width: f64,
        height: f64,
    ) -> Frame {
        use crate::preferences::diagram::{LineEnds, Shape};
        use std::fmt::Write as _;
        let plan =
            crate::preferences::pages::previews::diagram_plan(geometry, drawn, width, height, dark);
        let fit = plan.fit;
        let color = plan.stroke;
        let caps = if matches!(geometry.line_ends, LineEnds::Round) {
            " stroke-linecap=\"round\" stroke-linejoin=\"round\""
        } else {
            ""
        };
        let attrs = format!(
            "fill=\"none\" stroke=\"rgb({},{},{})\" stroke-width=\"{}\"{caps}",
            color.0,
            color.1,
            color.2,
            fit.length(geometry.stroke)
        );
        let mut svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">"
        );
        for shape in geometry.shapes {
            match *shape {
                Shape::Frame { x, y, w, h, dashed } => {
                    let (x, y) = fit.point(x, y);
                    let dash = if dashed {
                        format!(" stroke-dasharray=\"{0} {0}\"", fit.length(geometry.dash))
                    } else {
                        String::new()
                    };
                    write!(svg, "<rect x=\"{x}\" y=\"{y}\" width=\"{}\" height=\"{}\" rx=\"{}\" {attrs}{dash}/>", fit.length(f64::from(w)), fit.length(f64::from(h)), fit.length(geometry.frame_radius)).unwrap();
                }
                Shape::Line(points) | Shape::Closed(points) => {
                    let tag = if matches!(shape, Shape::Closed(_)) {
                        "polygon"
                    } else {
                        "polyline"
                    };
                    write!(svg, "<{tag} points=\"").unwrap();
                    for &(x, y) in points {
                        let (x, y) = fit.point(x, y);
                        write!(svg, "{x},{y} ").unwrap();
                    }
                    write!(svg, "\" {attrs}/>").unwrap();
                }
            }
        }
        svg.push_str("</svg>");
        Frame::still(svg.into())
    }
}

fn symbol_frame(art: Artwork, context: ArtworkContext) -> Option<Frame> {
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

impl PictureParts<'_> {
    fn artwork(&self, context: PictureContext) -> Option<Frame> {
        let PictureContext {
            dark,
            high_contrast,
            size: (width, height),
            playback,
        } = context;
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        let surface = self.id.surface();
        let playback = if matches!(surface, Surface::Tray | Surface::Notification) {
            Playback::Still
        } else {
            playback
        };
        let palette = preview_palette(self.drawn, dark);
        if let Some(topology) = self.monitor_topology {
            return topology.artwork(palette, width, height);
        }
        let art = if self.id.is_under(
            &crate::preferences::pages::welcome::id()
                .child("picture")
                .child("after"),
        ) && self
            .miniature
            .is_some_and(|m| m.layout == tessera_core::layout::LayoutId::Tall)
        {
            Artwork::Diagram(Diagram::Welcome)
        } else if let Some(mini) = self.miniature {
            if matches!(
                surface,
                Surface::Tray | Surface::Notification | Surface::Hud
            ) && *mini == crate::preview::tiles::thumbnail_miniature(mini.layout, 4)
            {
                Artwork::Layout(mini.layout, width.round() as u32)
            } else {
                return mini.artwork(self.drawn, dark, width, height);
            }
        } else if let Some(frame) = self.preview {
            return frame.artwork(self.drawn, dark, high_contrast, width, height, playback);
        } else {
            let geometry = self.diagram?;
            let Some(diagram) = Diagram::for_geometry(geometry, self.compact) else {
                return Some(ResolvedNode::diagram_fallback(
                    geometry, self.drawn, dark, width, height,
                ));
            };
            Artwork::Diagram(diagram)
        };
        art.frame(dark, Some(palette), None, playback)
    }
}
