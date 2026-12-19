// SPDX-License-Identifier: GPL-3.0-or-later
//! The descriptors of the About page.

use tessera_i18n::Localizer;

use crate::preferences::edit::ControlId;

use super::super::{ControlKind, PreferencesDraft, SectionControlDescriptor};

impl PreferencesDraft {
    pub(in crate::view_model) fn debug_controls(
        &self,
        localizer: &Localizer,
    ) -> Vec<SectionControlDescriptor> {
        vec![SectionControlDescriptor::catalog(
            localizer,
            ControlId::DebugShowInfo.id(),
            ControlKind::Toggle,
            true,
            (
                tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO,
                tessera_i18n::ids::UI_TOOLTIP_SHOW_DEBUG_INFO,
            ),
            self.model.preferences.debug.debug_layout_info.to_string(),
        )]
    }
}
