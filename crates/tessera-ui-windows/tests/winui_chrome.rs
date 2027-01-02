// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI preferences window's chrome: the core's organization switch sits in the title bar,
//! above the navigation, and the search box carries the shortcut capsule the catalog names.
//! The reader's hand is UI Automation on the real window. Needs a Windows desktop session. Off
//! Windows this file is empty (UNRUN).
#![cfg(windows)]

mod common;
#[path = "winui_chrome/welcome_fills.rs"]
mod welcome_fills;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::uia::{has_named_element, process_window, wait_until, with_uia};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{OpenWindows, PreferencesModel, Welcome};
use tessera_ui::{ActionBus, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui_windows::Win32RuntimeAdapter;
use tessera_ui_windows::platform;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_TextControlTypeId};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, GetWindowTextW};

const APPEAR: Duration = Duration::from_secs(30);

/// The screen rectangle of the first element named `name`.
fn rect_of(window: HWND, name: &str) -> Option<RECT> {
    with_uia(window, |automation, root| {
        let found = common::uia::named_element(automation, root, name)?;
        // SAFETY: plain query over the live UI Automation tree.
        unsafe { found.CurrentBoundingRectangle() }
    })
}

fn open_window(welcome: Option<Welcome>) -> (Win32RuntimeAdapter, Localizer, HWND) {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.welcome = welcome;
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let held = Rc::new(RefCell::new(model.clone()));
    adapter.configure_preferences(
        model,
        Rc::new(move || held.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(PREFERENCES_ACTION);
    let window =
        wait_until(APPEAR, process_window).expect("the preferences window appears in the session");

    (adapter, localizer, window)
}

fn assert_title(window: HWND, expected: &str) {
    let mut title = [0_u16; 128];
    // SAFETY: the window is live and the buffer writable.
    let length = unsafe { GetWindowTextW(window, &mut title) };
    assert_eq!(
        String::from_utf16_lossy(&title[..usize::try_from(length).unwrap_or(0)]),
        expected,
        "the taskbar and assistive technology read the title of the window"
    );
}

#[test]
fn welcome_renders_the_login_control_and_both_answers() {
    let (_adapter, localizer, window) = open_window(Some(Welcome {
        start_at_login: Some(true),
        needs_permission: false,
        can_arrange: true,
    }));
    use tessera_ui::toolkit::{layout::TranslationTable, names::Spacing};
    use tessera_ui_tables::windows::Win32Translation;

    let inset = f64::from(Win32Translation.spacing(Spacing::Page));
    for key in ["ui-welcome-login", "ui-welcome-later", "ui-welcome-arrange"] {
        let name = localizer.text(key);
        let control = wait_until(APPEAR, || {
            rect_of(window, &name).filter(|r| r.right > r.left)
        })
        .unwrap_or_else(|| panic!("missing welcome control {name}"));
        let mut frame = RECT::default();
        // SAFETY: the adapter keeps the window alive and frame is writable.
        unsafe { GetWindowRect(window, &mut frame) }.expect("welcome window bounds");
        assert!(
            common::uia::dip(window, control.left - frame.left) >= inset - 1.0,
            "{key} inside page margin: frame={frame:?} control={control:?}"
        );
        assert!(
            control.top >= frame.top && control.bottom <= frame.bottom,
            "{key} is in view when the window opens: frame={frame:?} control={control:?}"
        );
    }
    assert_title(window, &localizer.text("ui-welcome-title"));
}

/// In a window lower than its content the shortcuts scroll, and the line of all shortcuts, the
/// login choice and both buttons stay whole at its foot.
#[test]
fn welcome_answers_stay_whole_in_a_low_window() {
    use tessera_ui::toolkit::{layout::TranslationTable, names::Spacing};
    use tessera_ui_tables::windows::Win32Translation;
    use windows::Win32::UI::WindowsAndMessaging::{
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos,
    };

    let (_adapter, localizer, window) = open_window(Some(Welcome {
        start_at_login: Some(true),
        needs_permission: false,
        can_arrange: true,
    }));
    let names = [
        "All shortcuts   Alt+Shift+/".to_owned(),
        localizer.text("ui-welcome-login"),
        localizer.text("ui-welcome-later"),
        localizer.text("ui-welcome-arrange"),
    ];
    let places = || -> Option<Vec<RECT>> {
        names
            .iter()
            .map(|name| rect_of(window, name).filter(|r| r.right > r.left && r.bottom > r.top))
            .collect()
    };
    let frame = || {
        let mut frame = RECT::default();
        // SAFETY: the adapter keeps the window alive and frame is writable.
        unsafe { GetWindowRect(window, &mut frame) }.expect("welcome window bounds");
        frame
    };
    wait_until(APPEAR, places).expect("the answers are drawn");
    let opened = frame();
    let low = common::uia::px(window, 400);
    // SAFETY: resize only the live window owned by this test.
    unsafe {
        SetWindowPos(
            window,
            None,
            0,
            0,
            opened.right - opened.left,
            low,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .expect("set a low window");
    let margin = common::uia::px(window, Win32Translation.spacing(Spacing::Page));
    let whole = wait_until(APPEAR, || {
        let frame = frame();
        places().filter(|all| {
            frame.bottom - frame.top == low
                && all
                    .iter()
                    .all(|r| r.top >= frame.top && r.bottom + margin <= frame.bottom)
        })
    })
    .unwrap_or_else(|| panic!("the answers are cut in {:?}: {:?}", frame(), places()));

    let row = || rect_of(window, "Cycle layout forward   Alt+Shift+Space");
    let before = row();
    with_uia(window, common::uia::scroll_to_end).expect("scroll the content");
    wait_until(APPEAR, || (row() != before).then_some(()))
        .unwrap_or_else(|| panic!("the content does not scroll: {before:?}"));
    assert_eq!(places(), Some(whole), "the answers do not scroll");
}

fn welcome_control_names() -> Vec<String> {
    let (_adapter, localizer, window) = open_window(Some(Welcome {
        start_at_login: Some(true),
        needs_permission: false,
        can_arrange: true,
    }));
    let heading = localizer.text("ui-welcome-five");
    wait_until(APPEAR, || rect_of(window, &heading)).expect("the shortcuts are drawn");
    with_uia(window, |automation, root| {
        // SAFETY: read the accessible controls of the live Welcome window.
        unsafe {
            let controls =
                root.FindAll(TreeScope_Descendants, &automation.ControlViewCondition()?)?;
            let mut names = Vec::new();
            for i in 0..controls.Length()? {
                names.push(controls.GetElement(i)?.CurrentName()?.display().to_string());
            }
            Ok(names)
        }
    })
    .expect("read the Welcome accessibility tree")
}

const WELCOME_SHORTCUTS: [(&str, &str); 6] = [
    ("Cycle layout forward", "Alt+Shift+Space"),
    ("Focus next window", "Alt+Shift+K"),
    ("Swap with main window", "Alt+Shift+Enter"),
    ("Float or organize the window", "Alt+Shift+T"),
    ("Enable or disable window organization", "Ctrl+Alt+Shift+T"),
    ("All shortcuts", "Alt+Shift+/"),
];

#[test]
fn welcome_shortcuts_expose_one_command_and_chord() {
    let names = welcome_control_names();
    for (label, chord) in WELCOME_SHORTCUTS {
        let expected = format!("{label}   {chord}");
        assert_eq!(
            names.iter().filter(|name| **name == expected).count(),
            1,
            "{expected}: {names:?}"
        );
    }
}

#[test]
fn welcome_shortcut_labels_and_caps_are_silent() {
    let names = welcome_control_names();
    for label in WELCOME_SHORTCUTS
        .map(|(label, _)| label)
        .into_iter()
        .chain([
            "All shortcuts:",
            "Ctrl",
            "Alt",
            "Shift",
            "Space",
            "K",
            "Enter",
            "T",
            "/",
            "+",
        ])
    {
        assert!(
            !names.iter().any(|name| name == label),
            "decorative {label}: {names:?}"
        );
    }
}

#[test]
fn the_organization_switch_is_in_the_title_bar_and_the_search_carries_the_shortcut() {
    let (_adapter, localizer, window) = open_window(None);
    let shortcut = localizer.text("ui-nav-search-shortcut");
    wait_until(APPEAR, || {
        has_named_element(window, &shortcut).then_some(())
    })
    .expect("the search box carries the shortcut capsule of the catalog");
    let switch = localizer.text("ui-header-tiling-switch");
    let switch = rect_of(window, &switch).expect("the organization switch is on screen");
    let capsule = rect_of(window, &shortcut).expect("the shortcut capsule is on screen");
    let section = SectionId::all()[0].title(&localizer);
    let item = with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                if element.CurrentName()? == section
                    && element.CurrentControlType()? != UIA_TextControlTypeId
                {
                    return element.CurrentBoundingRectangle();
                }
            }
        }
        Err(windows::core::Error::empty())
    })
    .expect("the first navigation item is a UI Automation element");

    let mut frame = RECT::default();
    // SAFETY: window is the live Preferences HWND, and frame is writable.
    unsafe { GetWindowRect(window, &mut frame) }.expect("preferences window bounds");
    assert!(
        common::uia::dip(window, item.right - frame.left) <= 250.0 + 8.0,
        "the wide pane exceeds 250 logical pixels: frame={frame:?} item={item:?}"
    );

    assert!(
        switch.bottom <= item.top,
        "the switch is in the title bar, above the navigation: switch={switch:?} item={item:?}"
    );
    // The title bar control has the same name, and it is as wide as the window: read its text.
    let name = localizer.text("ui-nav-brand");
    let brand = with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let named = root.FindAll(
                TreeScope_Descendants,
                &common::uia::named_condition(automation, &name)?,
            )?;
            for index in 0..named.Length()? {
                let element = named.GetElement(index)?;
                if element.CurrentControlType()? == UIA_TextControlTypeId {
                    return element.CurrentBoundingRectangle();
                }
            }
        }
        Err(windows::core::Error::empty())
    })
    .expect("the title bar names the application");
    assert!(
        brand.bottom <= item.top && brand.right <= switch.left,
        "the name of the application is in the title bar: brand={brand:?} item={item:?}"
    );
    assert_title(window, &localizer.text("ui-preferences-title"));
    assert!(
        capsule.top >= switch.bottom && capsule.right <= item.right,
        "the capsule stands in the search box of the pane: capsule={capsule:?} item={item:?}"
    );
    assert!(
        switch.left >= item.right,
        "the switch stands at the end of the title bar, right of the pane: switch={switch:?} item={item:?}"
    );
}

