// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeMap;

use super::{ConfigStore, ProfileName};
use tessera_config::{AppConfig, ConfigOverrides, MonitorNames, WorkspaceLayoutEntry};
use tessera_core::layout::LayoutId;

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
#[test]
fn swap_offer_save_restores_layout_checkpoint_after_failure() {
    let directory = tempfile::tempdir().unwrap();
    let parent = directory.path().join("config");
    std::fs::create_dir(&parent).unwrap();
    let path = parent.join("tessera.yml");
    std::fs::write(&path, "layouts: [tall, wide]\n").unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    let old = store.config.clone();
    store.unsaved_base = Some(old.clone());
    let due = std::time::Instant::now();
    store.save_due = Some(due);
    let checkpoint = store.layout_checkpoint();
    store
        .edit_prefs(|preferences| preferences.active_layout = "wide".into())
        .unwrap();
    store.unsaved_base = None;
    store.save_due = None;
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(&parent).unwrap();
    std::fs::write(&parent, b"keep").unwrap();
    assert!(store.save_layout_or_restore(checkpoint).is_err());
    assert_eq!(store.config, old);
    assert_eq!(store.unsaved_base, Some(old));
    assert_eq!(store.save_due, Some(due));
    assert_eq!(std::fs::read(&parent).unwrap(), b"keep");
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
    for _ in 0..2000 {
        // A full tick slot means the editor is still on its last tick; skip it.
        let _ = ticks.try_send(());
        let consistent = match &store.file_text {
            Some(text) => {
                tessera_config::persistence::decode_config(text, &path)
                    .unwrap()
                    .0
                    == store.file_config
            }
            // The file is never deleted: reading it as absent puts the defaults in force.
            None => {
                absent += 1;
                true
            }
        };
        mismatches += usize::from(!consistent);
        store.reload().unwrap();
    }
    drop(ticks);
    let last = writer.join().unwrap();
    store.reload().unwrap();

    assert_eq!(mismatches, 0);
    assert_eq!(absent, 0, "a replaced file was read as absent");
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

const OF_THE_USER: &str =
    "# mine\nwindow-max-count: 7\nwindow-margin-size: 9\nlayouts:\n  - wide\nfuture: kept\n";

/// `act` on a session whose file another program takes away, and puts back in the third pause.
fn while_the_file_is_away(act: impl FnOnce(&mut ConfigStore)) -> (ConfigStore, String) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, OF_THE_USER).unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    std::fs::remove_file(&path).unwrap();
    let (pauses, back) = (std::cell::Cell::new(0), path.clone());
    store.pause = Box::new(move |_| {
        pauses.set(pauses.get() + 1);
        if pauses.get() == 3 {
            std::fs::write(&back, OF_THE_USER).unwrap();
        }
    });
    act(&mut store);
    (store, std::fs::read_to_string(&path).unwrap())
}

#[test]
fn a_reload_while_the_file_is_away_keeps_the_settings() {
    let (store, _) = while_the_file_is_away(|store| {
        store.reload().unwrap();
    });
    assert_eq!(store.config.window_max_count, 7);
    assert!(!store.file_is_missing());
}

#[test]
fn a_save_while_the_file_is_away_keeps_the_settings_of_the_user() {
    let (_, text) = while_the_file_is_away(|store| {
        store.config.window_max_count = 3;
        store.save().unwrap();
    });
    assert_eq!(text, OF_THE_USER.replace("count: 7", "count: 3"));
}

#[test]
fn a_look_for_edits_while_the_file_is_away_still_knows_the_file() {
    let (store, _) = while_the_file_is_away(|store| {
        assert!(!store.edited_outside().unwrap());
    });
    assert!(!store.file_is_missing());
}

#[test]
fn a_file_that_stays_away_was_removed_by_the_user() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, OF_THE_USER).unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    std::fs::remove_file(&path).unwrap();
    store.pause = Box::new(|_| {});
    store.reload().unwrap();
    assert_eq!(store.config, AppConfig::default());
}

