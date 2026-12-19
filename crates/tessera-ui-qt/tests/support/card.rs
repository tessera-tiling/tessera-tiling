// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page's cards and the main-pane controls in them stay inside the panel (shared by
//! the offscreen probes of `qt_ui` and the real window of `x11`).

use tessera_core::layout::LayoutId;
use tessera_ui_qt::platform::shim::Root;

use super::wait_for;

/// Every card of the gallery ends inside the gallery, the gallery and the detail card inside
/// the `panel`, and the main-pane controls of the card shown end inside their area and their
/// area inside the detail card; `what` names the case in the failure message.
pub fn assert_card_inside_panel(root: &Root, what: &str) {
    let n = |object: &str, property: &str| -> f64 {
        wait_for(&format!("{object}.{property}"), || {
            root.text_of(object, property)
        })
        .parse()
        .unwrap_or_else(|_| panic!("{object}.{property} is not a number"))
    };
    let panel = n("panel", "width");
    let gallery = n("layouts-gallery", "width");
    assert!(
        gallery <= panel + 0.5,
        "{what}: the gallery is {gallery} wide, the panel is {panel}"
    );
    let mut drawn = 0;
    for layout in LayoutId::ALL {
        let name = format!("layout-card-{}", layout.key());
        if root.text_of(&name, "width").is_none() {
            continue;
        }
        drawn += 1;
        let end = n(&name, "x") + n(&name, "width");
        assert!(
            end <= gallery + 0.5,
            "{what}: {name} ends at {end}, the gallery is {gallery} wide"
        );
    }
    assert!(drawn > 0, "{what}: the gallery shows a card");
    let detail = n("layouts-detail", "width");
    assert!(
        detail <= panel + 0.5,
        "{what}: the detail is {detail} wide, the panel is {panel}"
    );
    let knobs = n("layout-detail-knobs", "width");
    assert!(
        knobs <= detail + 0.5,
        "{what}: the main-pane area is {knobs} wide, the detail is {detail}"
    );
    for knob in [
        "layout-knob-session.main-pane-count",
        "layout-knob-session.main-pane-ratio-slider",
    ] {
        if root.text_of(knob, "width").is_none() {
            continue;
        }
        let end = n(knob, "x") + n(knob, "width");
        assert!(
            end <= knobs + 0.5,
            "{what}: {knob} ends at {end}, its area is {knobs} wide"
        );
    }
}
