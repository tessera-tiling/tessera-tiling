// SPDX-License-Identifier: GPL-3.0-or-later
//! The QML half for the looks that read the drawn values the window is handed: the
//! toast, and the Mouse shortcuts button. The window here is built with the probe's values, so
//! those items draw them; no value of the process stands in for them.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ChangeFailure, SectionId};
use tessera_ui_qt::palette;

crate::support::qt_tests! {
    /// Toast: a failed write floats a toast; its radius, paddings and fill are the probe's, as
    /// the live QML item reports them.
    fn the_toast_draws_the_probe_values() {
        let (probe, default) = (tessera_ui_test_support::test_support::DRAWN_PROBE, DrawnValues::DEFAULT);
        let open = OpenWindow::builder()
            .drawn(probe)
            .judge(|_, _| {
                Err(ChangeFailure::NotSaved {
                    message: "not saved".to_owned(),
                    detail: "disk full".to_owned(),
                })
            })
            .open();
        open.show(SectionId::Mouse);
        let row = open.row("general.focus-follows-mouse");
        let target = open.text(&row, "checked") != "true";
        assert!(open.root.set_text(&row, "checked", &target.to_string()));
        assert!(open.root.emit(&row, "toggled"));
        support::settle();
        assert_eq!(open.text("toast", "visible"), "true");

        let number = |object: &str, property: &str, probe: u32, default: u32| {
            let (read, value) = (open.number(object, property), f64::from(probe));
            assert_ne!(probe, default, "toast {property}: the probe equals the default");
            assert!((read - value).abs() < 0.51, "toast {property}: reads {read}, probe {value}");
        };
        let (values, was) = (probe.toast, default.toast);
        number("toast-background", "radius", values.pill_radius, was.pill_radius);
        number("toast", "leftPadding", values.padding_start, was.padding_start);
        number("toast", "rightPadding", values.padding_end, was.padding_end);
        number("toast", "topPadding", values.padding_block, was.padding_block);
        let fill = open.text("toast-background", "color");
        let (light, dark) = (
            palette::css(probe.light.toast_fill(Level::Failure), false),
            palette::css(probe.dark.toast_fill(Level::Failure), true),
        );
        assert!(
            fill.eq_ignore_ascii_case(&light) || fill.eq_ignore_ascii_case(&dark),
            "toast fill: reads {fill}, probe {light} (light) or {dark} (dark)"
        );
    }
}
