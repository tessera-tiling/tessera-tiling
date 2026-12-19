// SPDX-License-Identifier: GPL-3.0-or-later
//! Output contract of the private Xorg dummy harness, where RandR refuses what
//! the dummy driver cannot do. Ignored by default; they require
//! `TESSERA_X11_DUMMY_HARNESS=1` and a live xfwm4 on DISPLAY
//! (the `x11-dummy` live session).
//!
//! Evidence (xrandr on the dummy driver, probe of B12):
//! - `--rotate left` and `--reflect x`: "cannot use rotation", exit 1.
//! - `--scale 2x2`, `--scale 1.5x1.5`, `--transform`: X BadValue from
//!   RRSetCrtcTransform, exit 1.
//! - `--props DUMMY0`: no EDID property on either output.
//!
//! So rotation and fractional scale are not reachable on the dummy driver and
//! are tested as refusals: the refused command must fail, and Tessera must still
//! read the untouched state (`Rotation::Normal`, `RationalScale::ONE`). A
//! non-zero rotation or scale is not simulated here.
//!
//! EDID-based identity is not reachable either: the dummy outputs have no EDID,
//! so their `OutputId` must come from the connector name alone. The EDID branch
//! of the backend is covered only by its unit tests.

#![cfg(target_os = "linux")]

use crate::common;

use common::{PRIMARY, SECONDARY, snapshot};
use tessera_core::geometry::{RationalScale, Rotation};

/// Refused by the dummy driver; each must exit non-zero.
const REFUSED: &[&[&str]] = &[
    &["--output", PRIMARY, "--rotate", "left"],
    &["--output", PRIMARY, "--reflect", "x"],
    &["--output", PRIMARY, "--scale", "2x2"],
    &["--output", PRIMARY, "--scale", "1.5x1.5"],
    &["--output", PRIMARY, "--transform", "1.5,0,0,0,1.5,0,0,0,1"],
];

/// Runs `xrandr` with `args` and asserts that the server refused it.
fn assert_refused(args: &[&str]) {
    let status = common::xrandr_status(args);
    assert!(
        !status.success(),
        "xrandr {args:?} was accepted; the dummy driver is expected to refuse it"
    );
}

#[test]
#[ignore = "needs TESSERA_X11_DUMMY_HARNESS=1 + 2 connected dummy outputs + live xfwm4"]
fn refused_rotation_and_scale_leave_tessera_state_untouched() {
    let Some(_live) = common::live_or_unrun() else {
        return;
    };
    if !common::require_dummy_harness() {
        return;
    }
    let session = common::open_registry_session();

    let before = snapshot(&session);
    common::require_outputs(&before.keys().collect::<Vec<_>>(), 2);

    for args in REFUSED {
        assert_refused(args);
    }

    let geometry = session
        .output_geometry()
        .expect("Xfwm4Session must expose OutputGeometry");
    for name in [PRIMARY, SECONDARY] {
        let (id, _) = before[name];
        assert_eq!(
            geometry.rotation(id).expect("read rotation"),
            Rotation::Normal,
            "{name} rotation must stay Normal after refused rotate/reflect"
        );
        assert_eq!(
            geometry.scale(id).expect("read scale"),
            RationalScale::ONE,
            "{name} scale must stay 1:1 after refused scale/transform"
        );
    }

    // Refusals must not move or resize outputs either. A new session reads the
    // server; the cache `before` filled would answer from memory.
    assert_eq!(
        snapshot(&common::open_registry_session()),
        before,
        "refused commands changed output ids or frames"
    );
}