#[test]
fn welcome_draws_the_five_shortcuts_heading() {
    let (_adapter, localizer, window) = open_window(Some(Welcome {
        start_at_login: Some(true),
        needs_permission: false,
        can_arrange: true,
    }));
    let title = localizer.text("ui-welcome-five");
    wait_until(APPEAR, || {
        rect_of(window, &title).filter(|r| r.right > r.left && r.bottom > r.top)
    })
    .expect("Five shortcuts to start has visible bounds");
}
#[test]
fn welcome_title_and_shortcut_rows_keep_core_metrics() {
    use tessera_ui::toolkit::{layout::TranslationTable, names::Spacing};
    use tessera_ui_tables::windows::Win32Translation;
    let (_adapter, localizer, window) = open_window(Some(Welcome {
        start_at_login: Some(true),
        needs_permission: false,
        can_arrange: true,
    }));
    let title = rect_of(window, &localizer.text("ui-welcome-title")).expect("welcome title");
    let title_height = common::uia::dip(window, title.bottom - title.top);
    assert!(
        title_height >= f64::from(Win32Translation::TITLE_PIXELS - 2),
        "title height {title_height} DIP follows the core title size"
    );
    let first =
        rect_of(window, "Cycle layout forward   Alt+Shift+Space").expect("first shortcut row");
    let second = rect_of(window, "Focus next window   Alt+Shift+K").expect("second shortcut row");
    let row_padding = Win32Translation.spacing(Spacing::RowPadV);
    let height = common::uia::dip(window, first.bottom - first.top);
    assert!(
        height >= f64::from(2 * row_padding),
        "row height {height} DIP includes vertical padding"
    );
    assert!(second.top >= first.bottom, "shortcut rows do not overlap");
    // Each row is a card of its own: its content in the padding and the line of the card, never
    // under the least height of the core, and one list gap before the next.
    let drawn =
        tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::provider::Design::Windows);
    let row = drawn
        .look_box(tessera_ui::toolkit::component::Look::ReadRow)
        .expect("a read row has a box");
    let card = height + f64::from(2 * (row.padding_block + drawn.card.border_width));
    let gap = tessera_ui::toolkit::layout::LayoutSpec::of(
        tessera_ui::toolkit::component::NodeKind::Group,
    )
    .gap
    .map_or(0, |name| Win32Translation.spacing(name));
    let wanted = card.max(f64::from(row.min_height.unwrap_or(0))) + f64::from(gap);
    let pitch = common::uia::dip(window, second.top - first.top);
    assert!(
        (pitch - wanted).abs() <= 1.0,
        "rows repeat every {pitch} DIP, not {wanted}: content {height}"
    );
}

