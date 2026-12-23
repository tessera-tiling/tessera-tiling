// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeSet;

use tessera_backend::{
    OutputHandle, OutputId, OutputInfo, OutputStorageKey, output_storage_keys, parse_edid,
};
use tessera_backend_test_support::assert_eq;
use tessera_backend_test_support::contract::fakes::snapshot;
use tessera_backend_test_support::contract::monitors::edid;

const DELL: Option<(&str, u16, u32)> = Some(("DEL", 0xa0b1, 0x0012_ab34));
const PANEL: Option<(&str, u16, u32)> = Some(("BOE", 0x0a1b, 0));

/// A connected monitor on `handle`.
fn output(handle: &str, numbers: Option<(&str, u16, u32)>) -> OutputInfo {
    OutputInfo {
        output: OutputId::from_stable_key(handle),
        name: "the same name on the screen".to_owned(),
        connector: Some(handle.to_owned()),
        identity: numbers
            .and_then(|(maker, product, serial)| parse_edid(&edid(maker, product, serial))),
        ..snapshot().outputs.remove(0)
    }
}

fn keys(outputs: &[OutputInfo]) -> Vec<OutputStorageKey> {
    let outputs: Vec<_> = outputs
        .iter()
        .map(|output| (output, OutputHandle::of(output)))
        .collect();
    output_storage_keys(&outputs)
}

fn written(outputs: &[OutputInfo]) -> Vec<String> {
    keys(outputs).into_iter().map(|key| key.key).collect()
}

#[rstest::rstest]
#[case::a_serial("DP-1", DELL, "del-a0b1-0012ab34")]
#[case::no_serial("eDP-1", PANEL, "boe-0a1b")]
#[case::a_port("DP-1", None, "port-dp-1")]
#[case::a_windows_device(r"\\.\DISPLAY1", None, "port-display1")]
#[case::a_display_id("37D8832A-2D66", None, "port-37d8832a-2d66")]
#[case::free_text(" Mönitor  (2) ", None, "port-m-nitor-2")]
#[case::no_text("", None, "port-unnamed")]
#[case::no_letter("***", None, "port-unnamed")]
fn one_monitor(
    #[case] handle: &str,
    #[case] numbers: Option<(&str, u16, u32)>,
    #[case] expected: &str,
) {
    assert_eq!(written(&[output(handle, numbers)]), [expected]);
}

#[test]
fn an_output_without_a_connector_goes_by_its_name() {
    let unnamed = OutputInfo {
        connector: None,
        name: "A".to_owned(),
        ..output("DP-1", None)
    };
    assert_eq!(written(&[unnamed]), ["port-a"]);
}

#[test]
fn both_twins_get_their_port_and_the_order_changes_nothing() {
    let monitors = [
        output("DP-2", DELL),
        output("DP-1", DELL),
        output("eDP-1", PANEL),
    ];
    assert_eq!(
        written(&monitors),
        [
            "del-a0b1-0012ab34-dp-2",
            "del-a0b1-0012ab34-dp-1",
            "boe-0a1b",
        ]
    );
    let mut turned = monitors.clone();
    turned.reverse();
    let mut expected = keys(&monitors);
    expected.reverse();
    assert_eq!(keys(&turned), expected);
}

/// Three handles that a key spells alike, and one that already ends in the number.
#[test]
fn keys_are_unique_in_every_order() {
    let mut monitors = ["DP 1", "DP-1", "dp-1", "DP-1-2"].map(|handle| output(handle, None));
    let of = |monitors: &[OutputInfo]| -> BTreeSet<(String, String)> {
        monitors
            .iter()
            .map(|monitor| monitor.connector.clone().unwrap())
            .zip(written(monitors))
            .collect()
    };
    let first = of(&monitors);
    let unique: BTreeSet<_> = first.iter().map(|(_, key)| key).collect();
    assert_eq!(unique.len(), 4, "{first:?}");
    assert!(unique.contains(&"port-dp-1".to_owned()));
    for _ in 0..monitors.len() {
        monitors.rotate_left(1);
        assert_eq!(of(&monitors), first);
    }
}

#[test]
fn a_key_has_only_lower_case_letters_digits_and_hyphens() {
    for handle in ["DP-1", r"\\.\DISPLAY1", "a+b:c/d*e", "Ünï", "-x-", ""] {
        for numbers in [None, DELL, PANEL] {
            let twins = [output(handle, numbers), output("other", numbers)];
            for key in written(&twins) {
                assert!(
                    key.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                        && !key.starts_with('-')
                        && !key.ends_with('-')
                        && !key.contains("--"),
                    "{key}"
                );
            }
        }
    }
}

/// The names that are read, in their order, for each form of the key.
#[test]
fn the_other_names_follow_in_a_fixed_order() {
    assert_eq!(
        keys(&[output("DP-1", DELL)]),
        [OutputStorageKey {
            key: "del-a0b1-0012ab34".into(),
            legacy: vec![
                "del-a0b1-0012ab34-dp-1".into(),
                "port-dp-1".into(),
                "DP-1".into(),
            ],
            retired: vec![],
        }]
    );
    let twins = keys(&[output("DP-1", DELL), output("DP-2", DELL)]);
    assert_eq!(
        twins[1].legacy,
        ["del-a0b1-0012ab34", "port-dp-2", "DP-2"],
        "a twin still reads the entry from the time when it was alone"
    );
    assert_eq!(keys(&[output("DP-1", None)])[0].legacy, ["DP-1"]);
}

#[test]
fn earlier_keys_come_last_and_only_the_ones_of_one_monitor_retire() {
    let display = output("DP-1", DELL);
    let handle = OutputHandle {
        handle: "37D8832A".into(),
        retired_keys: vec!["37D8832A".into(), "Display 7".into()],
        shared_keys: vec!["Studio Display".into()],
    };
    assert_eq!(
        output_storage_keys(&[(&display, handle)]),
        [OutputStorageKey {
            key: "del-a0b1-0012ab34".into(),
            legacy: vec![
                "del-a0b1-0012ab34-37d8832a".into(),
                "port-37d8832a".into(),
                "37D8832A".into(),
                "Display 7".into(),
                "Studio Display".into(),
            ],
            retired: vec!["37D8832A".into(), "Display 7".into()],
        }]
    );
}

/// A monitor named like the key of another one does not get the entries of that one.
#[test]
fn the_key_of_a_connected_monitor_is_no_other_name_of_another() {
    let monitors = [output("DP-1", DELL), output("del-a0b1-0012ab34", None)];
    let keys = keys(&monitors);
    assert_eq!(keys[0].key, "del-a0b1-0012ab34");
    assert_eq!(keys[1].key, "port-del-a0b1-0012ab34");
    assert_eq!(keys[1].legacy, Vec::<String>::new());
}
