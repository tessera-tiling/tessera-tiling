// SPDX-License-Identifier: GPL-3.0-or-later
//! The glyph of an application follows the `sym` of the window.

use tessera_ui::toolkit::app_glyph::AppGlyph;

#[test]
fn an_application_gets_the_glyph_of_its_kind_by_identity_or_name() {
    let of = |names: &[&str]| AppGlyph::of(names.iter().copied());
    assert_eq!(of(&["org.mozilla.firefox"]), AppGlyph::Browser);
    assert_eq!(of(&["org.gnome.Terminal"]), AppGlyph::Terminal);
    assert_eq!(of(&["gnome-terminal-server"]), AppGlyph::Terminal);
    assert_eq!(of(&["com.microsoft.VSCode"]), AppGlyph::Editor);
    assert_eq!(of(&["org.gnome.Calculator"]), AppGlyph::Calculator);
    assert_eq!(of(&["org.gnome.Nautilus"]), AppGlyph::Folder);
    assert_eq!(of(&["com.spotify.Client", "Música"]), AppGlyph::Music);
    // Localized display names are not canonical application identifiers.
    assert_eq!(
        of(&["app-1234", "Calculadora", "Arquivos", "Música"]),
        AppGlyph::Window
    );
}

#[test]
fn an_unknown_application_keeps_the_plain_window() {
    assert_eq!(AppGlyph::of(["org.gimp.GIMP", "Gimp"]), AppGlyph::Window);
    assert_eq!(AppGlyph::of([]), AppGlyph::Window);
}
