// SPDX-License-Identifier: GPL-3.0-or-later
//! Toast delivery through the Windows App SDK `AppNotificationManager`.

use crate::notification::AppNotificationPayload;
use std::sync::{LazyLock, Mutex, Once};
static PENDING: LazyLock<Mutex<super::Pending>> = LazyLock::new(Mutex::default);
use std::sync::atomic::{AtomicU64, Ordering};
use tessera_ui::notification::{NotificationAvailability, NotificationError};
use winappsdk_notifications::{AppNotification, AppNotificationManager};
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
    tree: &tessera_ui::toolkit::component::Tree,
    localizer: &tessera_i18n::Localizer,
    callback: tessera_ui::tray::TrayActionCallback,
    directory: Option<&std::path::Path>,
) -> Result<(), NotificationError> {
    let manager = manager()?;
    static NEXT: AtomicU64 = AtomicU64::new(1);
    static LATEST: AtomicU64 = AtomicU64::new(0);
    static PROCESS: LazyLock<u128> = LazyLock::new(|| {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    });
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let id = format!("{}-{serial}", *PROCESS);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| NotificationError::DeliveryFailed(e.to_string()))?
        .as_secs();
    let retention =
        tessera_ui::notification::native_notice_lifetime(true) + std::time::Duration::from_secs(1);
    let assets = directory.and_then(|path| match super::picture_file::prepare(path) {
        Ok(()) => Some(tessera_ui::notification::PictureAssets::new(
            path.to_owned(),
        )),
        Err(error) => {
            tracing::warn!(%error, "Could not prepare private notification picture directory");
            None
        }
    });
    if let Some(assets) = &assets
        && let Err(error) = assets.cleanup(now, super::picture_file::is_regular)
    {
        tracing::warn!(%error, "Could not clean expired notification pictures");
    }
    let picture = unpackaged(windows::ApplicationModel::Package::Current())
        .then(|| hero(tree, localizer, assets.as_ref(), retention))
        .flatten();
    let mut picture_sent = picture.is_some();
    let toast = tessera_ui::notification::prepare_picture(picture.is_some(), |with_picture| {
        picture_sent = with_picture;
        if !with_picture
            && let (Some(assets), Some((path, _, _))) = (&assets, &picture)
            && let Err(error) = assets.retire(path)
        {
            tracing::warn!(%error, "Could not retire rejected notification picture");
        }
        let image = with_picture
            .then_some(picture.as_ref())
            .flatten()
            .map(|(_, uri, description)| (uri.as_str(), description.as_str()));
        let xml = payload.xml_for_picture(&id, image);
        let result = (|| {
            let toast =
                AppNotification::CreateInstance(&HSTRING::from(xml)).map_err(delivery_failed)?;
            if with_picture {
                let expires = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|error| NotificationError::DeliveryFailed(error.to_string()))?
                    .as_secs()
                    .saturating_add(
                        tessera_ui::notification::native_notice_lifetime(payload.hold_longer)
                            .as_secs(),
                    )
                    .saturating_add(1);
                let ticks = expires
                    .saturating_add(11_644_473_600)
                    .saturating_mul(10_000_000);
                let ticks = i64::try_from(ticks)
                    .map_err(|error| NotificationError::DeliveryFailed(error.to_string()))?;
                toast
                    .SetExpiration(windows::Foundation::DateTime {
                        universal_time: ticks,
                    })
                    .map_err(delivery_failed)?;
            }
            Ok(toast)
        })();
        if let Err(error) = &result {
            tracing::warn!(%error, "Could not prepare Windows notification");
        }
        result
    })?;
    if !payload.actions.is_empty() {
        PENDING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.clone(), (payload.actions.clone(), callback, None));
    }
    if let Err(err) = manager.Show(&toast) {
        PENDING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id);
        return Err(delivery_failed(err));
    }
    // Accepted by Windows; whether it is on screen is Windows' decision. The fields name the
    // kind of notice and how long the center keeps it, never its words.
    let answers = |wanted: tessera_ui::preferences::SwapAnswer| {
        payload.actions.iter().any(|(_, action)| {
            matches!(action, tessera_ui::tray::TrayAction::AnswerSwap { answer, .. } if *answer == wanted)
        })
    };
    tracing::debug!(
        toast = %id,
        kind = if answers(tessera_ui::preferences::SwapAnswer::Apply) {
            "swap-offer"
        } else if answers(tessera_ui::preferences::SwapAnswer::Undo) {
            "swap-receipt"
        } else {
            "notice"
        },
        level = ?tree.root().level,
        actions = payload.actions.len(),
        picture = picture_sent,
        lifetime_s = tessera_ui::notification::native_notice_lifetime(payload.hold_longer).as_secs(),
        "notification handed to Windows"
    );
    if picture_sent
        && let (Some(assets), Some((path, _, _))) = (&assets, &picture)
        && let Err(error) = assets.retain_for(path, retention)
    {
        tracing::warn!(%error, "Could not retain notification picture");
    }
    let is_swap =
        tessera_ui::notification::replaces_swap_actions(&payload.actions, &payload.actions);
    if is_swap && LATEST.fetch_max(serial, Ordering::SeqCst) > serial {
        PENDING
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id);
        return Ok(());
    }
    let deadline = payload.hold_longer.then(|| {
        std::time::Instant::now() + tessera_ui::notification::native_notice_lifetime(true)
    });
    let armed = {
        let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        if is_swap && LATEST.load(Ordering::SeqCst) != serial {
            pending.remove(&id);
            return Ok(());
        }
        super::retire_swap_deliveries(&mut pending, &id);
        if let (Some(deadline), Some(current)) = (deadline, pending.get_mut(&id)) {
            current.2 = Some(deadline);
            true
        } else {
            false
        }
    };
    if armed && let Some(deadline) = deadline {
        std::thread::spawn(move || {
            std::thread::sleep(deadline.saturating_duration_since(std::time::Instant::now()));
            PENDING
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&id);
        });
    }
    Ok(())
}
/// Whether `package`, the answer for this process, says that it has none. Only such an installation
/// may name a local file in a toast, so any other failure counts as packaged.
fn unpackaged<T>(package: windows::core::Result<T>) -> bool {
    package.is_err_and(|error| error.code().0 as u32 == 0x8007_3d54)
}
/// Writes the picture of `tree` for the hero slot: its file, its URI and its alternative text.
fn hero(
    tree: &tessera_ui::toolkit::component::Tree,
    localizer: &tessera_i18n::Localizer,
    assets: Option<&tessera_ui::notification::PictureAssets>,
    retention: std::time::Duration,
) -> Option<(std::path::PathBuf, String, String)> {
    use tessera_ui::EnvironmentAppearance;
    let picture = tree.root().notice_picture.as_ref()?;
    let dark = crate::appearance::WindowsEnvironmentAppearance::default().color_scheme()
        == tessera_ui::toolkit::names::ColorScheme::Dark;
    let raster = picture
        .raster(
            tessera_ui::notification::PicturePlatform::Windows,
            &crate::shell::drawn(),
            dark,
            localizer.text_direction() == tessera_i18n::TextDirection::Rtl,
        )
        .or_else(|| {
            tracing::warn!("Could not render notification picture");
            None
        })?;
    let png = raster.png().or_else(|| {
        tracing::warn!("Could not encode notification picture");
        None
    })?;
    let assets = assets.or_else(|| {
        tracing::warn!("Notification picture directory unavailable");
        None
    })?;
    let path = assets
        .write(
            &png,
            retention.as_secs(),
            super::picture_file::prepare,
            super::picture_file::create,
        )
        .map_err(|error| tracing::warn!(%error, "Could not write notification picture"))
        .ok()?;
    let Some(uri) = file_uri(&path) else {
        tracing::warn!("Could not encode notification picture URI");
        if let Err(error) = assets.retire(&path) {
            tracing::warn!(%error, "Could not retire notification picture");
        }
        return None;
    };
    Some((path, uri, raster.description))
}
fn file_uri(path: &std::path::Path) -> Option<String> {
    use std::fmt::Write;
    let path = path.to_str()?.replace('\\', "/");
    let mut uri = String::from("file:///");
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/' | b':') {
            uri.push(char::from(byte));
        } else {
            write!(uri, "%{byte:02X}").ok()?;
        }
    }
    Some(uri)
}

