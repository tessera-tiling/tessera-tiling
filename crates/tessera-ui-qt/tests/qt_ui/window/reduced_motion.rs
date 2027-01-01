// SPDX-License-Identifier: GPL-3.0-or-later
//! The animation speed of KDE, changed while the program runs: what the notice card and the
//! picture of a layout do with it.
//!
//! The library reads the speed from the settings of KDE in its KDE style, so the test runs in a
//! child with that style and with settings of its own.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::hud::{Hud, HudNotice, HudSurface};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::hud::QtHud;
use tessera_ui_qt::platform::shim;

use crate::support::fixtures::{OpenWindow, Probe};
use crate::support::{self, rerun};

const CHILD: &str = "TESSERA_QT_REDUCED_MOTION_CHILD";
const PICTURE: &str = "layout-detail-preview";

/// Writes the animation speed to the `kdeglobals` of `config` and tells the running programs.
fn set_animation_speed(config: &Path, factor: &str) {
    let status = Command::new("kwriteconfig6")
        .env("XDG_CONFIG_HOME", config)
        .args(["--notify", "--file", "kdeglobals", "--group", "KDE"])
        .args(["--key", "AnimationDurationFactor", factor])
        .status()
        .expect("kwriteconfig6 runs");
    assert!(status.success(), "kwriteconfig6: {status}");
}

fn check(config: &Path) {
    let open = OpenWindow::builder().locale("en").open();
    assert!(open.root.set_text("preferences", "fixedWidth", "1120"));
    open.show(SectionId::Layouts);
    let hud = QtHud::detached(
        Duration::from_secs(60),
        std::sync::Arc::new(Localizer::with_locale("en")),
        DrawnValues::DEFAULT,
    );
    hud.place_within(Rect::new(0, 0, 1280, 800).expect("a work area"));
    let notice = Hud::tree(&HudNotice::told(Level::Info, "Tall"));
    hud.show(&notice);
    let card = support::track(shim::top_window("hud")).expect("the HUD window is loaded");
    let faded = f64::from(DrawnValues::DEFAULT.hud.fade_in_scale_percent) / 100.0;

    for (factor, less) in [("1", false), ("0", true), ("1", false)] {
        set_animation_speed(config, factor);
        let told = less.to_string();
        assert!(
            support::until(|| {
                card.text("hud", "lessMotion") == told
                    && open.text(PICTURE, "reducedMotion") == told
            }),
            "the open windows never heard of the speed {factor}"
        );
        hud.show(&notice);
        let first = (card.number("card", "opacity"), card.number("card", "scale"));
        let expected = if less { (1.0, 1.0) } else { (0.0, faded) };
        assert_eq!(
            first, expected,
            "speed {factor}: the first frame of the card"
        );

        assert!(support::until(|| open.text(PICTURE, "ready") == "true"));
        // The picture of the new speed replaces the one before it in a frame of its own.
        support::settle();
        let side = |property| open.number(PICTURE, property).round() as u32;
        let (width, height) = (side("width"), side("height"));
        let paint = || {
            open.root
                .item_rgba(PICTURE, width, height)
                .expect("the picture paints")
        };
        let before = paint();
        assert!(
            before.iter().any(|channel| *channel != 0),
            "an empty picture"
        );
        if less {
            shim::process_events(Duration::from_millis(500));
            assert!(before == paint(), "the picture moves with the motion off");
        } else {
            assert!(
                support::until(|| before != paint()),
                "the picture stands still"
            );
        }
    }
    hud.destroy();
}

crate::support::qt_tests! {
    /// Red when the speed is read once at the start, when the card then still fades in, and when
    /// the picture of a layout still moves.
    fn the_card_and_the_layout_picture_follow_the_animation_speed_of_kde_at_once() {
        const TEST: &str = "the_card_and_the_layout_picture_follow_the_animation_speed_of_kde_at_once";
        if let Some(config) = std::env::var_os(CHILD) {
            return check(Path::new(&config));
        }
        if Command::new("kwriteconfig6").arg("--version").output().is_err() {
            return support::skip_test(TEST, "kwriteconfig6 is not installed");
        }
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
            return support::skip_test(TEST, "KDE announces its settings on a session bus");
        }
        let config = tempfile::tempdir().expect("settings of its own");
        let name = format!("{}::{TEST}", module_path!());
        let home = config.path().as_os_str();
        let envs = [
            (CHILD, home),
            ("XDG_CONFIG_HOME", home),
            ("QT_QUICK_CONTROLS_STYLE", "org.kde.desktop".as_ref()),
        ];
        let status = rerun::rerun_with_env(&["--exact", &name], &envs, &[]);
        assert!(status.success(), "{name} failed in its child run: {status}");
    }
}
