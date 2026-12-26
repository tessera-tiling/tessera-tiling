// SPDX-License-Identifier: GPL-3.0-or-later
use crate::geometry::{Insets, Rect};

/// Opaque, protocol-neutral window identifier.
///
/// A session-scoped id: it names one window only within one session. Its `u64`
/// form crosses the wire verbatim; every layer treats it as opaque and never
/// reinterprets it.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct WindowId(u64);

impl WindowId {
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// A window the layout places.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WindowTile {
    pub window: WindowId,
}

/// A window frame computed by a layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Placement {
    pub window: WindowId,
    pub frame: Rect,
}

/// User-configured layout knobs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutOptions {
    pub main_pane_count: usize,
    pub main_pane_ratio: f64,
    /// The padding the layout is computed with. `Session::output_options` takes it from
    /// the policy; the value in a stored slot is not read.
    pub margins: Insets,
}

/// The configured screen padding and which outputs keep it.
///
/// One value for every output: a layout remembers no padding of its own. The
/// `disable-padding-on-builtin-display` preference drops the padding on
/// the display built into the machine and on no other output. The core stays
/// protocol-neutral: it only knows *which* output is the built-in one, never
/// how the backend recognized it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ScreenPadding {
    /// The space kept free at each edge of an output.
    pub insets: Insets,
    /// Whether the built-in output keeps no padding at all.
    pub disabled_on_builtin: bool,
}

impl ScreenPadding {
    /// The padding of an output, which is `builtin` or not.
    pub fn on_output(&self, builtin: bool) -> Insets {
        if self.disabled_on_builtin && builtin {
            Insets::default()
        } else {
            self.insets
        }
    }
}

/// Per-window frame margins, separate from the outer screen-padding inset.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WindowFrameMargins {
    pub enabled: bool,
    pub smart: bool,
    pub size: u32,
}

/// When outer screen gaps collapse automatically.
#[derive(
    Clone, Copy, Debug, Default, Eq, Hash, PartialEq, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum SmartGapsMode {
    /// Outer gaps always apply (default).
    #[default]
    Off,
    /// Collapse outer gaps when only a single tiled window is visible on the output.
    SingleTiled,
    /// Collapse outer gaps when a single tiled window is visible or a window is zoomed.
    SingleOrZoomed,
}

/// Independent minimum dimensions applied to tiled frames after frame margins.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WindowMinimumSize {
    pub width: u32,
    pub height: u32,
}

impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            main_pane_count: 1,
            main_pane_ratio: 0.5,
            margins: Insets::default(),
        }
    }
}

/// Logical pixels per inch assumed when an output reports no physical size.
pub const ESTIMATE_LOGICAL_PPI: u32 = 96;

/// The physical width of the output a layout splits, and whether it is a fact.
///
/// `Estimated` comes from the logical width at [`ESTIMATE_LOGICAL_PPI`]; it is
/// never turned into `Measured`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OutputWidth {
    /// The width the output reported.
    Measured { mm: u32 },
    /// The width the logical pixels imply.
    Estimated { mm: u32 },
}

impl OutputWidth {
    /// The estimate for a logical width.
    pub const fn estimated(logical_width: u32) -> Self {
        // 25.4 mm per inch, kept integral as 254 / 10.
        let mm = logical_width as u64 * 254 / (ESTIMATE_LOGICAL_PPI as u64 * 10);
        Self::Estimated { mm: mm as u32 }
    }

    /// The measured width when the output reported one, the estimate otherwise.
    pub const fn from_physical(size: crate::PhysicalSize, logical_width: u32) -> Self {
        match size {
            crate::PhysicalSize::Reported { width_mm, .. } => Self::Measured { mm: width_mm },
            crate::PhysicalSize::Unknown(_) => Self::estimated(logical_width),
        }
    }

    pub const fn mm(self) -> u32 {
        match self {
            Self::Measured { mm } | Self::Estimated { mm } => mm,
        }
    }
}

/// The most columns `adaptive-columns` makes, however wide the output.
pub const ADAPTIVE_MAX_COLUMNS: usize = 6;

/// The width bounds of the width-aware layouts.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WidthLimits {
    /// The widest share of the area, in percent, a lone `centered` window takes.
    pub centered_max_percent: u32,
    /// The narrowest column `adaptive-columns` makes, in millimetres.
    pub adaptive_min_column_mm: u32,
}

impl WidthLimits {
    /// The limits used when nothing is configured.
    pub const DEFAULT: Self = Self {
        centered_max_percent: 60,
        adaptive_min_column_mm: 300,
    };
}

impl Default for WidthLimits {
    fn default() -> Self {
        Self::DEFAULT
    }
}
