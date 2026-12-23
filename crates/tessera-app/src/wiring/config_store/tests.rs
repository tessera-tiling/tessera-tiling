// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeMap;

use super::{ConfigStore, ProfileName};
use tessera_config::ConfigOverrides;

#[test]
fn failed_save_preserves_parent_file_bytes_and_leaves_no_temporary_file() {
    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("config");
    std::fs::create_dir(&parent).unwrap();
    let path = parent.join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();

    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&parent).unwrap();
    std::fs::write(&parent, b"precious parent bytes").unwrap();

    assert!(store.save().is_err());
    assert_eq!(std::fs::read(&parent).unwrap(), b"precious parent bytes");
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}

/// An editor rewriting the file while the store loads must not leave the
/// store comparing the disk against a text its configuration was not read
/// from: the baseline text and the decoded configuration come from one read.
#[test]
fn load_and_reload_keep_the_text_and_the_configuration_from_one_read() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let versions = ["window-max-count: 1\n", "window-max-count: 2\n"];
    std::fs::write(&path, versions[0]).unwrap();
    // One tick per read: the editor replaces the file once per read, so the replace window is a
    // small share of the time without pacing it by the clock. Dropping the sender stops it.
    let (ticks, paced) = std::sync::mpsc::sync_channel::<()>(1);
    let writer = {
        let path = path.clone();
        let scratch = directory.path().join("scratch.yml");
        std::thread::spawn(move || {
            let mut next = 0;
            let mut last = 1;
            while paced.recv().is_ok() {
                next ^= 1;
                std::fs::write(&scratch, versions[next]).unwrap();
                // Windows refuses a replace while a reader has the target open
                // (even with FILE_SHARE_DELETE, which std's File::open sets);
                // editors retry it, so the writer standing in for one does too.
                let mut retries = 0;
                while let Err(error) = std::fs::rename(&scratch, &path) {
                    assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
                    retries += 1;
                    assert!(
                        retries <= 10_000,
                        "rename kept failing with PermissionDenied"
                    );
                    std::thread::yield_now();
                }
                last = 1 + next as u32;
            }
            last
        })
    };

    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    let mut mismatches = 0;
    let mut absent = 0;
    let mut reads = 0;
    while reads - absent < 2000 && reads < 1_000_000 {
        reads += 1;
        // A full tick slot means the editor is still on its last tick; skip it.
        let _ = ticks.try_send(());
        // A replace in flight can make the file briefly absent on Windows
        // (MoveFileExW unlinks the target before it links the new one); an
        // absent file reads as the defaults, still one read for both halves.
        // Writer versions are never the defaults, so absence is counted and
        // counted: a silent fallback to defaults would never yield a present read.
        absent += usize::from(store.file_text.is_none());
        let consistent = match &store.file_text {
            Some(text) => {
                tessera_config::persistence::decode_config(text, &path)
                    .unwrap()
                    .0
                    == store.file_config
            }
            None => store.file_config == tessera_config::AppConfig::default(),
        };
        mismatches += usize::from(!consistent);
        store.reload().unwrap();
    }
    drop(ticks);
    let last = writer.join().unwrap();
    store.reload().unwrap();

    assert_eq!(mismatches, 0);
    eprintln!("absent reads: {absent}");
    // Absence comes in bursts on Windows (up to ~half the reads), so the proof
    // is that 2000 present reads arrived within the cap, not a small share.
    assert!(
        reads - absent >= 2000,
        "file read as absent {absent} of {reads} times"
    );
    assert!(store.file_text.is_some());
    assert_eq!(store.file_config.window_max_count, last);
}

/// A file that cannot be edited in place is refused with its own code,
/// not the generic save refusal, and the file stays as it is.
#[test]
fn a_file_that_cannot_be_edited_in_place_is_refused_with_its_own_code() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let before = "window-max-count: &n 8\nfuture: [*n]\n";
    std::fs::write(&path, before).unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    store.config.window_max_count = 9;

    let error = store.save().expect_err("the save must fail");

    assert_eq!(
        error.message_id(),
        tessera_i18n::ids::ERROR_CONFIG_SAVE_NOT_EDITABLE
    );
    assert_eq!(std::fs::read(&path).unwrap(), before.as_bytes());
}

