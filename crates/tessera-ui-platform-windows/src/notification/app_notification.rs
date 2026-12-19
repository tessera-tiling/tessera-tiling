// SPDX-License-Identifier: GPL-3.0-or-later
//! Toast delivery through the Windows App SDK `AppNotificationManager`.

use crate::notification::AppNotificationPayload;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};
use tessera_ui::notification::{NotificationAvailability, NotificationError};
use winappsdk_notifications::{AppNotification, AppNotificationManager};
use windows::Win32::System::Com::CoIncrementMTAUsage;
use windows::core::HSTRING;

/// Whether the service answers: activation fails when the App Runtime is not loaded or the
/// process has no toast identity.
pub(crate) fn availability() -> NotificationAvailability {
    match manager() {
        Ok(_) => NotificationAvailability::Available,
        Err(reason) => NotificationAvailability::Unavailable { reason },
    }
}

/// Shows `payload` as a toast. A service that cannot be reached is `UnsupportedPlatform` (the
/// notifier then posts the same payload to the HUD); a refusal after that is `DeliveryFailed`.
pub(crate) fn deliver(payload: &AppNotificationPayload) -> Result<(), NotificationError> {
    let manager = manager()?;
    let toast = AppNotification::CreateInstance(&HSTRING::from(payload.toast_xml()))
        .map_err(delivery_failed)?;
    manager.Show(&toast).map_err(delivery_failed)
}

fn manager() -> Result<AppNotificationManager, NotificationError> {
    static MTA: Once = Once::new();
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    // Keeps the multithreaded apartment alive so activation works on whichever thread posts.
    MTA.call_once(|| {
        // SAFETY: the cookie is deliberately never released; the apartment lives as the process does.
        let _ = unsafe { CoIncrementMTAUsage() };
    });
    if !AppNotificationManager::IsSupported().unwrap_or(false) {
        return Err(NotificationError::UnsupportedPlatform);
    }
    let manager =
        AppNotificationManager::Default().map_err(|_| NotificationError::UnsupportedPlatform)?;
    if !REGISTERED.load(Ordering::Acquire) {
        manager.Register().map_err(delivery_failed)?;
        REGISTERED.store(true, Ordering::Release);
    }
    Ok(manager)
}

fn delivery_failed(error: windows::core::Error) -> NotificationError {
    NotificationError::DeliveryFailed(error.message())
}
