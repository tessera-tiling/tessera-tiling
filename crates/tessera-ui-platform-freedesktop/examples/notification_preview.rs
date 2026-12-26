// SPDX-License-Identifier: GPL-3.0-or-later
//! Posts the real layout notice through the session bus's notification service and keeps the
//! process alive for a capture, until the file named by `TESSERA_PREVIEW_DONE` appears.
//!
//! The card is drawn by the desktop's own notification server; this fixture only posts what the
//! application posts when a layout changes: the title `Tessera` and the notice
//! `Layout: <name>`, with the symbol of the application as icon.
//!
//! Env: `TESSERA_LANG` (default `pt-BR`), `TESSERA_PREVIEW_DONE` (required),
//! `TESSERA_PREVIEW_NOTICE_MS` (how long the server shows the card, default 120000).

#[cfg(target_os = "linux")]
fn main() {
    use std::time::Duration;

    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::NotificationStrategy;
    use tessera_ui::hud::{HudMessage, HudNotice};
    use tessera_ui::toolkit::drawn::{DrawnValues, NoticeValues};

    let done = std::env::var_os("TESSERA_PREVIEW_DONE").expect("TESSERA_PREVIEW_DONE is not set");
    let lang = std::env::var("TESSERA_LANG").unwrap_or_else(|_| "pt-BR".into());
    let timeout_ms = std::env::var("TESSERA_PREVIEW_NOTICE_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
        .unwrap_or(120_000);
    let localizer = Localizer::with_locale(&lang);
    let drawn = DrawnValues {
        notice: NoticeValues {
            timeout_ms,
            ..DrawnValues::DEFAULT.notice
        },
        ..DrawnValues::DEFAULT
    };
    let notice = HudNotice::new(HudMessage::LayoutChanged(LayoutId::Tall), &localizer);
    tessera_ui_platform_freedesktop::system_notification_provider(&drawn)
        .try_deliver("Tessera", &notice)
        .expect("the notification server takes the notice");
    println!("posted: {}", notice.text);
    while !std::path::Path::new(&done).exists() {
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
