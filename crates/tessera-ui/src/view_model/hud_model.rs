// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD overlay state every provider renders.

use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

use crate::hud::{HudMessage, hud_text};
use crate::preferences::workspace_display_name;

/// Toolkit-neutral HUD overlay state; each provider renders it into its own overlay.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HudModel {
    pub visible: bool,
    pub workspace_index: u32,
    pub workspace_name: Option<String>,
    pub active_layout: LayoutId,
    pub window_count: Option<usize>,
    pub debug_line: Option<String>,
    pub timeout: Duration,
}

impl Default for HudModel {
    fn default() -> Self {
        Self {
            visible: false,
            workspace_index: 0,
            workspace_name: None,
            active_layout: LayoutId::Tall,
            window_count: None,
            debug_line: None,
            timeout: crate::hud::HUD_TIMEOUT,
        }
    }
}

impl HudModel {
    /// Renders the localized HUD window title via `tessera-i18n`.
    pub fn window_title(&self, localizer: &Localizer) -> String {
        localizer.text("hud-window-title")
    }

    /// Renders the localized workspace banner text via `tessera-i18n`.
    pub fn workspace_banner(&self, localizer: &Localizer) -> String {
        let ws_label = workspace_display_name(
            localizer,
            self.workspace_index,
            self.workspace_name.as_deref(),
        );
        hud_text(HudMessage::ScopeChanged(&ws_label), localizer)
    }

    /// Renders the localized active layout banner text via `tessera-i18n`.
    pub fn layout_banner(&self, localizer: &Localizer) -> String {
        hud_text(HudMessage::LayoutChanged(self.active_layout), localizer)
    }

    /// Renders the optional localized window count banner via `tessera-i18n`.
    pub fn window_count_banner(&self, localizer: &Localizer) -> Option<String> {
        self.window_count
            .map(|count| hud_text(HudMessage::WindowCount(count), localizer))
    }
}
