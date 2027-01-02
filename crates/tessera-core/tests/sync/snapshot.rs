// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeMap;
use std::path::Path;

use tessera_core::sync::folder::{FileNames, file_in, is_windows_name};
use tessera_core::sync::snapshot::{
    FILE_CAP, FileDigest, MAX_FILES, MAX_GENERATION, Manifest, SHARED_CAP, SnapshotError,
    next_generation,
};

const LAYOUT: &[u8] = b"export default () => [];";

fn manifest(files: &[(&str, &[u8])]) -> Manifest {
    Manifest {
        format: 2,
        system: None,
        machine: "a1".to_owned(),
        label: "desk".to_owned(),
        generation: 3,
        base: BTreeMap::from([("b2".to_owned(), 2)]),
        written_at_unix: 0,
        files: files
            .iter()
            .map(|(path, bytes)| ((*path).to_owned(), FileDigest::of(bytes)))
            .collect(),
        edits: None,
        before_update: BTreeMap::new(),
        open: Vec::new(),
        unsure: Vec::new(),
        history: std::collections::BTreeMap::new(),
        included: std::collections::BTreeMap::new(),
    }
}

fn reader<'a>(files: &'a [(&'a str, &'a [u8])]) -> impl FnMut(&str) -> Option<Vec<u8>> + 'a {
    move |path| {
        files
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| bytes.to_vec())
    }
}

#[test]
fn digest_is_sha256_hex_and_size() {
    let digest = FileDigest::of(b"abc");
    assert_eq!(
        digest.sha256,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(digest.size, 3);
}

#[test]
fn manifest_reads_the_wire_format() {
    let text = r#"{ "format": 1, "machine": "a1", "label": "desk", "generation": 4,
        "base": {"b2": 3}, "written_at_unix": 17,
        "files": { "shared.yml": {"sha256": "00", "size": 2} } }"#;
    let manifest: Manifest = serde_json::from_str(text).expect("manifest");
    assert_eq!(manifest.generation, 4);
    assert_eq!(manifest.base.get("b2"), Some(&3));
    assert_eq!(manifest.files["shared.yml"].size, 2);
}

#[test]
fn generation_is_one_past_every_generation_seen() {
    assert_eq!(next_generation([]), 1);
    assert_eq!(next_generation([4, 9, 2]), 10);
}

#[test]
fn a_snapshot_whose_files_match_is_complete() {
    let files: &[(&str, &[u8])] = &[("shared.yml", b"theme: dark\n"), ("layouts/a.js", LAYOUT)];
    assert_eq!(
        manifest(files).verify(reader(files), |_| true, |_, _| false),
        Ok(Vec::new())
    );
}

#[test]
fn a_file_that_has_not_arrived_is_incomplete() {
    let listed: &[(&str, &[u8])] = &[("shared.yml", b"x"), ("layouts/a.js", LAYOUT)];
    let arrived: &[(&str, &[u8])] = &[("shared.yml", b"x")];
    assert_eq!(
        manifest(listed).verify(reader(arrived), |_| true, |_, _| false),
        Err(SnapshotError::Missing("layouts/a.js".to_owned()))
    );
}

#[test]
fn a_file_with_another_digest_or_size_is_incomplete() {
    let listed: &[(&str, &[u8])] = &[("layouts/a.js", LAYOUT)];
    let same_size: &[(&str, &[u8])] = &[("layouts/a.js", b"export default () => [1]")];
    let shorter: &[(&str, &[u8])] = &[("layouts/a.js", b"export")];
    for arrived in [same_size, shorter] {
        assert_eq!(
            manifest(listed).verify(reader(arrived), |_| true, |_, _| false),
            Err(SnapshotError::Mismatch("layouts/a.js".to_owned()))
        );
    }
}

#[test]
fn an_unknown_format_is_refused() {
    let mut snapshot = manifest(&[]);
    snapshot.format = 3;
    assert_eq!(
        snapshot.verify(reader(&[]), |_| true, |_, _| false),
        Err(SnapshotError::UnsupportedFormat(3))
    );
}

#[test]
fn only_snapshot_paths_are_accepted() {
    for path in [
        "../tessera.yml",
        "license.key",
        "layouts/../x.js",
        "layouts/.tessera-tmp-1.js",
        "layouts/a.yml",
        "layouts/.js",
        "layouts/sub/a.js",
        "sessions/a.js",
        "sessions/../x.json",
        "sessions/My Work.json",
        "/etc/passwd",
        "manifest.json",
    ] {
        let snapshot = manifest(&[(path, b"x")]);
        assert_eq!(
            snapshot.verify(reader(&[(path, b"x")]), |_| true, |_, _| false),
            Err(SnapshotError::UnsafePath(path.to_owned())),
            "{path}"
        );
    }
    let ok: &[(&str, &[u8])] = &[("sessions/work.json", b"{}")];
    assert_eq!(
        manifest(ok).verify(reader(ok), |_| true, |_, _| false),
        Ok(Vec::new())
    );
}

