// SPDX-License-Identifier: GPL-3.0-or-later
//! The preview pieces a node carries: miniatures, preview frames, monitors and spacing.

use super::*;

/// One window a miniature draws: where it sits inside
/// the preview area ([`PreviewValues::area`](crate::toolkit::drawn::PreviewValues::area)), the letter that stands for it and whether
/// the layout puts it in its main pane.
#[derive(Clone, Debug, PartialEq)]
pub struct MiniaturePiece {
    pub window: Option<tessera_core::layout::WindowId>,
    pub rect: PreviewRect,
    pub letter: String,
    /// Whether this is the layout's main pane: one piece of a layout without a main pane, and
    /// every main pane of a layout with one. A library draws it; it never decides it.
    pub main: bool,
}

/// What the miniature of a card draws: the layout in use, the
/// windows it arranges and the floating ones over them. Every library draws the same
/// picture from it and converts the unit alone.
#[derive(Clone, Debug, PartialEq)]
pub struct Miniature {
    pub layout: LayoutId,
    pub tiled: Vec<MiniaturePiece>,
    pub floating: Vec<MiniaturePiece>,
    /// How many windows the picture leaves out because another one covers them (a maximized
    /// layout stacks every window on one frame): the "+N" badge. A library draws it; it never
    /// decides it.
    pub hidden: usize,
    /// The height of the picture for its width when the miniature is the picture of a monitor
    /// that is not as wide as its band (a portrait one): the picture keeps that aspect, as tall
    /// as the band and centered in it. `None` when the picture fills the band.
    pub picture_aspect: Option<f64>,
}

/// One option of a [`NodeKind::Choice`]: the domain key that names it and its text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChoiceOption {
    pub key: String,
    pub text: TextRef,
    /// The full name announced for an abbreviated option.
    pub accessible_name: Option<TextRef>,
}

/// What a preview draws: the layout it shows, the aspect of the picture, the width the picture
/// is capped at and, for the picture of the session's spacing, the arrangement it shows. The
/// values are the core's; a library converts the unit alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewFrame {
    /// The layout the picture shows; `None` for the picture of the spacing, which names its
    /// layout in [`PreviewSpacing::layout`].
    pub layout: Option<LayoutId>,
    /// The height of the picture for its width.
    pub aspect: f64,
    /// The width the picture is capped at, which is its natural width; `None` when it takes the
    /// width it is given.
    pub cap_width: Option<f64>,
    /// The spacing the picture shows; `None` for a picture of one layout alone.
    pub spacing: Option<PreviewSpacing>,
    /// The gap and the screen margins the windows of a picture of one layout keep; `None` for
    /// the look the picture has by default.
    pub layout_spacing: Option<crate::preview::LayoutSpacing>,
    /// How many sample windows the picture opens one after the other; `None` for the number
    /// every picture draws by default ([`SAMPLE_WINDOWS`](crate::preview::SAMPLE_WINDOWS)). The
    /// Layouts page sets it from its stepper.
    pub windows: Option<u32>,
    /// The main pane a picture of one layout arranges its windows with; `None` for the one a
    /// layout has by default.
    pub options: Option<LayoutOptions>,
}

impl PreviewFrame {
    /// Where a picture capped at its natural width sits in its area, in the form (`compact` or
    /// wide): the whole width of the page in the compact form; in the wide one in the middle,
    /// so a portrait card picture narrower than its card is centered. `Start` is that of the
    /// reading direction: the library mirrors none of it.
    #[must_use]
    pub const fn cap_align_in(&self, compact: bool) -> Align {
        match (compact, self.spacing.is_some()) {
            (true, _) => Align::Stretch,
            (false, _) => Align::Center,
        }
    }

    /// A proportional multi-monitor topology preview frame.
    #[must_use]
    pub const fn monitor_topology(aspect: f64) -> Self {
        Self {
            layout: None,
            aspect,
            cap_width: None,
            spacing: None,
            layout_spacing: None,
            windows: None,
            options: None,
        }
    }
}

