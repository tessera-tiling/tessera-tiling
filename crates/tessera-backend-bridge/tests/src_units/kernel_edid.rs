// SPDX-License-Identifier: GPL-3.0-or-later
use std::fs;
use std::path::Path;

use tessera_backend::parse_edid;
use tessera_backend_bridge::{KERNEL_PORTS, kernel_edid};
use tessera_backend_test_support::assert_eq;
use tessera_backend_test_support::contract::monitors::edid;

/// A folder like the one of the kernel, with these entries: name, status and EDID.
fn ports(entries: &[(&str, &str, &[u8])]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().expect("a folder");
    fs::write(folder.path().join("version"), "drm 1.1.0 20060810").expect("version");
    for (name, status, edid) in entries {
        let entry = folder.path().join(name);
        fs::create_dir(&entry).expect("an entry");
        fs::write(entry.join("status"), format!("{status}\n")).expect("status");
        fs::write(entry.join("edid"), edid).expect("edid");
    }
    folder
}

fn key(entries: &[(&str, &str, &[u8])], port: &str) -> Option<String> {
    kernel_edid(ports(entries).path(), port).map(|identity| identity.key())
}

#[test]
fn the_edid_of_the_one_connected_port_is_read() {
    let (dell, panel) = (edid("DEL", 0xa0b1, 7), edid("BOE", 0x0a1b, 0));
    let entries: &[(&str, &str, &[u8])] = &[
        ("card0", "connected", b""),
        ("card0-DP-1", "connected", &dell),
        ("card1-eDP-1", "connected", &panel),
        ("card1-DP-1", "disconnected", &panel),
        ("card1-DP-11", "connected", &panel),
        ("renderD128-DP-1", "connected", &panel),
    ];
    assert_eq!(key(entries, "DP-1").as_deref(), Some("del-a0b1-00000007"));
    assert_eq!(key(entries, "eDP-1").as_deref(), Some("boe-0a1b"));
}

#[test]
fn a_port_without_one_certain_edid_has_no_facts() {
    let dell = edid("DEL", 0xa0b1, 7);
    let mut broken = dell.clone();
    broken[0] = 1;
    let two: &[(&str, &str, &[u8])] = &[
        ("card0-DP-1", "connected", &dell),
        ("card1-DP-1", "connected", &dell),
    ];
    assert_eq!(key(two, "DP-1"), None, "two ports have this name");
    for (status, bytes) in [
        ("disconnected", &dell[..]),
        ("unknown", &dell[..]),
        ("connected", &[]),
        ("connected", &broken[..]),
    ] {
        assert_eq!(key(&[("card0-DP-1", status, bytes)], "DP-1"), None);
    }
    for unlisted in ["DP-2", "None", "WRITEBACK", "", "../card0-DP-1"] {
        assert_eq!(key(&[("card0-DP-1", "connected", &dell)], unlisted), None);
    }
    assert_eq!(kernel_edid(Path::new("/no/such/folder"), "DP-1"), None);
}

/// The ports of this computer, when it has any with an EDID. Prints how many, never a number.
#[test]
fn the_real_ports_give_what_their_bytes_say() {
    let mut read = 0;
    for entry in fs::read_dir(KERNEL_PORTS).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((_, port)) = name.split_once('-') else {
            continue;
        };
        let connected = fs::read_to_string(entry.path().join("status"));
        if !connected.is_ok_and(|status| status.trim() == "connected") {
            continue;
        }
        let expected = parse_edid(&fs::read(entry.path().join("edid")).unwrap_or_default());
        assert!(
            kernel_edid(Path::new(KERNEL_PORTS), port) == expected,
            "the reader and the bytes differ"
        );
        read += usize::from(expected.is_some());
    }
    eprintln!("KERNEL_EDID read {read}");
}