/// The floating rules the store hands out now.
fn floating_rules(store: &ConfigStore) -> Vec<tessera_core::rules::WindowRule> {
    store.rule_set().floating_rules.clone()
}

/// The rules the store hands out are those of a fresh decode of the file,
/// after a reload and after a save that adopts an external edit.
#[test]
fn rule_set_follows_the_file_after_reload_and_after_save() {
    use tessera_core::rules::WindowRule;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let decoded_rules = || {
        let text = std::fs::read_to_string(&path).unwrap();
        let config = tessera_config::persistence::decode_config(&text, &path)
            .unwrap()
            .0;
        config.rule_set().normalize().floating_rules.clone()
    };
    std::fs::write(&path, "floating:\n  - gimp\n").unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    assert_eq!(floating_rules(&store), decoded_rules());
    assert!(floating_rules(&store).contains(&WindowRule::from("gimp")));

    std::fs::write(&path, "floating:\n  - krita\n").unwrap();
    store.reload().unwrap();
    assert_eq!(floating_rules(&store), decoded_rules());
    assert!(floating_rules(&store).contains(&WindowRule::from("krita")));
    assert!(!floating_rules(&store).contains(&WindowRule::from("gimp")));

    std::fs::write(&path, "floating:\n  - inkscape\n").unwrap();
    store.save().unwrap();
    assert_eq!(floating_rules(&store), decoded_rules());
    assert!(floating_rules(&store).contains(&WindowRule::from("inkscape")));
    assert!(!floating_rules(&store).contains(&WindowRule::from("krita")));
}

/// An extension added after the save read the file and before it wrote
/// must survive: the save notices the file moved, merges the new text and
/// writes again, together with the session's own change.
#[test]
fn an_extension_added_between_the_read_and_the_write_survives_the_save() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, "window-max-count: 8\n").unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    store.config.window_max_count = 9;

    let mut edits = 0;
    store
        .save_observing(|| {
            if edits == 0 {
                std::fs::write(&path, "window-max-count: 8\nmy-own-key: kept\n").unwrap();
            }
            edits += 1;
        })
        .unwrap();

    assert_eq!(edits, 2, "the save merges again after the file moved");
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.contains("my-own-key: kept"), "{saved}");
    assert!(saved.contains("window-max-count: 9"), "{saved}");
}

/// A file that keeps changing is not looped on: the save gives up after
/// its attempts and leaves the last text the other writer left.
#[test]
fn a_file_that_keeps_changing_fails_the_save_without_overwriting_it() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, "window-max-count: 8\n").unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    store.config.window_max_count = 9;

    let mut edits = 0;
    let error = store
        .save_observing(|| {
            edits += 1;
            std::fs::write(&path, format!("my-own-key: v{edits}\n")).unwrap();
        })
        .expect_err("the save must give up");

    assert_eq!(
        error.message_id(),
        tessera_i18n::ids::ERROR_CONFIG_CHANGED_DURING_SAVE
    );
    assert_eq!(edits, tessera_config::persistence::SAVE_ATTEMPTS);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        format!("my-own-key: v{edits}\n")
    );
}

/// A failure after the replacement is not a failed save: the store keeps
/// the configuration it wrote and counts the save, so no caller reverts
/// state the disk already holds, and the error only reports that the
/// durability is unconfirmed.
#[test]
fn a_failed_flush_after_the_rename_keeps_the_written_configuration() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, "window-max-count: 8\n").unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    store.config.window_max_count = 9;
    store.set_directory_flush(tessera_app_test_support::failing_directory_flush);

    store
        .save()
        .expect("the file was replaced, so the save is complete");

    let warning = store
        .take_unsynced()
        .expect("the failed directory flush is reported as a warning");
    assert_eq!(
        warning.message_id(),
        tessera_i18n::ids::ERROR_CONFIG_SAVED_UNSYNCED
    );
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("window-max-count: 9")
    );
    assert_eq!(store.config.window_max_count, 9, "not reverted");
    assert_eq!(store.successful_saves(), 1, "the write counts as saved");
    assert_eq!(
        store.file_text.as_deref(),
        Some(std::fs::read_to_string(&path).unwrap().as_str())
    );
}