#[cfg(test)]
#[test]
fn file_uri_encodes_spaces_unicode_and_reserved_characters() {
    let path = std::path::Path::new("C:\\Users\\name\\A & café.png");
    assert_eq!(
        file_uri(path).as_deref(),
        Some("file:///C:/Users/name/A%20%26%20caf%C3%A9.png")
    );
}

#[cfg(test)]
#[test]
fn swap_picture_native_names_a_local_file_only_without_a_package() {
    let refused = |code: u32| Err::<(), _>(windows::core::HRESULT(code as i32).into());
    assert!(unpackaged(refused(0x8007_3d54)));
    assert!(!unpackaged(refused(0x8000_4005)));
    assert!(!unpackaged(Ok(())));
}

#[cfg(test)]
#[test]
fn swap_picture_native_hero_is_the_whole_comparison_with_its_alternative_text() {
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let tree = super::swap_offer_tree(&localizer);
    let root = tempfile::tempdir().unwrap();
    let assets = tessera_ui::notification::PictureAssets::new(root.path().join("pictures"));
    let (path, uri, description) = hero(
        &tree,
        &localizer,
        Some(&assets),
        std::time::Duration::from_secs(9),
    )
    .expect("an offer has a picture");
    let file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
    let picture = png::Decoder::new(file).read_info().unwrap();
    assert_eq!(picture.info().size(), (364, 180));
    assert_eq!(description, "Tall & Wide");
    let xml = AppNotificationPayload::from_tree(&tree, &localizer)
        .unwrap()
        .xml_for_picture("1-1", Some((&uri, &description)));
    assert!(
        xml.contains(&format!(
            "<image placement=\"hero\" src=\"{uri}\" alt=\"Tall &amp; Wide\"/>"
        )),
        "{xml}"
    );
}

fn manager() -> Result<AppNotificationManager, NotificationError> {
    static MTA: Once = Once::new();
    static REGISTERED: Mutex<bool> = Mutex::new(false);
    // Keeps the multithreaded apartment alive so activation works on whichever thread posts.
    MTA.call_once(|| {
        let _ = windows::core::init_mta();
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
                } else if !argument.is_empty() {
                    tracing::warn!("Windows notice action did not match a pending action");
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
