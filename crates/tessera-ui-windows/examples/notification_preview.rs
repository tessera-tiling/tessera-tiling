// SPDX-License-Identifier: GPL-3.0-or-later
//! Posts the real layout notice through the notification-area icon (a balloon, which Windows draws
//! as a toast card) and keeps the process alive for a capture, until the file named by
//! `TESSERA_PREVIEW_DONE` appears.
//!
//! The card is drawn by the shell; this fixture only posts what the application posts when a
//! layout changes: the title `Tessera` and the notice `Layout: <name>`, with the symbol of the
//! application as icon.
//!
//! Env: `TESSERA_LANG` (default `pt-BR`), `TESSERA_PREVIEW_DONE` (required).

#[cfg(windows)]
fn main() {
    use std::time::Duration;

    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::NotificationStrategy;
    use tessera_ui::hud::{HudMessage, HudNotice};
    use tessera_ui_platform_windows::Win32TrayHost;

    let done = std::env::var_os("TESSERA_PREVIEW_DONE").expect("TESSERA_PREVIEW_DONE is not set");
    let lang = std::env::var("TESSERA_LANG").unwrap_or_else(|_| "pt-BR".into());
    let localizer = Localizer::with_locale(&lang);
    let notice = HudNotice::new(HudMessage::LayoutChanged(LayoutId::Tall), &localizer);
    tessera_ui::NativeNotificationProvider::with_backend(std::sync::Arc::new(
        Win32TrayHost::shared(),
    ))
    .try_deliver("Tessera", &notice)
    .expect("the shell takes the notice");
    println!("posted: {}", notice.text);
    while !std::path::Path::new(&done).exists() {
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(not(windows))]
fn main() {}