#[test]
fn welcome_hint_is_painted_in_view_in_light_and_dark() {
    use tessera_ui::color_scheme::SchemeChoice;
    use tessera_ui::plugin::notify_scheme;
    use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
    // The product opens its provider first; from there on its windows follow the scheme.
    let _session = tessera_ui_windows::WinUiProviderFactory::SYSTEM
        .open(&UiSessionFacts::new(Platform::Windows))
        .expect("the WinUI provider opens");
    let (_adapter, localizer, window) = open_window(Some(Welcome {
        start_at_login: Some(true),
        needs_permission: false,
        can_arrange: true,
    }));
    // The line is one group for a reader; its label and caps are silent.
    let hint = wait_until(APPEAR, || rect_of(window, "All shortcuts   Alt+Shift+/"))
        .expect("the line of all shortcuts");
    let login = rect_of(window, &localizer.text("ui-welcome-login")).expect("login choice");
    assert!(
        hint.bottom <= login.top,
        "the hint {hint:?} stands whole over the login choice {login:?}"
    );
    for (choice, dark) in [(SchemeChoice::Light, false), (SchemeChoice::Dark, true)] {
        notify_scheme(choice);
        // Ink on a ground of the scheme: most of the line is ground, some of it far from that.
        let seen = wait_until(APPEAR, || {
            greens(window, hint).filter(|(ground, spread)| (*ground < 128) == dark && *spread > 60)
        });
        assert!(
            seen.is_some(),
            "{choice:?}: the hint is not painted at {hint:?}: {:?}",
            greens(window, hint)
        );
    }
    notify_scheme(SchemeChoice::System);
}

