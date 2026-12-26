// SPDX-License-Identifier: GPL-3.0-or-later
//! The RandR read path of a real `Xfwm4Session` over the scripted server.
//!
//! The server negotiates RandR 1.4, so the session takes its physical-output path: one
//! monitor per connected output driving a CRTC, identity from the connector (no EDID), and
//! the rotation of that CRTC. These pin what the conformance kit's output checks read.

use std::sync::Arc;

use tessera_backend::facets::{OutputEnumeration, OutputGeometry};
use tessera_core::geometry::Rotation;
use x11rb::protocol::randr::Rotation as X11Rotation;

use crate::scripted_x::{Script, ScriptOutput, SystemClock, session_with_outputs};

const DP1: u32 = 0x200;
const HDMI1: u32 = 0x201;

/// Two outputs side by side inside the root, left to right as `x` states them: the listing
/// order follows the geometry. An output whose frame falls outside the root is not a monitor.
fn script(x: [i16; 2]) -> Script {
    Script {
        outputs: vec![
            ScriptOutput {
                id: DP1,
                crtc: 0x300,
                name: "DP-1",
                x: x[0],
                y: 0,
                width: 960,
                height: 1080,
                rotation: X11Rotation::ROTATE0,
                primary: true,
                edid: None,
            },
            ScriptOutput {
                id: HDMI1,
                crtc: 0x301,
                name: "HDMI-1",
                x: x[1],
                y: 0,
                width: 960,
                height: 720,
                rotation: X11Rotation::ROTATE90,
                primary: false,
                edid: None,
            },
        ],
        ..Script::default()
    }
}

#[test]
fn the_session_lists_the_scripted_outputs_in_spatial_order() {
    let (session, _server, _thread) = session_with_outputs(script([0, 960]), Arc::new(SystemClock));
    let outputs = session.outputs().expect("output enumeration");
    let names: Vec<&str> = outputs.iter().map(|info| info.name.as_str()).collect();
    assert_eq!(names, ["DP-1", "HDMI-1"]);
    assert!(outputs[0].primary);
    assert!(outputs.iter().all(|info| info.connected));
    assert_ne!(outputs[0].output, outputs[1].output);
}

#[test]
fn the_session_reports_the_rotation_its_crtc_states() {
    let (session, _server, _thread) = session_with_outputs(script([0, 960]), Arc::new(SystemClock));
    let outputs = session.outputs().expect("output enumeration");
    assert_eq!(
        session.rotation(outputs[0].output).expect("rotation"),
        Rotation::Normal
    );
    assert_eq!(
        session.rotation(outputs[1].output).expect("rotation"),
        Rotation::Rotate90
    );
}

/// The identity of an output is its connector, so swapping the two outputs' positions
/// reorders the listing without changing which id names which display.
#[test]
fn an_output_keeps_its_identity_when_the_listing_is_reordered() {
    let (before, _server, _thread) = session_with_outputs(script([0, 960]), Arc::new(SystemClock));
    let (after, _server, _thread) = session_with_outputs(script([960, 0]), Arc::new(SystemClock));

    let listing = |session: &tessera_backend_x11::session_internals::Xfwm4Session| {
        session
            .outputs()
            .expect("output enumeration")
            .into_iter()
            .map(|info| (info.name, info.output))
            .collect::<Vec<_>>()
    };
    let before = listing(&before);
    let after = listing(&after);

    assert_eq!(
        before
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["DP-1", "HDMI-1"]
    );
    assert_eq!(
        after
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["HDMI-1", "DP-1"]
    );
    for (name, output) in &before {
        let again = after
            .iter()
            .find(|(other, _)| other == name)
            .expect("the same display is listed after the reorder");
        assert_eq!(*output, again.1, "{name} kept its id across the reorder");
    }
}