#[test]
fn caps_refuse_large_snapshots() {
    let mut snapshot = manifest(&[]);
    snapshot.files.insert(
        "shared.yml".to_owned(),
        FileDigest {
            sha256: String::new(),
            size: SHARED_CAP + 1,
        },
    );
    assert_eq!(
        snapshot.verify(reader(&[]), |_| true, |_, _| false),
        Err(SnapshotError::TooLarge {
            path: "shared.yml".to_owned(),
            size: SHARED_CAP + 1,
            cap: SHARED_CAP
        })
    );

    let mut snapshot = manifest(&[]);
    snapshot.files.insert(
        "layouts/big.js".to_owned(),
        FileDigest {
            sha256: String::new(),
            size: FILE_CAP + 1,
        },
    );
    assert!(matches!(
        snapshot.verify(reader(&[]), |_| true, |_, _| false),
        Err(SnapshotError::TooLarge { .. })
    ));

    let mut snapshot = manifest(&[]);
    for index in 0..=MAX_FILES {
        snapshot
            .files
            .insert(format!("layouts/l{index}.js"), FileDigest::of(b""));
    }
    assert_eq!(
        snapshot.verify(reader(&[]), |_| true, |_, _| false),
        Err(SnapshotError::TooManyFiles(MAX_FILES + 1))
    );
}

#[test]
fn a_generation_over_the_limit_is_refused_wherever_it_is() {
    let over = MAX_GENERATION + 1;
    let clock = BTreeMap::from([("b2".to_owned(), over)]);
    let own = Manifest {
        generation: over,
        ..manifest(&[])
    };
    let base = Manifest {
        base: clock.clone(),
        ..manifest(&[])
    };
    let before_update = Manifest {
        before_update: clock.clone(),
        open: Vec::new(),
        unsure: Vec::new(),
        history: std::collections::BTreeMap::new(),
        included: std::collections::BTreeMap::new(),
        ..manifest(&[])
    };
    let edits = Manifest {
        edits: Some(BTreeMap::from([("theme".to_owned(), clock.clone())])),
        ..manifest(&[])
    };
    let history = Manifest {
        history: BTreeMap::from([(over, String::new())]),
        ..manifest(&[])
    };
    let included = Manifest {
        included: BTreeMap::from([("b2".to_owned(), clock.clone())]),
        ..manifest(&[])
    };
    for snapshot in [own, base, before_update, edits, history, included] {
        assert_eq!(
            snapshot.verify(reader(&[]), |_| true, |_, _| false),
            Err(SnapshotError::GenerationOutOfRange)
        );
    }
    let highest = Manifest {
        generation: MAX_GENERATION,
        ..manifest(&[])
    };
    assert_eq!(
        highest.verify(reader(&[]), |_| true, |_, _| false),
        Ok(Vec::new())
    );
}

/// On a disk that takes `Grid.js` and `grid.js` for one name, both give the text of the one that
/// is there. A text that is of neither one is still on its way.
#[test]
fn a_file_whose_place_its_case_twin_has_is_named_and_the_rest_is_complete() {
    let listed: &[(&str, &[u8])] = &[
        ("layouts/Grid.js", b"upper"),
        ("layouts/grid.js", b"lower"),
        ("layouts/other.js", b"other"),
        ("shared.yml", b"{}\n"),
    ];
    let on_disk = |text: &'static [u8]| {
        move |path: &str| match path {
            "shared.yml" => Some(b"{}\n".to_vec()),
            "layouts/other.js" => Some(b"other".to_vec()),
            _ => Some(text.to_vec()),
        }
    };
    let snapshot = manifest(listed);
    assert_eq!(
        snapshot.verify(on_disk(b"lower"), |_| true, |_, _| true),
        Ok(vec!["layouts/Grid.js".to_owned()])
    );
    assert_eq!(
        snapshot.verify(on_disk(b"upper"), |_| true, |_, _| true),
        Ok(vec!["layouts/grid.js".to_owned()])
    );
    assert_eq!(
        snapshot.verify(on_disk(b"half"), |_| true, |_, _| true),
        Err(SnapshotError::Mismatch("layouts/Grid.js".to_owned()))
    );
    assert_eq!(
        snapshot.verify(
            |path| (path != "layouts/grid.js").then(|| on_disk(b"upper")(path))?,
            |_| true,
            |_, _| true
        ),
        Err(SnapshotError::Missing("layouts/grid.js".to_owned()))
    );
    assert_eq!(
        snapshot.verify(on_disk(b"upper"), |_| true, |_, _| false),
        Err(SnapshotError::Mismatch("layouts/grid.js".to_owned())),
        "a disk that keeps both names still gets the text"
    );
}