/// One monitor rectangle in a [`MonitorTopology`], in logical coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorRect {
    /// Output identifier.
    pub id: u32,
    /// Display name of the monitor.
    pub name: String,
    /// Physical connector of the monitor (`DP-2`, `eDP-1`), when its platform reports one.
    pub connector: Option<String>,
    /// Logical X origin.
    pub x: i32,
    /// Logical Y origin.
    pub y: i32,
    /// Logical width.
    pub width: u32,
    /// Logical height.
    pub height: u32,
    /// Whether this monitor is currently selected as the active filter.
    pub active: bool,
    /// Whether this monitor currently holds session focus.
    pub focused: bool,
}

impl MonitorRect {
    /// A monitor map node is drawn at this share of the monitor's logical size.
    pub const NODE_SCALE: f64 = 0.048;
    /// The narrowest a map node is drawn, in logical pixels, so its two lines never clip.
    pub const MIN_NODE_WIDTH_PX: f64 = 76.0;
    /// The shortest a map node is drawn, in logical pixels.
    pub const MIN_NODE_HEIGHT_PX: f64 = 56.0;
    /// The logical size a node is scaled from when the monitor reports none (a zero side).
    pub(super) const UNREPORTED_LOGICAL: (u32, u32) = (1920, 1080);

    /// The size the map draws this monitor's node at: [`Self::NODE_SCALE`] of its
    /// logical size, rounded, never below [`Self::MIN_NODE_WIDTH_PX`] by
    /// [`Self::MIN_NODE_HEIGHT_PX`]. Peers draw the node at this size and decide none.
    #[must_use]
    pub fn node_size(&self) -> (f64, f64) {
        let side = |logical: u32, unreported: u32, minimum: f64| {
            let logical = if logical == 0 { unreported } else { logical };
            (f64::from(logical) * Self::NODE_SCALE).round().max(minimum)
        };
        (
            side(
                self.width,
                Self::UNREPORTED_LOGICAL.0,
                Self::MIN_NODE_WIDTH_PX,
            ),
            side(
                self.height,
                Self::UNREPORTED_LOGICAL.1,
                Self::MIN_NODE_HEIGHT_PX,
            ),
        )
    }

    /// The node's second line: the connector (`DP-2`) when it says more than the
    /// name, else none. The name (`Primary`) is the first line.
    #[must_use]
    pub fn connector_line(&self) -> Option<&str> {
        self.connector
            .as_deref()
            .filter(|connector| *connector != self.name)
    }
}

/// A monitor as the reader names it: `Primary (DP-2)` when the connector says more than the
/// name, else the name alone.
#[must_use]
pub fn monitor_label(name: &str, connector: Option<&str>) -> String {
    match connector {
        Some(connector) if connector != name => format!("{name} ({connector})"),
        _ => name.to_owned(),
    }
}

/// Scope strip metadata for the active monitor in [`MonitorTopologySelector`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MonitorScopeSpec {
    /// Active monitor name.
    pub monitor_name: String,
    /// Physical connector of the active monitor, when its platform reports one.
    pub connector: Option<String>,
    /// Active monitor logical width.
    pub width: u32,
    /// Active monitor logical height.
    pub height: u32,
}

impl MonitorScopeSpec {
    /// The monitor as the heading names it: `Primary (DP-2)` when the connector says more
    /// than the name, else the name alone.
    #[must_use]
    pub fn monitor_label(&self) -> String {
        monitor_label(&self.monitor_name, self.connector.as_deref())
    }

    /// Scope banner label: `Áreas de trabalho em <Monitor>`.
    #[must_use]
    pub fn scope_label(&self) -> String {
        format!("Áreas de trabalho em {}", self.monitor_name)
    }

    /// Resolution label: `<width>×<height>`.
    #[must_use]
    pub fn resolution_label(&self) -> String {
        format!("{}×{}", self.width, self.height)
    }
}

