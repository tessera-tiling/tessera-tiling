// SPDX-License-Identifier: GPL-3.0-or-later
//! D6 and the board: in the compact WinUI Areas page a window row is two lines: the check box, icon, names
//! and badge on the first, the destination pop-up (and rule button) on the second, indented
//! 44 dip. One test per binary: it narrows the desktop work area, which no other live window
//! may share.

use std::rc::Rc;
use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::plugin::notify_scheme;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel, WorkspaceLayoutRow};
use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::TreeScope_Descendants;

use crate::common;

/// UI Automation control types: check box and combo box.
const CHECK_BOX: i32 = 50002;
const COMBO_BOX: i32 = 50003;

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn a_compact_window_row_puts_its_pop_up_on_a_second_line_indented_44_dip() {
    let _restore = common::work_area::narrow_work_area();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    // Two monitors, one area each: the page lists the windows of the focused monitor's area.
    model.monitor_move_targets = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
    model.monitor_sizes.insert(1, (1920, 1080));
    model.monitor_sizes.insert(2, (1920, 1080));
    model.focused_output = Some(1);
    model.workspace_layout_rows = (1..=2)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Area {workspace}"),
            layout: LayoutId::Floating,
        })
        .collect();
    let snapshot = model.clone();
    let rows = vec![common::window(10, "Firefox", 1)];
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(move || OpenWindows::Listed(rows.clone())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Session));
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("areas window appears");
    let (select, pop_up) =
        common::uia::scroll_until(window, Duration::from_secs(30), |automation, root| {
            // SAFETY: plain reads over the live UI Automation tree: `GetElement` indexes
            // below the `Length` just read, and `scroll_until` keeps COM initialized on this
            // thread until the closure returns.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut select = None::<RECT>;
                let mut combos = Vec::new();
                for i in 0..all.Length()? {
                    let element = all.GetElement(i)?;
                    if element.CurrentIsOffscreen()?.as_bool() {
                        continue;
                    }
                    let rect = element.CurrentBoundingRectangle()?;
                    match element.CurrentControlType()?.0 {
                        CHECK_BOX if select.is_none() => select = Some(rect),
                        COMBO_BOX => combos.push(rect),
                        _ => {}
                    }
                }
                // The row's pop-up is the first combo box at or below its check box.
                let select = select.ok_or_else(windows::core::Error::empty)?;
                let pop_up = combos
                    .into_iter()
                    .filter(|rect| rect.top >= select.top - 4)
                    .min_by_key(|rect| rect.top)
                    .ok_or_else(windows::core::Error::empty)?;
                Ok((select, pop_up))
            }
        })
        .expect("the window row draws its check box and its pop-up");
    // SAFETY: the window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    assert_ne!(dpi, 0, "window DPI");
    let dip = |pixels: i32| f64::from(pixels) * 96.0 / f64::from(dpi);
    assert!(
        pop_up.top >= select.bottom,
        "the pop-up {pop_up:?} is not on a line under the check box {select:?}"
    );
    let indent = dip(pop_up.left - select.left);
    assert!(
        (indent - 44.0).abs() <= 6.0,
        "the pop-up is indented {indent} dip from the check box, not 44"
    );
}

/// The controls of the compact board stay inside the window and the cards wrap, in both schemes
/// of the application: the setting of Windows plays no part.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn compact_area_cards_wrap_inside_the_window() {
    // The product opens its provider first; from there on its windows follow the scheme.
    let _session = tessera_ui_windows::WinUiProviderFactory::SYSTEM
        .open(&UiSessionFacts::new(Platform::Windows))
        .expect("the WinUI provider opens");
    let _restore = common::work_area::narrow_work_area();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.monitor_move_targets = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
    model.monitor_sizes.insert(1, (2560, 1440));
    model.monitor_sizes.insert(2, (1920, 1080));
    model.focused_output = Some(1);
    model.workspace_layout_rows = (1..=3)
        .map(|workspace| WorkspaceLayoutRow {
            workspace,
            name: format!("Area {workspace}"),
            layout: LayoutId::Floating,
        })
        .collect();
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Session));
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("areas window appears");
    let faces = [SchemeChoice::Light, SchemeChoice::Dark].map(|scheme| {
        notify_scheme(scheme);
        std::thread::sleep(Duration::from_secs(3));
        let face = assert_compact_cards(window);
        eprintln!("compact area cards: {scheme:?}, the first selector is {face:?}");
        face
    });
    notify_scheme(SchemeChoice::System);
    assert_ne!(faces[0], faces[1], "the window kept one scheme");
}

