// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcut announcements format with real placeables in every shipped locale. Moved from
//! the Linux-only GTK binary.

use tessera_i18n::Localizer;

/// The announcement keys for setting and disabling shortcuts format cleanly
/// with real placeables across all shipped locales, without unreplaced
/// placeholders or missing variables.
#[test]
fn shortcut_announcements_format_across_shipped_locales_without_missing_placeables() {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let action = "Cycle layout forward";
        let combination = "Ctrl+Alt+J";

        let mut set_args = tessera_i18n::FluentArgs::new();
        set_args.set("action", action);
        set_args.set("combination", combination);
        let formatted_set = localizer.text_with("ui-shortcut-announce-set", &set_args);
        assert!(
            formatted_set.contains(action),
            "{locale}: ui-shortcut-announce-set includes action; got {formatted_set:?}"
        );
        assert!(
            formatted_set.contains(combination),
            "{locale}: ui-shortcut-announce-set includes combination; got {formatted_set:?}"
        );
        assert!(
            !formatted_set.contains('{') && !formatted_set.contains('}'),
            "{locale}: ui-shortcut-announce-set has unreplaced placeables: {formatted_set:?}"
        );

        let mut disabled_args = tessera_i18n::FluentArgs::new();
        disabled_args.set("action", action);
        let formatted_disabled =
            localizer.text_with("ui-shortcut-announce-disabled", &disabled_args);
        assert!(
            formatted_disabled.contains(action),
            "{locale}: ui-shortcut-announce-disabled includes action; got {formatted_disabled:?}"
        );
        assert!(
            !formatted_disabled.contains('{') && !formatted_disabled.contains('}'),
            "{locale}: ui-shortcut-announce-disabled has unreplaced placeables: {formatted_disabled:?}"
        );
    }
}