/// Single-selector contract for monitor topology with scope strip and anti-clipping minimum width.
pub trait MonitorTopologySelector {
    /// Minimum width in logical pixels for a vertical/stacked monitor node so labels never clip.
    const MIN_VERTICAL_NODE_WIDTH_PX: f64 = 72.0;

    /// Returns the underlying monitor topology.
    fn topology(&self) -> &MonitorTopology;

    /// Returns the active monitor scope metadata, if any monitor is active.
    fn active_scope(&self) -> Option<MonitorScopeSpec>;

    /// Returns the anti-clipping minimum width for a monitor node.
    fn min_node_width(&self) -> f64 {
        Self::MIN_VERTICAL_NODE_WIDTH_PX
    }
}

/// Proportional multi-monitor layout shown on the Areas and windows page.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MonitorTopology {
    /// Monitors in display order.
    pub monitors: Vec<MonitorRect>,
}

impl MonitorTopologySelector for MonitorTopology {
    fn topology(&self) -> &MonitorTopology {
        self
    }

    fn active_scope(&self) -> Option<MonitorScopeSpec> {
        let active = self.monitors.iter().find(|mon| mon.active)?;
        Some(MonitorScopeSpec {
            monitor_name: active.name.clone(),
            connector: active.connector.clone(),
            width: active.width,
            height: active.height,
        })
    }
}

impl MonitorTopology {
    /// Canvas size for the monitor selector, in logical pixels.
    pub fn canvas_size(&self) -> (f64, f64) {
        let width = self.min_node_width() * self.monitors.len().max(1) as f64;
        (width, width * self.aspect())
    }

    /// Aspect ratio (`height / width`) of the bounding box of all monitors, clamped to a
    /// compact strip range.
    #[must_use]
    pub fn aspect(&self) -> f64 {
        let Some((min_x, min_y, max_x, max_y)) = self.bounds() else {
            return 0.32;
        };
        let total_w = f64::from((max_x - min_x).max(1));
        let total_h = f64::from((max_y - min_y).max(1));
        (total_h / total_w).clamp(0.18, 0.5)
    }

    /// Bounding box `(min_x, min_y, max_x, max_y)` across all monitors.
    pub(super) fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let mut iter = self.monitors.iter();
        let first = iter.next()?;
        let mut min_x = first.x;
        let mut min_y = first.y;
        let mut max_x = first.x.saturating_add_unsigned(first.width.max(1));
        let mut max_y = first.y.saturating_add_unsigned(first.height.max(1));
        for mon in iter {
            min_x = min_x.min(mon.x);
            min_y = min_y.min(mon.y);
            max_x = max_x.max(mon.x.saturating_add_unsigned(mon.width.max(1)));
            max_y = max_y.max(mon.y.saturating_add_unsigned(mon.height.max(1)));
        }
        Some((min_x, min_y, max_x, max_y))
    }

    /// Maps each monitor into `width` × `height` logical drawing coordinates.
    #[must_use]
    pub fn fit_rects(
        &self,
        width: f64,
        height: f64,
    ) -> Vec<(&MonitorRect, crate::toolkit::paint::RectF)> {
        let Some((min_x, min_y, max_x, max_y)) = self.bounds() else {
            return Vec::new();
        };
        if width <= 0.0 || height <= 0.0 {
            return Vec::new();
        }
        let pad = 4.0_f64.min(width * 0.05).min(height * 0.05);
        let avail_w = (width - 2.0 * pad).max(1.0);
        let avail_h = (height - 2.0 * pad).max(1.0);
        let total_w = f64::from((max_x - min_x).max(1));
        let total_h = f64::from((max_y - min_y).max(1));
        let scale = (avail_w / total_w).min(avail_h / total_h);
        let offset_x = (width - total_w * scale) / 2.0;
        let offset_y = (height - total_h * scale) / 2.0;
        self.monitors
            .iter()
            .map(|mon| {
                let rect = crate::toolkit::paint::RectF {
                    x: offset_x + f64::from(mon.x - min_x) * scale,
                    y: offset_y + f64::from(mon.y - min_y) * scale,
                    width: f64::from(mon.width.max(1)) * scale,
                    height: f64::from(mon.height.max(1)) * scale,
                };
                (mon, rect)
            })
            .collect()
    }

    /// Returns the monitor id at `(x, y)` inside a `width` × `height` drawing area.
    #[must_use]
    pub fn monitor_at(&self, x: f64, y: f64, width: f64, height: f64) -> Option<u32> {
        self.fit_rects(width, height)
            .into_iter()
            .find(|(_, rect)| {
                x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height
            })
            .map(|(mon, _)| mon.id)
    }
}

