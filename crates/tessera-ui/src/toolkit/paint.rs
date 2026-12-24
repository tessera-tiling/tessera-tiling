// SPDX-License-Identifier: GPL-3.0-or-later
//! Toolkit-neutral vector painting contract and pure painters for previews,
//! miniatures, mouse diagrams, and HUD cards.

use tessera_core::layout::{LayoutId, LayoutOptions};

use crate::hud::{HudCard, HudColor};
use crate::preferences::diagram::{DiagramFit, DiagramGeometry, LineEnds, Shape};
use crate::preview::tiles::MENU_THUMBNAIL_WINDOWS;
use crate::preview::{
    Badge, CellPlan, PicturePlan, PreviewColor, PreviewPalette, PreviewRect, ScreenPlan,
    WindowPlan, arrangement_frames,
};
use crate::toolkit::component::{
    Level, MonitorTopology, MonitorTopologySelector, SpacingHighlight,
};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::layout::Weight;
use crate::toolkit::names::{Color, ColorScheme, ColorSpec, ThemePalette};

mod diagrams;
mod display_list;
mod previews;
mod primitives;
pub use diagrams::*;
pub use display_list::*;
pub use previews::*;
pub use primitives::*;