/// A file that is gone, or that a full disk left blank, is no edit of the user.
#[rstest::rstest]
#[case::gone(None)]
#[case::empty(Some(""))]
#[case::blank(Some("\n \n"))]
fn a_save_over_a_lost_file_writes_every_setting_back(#[case] left: Option<&str>) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\nwindow-max-count: 3\n").unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    match left {
        Some(text) => std::fs::write(&path, text).unwrap(),
        None => std::fs::remove_file(&path).unwrap(),
    }
    assert!(!store.edited_outside().unwrap());

    store
        .edit_prefs(|prefs| prefs.focus_follows_mouse = true)
        .unwrap();
    store.save().unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("window-max-count: 3"), "{text}");
    assert!(text.contains("focus-follows-mouse: true"), "{text}");
}

#[test]
fn first_question_shared_import_keeps_the_unsaved_answer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\n").unwrap();
    super::super::startup::first_start::remember(&path, false).unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    store
        .import_shared(&BTreeMap::from([(
            "window-margin-size".to_owned(),
            Some(serde_json::from_value(serde_json::json!(20)).unwrap()),
        )]))
        .unwrap();
    assert!(store.saved().tiling_enabled);
    assert!(!store.config.tiling_enabled);
    assert!(dir.path().join("welcome-pending").exists());
    store.reload().unwrap();
    assert!(!store.config.tiling_enabled);
    store.save().unwrap();
    assert!(!store.saved().tiling_enabled);
    assert!(!dir.path().join("welcome-pending").exists());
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
    if rustix::process::geteuid().is_root() && std::fs::read(&path).is_ok() {
        return; // the RPM build runs this as root, and root reads any file
    }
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

/// An import takes the settings of the file, so it waits until an open change is in there.
#[test]
fn an_import_waits_for_a_save_that_is_still_open() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, "window-margin-size: 5\n").unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    let now = std::time::Instant::now();
    store.config.window_max_count = 3;
    store.schedule_save(now);
    let gap = BTreeMap::from([(
        "window-margin-size".to_owned(),
        Some(tessera_config::RawValue::Integer(20)),
    )]);

    assert!(store.import_shared(&gap).is_err());
    assert_eq!(store.config.window_max_count, 3);

    store.flush_scheduled_save(now, true).unwrap();
    store.import_shared(&gap).unwrap();
    assert_eq!(store.config.window_max_count, 3);
    assert_eq!(store.config.window_margin_size, 20);
}

/// The key of a monitor changes while a profile is active and the file cannot be written: the
/// layout that waits for its save stays, and reaches the file with the next save that works.
#[test]
fn an_unsaved_layout_follows_its_monitor_to_the_new_key_under_a_profile() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let text = "window-margin-size: 13\nprofiles:\n  - name: evening\n    when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set:\n      window-margin-size: 15\n";
    std::fs::write(&path, text).unwrap();
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
    let now = std::time::Instant::now();
    let monitor = |names: &[&str]| {
        vec![MonitorNames {
            names: names.iter().map(|name| (*name).to_owned()).collect(),
            with_handle: None,
        }]
    };
    let layout = |config: &AppConfig, key: &str| config.output_layouts().get(key).copied();
    store
        .set_monitors(monitor(&["port-dp-1", "DP-1"]), now)
        .unwrap();
    store.set_profile(Some(ProfileName::parse("evening").unwrap()));
    let wide = WorkspaceLayoutEntry::plain(LayoutId::Wide);
    store
        .config
        .set_output_layout_entry("port-dp-1", wide)
        .unwrap();
    store.schedule_save(now);
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();

    let key = "del-a0b1-0012ab34";
    let names = monitor(&[key, "port-dp-1", "DP-1"]);
    assert!(store.set_monitors(names, now).is_err());

    assert_eq!(layout(&store.config, key), Some(LayoutId::Wide));
    assert_eq!(store.config.window_margin_size, 15);
    assert!(store.save_due().is_some(), "the save is tried again");

    std::fs::remove_dir(&path).unwrap();
    std::fs::write(&path, text).unwrap();
    store.flush_scheduled_save(now, true).unwrap();
    assert_eq!(layout(store.saved(), key), Some(LayoutId::Wide));
    assert_eq!(store.saved().window_margin_size, 13);
    store.retry_save(now);
    assert!(store.save_due().is_none(), "nothing is open");
}

