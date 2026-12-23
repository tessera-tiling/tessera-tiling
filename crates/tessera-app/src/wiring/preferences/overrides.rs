// SPDX-License-Identifier: GPL-3.0-or-later
//! The effective value of an override is not a former value of the file.
use super::super::config_store::ConfigStore;
use tessera_ui::preferences::{PreferencesModel, edit::ControlId as K};

pub(super) fn mark(store: &ConfigStore, m: &mut PreferencesModel, forced: bool) {
    m.pending_reload = store.changed_on_disk();
    let cli = &store.overrides;
    let profile = store.overlay().unwrap_or_default();
    let margins = cli.window_margins.is_some() || profile.window_margins.is_some();
    let gap = cli.window_margin_size.is_some() || profile.window_margin_size.is_some();
    for (key, locked) in [
        (K::UiStyle, forced),
        (K::Tiling, cli.tiling_enabled.is_some()),
        (
            K::MaxCount,
            cli.window_max_count.is_some() || profile.window_max_count.is_some(),
        ),
        (K::TilingGap, margins || gap),
        (K::OuterMargins, margins),
        (K::SmartMargins, profile.smart_window_margins.is_some()),
        (
            K::TilingPadding,
            [
                profile.screen_padding_top,
                profile.screen_padding_left,
                profile.screen_padding_right,
                profile.screen_padding_bottom,
            ]
            .iter()
            .any(Option::is_some),
        ),
        (
            K::TilingLayout,
            profile.layouts.is_some() || !profile.output_layouts.is_empty(),
        ),
    ] {
        if locked {
            m.overridden.push(key.id().to_owned());
        }
    }
    m.overridden.extend(profile.rules_enabled);
    m.overridden.extend(profile.rules_disabled);
}
