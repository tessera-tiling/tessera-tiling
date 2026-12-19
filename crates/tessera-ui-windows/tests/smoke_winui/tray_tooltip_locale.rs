// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray icon's tooltip reads the organization state and the layout in the session's
//! language, and follows them when they change. The reader is UI Automation: the
//! notification-area button carries the tooltip as its name. Needs a Windows desktop session
//! with Explorer running; off Windows this file is empty (UNRUN).
use crate::common;

use std::sync::Arc;
use std::time::Duration;

use common::uia::{desktop_button_names, tray_icon_center, wait_until};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::{TrayHost, TrayMenuModel};
use tessera_ui_windows::Win32RuntimeAdapter;

const APPEAR: Duration = Duration::from_secs(30);

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tray_tooltip_reads_state_and_layout_in_portuguese_and_follows_them() {
    let adapter = Win32RuntimeAdapter::new();
    let layouts = vec![LayoutId::Column, LayoutId::Grid];
    let off = TrayMenuModel::new(false, LayoutId::Column, layouts.clone());
    let tray = adapter
        .create_tray(
            off.icon(),
            &tray_menu(&off),
            Arc::new(Localizer::with_locale("pt-BR")),
            Arc::new(|_| {}),
            DrawnValues::DEFAULT,
        )
        .expect("the tray icon is created");
    let shows = |tooltip: &str| {
        wait_until(APPEAR, || {
            tray_icon_center(tooltip)?;
            desktop_button_names()
                .iter()
                // The shell keeps earlier tooltips of this program's icon in the button's
                // name and appends the one it shows last.
                .any(|name| name.ends_with(tooltip))
                .then_some(())
        })
        .is_some()
    };
    let first = "Tessera: Organização desativada, layout Colunas";
    assert!(
        shows(first),
        "the shell shows {first:?}; desktop buttons: {:?}",
        desktop_button_names()
    );

    let on = TrayMenuModel::new(true, LayoutId::Grid, layouts);
    tray.update(on.icon(), &tray_menu(&on), &DrawnValues::DEFAULT)
        .expect("the tray takes the new state");
    let second = "Tessera: Organização ativa, layout Grade";
    assert!(
        shows(second),
        "the tooltip follows the state and the layout to {second:?}; desktop buttons: {:?}",
        desktop_button_names()
    );
}
