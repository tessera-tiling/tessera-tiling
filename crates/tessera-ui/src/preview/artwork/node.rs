// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::preview_palette;
use super::{Artwork, Diagram, Frame, Playback, PreviewColor, RowDiagram};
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

impl ResolvedNode {
    /// `None` leaves native controls, actual application icons and extension symbols alone.
    pub fn artwork(&self, context: ArtworkContext) -> Option<Frame> {
        let ArtworkContext {
            design,
            dark,
            high_contrast,
            rtl,
            foreground,
            size: (width, height),
            playback,
        } = context;
        if width <= 0. || height <= 0. {
            return None;
        }
        let surface = self.id.surface();
        let still = matches!(surface, Surface::Tray | Surface::Notification);
        let playback = if still { Playback::Still } else { playback };
        let palette = preview_palette(&self.drawn, dark);
        if let Some(topology) = &self.monitor_topology {
            return topology.artwork(palette, width, height);
        }
        let art = if surface == Surface::Notification && self.id.name() == Some("swap-notice") {
            Artwork::Diagram(Diagram::SwapNotice)
        } else if self.id.is_under(
            &crate::preferences::pages::welcome::id()
                .child("picture")
                .child("after"),
        ) && self
            .miniature
            .as_ref()
            .is_some_and(|m| m.layout == tessera_core::layout::LayoutId::Tall)
        {
            Artwork::Diagram(Diagram::Welcome)
        } else if let Some(mini) = &self.miniature {
            if matches!(
                surface,
                Surface::Tray | Surface::Notification | Surface::Hud
            ) && self.id.name() != Some("progress")
            {
                Artwork::Layout(mini.layout, width.round() as u32)
            } else {
                return mini.artwork(&self.drawn, dark, width, height);
            }
        } else if let Some(frame) = self.preview {
            return frame.artwork(&self.drawn, dark, high_contrast, width, height, playback);
        } else if let Some(geometry) = &self.diagram {
            let diagram = if geometry.shapes == crate::preferences::diagram::pro_tiles().shapes {
                if self.compact {
                    Diagram::ProApp
                } else {
                    Diagram::Pro
                }
            } else {
                [
                    RowDiagram::PointerFollowsFocus,
                    RowDiagram::FocusFollowsPointer,
                    RowDiagram::SwapOnDrag,
                    RowDiagram::ResizeOnDrag,
                ]
                .into_iter()
                .find(|row| row.shapes() == geometry.shapes)?
                .into()
            };
            Artwork::Diagram(diagram)
        } else {
            let symbol = self.symbol?;
            match (surface, design, symbol) {
                (Surface::Hud, _, Symbol::Level(Level::Warning) | Symbol::Warning) => {
                    Artwork::Status("hud-warning")
                }
                (Surface::Hud, _, Symbol::Level(Level::Failure)) => Artwork::Status("hud-error"),
                (_, Design::Kde, Symbol::Level(Level::Failure)) => Artwork::Status("emblem-error"),
                (_, Design::Kde, Symbol::Level(Level::Warning) | Symbol::Warning) => {
                    Artwork::Status("emblem-warning")
                }
                (_, Design::Kde, Symbol::Level(Level::Info)) => {
                    Artwork::Status("emblem-information")
                }
                (_, _, Symbol::OwnApplication) => Artwork::Brand {
                    size: width.round() as u32,
                    active: true,
                },
                _ => Artwork::symbol(symbol, matches!(design, Design::Gnome | Design::Xfce))?,
            }
        };
        let mut frame = art.frame(dark, Some(palette), Some(foreground), playback)?;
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
}