#[test]
fn a_broken_file_is_not_a_missing_one() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    std::fs::write(&path, "floating: [a\n").unwrap();
    let (store, _) = ConfigStore::load(path, &ConfigOverrides::default()).unwrap();
    assert!(store.fault.is_some());
    assert!(!store.file_is_missing());
}

fn older_refusal(path: &std::path::Path) {
    super::super::startup::first_start::remember(path, false).unwrap();
    std::fs::File::options()
        .write(true)
        .open(path.with_file_name("welcome-pending"))
        .unwrap()
        .set_modified(
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000),
        )
        .unwrap();
}

#[test]
fn first_question_fault_keeps_the_answer_until_recovery() {
    for bytes in [b"tiling-enabled: [".as_slice(), b"\xff"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        older_refusal(&path);
        std::fs::write(&path, bytes).unwrap();
        let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
        assert!(store.fault.is_some());
        assert!(!store.file_is_missing());
        assert!(!store.config.tiling_enabled);
        assert_eq!(
            std::fs::read(dir.path().join("welcome-pending")).unwrap(),
            b"off"
        );
        std::fs::write(&path, "window-max-count: 2\n").unwrap();
        store.reload().unwrap();
        assert!(store.fault.is_none());
        assert!(!store.config.tiling_enabled);
    }
}

#[test]
fn first_question_only_a_newer_explicit_switch_retires_the_answer() {
    for (text, explicit) in [
        ("", false),
        ("# tiling-enabled: true\nwindow-max-count: 2\n", false),
        ("{\"tiling-enabled\": true}", true),
    ] {
        for reload in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("tessera.yml");
            older_refusal(&path);
            let load = || {
                ConfigStore::load(path.clone(), &ConfigOverrides::default())
                    .unwrap()
                    .0
            };
            let previous = reload.then(load);
            std::fs::write(&path, text).unwrap();
            let store = if let Some(mut store) = previous {
                store.reload().unwrap();
                store
            } else {
                load()
            };
            assert_eq!(
                store.config.tiling_enabled, explicit,
                "{text:?}, reload={reload}"
            );
            assert_eq!(dir.path().join("welcome-pending").exists(), !explicit);
        }
    }
}

#[test]
fn first_question_retry_preserves_a_newer_explicit_switch() {
    for force in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tessera.yml");
        let initial = "tiling-enabled: true\n";
        std::fs::write(&path, initial).unwrap();
        let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();
        store.config.tiling_enabled = false;
        store.config.window_margin_size = 13;
        std::fs::remove_file(&path).unwrap();
        std::fs::create_dir(&path).unwrap();
        let now = std::time::Instant::now();
        assert!(store.save_or_retry(now).is_err());
        older_refusal(&path);
        std::fs::remove_dir(&path).unwrap();
        std::fs::write(&path, initial).unwrap();

        let due = store.save_due().unwrap();
        store
            .flush_scheduled_save(if force { now } else { due }, force)
            .unwrap();
        assert!(store.saved().tiling_enabled);
        assert_eq!(store.saved().window_margin_size, 13);
        assert!(!path.with_file_name("welcome-pending").exists());
    }
}

/// An edit of the file, or of the target of a link (stow, chezmoi), is what the running
/// program reads on a reload, and a save leaves the link in place.
#[cfg(unix)]
#[rstest::rstest]
fn an_edit_behind_the_configuration_path_reaches_the_store(#[values(false, true)] linked: bool) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("tessera.yml");
    let target = directory.path().join("dotfiles.yml");
    let edited = if linked { &target } else { &path };
    std::fs::write(edited, "window-max-count: 1\n").unwrap();
    if linked {
        std::os::unix::fs::symlink(&target, &path).unwrap();
    }
    let (mut store, _) = ConfigStore::load(path.clone(), &ConfigOverrides::default()).unwrap();

    std::fs::write(edited, "window-max-count: 2\n").unwrap();
    assert!(store.disk_changed().unwrap());
    store.reload().unwrap();
    assert_eq!(store.config.window_max_count, 2);

    store.save().unwrap();
    assert_eq!(path.is_symlink(), linked);
}
