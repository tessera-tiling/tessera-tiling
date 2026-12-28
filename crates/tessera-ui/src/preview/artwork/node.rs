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
        let ArtworkContext {
            design,
            dark,
            high_contrast,
            rtl,
            foreground,
            size,
            playback,
        } = context;
        if self.monitor_topology.is_some()
            || self.miniature.is_some()
            || self.preview.is_some()
            || self.diagram.is_some()
        {
            return self.picture_artwork(PictureContext {
                dark,
                high_contrast,
                size,
                playback,
            });
        }
        let surface = self.id.surface();
        let symbol = self.symbol?;
        let art = match (surface, design, symbol) {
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
            _ => Artwork::symbol(symbol, matches!(design, Design::Gnome | Design::Xfce))?,
        };
        let mut frame = art.frame(
            dark,
            Some(preview_palette(&self.drawn, dark)),
            Some(foreground),
            playback,
        )?;
        if rtl && matches!(art, Artwork::Icon("right" | "arrow")) {
            let (head, rest) = frame.svg().split_once('>')?;
            let (body, _) = rest.rsplit_once("</svg>")?;
            frame = Frame::still(
                format!(r#"{head}><g transform="translate(16 0) scale(-1 1)">{body}</g></svg>"#)
                    .into(),
            );
        }
        Some(frame)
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
