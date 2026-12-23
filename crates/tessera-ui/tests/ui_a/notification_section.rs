// SPDX-License-Identifier: GPL-3.0-or-later
//! The Notifications section is decided by tessera-ui: the channels offered, their label and
//! help ids, the selected one, and when the overlay sub-rows show.

use tessera_settings::NotificationStyle;
use tessera_ui::Desktop;
use tessera_ui::view_model::{notification_overlay_rows_shown, notification_section};

#[test]
fn offers_overlay_then_system_with_help_ids() {
    let section = notification_section(
        NotificationStyle::Hud,
        Default::default(),
        Some(Desktop::Gnome.notice_style_label()),
    );
    let styles: Vec<_> = section.options.iter().map(|o| o.style).collect();
    assert_eq!(styles, [NotificationStyle::Hud, NotificationStyle::System]);
    let helps: Vec<_> = section.options.iter().map(|o| o.help_id).collect();
    assert_eq!(
        helps,
        [
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_OVERLAY_HELP,
            tessera_i18n::ids::UI_NOTIFICATION_STYLE_SYSTEM_HELP
        ]
    );
}

#[test]
fn exactly_the_saved_style_is_selected() {
    for (style, index) in [(NotificationStyle::Hud, 0), (NotificationStyle::System, 1)] {
        let section = notification_section(style, Default::default(), None);
        assert_eq!(section.selected(), index);
        assert_eq!(section.options.iter().filter(|o| o.selected).count(), 1);
    }
}

#[test]
fn overlay_rows_show_only_on_the_overlay_channel() {
    assert!(
        notification_section(NotificationStyle::Hud, Default::default(), None).overlay_rows_shown
    );
    assert!(
        !notification_section(NotificationStyle::System, Default::default(), None)
            .overlay_rows_shown
    );
    assert!(notification_overlay_rows_shown(NotificationStyle::Hud));
    assert!(!notification_overlay_rows_shown(NotificationStyle::System));
}