/// Checks the cards of the board in `window` and answers the face of the first selector.
fn assert_compact_cards(window: HWND) -> [i32; 3] {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    use windows::Win32::UI::WindowsAndMessaging::GetClientRect;
    let (controls, labels, combo, label) = common::uia::with_uia(window, |automation, root| {
        // SAFETY: plain reads over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut controls = Vec::new();
            let mut labels = Vec::new();
            let mut combo = None;
            let mut label = None;
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let rect = e.CurrentBoundingRectangle()?;
                let name = String::from_utf16_lossy(&e.CurrentName()?);
                let kind = e.CurrentControlType()?.0;
                if kind == 50020 && name == "Active layout in Area 1" {
                    label = Some(rect);
                }
                if kind == COMBO_BOX && name.starts_with("Active layout in Area ") {
                    if name == "Active layout in Area 1" {
                        combo = Some(rect);
                    }
                    controls.push((name, rect));
                } else if kind == 50020 && (name == "Area 1" || name == "Area 2") {
                    labels.push((name, rect));
                }
            }
            Ok((controls, labels, combo, label))
        }
    })
    .expect("the page is read");
    assert!(
        label.is_none(),
        "the card pop-up has no separate label: {label:?}"
    );
    assert!(combo.is_some(), "the first card has its layout pop-up");
    let mut frame = RECT::default();
    let mut origin = POINT::default();
    // SAFETY: `window` is live and both pointers are writable.
    unsafe {
        GetClientRect(window, &raw mut frame).expect("client rectangle");
        assert!(
            ClientToScreen(window, &raw mut origin).as_bool(),
            "client origin"
        );
    }
    frame.left += origin.x;
    frame.right += origin.x;
    frame.top += origin.y;
    frame.bottom += origin.y;
    assert!(
        controls.len() >= 2,
        "the board has card selectors: {controls:?}"
    );
    assert_eq!(labels.len(), 2, "both card names are visible: {labels:?}");
    let first = controls
        .iter()
        .find(|(name, _)| name == "Active layout in Area 1")
        .expect("first selector")
        .1;
    assert!(
        controls
            .iter()
            .any(|(name, _)| name == "Active layout in Area 2"),
        "second selector"
    );
    for (name, rect) in controls.iter().chain(labels.iter()) {
        assert!(
            rect.right > rect.left && rect.left >= frame.left && rect.right <= frame.right,
            "card control {name:?} {rect:?} is cut by the window {frame:?}"
        );
    }
    // SAFETY: the window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    assert_ne!(dpi, 0, "window DPI");
    let width = ((frame.right - frame.left) as f64 * 96.0 / f64::from(dpi)) as u32;
    let drawn = tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Windows);
    let room = tessera_ui_windows::preferences::paint::page_room(width, None, &drawn);
    let viewport = tessera_ui::toolkit::layout::Viewport {
        size: tessera_ui::toolkit::layout::Size {
            width: room,
            height: 0,
        },
        compact: true,
    };
    let expected =
        tessera_ui::preferences::pages::areas::board_layout(viewport, controls.len()).columns;
    let actual = controls
        .iter()
        .filter(|(_, rect)| rect.top == first.top)
        .count();
    assert_eq!(
        actual, expected,
        "card columns for {room} dip: {controls:?}"
    );
    for (name, rect) in &controls {
        let dip = f64::from(rect.right - rect.left) * 96.0 / f64::from(dpi);
        assert!(
            dip >= 140.0,
            "card selector {name:?} is {dip} dip wide: clipped"
        );
    }
    common::uia::Printed::of(window).at(
        first.left + common::uia::px(window, 4),
        (first.top + first.bottom) / 2,
    )
}

/// The card of a portrait monitor stands beside the one of a landscape monitor with the mark "You
/// are here": the mark and a name longer than its line move neither the names nor the selectors.
#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_cards_of_a_portrait_and_a_landscape_monitor_line_up() {
    const LONG: &str = "A portrait monitor with a name longer than the line of its card";
    const TEXT: i32 = 50020;
    let adapter = Win32RuntimeAdapter::new();
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.monitors = vec![(1, "Left".to_owned()), (2, LONG.to_owned())];
    model.monitor_move_targets = model.monitors.clone();
    model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
    model.focused_output = Some(1);
    model
        .general
        .unavailable
        .insert("workspaces.assignments".to_owned(), "monitors".to_owned());
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Session));
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("areas window appears");
    let [left, long] = common::uia::wait_until(Duration::from_secs(30), || {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: plain reads over the live UI Automation tree: `GetElement` indexes below
            // the `Length` just read, and `with_uia` keeps COM initialized on this thread until
            // the closure returns.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut elements = Vec::new();
                for i in 0..all.Length()? {
                    let element = all.GetElement(i)?;
                    elements.push((
                        element.CurrentControlType()?.0,
                        String::from_utf16_lossy(&element.CurrentName()?),
                        element.CurrentBoundingRectangle()?,
                    ));
                }
                // The selector of a card, and the name nearest above it.
                let card = |name: &str| {
                    let selector = elements
                        .iter()
                        .find(|(kind, spoken, _)| *kind == COMBO_BOX && spoken.ends_with(name))?
                        .2;
                    elements
                        .iter()
                        .filter(|(kind, spoken, rect)| {
                            *kind == TEXT && spoken == name && rect.bottom <= selector.top
                        })
                        .map(|(_, _, rect)| *rect)
                        .max_by_key(|rect| rect.top)
                        .map(|rect| (rect, selector))
                };
                card("Left")
                    .zip(card(LONG))
                    .map(|(left, long)| [left, long])
                    .ok_or_else(windows::core::Error::empty)
            }
        })
    })
    .expect("both cards have a name and a selector");
    assert_eq!(left.0.top, long.0.top, "the names: {left:?} {long:?}");
    assert_eq!(left.1.top, long.1.top, "the selectors: {left:?} {long:?}");
    assert_eq!(
        left.0.bottom - left.0.top,
        long.0.bottom - long.0.top,
        "the long name stays on one line: {left:?} {long:?}"
    );
}
