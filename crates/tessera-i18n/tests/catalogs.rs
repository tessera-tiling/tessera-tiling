// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(
    clippy::duplicate_mod,
    reason = "each catalog suite owns its copy of the shared test helpers"
)]

#[path = "about_fold_state_ids.rs"]
mod about_fold_state_ids;
#[path = "accent_catalog_ids.rs"]
mod accent_catalog_ids;
#[path = "application_copy.rs"]
mod application_copy;
#[path = "catalog_discovery.rs"]
mod catalog_discovery;
#[path = "catalog_stress.rs"]
mod catalog_stress;
#[path = "catalog_surface_coverage.rs"]
mod catalog_surface_coverage;
#[path = "cli_help.rs"]
mod cli_help;
#[path = "count_agreement.rs"]
mod count_agreement;
#[path = "dock_words.rs"]
mod dock_words;
#[path = "error_mapping.rs"]
mod error_mapping;
#[path = "form_label.rs"]
mod form_label;
#[path = "gtk_shortcuts_page_ids.rs"]
mod gtk_shortcuts_page_ids;
#[path = "language_help.rs"]
mod language_help;
#[path = "layout_copy.rs"]
mod layout_copy;
#[path = "layouts_used_notice.rs"]
mod layouts_used_notice;
#[path = "license_open_failed.rs"]
mod license_open_failed;
#[path = "localization/main.rs"]
mod localization;
#[path = "macos_session_shortcuts_ids.rs"]
mod macos_session_shortcuts_ids;
#[path = "message_ids.rs"]
mod message_ids;
#[path = "native_formatting.rs"]
mod native_formatting;
#[path = "no_isolation_marks.rs"]
mod no_isolation_marks;
#[path = "operation_diagnostics.rs"]
mod operation_diagnostics;
#[path = "orphan_ids.rs"]
mod orphan_ids;
#[path = "page_slogan.rs"]
mod page_slogan;
#[path = "preferences_copy_localized.rs"]
mod preferences_copy_localized;
#[path = "preferences_navigation_i18n.rs"]
mod preferences_navigation_i18n;
#[path = "preferences_tabs_i18n.rs"]
mod preferences_tabs_i18n;
#[path = "prototype_english_copy.rs"]
mod prototype_english_copy;
#[path = "prototype_parity.rs"]
mod prototype_parity;
#[path = "provider_log_messages.rs"]
mod provider_log_messages;
#[path = "qt_review_ids.rs"]
mod qt_review_ids;
#[path = "qt_shortcuts_ids.rs"]
mod qt_shortcuts_ids;
#[path = "reason_prose.rs"]
mod reason_prose;
#[path = "rule_enabled_keys.rs"]
mod rule_enabled_keys;
#[path = "shipped_catalogs.rs"]
mod shipped_catalogs;
#[path = "system_languages.rs"]
mod system_languages;
#[path = "theme_catalog_ids.rs"]
mod theme_catalog_ids;
#[path = "window_lists_unreadable_i18n.rs"]
mod window_lists_unreadable_i18n;
#[path = "windows_parity_ids.rs"]
mod windows_parity_ids;
