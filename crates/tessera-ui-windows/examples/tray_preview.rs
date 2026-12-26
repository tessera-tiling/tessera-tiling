// SPDX-License-Identifier: GPL-3.0-or-later
//! Shows the real tray icon with its menu, or the real layout notice, and stays up until the process
//! is stopped. It opens nothing by itself and judges nothing: the parity capture clicks the icon and
//! reads the screen through UI Automation.
//!
//! Env:
//!   `TESSERA_PREVIEW_STATE`  `normal` (default), `off` (organizing is off), `notice` or
//!     `notice-count` (the notice of a layout change, without and with its count of windows),
//!     `notice-plain` (one line), `notice-warning` or `notice-failure` (a problem with its button)
//!   `TESSERA_PREVIEW_WORDS`  required: the file that takes the words the core gives this state, one per
//!     line. A menu: its first line, its first submenu, an entry of it, its last submenu, an entry of
//!     that. A notice: its title and its detail.
//!   `TESSERA_LANG`           default `en`

#[cfg(windows)]
fn main() {
    use std::sync::Arc;
    use std::time::Duration;

    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::hud::{Hud, HudMessage, HudNotice};
    use tessera_ui::preferences::problems::{self, Problem};
    use tessera_ui::preferences::{DebugPaneModel, FileWarning, PreferencesModel, UnusedReason};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::tray::{tray_items, tray_menu};
    use tessera_ui::{Design, HudSurface, TrayHost, TrayLayoutPlace, TrayMenuModel, TrayShortcut};
    use tessera_ui_platform_windows::Win32HudSurface;
    use tessera_ui_windows::Win32RuntimeAdapter;

    let words =
        std::env::var_os("TESSERA_PREVIEW_WORDS").expect("TESSERA_PREVIEW_WORDS is not set");
    let state = std::env::var("TESSERA_PREVIEW_STATE").unwrap_or_else(|_| "normal".into());
    let lang = std::env::var("TESSERA_LANG").unwrap_or_else(|_| "en".into());
    let localizer = Arc::new(Localizer::with_locale(&lang));
    let drawn = DrawnValues::for_design(Design::Windows);
    let write =
        |lines: &[String]| std::fs::write(&words, lines.join("\n")).expect("the words are written");
    let hold = || loop {
        std::thread::sleep(Duration::from_secs(1));
    };

    if state.starts_with("notice") {
        let problem = |fill: fn(&mut DebugPaneModel), problem| {
            let mut model = PreferencesModel::new(&localizer);
            fill(&mut model.debug);
            problems::notice(&model, &[problem], false, false, false, true, &localizer)
        };
        let notice = match state.as_str() {
            "notice-plain" => HudNotice::new(HudMessage::ScopeChanged("Mail"), &localizer),
            "notice-warning" => problem(
                |debug| {
                    debug.file_warnings.push(FileWarning {
                        name: "window-margns".into(),
                        kind: UnusedReason::Unknown,
                        ..Default::default()
                    });
                },
                Problem::Settings,
            ),
            "notice-failure" => problem(|debug| debug.window_sizes_unsaved = true, Problem::Save),
            _ => {
                let windows = (state == "notice-count").then_some(6);
                HudNotice::layout_card(LayoutId::Tall, Some("Primary (DP-2)"), windows, &localizer)
            }
        };
        let hud = Win32HudSurface::with_errors(
            Duration::from_secs(60),
            Default::default(),
            Arc::clone(&localizer),
            drawn,
        );
        // The application picks the work area of the notice: without one the card stays down.
        hud.place_within(work_area());
        hud.show(&Hud::tree(&notice));
        write(&[
            notice.title.unwrap_or(notice.text),
            notice.detail.unwrap_or_default(),
        ]);
        hold()
    }

    let layouts = vec![
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Maximized,
    ];
    let model = TrayMenuModel::new(state != "off", LayoutId::Tall, layouts)
        .with_toggle_shortcut(TrayShortcut::parse("<Control><Alt><Shift>t"))
        .with_layout_place(Some(TrayLayoutPlace::Monitor("Primary (DP-2)".to_owned())));
    let tree = tray_menu(&model);
    let items = tray_items(&tree, &localizer);
    let mut lines = vec![
        items
            .first()
            .expect("the menu has a first line")
            .label
            .clone(),
    ];
    let submenus: Vec<_> = items.iter().filter(|item| item.is_submenu()).collect();
    for submenu in [submenus.first(), submenus.last()].into_iter().flatten() {
        let entry = submenu.submenu.iter().find(|entry| !entry.is_separator());
        lines.extend([
            submenu.label.clone(),
            entry.expect("the submenu has an entry").label.clone(),
        ]);
    }
    let _tray = Win32RuntimeAdapter::new()
        .create_tray(model.icon(), &tree, localizer, Arc::new(|_| {}), drawn)
        .expect("the tray icon is created");
    write(&lines);
    hold()
}

/// The work area of the primary display.
#[cfg(windows)]
fn work_area() -> tessera_core::geometry::Rect {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETWORKAREA, SystemParametersInfoW};

    let mut area = RECT::default();
    // SAFETY: the call writes one `RECT`, which outlives it.
    unsafe {
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut area).cast()),
            Default::default(),
        )
    }
    .expect("the work area is read");
    tessera_core::geometry::Rect::new(
        area.left,
        area.top,
        (area.right - area.left).unsigned_abs(),
        (area.bottom - area.top).unsigned_abs(),
    )
    .expect("a work area has a size")
}

#[cfg(not(windows))]
fn main() {}
