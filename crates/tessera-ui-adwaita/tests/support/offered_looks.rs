// SPDX-License-Identifier: GPL-3.0-or-later
//! Provider choices offered by a Linux build with both GTK and libadwaita.

use tessera_ui::UiProviderId;
use tessera_ui::view_model::{UiStyleChoice, ui_style_choices_for};

/// Provider choices offered by a Linux build with GTK and libadwaita.
pub fn offered_looks() -> Vec<UiStyleChoice> {
    ui_style_choices_for(&[UiProviderId::GTK, UiProviderId::ADWAITA])
}
