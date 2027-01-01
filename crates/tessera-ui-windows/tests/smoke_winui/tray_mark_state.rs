// SPDX-License-Identifier: GPL-3.0-or-later
//! The notification area shows the mark of the state in force, and changes it when the state
//! changes. The reader is the screen: the pixels around the notification-area button that carries
//! the tooltip of the state are compared with the approved mark of each state. Needs a Windows
//! desktop session with Explorer running. `TESSERA_ARTWORK_SCALE=1` (default) or `2` names the
//! real display scale; off Windows this file is empty (UNRUN).
use crate::common;

use std::sync::Arc;
use std::time::Duration;

use common::uia::{desktop_button_names, live_window, tray_icon_center, wait_until};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tooltip_text, tray_menu};
use tessera_ui::tray::{ICON_SIZES, TrayIcon, icon_rgba};
use tessera_ui::{TrayHost, TrayMenuModel};
use tessera_ui_windows::Win32RuntimeAdapter;
use windows::Win32::Foundation::RECT;

const APPEAR: Duration = Duration::from_secs(30);
/// Search distance in logical pixels around the notification-area button's centre.
const REACH: usize = 6;

/// The mean difference of a colour channel between the screen and the mark of `icon`, at the
/// place around `center` where the two are nearest. Only the opaque pixels of the mark count.
fn distance(screen: &[Vec<(u8, u8, u8)>], icon: TrayIcon, size: usize, reach: usize) -> u32 {
    let side = ICON_SIZES[size] as usize;
    let mark = icon_rgba(icon)[size].as_chunks::<4>().0;
    let at = |left: usize, top: usize| {
        let (mut sum, mut count) = (0, 0);
        for (index, &[r, g, b, alpha]) in mark.iter().enumerate() {
            if alpha == 255 {
                let seen = screen[top + index / side][left + index % side];
                sum += u32::from(seen.0.abs_diff(r))
                    + u32::from(seen.1.abs_diff(g))
                    + u32::from(seen.2.abs_diff(b));
                count += 3;
            }
        }
        sum / count
    };
    (0..=2 * reach)
        .flat_map(|top| (0..=2 * reach).map(move |left| (left, top)))
        .map(|(left, top)| at(left, top))
        .min()
        .expect("a place")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tray_mark_follows_the_state() {
    let _live = live_window();
    let scale: usize = std::env::var("TESSERA_ARTWORK_SCALE").map_or(1, |value| {
        value
            .parse()
            .expect("TESSERA_ARTWORK_SCALE must be an integer")
    });
    assert!(scale == 1 || scale == 2, "expected 1x or 2x display");
    let side = ICON_SIZES[0] as usize * scale;
    let size = ICON_SIZES
        .iter()
        .position(|&value| value as usize == side)
        .expect("a tray size");
    let reach = REACH * scale;
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let model = |on| TrayMenuModel::new(on, LayoutId::Grid, vec![LayoutId::Grid]);
    let first = model(false);
    let tray = adapter
        .create_tray(
            first.icon(),
            &tray_menu(&first),
            Arc::new(Localizer::with_locale("en")),
            Arc::new(|_| {}),
            DrawnValues::DEFAULT,
        )
        .expect("the tray icon is created");
    for (on, icon, other) in [
        (false, TrayIcon::Disabled, TrayIcon::Enabled),
        (true, TrayIcon::Enabled, TrayIcon::Disabled),
        (false, TrayIcon::Disabled, TrayIcon::Enabled),
    ] {
        let state = model(on);
        assert_eq!(state.icon(), icon);
        let tree = tray_menu(&state);
        tray.update(icon, &tree, &DrawnValues::DEFAULT)
            .expect("the tray takes the state");
        let tooltip = tooltip_text(&tree, &localizer);
        let mut last = None;
        let shown = wait_until(APPEAR, || {
            let (x, y) = tray_icon_center(&tooltip)?;
            let half = (side / 2 + reach) as i32;
            let screen = super::winui_page_states::grab(RECT {
                left: x - half,
                top: y - half,
                right: x + half,
                bottom: y + half,
            });
            let seen = (
                distance(&screen, icon, size, reach),
                distance(&screen, other, size, reach),
            );
            last = Some(seen);
            // The other mark is far from the one on screen: no ground passes for a mark.
            (seen.0 <= 16 && seen.1 >= 2 * seen.0.max(12)).then_some(())
        });
        println!(
            "tray mark {icon:?} at {scale}x ({side}px): distance to it and to the other {last:?}"
        );
        assert!(
            shown.is_some(),
            "the notification area shows {icon:?} ({tooltip:?}): {last:?}; desktop buttons: {:?}",
            desktop_button_names()
        );
    }
}