/// The cap of the shortcut in the search box takes its face and its ink from the scheme chosen in
/// Tessera. One of the two schemes is not that of the desktop.
#[test]
fn the_shortcut_of_the_search_reads_on_its_cap_in_both_schemes() {
    use tessera_ui::color_scheme::SchemeChoice;
    use tessera_ui::plugin::notify_scheme;
    use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
    let _session = tessera_ui_windows::WinUiProviderFactory::SYSTEM
        .open(&UiSessionFacts::new(Platform::Windows))
        .expect("the WinUI provider opens");
    let (_adapter, localizer, window) = open_window(None);
    let shortcut = localizer.text("ui-nav-search-shortcut");
    let text = wait_until(APPEAR, || {
        rect_of(window, &shortcut).filter(|text| text.right > text.left)
    })
    .expect("the search box carries its shortcut");
    for (choice, dark) in [(SchemeChoice::Light, false), (SchemeChoice::Dark, true)] {
        notify_scheme(choice);
        // The ink of the other scheme is at most 55 from the face.
        let seen = wait_until(APPEAR, || {
            greens(window, text).filter(|(face, spread)| (*face < 128) == dark && *spread > 70)
        });
        assert!(
            seen.is_some(),
            "{choice:?}: the face and the spread of the cap at {text:?} are {:?}",
            greens(window, text)
        );
    }
    notify_scheme(SchemeChoice::System);
}

/// The median and the spread of the green channel inside `area`, from one capture of the window.
fn greens(window: HWND, area: RECT) -> Option<(u32, u32)> {
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, HDC, SelectObject,
    };

    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(window: HWND, dc: HDC, flags: u32) -> i32;
    }

    // SAFETY: the window is live, and the bitmap and the DC are owned and released here.
    let mut greens: Vec<u32> = unsafe {
        let mut frame = RECT::default();
        GetWindowRect(window, &mut frame).ok()?;
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        let dc = CreateCompatibleDC(None);
        let old = SelectObject(dc, bitmap.into());
        // 2 is PW_RENDERFULLCONTENT: the composed XAML content too.
        let printed = PrintWindow(window, dc, 2) != 0;
        let pixels = std::slice::from_raw_parts(bits.cast::<u32>(), (width * height) as usize);
        let inside = |v: i32, low: i32, high: i32| (v - low).clamp(0, high) as usize;
        let columns = inside(area.left, frame.left, width)..inside(area.right, frame.left, width);
        let greens = (inside(area.top, frame.top, height)..inside(area.bottom, frame.top, height))
            .flat_map(|y| pixels[y * width as usize..][columns.clone()].iter())
            .map(|pixel| (pixel >> 8) & 0xff)
            .collect();
        SelectObject(dc, old);
        let _ = DeleteDC(dc);
        let _ = DeleteObject(bitmap.into());
        printed.then_some(greens)?
    };
    greens.sort_unstable();
    Some((
        *greens.get(greens.len() / 2)?,
        greens.last()? - greens.first()?,
    ))
}

#[test]
fn title_bar_leaves_the_related_gap_before_the_switch() {
    use tessera_ui::toolkit::{layout::TranslationTable, names::Spacing};
    use tessera_ui_tables::windows::Win32Translation;
    let (_adapter, localizer, window) = open_window(None);
    let switch = wait_until(APPEAR, || {
        rect_of(window, &localizer.text("ui-header-tiling-switch"))
    })
    .unwrap();
    let status = ["ui-header-tiling-on", "ui-header-tiling-off"]
        .into_iter()
        .find_map(|key| rect_of(window, &localizer.text(key)))
        .expect("organization status");
    let gap = common::uia::dip(window, switch.left - status.right);
    assert!(
        gap >= f64::from(Win32Translation.spacing(Spacing::Related)) - 1.0,
        "gap {gap} DIP"
    );
}
