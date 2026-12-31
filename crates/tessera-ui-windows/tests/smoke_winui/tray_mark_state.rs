// SPDX-License-Identifier: GPL-3.0-or-later
//! The notification area shows the mark of the state in force, and changes it when the state
//! changes. The reader is the screen: the pixels around the notification-area button that carries
//! the tooltip of the state are compared with the approved mark of each state. Needs a Windows
//! desktop session at 100 % with Explorer running; off Windows this file is empty (UNRUN).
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
/// The side of the mark at 100 %, and how far from the centre of its button it is looked for.
const SIDE: usize = ICON_SIZES[0] as usize;
const REACH: usize = 6;

/// The mean difference of a colour channel between the screen and the mark of `icon`, at the
/// place around `center` where the two are nearest. Only the opaque pixels of the mark count.
fn distance(screen: &[Vec<(u8, u8, u8)>], icon: TrayIcon) -> u32 {
    let mark = icon_rgba(icon)[0].as_chunks::<4>().0;
    let at = |left: usize, top: usize| {
        let (mut sum, mut count) = (0, 0);
        for (index, &[r, g, b, alpha]) in mark.iter().enumerate() {
            if alpha == 255 {
                let seen = screen[top + index / SIDE][left + index % SIDE];
                sum += u32::from(seen.0.abs_diff(r))
                    + u32::from(seen.1.abs_diff(g))
                    + u32::from(seen.2.abs_diff(b));
                count += 3;
            }
        }
        sum / count
    };
    (0..=2 * REACH)
        .flat_map(|top| (0..=2 * REACH).map(move |left| (left, top)))
        .map(|(left, top)| at(left, top))
        .min()
        .expect("a place")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tray_mark_follows_the_state() {
    let _live = live_window();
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
            let half = (SIDE / 2 + REACH) as i32;
            let screen = super::winui_page_states::grab(RECT {
                left: x - half,
                top: y - half,
                right: x + half,
                bottom: y + half,
            });
            let seen = (distance(&screen, icon), distance(&screen, other));
            last = Some(seen);
            // The other mark is far from the one on screen: no ground passes for a mark.
            (seen.0 <= 16 && seen.1 >= 2 * seen.0.max(12)).then_some(())
        });
        println!("tray mark {icon:?}: distance to it and to the other {last:?}");
        assert!(
            shown.is_some(),
            "the notification area shows {icon:?} ({tooltip:?}): {last:?}; desktop buttons: {:?}",
            desktop_button_names()
        );
    }
}
