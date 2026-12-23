// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_config::first_frames::*;
use tessera_core::{geometry::Rect, observed::InitialFrame};
#[test]
fn first_frames_private_bounded_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("frames");
    let last = Rect::new(1, 2, 3, 4).unwrap();
    let row = Entry {
        class: "Editor".into(),
        last,
        before_order: Some(Rect::new(5, 6, 7, 8).unwrap()),
        first: InitialFrame {
            frame: last,
            extents: None,
        },
        user_float: Some(true),
        own_size: Some((640, 560)),
    };
    save(&path, std::slice::from_ref(&row)).unwrap();
    assert_eq!(load(&path).unwrap().as_slice(), std::slice::from_ref(&row));
    // An entry of a version that saved neither the choice of the user nor the size.
    let old = Entry {
        before_order: None,
        user_float: None,
        own_size: None,
        ..row.clone()
    };
    save(&path, std::slice::from_ref(&old)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("user_float") && !text.contains("own_size"));
    assert_eq!(load(&path).unwrap(), [old]);
    assert!(!std::fs::read_to_string(&path).unwrap().contains("title"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }
    assert!(save(&path, &vec![row; 257]).is_err());
    for bad in [vec![0; 300000], b"{".to_vec()] {
        std::fs::write(&path, bad).unwrap();
        assert!(load(&path).is_err());
    }
    save(&path, &[]).unwrap();
    assert!(!path.exists());
}

#[test]
fn monitor_arrangements_are_private_and_corruption_is_detected() {
    use tessera_config::monitor_arrangements::{self, Archive};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("monitor-arrangements.json");
    let data = Archive::default();
    monitor_arrangements::save(&path, &data).unwrap();
    let bytes = std::fs::read_to_string(&path).unwrap();
    assert!(!bytes.contains("title"));
    assert_eq!(monitor_arrangements::load(&path).unwrap(), data);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }
    std::fs::write(&path, b"{").unwrap();
    assert!(monitor_arrangements::load(&path).is_err());
    monitor_arrangements::clear(&path).unwrap();
    assert!(!path.exists());
}

#[test]
fn reads_a_record_from_before_relaunch_kept_two_frames() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("frames");
    std::fs::write(
        &path,
        r#"[{
        "class":"Editor",
        "last":{"x":1,"y":2,"width":300,"height":200},
        "first":{"frame":{"x":3,"y":4,"width":600,"height":500},"extents":null},
        "user_float":false,
        "own_size":[600,500]
    }]"#,
    )
    .unwrap();
    let rows = load(&path).unwrap();
    assert_eq!(rows[0].before_order, None);
    assert_eq!(rows[0].last, Rect::new(1, 2, 300, 200).unwrap());
    assert_eq!(rows[0].user_float, Some(false));
    assert_eq!(rows[0].own_size, Some((600, 500)));
    save(&path, &rows).unwrap();
    assert!(
        !std::fs::read_to_string(&path)
            .unwrap()
            .contains("before_order")
    );
}

#[test]
fn monitor_arrangements_keep_the_old_entries_and_remap_the_last_shown_frame() {
    use std::collections::BTreeMap;
    use tessera_config::monitor_arrangements::{self, Archive};
    use tessera_core::{layout::WindowId, model::arrangement::ArrangementStore};

    #[derive(serde::Deserialize)]
    struct OldArchive {
        store: ArrangementStore,
        entries: BTreeMap<WindowId, (String, Rect)>,
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("monitor-arrangements.json");
    let mut data = Archive::default();
    let slot = WindowId::new(8);
    let target = Rect::new(20, 30, 400, 300).unwrap();
    let shown = Rect::new(0, 0, 800, 600).unwrap();
    data.entries.insert(slot, ("Editor".into(), target));
    monitor_arrangements::save(&path, &data).unwrap();
    let mut raw: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert!(raw.get("last_shown").is_none());
    let old = monitor_arrangements::load(&path).unwrap();
    raw["last_shown"] = serde_json::json!({"8": shown, "9": target});
    std::fs::write(&path, serde_json::to_vec(&raw).unwrap()).unwrap();
    let loaded = monitor_arrangements::load(&path).unwrap();
    assert_eq!(loaded.entries, old.entries);
    monitor_arrangements::save(&path, &loaded).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let legacy: OldArchive = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(legacy.store, old.store);
    assert_eq!(legacy.entries, old.entries);
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved["last_shown"], serde_json::json!({"1": shown}));
}
