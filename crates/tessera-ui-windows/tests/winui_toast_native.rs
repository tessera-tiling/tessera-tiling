// SPDX-License-Identifier: GPL-3.0-or-later
//! The system notification as the Windows provider really sends it: `AppNotificationManager`
//! takes the toast. A machine without the service prints UNRUN; each other refusal fails the test
//! (the HUD card in its place is pinned by the contract tests in `winui_provider_contract`).
//! Needs a Windows desktop session; off Windows this file is empty (UNRUN).
#![cfg(windows)]

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use common::uia::wait_until;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::TrayMenuModel;
use tessera_ui::hud::HudNotice;
use tessera_ui::notification::NotificationError;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::{NativeNotificationBackend, TrayHost};
use tessera_ui_platform_windows::Win32TrayHost;
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::REGDB_E_CLASSNOTREG;
use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
use windows::core::{PCWSTR, w};

mod common;

/// Says that the machine has no service to test; libtest hides the output of the print macros.
fn unrun(reason: &str) {
    let test = "the_toast_is_delivered_or_refused_as_unsupported_never_lost";
    let _ = writeln!(std::io::stderr(), "UNRUN: {test}: {reason}");
}

#[test]
fn the_toast_is_delivered_or_refused_as_unsupported_never_lost() {
    let adapter = Win32RuntimeAdapter::new();
    // The shell run bootstraps the Windows App Runtime in this process, which the toast service
    // needs: the tray (as in the product) brings it up first.
    let tray_model = TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid]);
    let _tray = adapter
        .create_tray(
            tray_model.icon(),
            &tray_menu(&tray_model),
            Arc::new(Localizer::with_locale("en")),
            Arc::new(|_| {}),
            DrawnValues::DEFAULT,
        )
        .expect("the tray icon is created");
    // SAFETY: plain lookup of a top-level window by its title.
    let up = wait_until(Duration::from_secs(20), || unsafe {
        FindWindowW(PCWSTR::null(), w!("windows-notifyicon"))
            .ok()
            .filter(|window| !window.0.is_null())
    });
    assert!(up.is_some(), "the shell run is up");
    let strategy = adapter.create_notifier(DrawnValues::DEFAULT, std::sync::Arc::new(|_| {}));
    let availability = NativeNotificationBackend::availability(&Win32TrayHost::shared());
    let outcome = strategy.try_deliver("Tessera", &HudNotice::from("Window moved".to_owned()));
    eprintln!("PROBE toast availability={availability:?} outcome={outcome:?}");
    match outcome {
        Ok(()) => assert!(
            matches!(
                availability,
                tessera_ui::notification::NotificationAvailability::Available
            ),
            "a delivered toast means the service is available"
        ),
        // This test program has no Windows App Runtime beside it, and a machine without the
        // framework package cannot load the service: nothing was tested.
        Err(NotificationError::UnsupportedPlatform) => unrun("the service is not supported"),
        Err(NotificationError::DeliveryFailed(reason))
            if reason == REGDB_E_CLASSNOTREG.message() =>
        {
            unrun(&reason);
        }
        Err(other) => panic!("the toast failed with {other:?}"),
    }
}
