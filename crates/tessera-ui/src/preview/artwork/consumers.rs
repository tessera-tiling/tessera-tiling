// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::{miniature_cells, preview_palette, thumbnail_plan};
use super::{Artwork, Diagram, Frame, Playback};
use crate::hud::HudNotice;
use crate::preferences::pages::previews::{picture_plan, picture_plan_settled};
use crate::toolkit::component::{Level, Miniature, PreviewFrame};
use crate::toolkit::drawn::DrawnValues;
use crate::tray::TrayIcon;

impl crate::toolkit::component::MonitorTopology {
    pub fn artwork(
        &self,
        palette: &super::PreviewPalette,
        width: f64,
        height: f64,
    ) -> Option<Frame> {
        use super::super::{CellKind, PictureFit, ThumbnailCell};
        let cells: Vec<_> = self
            .fit_rects(width, height)
            .into_iter()
            .map(|(monitor, r)| ThumbnailCell {
                window: None,
                rect: super::PreviewRect {
                    x: r.x,
                    y: r.y,
                    width: r.width,
                    height: r.height,
                },
                letter: monitor.connector_line().unwrap_or(&monitor.name).to_owned(),
                kind: if monitor.active {
                    CellKind::Main
                } else {
                    CellKind::Tiled
                },
            })
            .collect();
        if cells.is_empty() {
            return None;
        }
        let mut drawn = DrawnValues::DEFAULT;
        drawn.preview.area =
            tessera_core::geometry::Rect::new(0, 0, width.round() as u32, height.round() as u32)?;
        let mut plan = thumbnail_plan(&cells, 0, &drawn, width, height, None)?;
        plan.fit = PictureFit {
            left: 0.,
            top: 0.,
            scale: 1.,
        };
        plan.scene_size = (width, height);
        for (cell, source) in plan.cells.iter_mut().zip(cells) {
            cell.body.rect = source.rect;
        }
        Some(plan.artwork(palette))
    }
}

impl TrayIcon {
    pub const fn artwork(self, size: u32) -> Artwork {
        Artwork::Brand {
            size,
            active: matches!(self, Self::Enabled),
        }
    }
}

impl Level {
    pub fn hud_sign_artwork(self) -> Option<Artwork> {
        match self {
            Self::Warning => Some(Artwork::Status("hud-warning")),
            Self::Failure => Some(Artwork::Status("hud-error")),
            _ => None,
        }
    }
}

impl HudNotice {
    pub fn sign_artwork(&self) -> Option<Artwork> {
        self.level.hud_sign_artwork()
    }
    pub fn still_artwork(&self, drawn: &DrawnValues, dark: bool) -> Option<Frame> {
        Artwork::Layout(self.layout?, drawn.hud.thumbnail_width).frame(
            dark,
            Some(preview_palette(drawn, dark)),
            None,
            Playback::Still,
        )
    }
}

impl PreviewFrame {
    /// The default sample uses the original optical file. User settings always win.
    pub fn artwork(
        &self,
        drawn: &DrawnValues,
        dark: bool,
        high_contrast: bool,
        width: f64,
        height: f64,
        playback: Playback,
    ) -> Option<Frame> {
        if width <= 0. || height <= 0. {
            return None;
        }
        let palette = &super::super::spacing_preview_palette(
            drawn,
            dark,
            self.spacing.is_some() || self.layout_spacing.is_some(),
            || high_contrast,
        );
        if let Some(spacing) = self.spacing
            && spacing
                == (crate::toolkit::component::PreviewSpacing {
                    menu_bar: spacing.menu_bar,
                    ..Default::default()
                })
            && drawn.screen == DrawnValues::DEFAULT.screen
            && drawn.preview == DrawnValues::DEFAULT.preview
            && drawn.picture == DrawnValues::DEFAULT.picture
            && drawn.thumbnail == DrawnValues::DEFAULT.thumbnail
            && !high_contrast
            && matches!(width, 160.0 | 420.0)
        {
            return Artwork::Diagram(Diagram::spacing(spacing.menu_bar, width == 160.)).frame(
                dark,
                Some(palette),
                None,
                playback,
            );
        }
        if self.spacing.is_none()
            && self.layout_spacing.is_none()
            && self.options.is_none()
            && self.windows.is_none()
        {
            let playback = if self.cap_width.is_some() {
                Playback::Still
            } else {
                playback
            };
            return Artwork::Layout(
                self.layout?,
                self.cap_width.unwrap_or(width).min(width).round() as u32,
            )
            .frame(dark, Some(palette), None, playback);
        }
        let plan = match playback {
            Playback::Still => picture_plan_settled(self, drawn, width, height),
            Playback::At(ms) => picture_plan(self, drawn, width, height, ms),
        }?;
        Some(plan.artwork(palette))
    }
}

impl Miniature {
    /// Workspace and monitor cards use the actual window order, including floating pieces.
    pub fn artwork(
        &self,
        drawn: &DrawnValues,
        dark: bool,
        width: f64,
        height: f64,
    ) -> Option<Frame> {
        let plan = thumbnail_plan(
            &miniature_cells(self),
            self.hidden,
            drawn,
            width,
            height,
            self.picture_aspect,
        )?;
        Some(plan.artwork(preview_palette(drawn, dark)))
    }
}

impl Diagram {
    pub const fn spacing(panel: bool, small: bool) -> Self {
        match (panel, small) {
            (true, true) => Self::SpacingPanelSmall,
            (true, false) => Self::SpacingPanel,
            (false, true) => Self::SpacingSmall,
            (false, false) => Self::Spacing,
        }
    }
}