/// Which spacing dimension is currently highlighted in [`PreviewSpacing`].
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SpacingHighlight {
    Gap,
    MarginAll,
    MarginTop,
    MarginRight,
    MarginBottom,
    MarginLeft,
}

/// What the picture of the session's spacing shows: the layout in use with the main pane the
/// Layouts page sets, the margins at the screen edges, the gap between the windows and the
/// menu bar, as the user set them. The core reads the settings and declares the values here;
/// a library draws them and never reads the session for them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreviewSpacing {
    /// The layout in use.
    pub layout: LayoutId,
    /// How many windows the main pane holds.
    pub main_pane_count: u32,
    /// The share of the screen the main pane takes, in percent.
    pub main_pane_ratio_percent: u32,
    /// The gap between two windows, in pixels; `None` while the margins are off.
    pub gap: Option<u32>,
    /// The distance at each screen edge, in pixels.
    pub margins: Margins,
    /// Whether the menu bar keeps its strip at the top of the screen.
    pub menu_bar: bool,
    /// Active spacing dimension highlighted during focus or editing.
    pub highlight: Option<SpacingHighlight>,
}

impl Default for PreviewSpacing {
    fn default() -> Self {
        let options = tessera_core::layout::LayoutOptions::default();
        Self {
            layout: LayoutId::DEFAULT,
            main_pane_count: u32::try_from(options.main_pane_count).unwrap_or(1),
            // The ratio is a share in 0.0..=1.0; the preview names it in whole percent.
            main_pane_ratio_percent: (options.main_pane_ratio * 100.0).round() as u32, // shortcut: ratio is within 0..=1
            gap: None,
            margins: Margins::default(),
            menu_bar: false,
            highlight: None,
        }
    }
}

impl PreviewSpacing {
    /// Returns a copy with `highlight` set.
    #[must_use]
    pub const fn with_highlight(mut self, highlight: Option<SpacingHighlight>) -> Self {
        self.highlight = highlight;
        self
    }

    /// The share of the screen the main pane takes, as the fraction a layout takes: what a
    /// library hands its drawing, never `main_pane_ratio_percent` divided by hand.
    #[must_use]
    pub fn main_pane_ratio(self) -> f64 {
        main_pane_ratio_fraction(self.main_pane_ratio_percent)
    }

    /// The options the layout arranges the windows with: the main pane the user set, no
    /// margins (the picture spaces the windows itself, see [`Self::style`]).
    #[must_use]
    pub fn layout_options(self) -> LayoutOptions {
        LayoutOptions {
            main_pane_count: usize::try_from(self.main_pane_count).unwrap_or(usize::MAX),
            main_pane_ratio: self.main_pane_ratio(),
            ..LayoutOptions::default()
        }
    }

    /// The gap and the distance at each edge the picture spaces the windows by. The strip of
    /// the menu bar is the library's: it knows how tall its own bar is.
    #[must_use]
    pub fn style(self) -> SpacingStyle {
        SpacingStyle {
            gap_px: self.gap,
            top: self.margins.top,
            right: self.margins.right,
            bottom: self.margins.bottom,
            left: self.margins.left,
            reserved_top: 0,
        }
    }
}
