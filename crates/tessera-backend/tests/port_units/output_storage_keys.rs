// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeSet;

use tessera_backend::{
    OutputHandle, OutputId, OutputInfo, OutputStorageKey, first_active_rotation,
    first_output_identity, fullscreen_output_for_frame, hide_serial_numbers,
    output_id_from_identity, output_storage_keys, parse_edid,
};
use tessera_backend_test_support::assert_eq;
use tessera_backend_test_support::contract::fakes::snapshot;
use tessera_backend_test_support::contract::monitors::edid;

const DELL: Option<(&str, u16, u32)> = Some(("DEL", 0xa0b1, 0x0012_ab34));
const PANEL: Option<(&str, u16, u32)> = Some(("BOE", 0x0a1b, 0));

type SavedMonitor = (&'static str, &'static [&'static str], Option<&'static str>);

const ONE: &[SavedMonitor] = &[(
    "del-a0b1-0012ab34",
    &[
        "del-a0b1-0012ab34",
        "del-a0b1-0012ab34-dp-1",
        "port-dp-1",
        "DP-1",
        "Display 1",
    ],
    Some("del-a0b1-0012ab34-dp-1"),
)];
const TWO: &[SavedMonitor] = &[
    ONE[0],
    (
        "boe-0a1b",
        &[
            "boe-0a1b",
            "boe-0a1b-edp-1",
            "port-edp-1",
            "eDP-1",
            "Display 2",
        ],
        Some("boe-0a1b-edp-1"),
    ),
];
const TWINS: &[SavedMonitor] = &[
    (
        "del-a0b1-0012ab34-dp-1",
        &[
            "del-a0b1-0012ab34-dp-1",
            "port-dp-1",
            "DP-1",
            "del-a0b1-0012ab34",
            "Display 1",
        ],
        None,
    ),
    (
        "del-a0b1-0012ab34-dp-2",
        &[
            "del-a0b1-0012ab34-dp-2",
            "port-dp-2",
            "DP-2",
            "del-a0b1-0012ab34",
            "Display 2",
        ],
        None,
    ),
];
const NO_EDID: &[SavedMonitor] = &[("port-dp-1", &["port-dp-1", "DP-1", "Display 1"], None)];

#[rstest::rstest]
#[case::one(&["DP-1"], &[DELL], ONE)]
#[case::different_monitors(&["DP-1", "eDP-1"], &[DELL, PANEL], TWO)]
#[case::equal_monitors(&["DP-1", "DP-2"], &[DELL, DELL], TWINS)]
#[case::no_edid(&["DP-1"], &[None], NO_EDID)]
fn saved_monitor_layouts_and_rules_keep_their_keys_and_alias_order(
    #[case] connectors: &[&str],
    #[case] identities: &[Option<(&str, u16, u32)>],
    #[case] expected: &[SavedMonitor],
) {
    let outputs: Vec<_> = connectors
        .iter()
        .zip(identities)
        .map(|(connector, identity)| output(connector, *identity))
        .collect();
    let observed: Vec<_> = outputs
        .iter()
        .enumerate()
        .map(|(index, output)| {
            let mut handle =
                OutputHandle::from_identity(output.connector.as_deref(), Some(&output.name))
                    .expect("the output has a connector");
            handle.older_keys = vec![format!("Display {}", index + 1)];
            (output, handle)
        })
        .collect();
    let keys = output_storage_keys(&observed);
    assert_eq!(keys.len(), expected.len());
    for (found, &(key, names, with_handle)) in keys.iter().zip(expected) {
        assert_eq!(found.key, key);
        assert_eq!(found.names, names);
        assert_eq!(found.with_handle.as_deref(), with_handle);
    }
}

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

fn names(outputs: &[OutputInfo], at: usize) -> Vec<String> {
    keys(outputs).swap_remove(at).names
}

/// The key is the last thing that was saved, so no older name comes before it.
#[test]
fn a_monitor_without_a_twin_reads_its_key_first() {
    let monitor = [output("DP-1", DELL)];
    assert_eq!(
        keys(&monitor),
        [OutputStorageKey {
            key: "del-a0b1-0012ab34".into(),
            names: vec![
                "del-a0b1-0012ab34".into(),
                "del-a0b1-0012ab34-dp-1".into(),
                "port-dp-1".into(),
                "DP-1".into(),
            ],
            with_handle: Some("del-a0b1-0012ab34-dp-1".into()),
        }]
    );
    assert_eq!(names(&[output("DP-1", None)], 0), ["port-dp-1", "DP-1"]);
}

#[test]
fn a_twin_reads_the_name_of_both_after_the_names_of_its_port() {
    let twins = [output("DP-1", DELL), output("DP-2", DELL)];
    assert_eq!(
        names(&twins, 1),
        [
            "del-a0b1-0012ab34-dp-2",
            "port-dp-2",
            "DP-2",
            "del-a0b1-0012ab34",
        ]
    );
    assert_eq!(keys(&twins)[1].with_handle, None);
}

#[test]
fn the_older_keys_of_the_adapter_come_last() {
    for (monitors, key) in [
        (vec![DELL], "del-a0b1-0012ab34"),
        (vec![DELL, DELL], "del-a0b1-0012ab34"),
        (vec![None], "37D8832A"),
    ] {
        let outputs: Vec<_> = ["37D8832A", "9AA1B2C3"]
            .into_iter()
            .zip(monitors)
            .map(|(handle, numbers)| output(handle, numbers))
            .collect();
        let listed: Vec<_> = outputs
            .iter()
            .map(|output| {
                let mut handle = OutputHandle::of(output);
                handle.older_keys = vec!["Display 7".into(), "Studio Display".into()];
                (output, handle)
            })
            .collect();
        let names = output_storage_keys(&listed).swap_remove(0).names;
        assert_eq!(names[names.len() - 2..], ["Display 7", "Studio Display"]);
        assert!(names.contains(&key.to_owned()), "{names:?}");
    }
}

/// A monitor named like the key of another one does not get the entries of that one.
#[test]
fn the_key_of_a_connected_monitor_is_no_name_of_another() {
    let monitors = [output("DP-1", DELL), output("del-a0b1-0012ab34", None)];
    assert_eq!(names(&monitors, 0)[0], "del-a0b1-0012ab34");
    assert_eq!(names(&monitors, 1), ["port-del-a0b1-0012ab34"]);
}

#[test]
fn a_log_line_shows_no_serial_number() {
    let outputs = [output("DP-1", DELL)];
    assert!(!format!("{:?}", keys(&outputs)).contains("0012ab34"));
    assert_eq!(
        hide_serial_numbers("tessera-workspace-layouts[2].outputs.del-a0b1-0012ab34-dp-1: é"),
        "tessera-workspace-layouts[2].outputs.del-a0b1-********-dp-1: é"
    );
    for text in ["", "del-a0b1", "del-a0b1-dp-1", "port-dp-1 and more text"] {
        assert_eq!(hide_serial_numbers(text), text);
    }
}

#[test]
fn output_id_prefers_a_reported_identity_and_rejects_a_blank_fallback() {
    assert_eq!(
        output_id_from_identity(Some("uuid-1"), Some("Display 1")),
        Some(OutputId::from_stable_key("uuid-1"))
    );
    assert_eq!(
        output_id_from_identity(None, Some("Display 1")),
        Some(OutputId::from_stable_key("Display 1"))
    );
    assert_eq!(output_id_from_identity(None, Some("")), None);
    assert_eq!(output_id_from_identity(None, None), None);
}

#[test]
fn fullscreen_output_uses_the_frame_center_and_has_no_miss_fallback() {
    let mut first = output("DP-1", None);
    first.frame = Some(tessera_core::geometry::Rect::new(0, 0, 100, 100).unwrap());
    let mut second = output("HDMI-1", None);
    second.frame = Some(tessera_core::geometry::Rect::new(100, 0, 100, 100).unwrap());
    let outputs = [first, second];
    let on_second = tessera_core::geometry::Rect::new(90, 20, 30, 30).unwrap();
    let outside = tessera_core::geometry::Rect::new(500, 500, 20, 20).unwrap();
    assert_eq!(
        fullscreen_output_for_frame(on_second, &outputs),
        Some(OutputId::from_stable_key("HDMI-1"))
    );
    assert_eq!(fullscreen_output_for_frame(outside, &outputs), None);
}

#[test]
fn output_rotation_uses_the_first_active_crtc_or_normal() {
    use tessera_core::geometry::Rotation;
    assert_eq!(
        first_active_rotation::<&str>([
            Ok(None),
            Ok(Some(Rotation::Rotate90)),
            Ok(Some(Rotation::Rotate180)),
        ]),
        Ok(Rotation::Rotate90)
    );
    assert_eq!(
        first_active_rotation::<&str>([Ok(None), Ok(None)]),
        Ok(Rotation::Normal)
    );
}

#[test]
fn logical_monitor_identity_uses_only_the_first_output_edid() {
    let first = parse_edid(&edid("DEL", 0xa0b1, 0x0012_ab34)).unwrap();
    let second = parse_edid(&edid("BOE", 0x0a1b, 0)).unwrap();
    assert_eq!(
        first_output_identity::<&str>([Ok(Some(first.clone())), Ok(Some(second))]).unwrap(),
        Some(first)
    );
    assert_eq!(
        first_output_identity::<&str>([
            Ok(None),
            Ok(Some(parse_edid(&edid("BOE", 0x0a1b, 0)).unwrap())),
        ])
        .unwrap(),
        None
    );
}

#[test]
fn output_handle_prefers_identity_then_nonempty_name() {
    let handle =
        |preferred, name| OutputHandle::from_identity(preferred, name).map(|output| output.handle);
    assert_eq!(
        handle(Some("uuid-1"), Some("Display 1")),
        Some("uuid-1".to_owned())
    );
    assert_eq!(
        handle(None, Some("Display 1")),
        Some("Display 1".to_owned())
    );
    assert_eq!(handle(None, None), None);
}

#[test]
fn shared_output_values_keep_reservations_and_unscaled_x11_outputs_explicit() {
    assert_eq!(
        tessera_backend::TESSERA_COMPUTED_WORK_AREA_SOURCE,
        tessera_backend::facets::WorkAreaSource::TesseraComputedFromReservations
    );
    assert_eq!(
        tessera_backend::X11_PIXEL_SCALE,
        tessera_core::geometry::RationalScale::ONE
    );
}
