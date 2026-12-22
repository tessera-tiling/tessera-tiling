// SPDX-License-Identifier: GPL-3.0-or-later
//! Toast delivery through the Windows App SDK `AppNotificationManager`.

use crate::notification::AppNotificationPayload;
use std::sync::{LazyLock, Mutex, Once};
static PENDING: LazyLock<Mutex<super::Pending>> = LazyLock::new(Mutex::default);
use std::sync::atomic::{AtomicU64, Ordering};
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
pub(crate) fn deliver(
    payload: &AppNotificationPayload,
    callback: tessera_ui::tray::TrayActionCallback,
) -> Result<(), NotificationError> {
    let manager = manager()?;
    static NEXT: AtomicU64 = AtomicU64::new(1);
    static PROCESS: LazyLock<u128> = LazyLock::new(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    });
    let id = format!("{}-{}", *PROCESS, NEXT.fetch_add(1, Ordering::Relaxed));
    let toast = AppNotification::CreateInstance(&HSTRING::from(payload.xml_for(&id)))
        .map_err(delivery_failed)?;
    if !payload.actions.is_empty() {
        PENDING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.clone(), (payload.actions.clone(), callback));
    }
    manager.Show(&toast).map_err(|err| {
        PENDING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id);
        delivery_failed(err)
    })
}

fn manager() -> Result<AppNotificationManager, NotificationError> {
    static MTA: Once = Once::new();
    static REGISTERED: Mutex<bool> = Mutex::new(false);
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
    let mut registered = REGISTERED.lock().unwrap_or_else(|e| e.into_inner());
    if !*registered {
        use winappsdk_notifications::AppNotificationActivatedEventArgs;
        let handler = windows::Foundation::TypedEventHandler::<
            AppNotificationManager,
            AppNotificationActivatedEventArgs,
        >::new(|_, args| {
            if let Some(args) = args.as_ref() {
                let argument = args.Argument()?.to_string_lossy();
                let activation = super::invoked(
                    &mut PENDING.lock().unwrap_or_else(|e| e.into_inner()),
                    &argument,
                );
                if let Some((callback, action)) = activation {
                    callback(action);
                }
            }
            Ok(())
        });
        let token = manager
            .NotificationInvoked(&handler)
            .map_err(delivery_failed)?;
        if let Err(error) = manager.Register() {
            let _ = manager.RemoveNotificationInvoked(token);
            return Err(delivery_failed(error));
        }
        *registered = true;
    }
    Ok(manager)
}

fn delivery_failed(error: windows::core::Error) -> NotificationError {
    NotificationError::DeliveryFailed(error.message())
}