#[test]
fn windows_holds_only_names_of_plain_files() {
    for name in [
        "a:b.js",
        "C:grid.js",
        "a?.js",
        "a*.js",
        "a\"b.js",
        "a<b.js",
        "a>b.js",
        "a|b.js",
        "a\nb.js",
        r"a\b.js",
        "con.js",
        "Nul.js",
        "AUX",
        "prn.old.js",
        "con .js",
        "com1.js",
        "LPT9.js",
        "com².js",
        "conin$.js",
        "CONOUT$",
        "a.",
        "a ",
    ] {
        assert!(!is_windows_name(&format!("layouts/{name}")), "{name}");
    }
    for name in [
        "grid.js",
        "Grid 2.js",
        "a .js",
        "console.js",
        "com.js",
        "com0.js",
        "com10.js",
        "lpt.js",
        "nul-1.js",
        "é.js",
        "네.js",
        "a+b,c;[d]=e.js",
    ] {
        assert!(is_windows_name(&format!("layouts/{name}")), "{name}");
    }
}

#[test]
fn a_file_with_a_name_that_has_no_place_here_is_named_and_not_read() {
    let listed: &[(&str, &[u8])] = &[("layouts/a:b.js", LAYOUT), ("shared.yml", b"{}\n")];
    let read = |path: &str| {
        assert_eq!(path, "shared.yml");
        Some(b"{}\n".to_vec())
    };
    assert_eq!(
        manifest(listed).verify(read, is_windows_name, |_, _| false),
        Ok(vec!["layouts/a:b.js".to_owned()])
    );
}

#[test]
fn a_file_of_a_folder_is_right_inside_it() {
    let dir = Path::new("scripts");
    let both = [FileNames::Any, FileNames::Windows];
    for names in both {
        assert_eq!(file_in(dir, "grid.js", names), Some(dir.join("grid.js")));
    }
    for name in [
        "",
        ".",
        "..",
        "../grid.js",
        "sub/grid.js",
        "sub/../grid.js",
        "/grid.js",
        "grid.js/",
    ] {
        for names in both {
            assert_eq!(file_in(dir, name, names), None, "{name}");
        }
    }
    let on_windows = [
        "C:grid.js",
        "C:\\grid.js",
        "grid:a.js",
        "x\\..\\..\\grid.js",
        "con.js",
        "grid.js.",
    ];
    for name in on_windows {
        assert_eq!(file_in(dir, name, FileNames::Windows), None, "{name}");
    }
}

#[test]
fn machine_folders_accept_only_portable_names_and_known_files() {
    use tessera_core::sync::folder::{check_paths, file_name, folder_cap, is_machine_id};
    let machine = "0123456789abcdef0123456789abcdef";
    assert!(is_machine_id(machine));
    assert!(!is_machine_id("abc"));
    assert!(!is_machine_id(&machine.to_uppercase()));
    assert_eq!(
        file_name(machine, "shared.yml"),
        "Tessera/machines/0123456789abcdef0123456789abcdef/shared.yml"
    );
    assert_eq!(
        folder_cap("manifest.json", FileNames::Any).unwrap(),
        8_388_608
    );
    assert_eq!(folder_cap("shared.yml", FileNames::Any).unwrap(), 1_048_576);
    assert_eq!(folder_cap("layouts/a.js", FileNames::Any).unwrap(), 262_144);
    assert!(
        check_paths(
            ["shared.yml".to_owned(), "../private".to_owned()].iter(),
            FileNames::Any
        )
        .is_err()
    );
}

#[test]
fn a_snapshot_can_fill_both_limits_exactly() {
    let shared = vec![0; 1_048_576];
    let mut snapshot = manifest(&[("shared.yml", &shared)]);
    for index in 1..MAX_FILES {
        snapshot
            .files
            .insert(format!("layouts/item{index}.js"), FileDigest::of(LAYOUT));
    }
    assert_eq!(
        snapshot.verify(
            |path| Some(if path == "shared.yml" {
                shared.clone()
            } else {
                LAYOUT.to_vec()
            }),
            |_| true,
            |_, _| false
        ),
        Ok(Vec::new())
    );
}
