// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::path::Path;

#[test]
fn an_output_not_marked_primary_stays_unmarked() {
    let page: KWinSnapshotPage = serde_json::from_str(r#"{"epoch":1,"page_index":0,"total_pages":1,"windows":[],"outputs":[{"id":1,"name":"test","geometry":{"x":0,"y":0,"width":800,"height":600},"work_area":null,"scale":1,"primary":false}],"active_workspace":1,"workspaces_count":1,"focused_window":null}"#).unwrap();
    let snapshot = assemble(&[page], Path::new("/no/ports")).unwrap();
    assert!(!snapshot.snapshot.outputs[0].primary);
}

#[test]
fn bounding_box_is_none_when_outputs_have_no_usable_frame() {
    assert_eq!(bounding_box(&[]), None);
    let no_frame = OutputInfo {
        identity: None,
        output: OutputId::new(1),
        name: "eDP-1".to_owned(),
        frame: None,
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        primary: true,
        connected: true,
        connector: None,
    };
    assert_eq!(bounding_box(std::slice::from_ref(&no_frame)), None);
    let with_frame = OutputInfo {
        frame: Rect::new(0, 0, 1920, 1080),
        ..no_frame
    };
    assert_eq!(bounding_box(&[with_frame]), Rect::new(0, 0, 1920, 1080));
}
