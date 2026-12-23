// SPDX-License-Identifier: Elastic-2.0
mod common;

use common::*;
use tessera_license::verify;

fn shown(name: &str) -> Option<String> {
    let key = sign(1, &payload("k2", "i", name));
    verify(&key, &[trusted("k2", 1)])
        .unwrap()
        .holder()
        .map(String::from)
}

#[test]
fn bidi_invisible_and_control_characters_are_removed() {
    let name = "A\u{202E}B\u{2066}C\u{200B}D\u{7}E\u{61C}F\u{200E}G\u{2060}H\u{FEFF}I\u{90}J";
    assert_eq!(shown(name).as_deref(), Some("ABCDEFGHIJ"));
}

#[test]
fn joiners_are_kept() {
    let name = "\u{1F469}\u{200D}\u{1F4BB} a\u{200C}b";
    assert_eq!(shown(name).as_deref(), Some(name));
}

#[test]
fn line_breaks_and_runs_of_space_collapse() {
    assert_eq!(shown("A\n\n  B\t C").as_deref(), Some("A B C"));
}

#[test]
fn name_is_cut_to_64_code_points() {
    assert_eq!(shown(&"\u{E9}".repeat(100)).unwrap().chars().count(), 64);
}

#[test]
fn emoji_name_is_cut_without_splitting_a_code_point() {
    let shown = shown(&"\u{1F600}".repeat(70)).unwrap();
    assert_eq!(shown, "\u{1F600}".repeat(64));
}

#[test]
fn empty_result_has_no_holder() {
    assert_eq!(shown("\u{202E}\u{200B}  "), None);
    assert_eq!(shown(""), None);
}
