// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_hostile_title_reaches_the_overflow_hud_cleaned_and_cut() {
    let title = format!("Bank\u{202e}\u{2028}\u{1b}[2J{}", "A".repeat(64 * 1024));
    let label = hud_window_label(&title, WindowId::new(7));
    assert_eq!(
        label,
        format!("Bank[2J{}…", "A".repeat(WINDOW_LABEL_MAX_CHARS - 7))
    );
    assert_eq!(label.chars().count(), WINDOW_LABEL_MAX_CHARS + 1);

    let hud = tessera_ui::hud_text(
        HudMessage::OverflowApplied {
            policy: OverflowPolicy::default(),
            window: &label,
        },
        &tessera_i18n::Localizer::with_locale("en"),
    );
    assert!(
        !hud.chars()
            .any(|c| c == '\u{202e}' || c == '\u{2028}' || c == '\u{1b}')
    );
    assert!(hud.chars().count() < 200, "{}", hud.chars().count());
}

#[test]
fn a_title_of_only_hostile_characters_falls_back_to_the_window_id() {
    assert_eq!(hud_window_label("\u{202e}\n", WindowId::new(7)), "7");
    assert_eq!(hud_window_label("", WindowId::new(7)), "7");
}