/// An import changes what is saved; the active profile stays on top of it. An edit that the
/// session did not read is never overwritten.
#[test]
fn an_import_writes_under_the_active_profile_and_never_over_an_edit() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let text = "window-margin-size: 13\nprofiles:\n  - name: evening\n    when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set:\n      window-margin-size: 15\n";
    std::fs::write(&path, text).unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    store.set_profile(Some(ProfileName::parse("evening").unwrap()));
    let gap = |value| {
        BTreeMap::from([(
            "window-margin-size".to_owned(),
            Some(serde_json::from_value(serde_json::json!(value)).unwrap()),
        )])
    };

    store.import_shared(&gap(20)).unwrap();

    assert_eq!(store.config.window_margin_size, 15);
    assert_eq!(store.saved().window_margin_size, 20);
    store.set_profile(None);
    assert_eq!(store.config.window_margin_size, 20);

    assert!(!store.edited_outside().unwrap());
    std::fs::write(&path, "window-margin-size: 9\n").unwrap();
    assert!(store.import_shared(&gap(30)).is_err());
    assert!(store.edited_outside().unwrap());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "window-margin-size: 9\n"
    );
    assert_eq!(store.saved().window_margin_size, 20);
}

#[test]
fn broken_configuration_pauses_even_with_override_and_never_saves() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    let overrides = ConfigOverrides {
        tiling_enabled: Some(true),
        ..Default::default()
    };
    assert!(
        ConfigStore::load(path.clone(), &overrides)
            .unwrap()
            .0
            .config
            .tiling_enabled
    );
    for bytes in [
        b"window-max-count: [".as_slice(),
        b"window-max-count: 8px",
        b"\xff",
    ] {
        std::fs::write(&path, bytes).unwrap();
        let (mut store, _) = ConfigStore::load(path.clone(), &overrides).unwrap();
        assert!(!store.config.tiling_enabled);
        store.schedule_save(std::time::Instant::now());
        assert!(store.save_due().is_none());
        assert!(store.save().is_err());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
    }
    let (store, _) = ConfigStore::load(dir.path().into(), &overrides).unwrap();
    assert!(!store.config.tiling_enabled);
}

#[test]
fn broken_configuration_requires_two_equal_reads_and_keeps_last_good_session() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    std::fs::write(&path, "window-max-count: ]").unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &Default::default()).unwrap();
    let mut now = std::time::Instant::now();
    let mut poll = |store: &mut ConfigStore| {
        now += std::time::Duration::from_secs(1);
        store.stable_correction(now)
    };
    std::fs::remove_file(&path).unwrap();
    assert!(!poll(&mut store) && !poll(&mut store));
    std::fs::write(&path, "window-max-count: 2").unwrap();
    assert!(!poll(&mut store));
    std::fs::write(&path, "# second\nwindow-max-count: ]").unwrap();
    assert!(!poll(&mut store) && poll(&mut store));
    assert!(store.reload().is_err());
    assert_eq!(store.fault.as_ref().unwrap().line, Some(2));
    std::fs::write(&path, "window-max-count: 3").unwrap();
    assert!(!poll(&mut store) && poll(&mut store));
    store.reload().unwrap();
    assert!(store.fault.is_none());
    std::fs::write(&path, "window-max-count: ]").unwrap();
    assert!(store.reload().is_err());
    assert!(store.fault.is_none() && store.config.tiling_enabled);
    assert_eq!(store.config.window_max_count, 3);
}

#[cfg(unix)]
#[test]
fn broken_configuration_permission_denied_on_a_regular_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    let bytes = b"tiling-enabled: true\n";
    std::fs::write(&path, bytes).unwrap();
    let original = std::fs::metadata(&path).unwrap().permissions();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert_eq!(
        std::fs::read(&path).unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    let (mut store, _) = ConfigStore::load(
        path.clone(),
        &ConfigOverrides {
            tiling_enabled: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(store.fault.is_some());
    assert!(!store.config.tiling_enabled);
    std::fs::set_permissions(&path, original).unwrap();
    assert!(store.save().is_err());
    assert_eq!(std::fs::read(path).unwrap(), bytes);
}
