// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

fn prepare(path: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(path)
}

fn create(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

#[test]
fn swap_picture_delivery_retries_rejected_preparation_once_without_image() {
    let mut calls = Vec::new();
    let result = prepare_picture(true, |picture| {
        calls.push(picture);
        if picture { Err("rejected") } else { Ok("text") }
    });
    assert_eq!(result, Ok("text"));
    assert_eq!(calls, [true, false]);

    calls.clear();
    assert_eq!(
        prepare_picture(false, |picture| {
            calls.push(picture);
            Err::<(), _>("rejected")
        }),
        Err("rejected")
    );
    assert_eq!(calls, [false]);
}

#[test]
fn swap_picture_delivery_retries_only_a_definite_rejection() {
    assert!(retry_without_picture(
        PictureDelivery::RejectedBeforeDelivery
    ));
    assert!(!retry_without_picture(PictureDelivery::Accepted));
    assert!(!retry_without_picture(PictureDelivery::Uncertain));
}

#[test]
fn swap_picture_delivery_submits_text_at_most_once() {
    for (result, expected) in [
        (PictureDelivery::Accepted, 1),
        (PictureDelivery::Uncertain, 1),
        (PictureDelivery::RejectedBeforeDelivery, 2),
    ] {
        let mut calls = Vec::new();
        deliver_picture(|picture| {
            calls.push(picture);
            result
        });
        assert_eq!(calls.len(), expected);
        assert!(calls[0]);
        if expected == 2 {
            assert!(!calls[1]);
        }
    }
}
#[test]
fn picture_expiry_follows_its_modification_time() {
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    let root = tempfile::tempdir().unwrap();
    let store = PictureAssets::new(root.path().to_owned());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let path = store.write(b"picture", 8, prepare, create).unwrap();
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_times(
        std::fs::FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(now - 20)),
    )
    .unwrap();
    store
        .cleanup(now, |entry| Ok(entry.file_type()?.is_file()))
        .unwrap();
    assert!(!path.exists());
}
#[test]
fn accepted_picture_stays_at_its_path_until_retirement() {
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    let root = tempfile::tempdir().unwrap();
    let store = PictureAssets::new(root.path().to_owned());
    let path = store.write(b"picture", 8, prepare, create).unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .unwrap()
        .set_times(
            std::fs::FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(now - 20)),
        )
        .unwrap();
    store.retain_for(&path, Duration::from_secs(60)).unwrap();
    store
        .cleanup(now, |entry| Ok(entry.file_type()?.is_file()))
        .unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"picture");
    store.retain_for(&path, Duration::ZERO).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    while path.exists() && Instant::now() < deadline {
        std::thread::yield_now();
    }
    assert!(!path.exists());
}
/// macOS moves the file of an accepted attachment into its own store.
#[test]
fn swap_picture_delivery_accepts_a_picture_the_system_already_took() {
    let root = tempfile::tempdir().unwrap();
    let store = PictureAssets::new(root.path().to_owned());
    let path = store.write(b"picture", 8, prepare, create).unwrap();
    std::fs::rename(&path, root.path().join("taken-by-the-system")).unwrap();
    store
        .retain_for(&path, std::time::Duration::from_secs(8))
        .expect("a moved picture needs no retention");
}

#[test]
fn swap_picture_delivery_retires_only_expired_owned_assets_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let store = PictureAssets::new(dir.path().to_owned());
    let old = store.write(b"old", 100, prepare, create).unwrap();
    let current = store.write(b"new", 200, prepare, create).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert_ne!(old, current);
    std::fs::write(dir.path().join("unrelated"), b"keep").unwrap();
    drop(store);
    let reopened = PictureAssets::new(dir.path().to_owned());
    reopened
        .cleanup(now + 150, |entry| Ok(entry.file_type()?.is_file()))
        .unwrap();
    assert!(!old.exists());
    assert_eq!(std::fs::read(&current).unwrap(), b"new");
    assert!(dir.path().join("unrelated").exists());
    reopened
        .cleanup(now + 201, |entry| Ok(entry.file_type()?.is_file()))
        .unwrap();
    assert!(!current.exists());
}

#[test]
fn swap_picture_delivery_write_failure_leaves_existing_notice_intact() {
    let dir = tempfile::tempdir().unwrap();
    let store = PictureAssets::new(dir.path().join("pictures"));
    let old = store.write(b"old", 500, prepare, create).unwrap();
    let invalid = PictureAssets::new(old.clone());
    assert!(invalid.write(b"new", 600, prepare, create).is_err());
    assert_eq!(std::fs::read(old).unwrap(), b"old");
}

#[test]
fn swap_picture_delivery_cancelling_old_notice_keeps_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let store = PictureAssets::new(dir.path().to_owned());
    let old = store.write(b"old", 200, prepare, create).unwrap();
    let newer = store.write(b"new", 200, prepare, create).unwrap();
    store.retire(&old).unwrap();
    assert!(!old.exists());
    assert_eq!(std::fs::read(&newer).unwrap(), b"new");
    store.retire(&old).unwrap();
    assert!(newer.exists());
}
