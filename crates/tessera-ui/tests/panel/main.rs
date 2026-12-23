// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests: the shortcuts panel.

use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::panel::Panel;

mod held_keys;
mod refused_keys;
mod session;
mod text_room;

const LOCALES: [&str; 10] = [
    "de", "en", "es", "fr", "it", "ja", "ko", "pt-BR", "ru", "zh-CN",
];

/// The panel of a session with the default shortcuts, three monitors and four workspaces.
fn panel(locale: &str) -> Panel {
    let l = Localizer::with_locale(locale);
    Panel::build(&PreferencesModel::new(&l), &l, 3, 4, "tall", [10, 132, 255])
}
