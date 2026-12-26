// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(dead_code)] // each including test crate uses only part of this shared list
//! Ids whose English text a language borrows unchanged, shared by every
//! parity test that must allow a loanword to equal its English text.

/// Ids whose English text a language borrows unchanged: the same word in that
/// language, or a loanword its desktop vocabulary uses.
pub const BORROWED_TEXT_KEYS: &[(&str, &[&str])] = &[
    (
        "de",
        &["ui-label-about-version", "ui-nav-result-in-section"],
    ),
    (
        "es",
        &[
            "hud-notified-error",
            "hud-spoken-error",
            "ui-key-insert",
            "ui-preferences-mcp-mode-control",
        ],
    ),
    (
        "fr",
        &[
            "ui-label-about-interface",
            "ui-label-about-session",
            "ui-label-about-version",
            "ui-nav-section-label",
            "ui-search-synonym-cycle",
            "ui-search-synonym-notifications",
            "ui-section-actions",
            "ui-shortcuts-group-session",
        ],
    ),
    (
        "it",
        &[
            "hud-layout-changed",
            "hud-layout-changed-in",
            "ui-key-backspace",
            "ui-key-home",
            "ui-nav-result-in-section",
            "ui-search-synonym-debug",
            "ui-search-synonym-mouse",
            "ui-section-layout",
            "ui-tab-mouse",
        ],
    ),
    ("ja", &["hud-window-title"]),
    ("ko", &["hud-window-title"]),
    (
        "pt-BR",
        &[
            "hud-layout-changed",
            "hud-layout-changed-in",
            "ui-areas-scratchpad",
            "ui-key-backspace",
            "ui-key-delete",
            "ui-key-end",
            "ui-key-home",
            "ui-key-insert",
            "ui-key-page-down",
            "ui-key-page-up",
            "ui-key-return",
            "ui-key-shift",
            "ui-label-about-interface",
            "ui-panel-layouts",
            "ui-report-interface",
            "ui-search-synonym-mouse",
            "ui-section-layout",
            "ui-shortcuts-group-layouts",
            "ui-tab-layouts",
            "ui-tab-mouse",
        ],
    ),
    ("zh-CN", &["hud-window-title"]),
];

/// The ids `locale` borrows unchanged from English.
pub fn borrowed_text_keys(locale: &str) -> &'static [&'static str] {
    BORROWED_TEXT_KEYS
        .iter()
        .find(|(language, _)| *language == locale)
        .map_or(&[][..], |(_, keys)| *keys)
}
