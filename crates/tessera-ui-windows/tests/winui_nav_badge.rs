// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI preferences window realizes the core's `section_badges` on its navigation: the
//! Shortcuts item carries the conflict count after its label, inside the item, and no other
//! item carries one. When the last conflict is resolved through the page the badge goes, and
//! the item stays. The reader's hand is UI Automation on the real window. Needs a Windows
//! desktop session. Off Windows this file is empty (UNRUN).
#![cfg(windows)]

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::uia::{
    has_named_element, invoke_named, named_element, process_window, wait_until, with_uia,
};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::shell::section_badges;
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel, command_label};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ActionBus, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui::{Design, ShortcutAction, ShortcutCollisionRow};
use tessera_ui_test_support::conformance::{BadgeDrawn, assert_badge_is_core};

use tessera_ui_windows::Win32RuntimeAdapter;
use tessera_ui_windows::platform;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationExpandCollapsePattern, IUIAutomationSelectionItemPattern,
    TreeScope_Descendants, UIA_ExpandCollapsePatternId, UIA_SelectionItemPatternId,
    UIA_TextControlTypeId,
};
use windows::core::Interface;

const APPEAR: Duration = Duration::from_secs(30);

/// The element's screen rectangle and whether it is a text element.
struct Found {
    name: String,
    rect: RECT,
    text: bool,
}

fn inside(inner: &RECT, outer: &RECT) -> bool {
    inner.left >= outer.left
        && inner.right <= outer.right
        && inner.top >= outer.top
        && inner.bottom <= outer.bottom
}

/// Every element of the window's UI Automation tree.
fn items(window: HWND) -> Option<Vec<Found>> {
    with_uia(window, |automation, root| {
        // SAFETY: plain queries over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut found = Vec::new();
            for index in 0..all.Length()? {
                let element: IUIAutomationElement = all.GetElement(index)?;
                found.push(Found {
                    name: String::from_utf16_lossy(&element.CurrentName()?),
                    rect: element.CurrentBoundingRectangle()?,
                    text: element.CurrentControlType()? == UIA_TextControlTypeId,
                });
            }
            Ok(found)
        }
    })
}

/// A model whose only conflict is the Cycle layout forward shortcut's, and the words
/// the core gives its nav badge.
fn conflicted(localizer: &Localizer) -> (PreferencesModel, String) {
    let mut model = PreferencesModel::new(localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: ShortcutAction::CycleLayoutForward.action_id().into(),
        accelerator: "<Super>space".to_owned(),
        owner: "org.example.Owner".to_owned(),
    });
    let count = section_badges(&model)[&SectionId::Shortcuts]
        .spoken
        .resolve(localizer);
    (model, count)
}

#[test]
fn the_shortcuts_item_carries_the_conflict_count_of_the_core() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let (model, count) = conflicted(&localizer);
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

    let shortcuts = SectionId::Shortcuts.title(&localizer);
    let found = wait_until(APPEAR, || {
        items(window).filter(|found| found.iter().any(|f| f.name == count && f.text))
    })
    .expect("the conflict count is a text element of the navigation");

    let item = found
        .iter()
        .find(|f| f.name == format!("{shortcuts}, {count}") && !f.text)
        .expect("the Shortcuts navigation item is a UI Automation element");
    let label = found
        .iter()
        .find(|f| f.name == shortcuts && f.text && inside(&f.rect, &item.rect))
        .expect("the label is a text element inside the item");
    let counts: Vec<&Found> = found.iter().filter(|f| f.name == count && f.text).collect();
    assert_eq!(counts.len(), 1, "one badge, on one item");
    let badge = counts[0];
    assert!(
        inside(&badge.rect, &item.rect),
        "the badge sits inside the Shortcuts item: badge={:?} item={:?}",
        badge.rect,
        item.rect
    );
    assert!(
        badge.rect.left >= label.rect.right,
        "the badge stands after the label: badge={:?} label={:?}",
        badge.rect,
        label.rect
    );

    // The pill around the count, read from the composed window at the row's middle.
    let level = section_badges(&conflicted(&localizer).0)
        .remove(&SectionId::Shortcuts)
        .unwrap()
        .level;
    let values_drawn = DrawnValues::for_design(Design::Windows);
    let values = values_drawn.nav_badge;
    let mut shot = Printed::of(window);
    let scale = f64::from(shot.dpi) / 96.0;
    let pad_x = (f64::from(values.pill.padding_inline) * scale).round() as i32;
    let pad_y = (f64::from(values.pill.padding_block) * scale).round() as i32;
    let mid = (badge.rect.top + badge.rect.bottom) / 2;
    let beside = badge.rect.left - pad_x - (4.0 * scale) as i32;
    // UI Automation reports the badge before the window paints it: wait for the first paint.
    let _ = wait_until(APPEAR, || {
        shot = Printed::of(window);
        (shot.at(badge.rect.left - pad_x / 2 - 1, mid) != shot.at(beside, mid)).then_some(())
    });
    let background = shot.at(beside, mid);
    let dark = background.iter().sum::<i32>() < 3 * 128;
    let (fill, ink) = values.colors(level, dark);
    let fill = fill.map(i32::from);
    let ink = ink.map(i32::from);
    let near = |a: [i32; 3], b: [i32; 3], by: i32| (0..3).all(|c| (a[c] - b[c]).abs() <= by);
    assert!(
        near(shot.at(badge.rect.left - pad_x / 2 - 1, mid), fill, 10),
        "the pill is filled with its level's colour at full opacity: saw {:?}, want {fill:?} over {background:?}",
        shot.at(badge.rect.left - pad_x / 2 - 1, mid)
    );
    let left = (badge.rect.left - 3 * pad_x..badge.rect.left)
        .rev()
        .take_while(|&x| near(shot.at(x, mid), fill, 10))
        .last()
        .expect("the fill reaches the text");
    let right = (badge.rect.right..badge.rect.right + 3 * pad_x)
        .take_while(|&x| near(shot.at(x, mid), fill, 10))
        .last()
        .expect("the fill reaches the text");
    assert!(
        ((badge.rect.left - left) - pad_x).abs() <= 2
            && ((right + 1 - badge.rect.right) - pad_x).abs() <= 2,
        "the pill pads the text by {pad_x}px on each side: fill {left}..={right}, text {:?}",
        badge.rect
    );
    assert!(
        (left - 3..badge.rect.left)
            .chain(badge.rect.right..=right + 3)
            // The dark scheme's ink is as dark as the row: the row itself is no border.
            .map(|x| shot.at(x, mid))
            .all(|p| near(p, background, 10) || !near(p, ink, 40)),
        "the pill has no border in its ink beside the text"
    );
    let top = badge.rect.top - pad_y;
    assert!(
        near(shot.at(left + 1, top + 1), background, 10)
            && near(shot.at(right - 1, top + 1), background, 10),
        "the pill's corners are fully round: corners {:?} {:?}, background {background:?}",
        shot.at(left + 1, top + 1),
        shot.at(right - 1, top + 1)
    );
    assert!(
        // Not after the label's text: the pill keeps the item's right inset, which is narrower
        // than the icon and inset before the label.
        item.rect.right - right <= label.rect.left - item.rect.left,
        "the pill stands at the right end of the row: pill {left}..={right}, label {:?}, item {:?}",
        label.rect,
        item.rect
    );
    // The shared check, on the selected row.
    let spoken = count.clone();
    let item = format!("{shortcuts}, {count}");
    with_uia(window, |automation, root| {
        // SAFETY: the pattern acts on the live navigation item under test.
        unsafe {
            named_element(automation, root, &item)?
                .GetCurrentPattern(UIA_SelectionItemPatternId)?
                .cast::<IUIAutomationSelectionItemPattern>()?
                .Select()
        }
    })
    .expect("the Shortcuts item opens");
    let outlined = wait_until(APPEAR, || {
        shot = Printed::of(window);
        let beside = shot.at(left - 1, mid);
        (!near(beside, background, 40) && !near(beside, fill, 40)).then_some(beside)
    });
    // The role the pixel is: a text colour that reads on the row, or none of the core's.
    let role = match outlined {
        Some(pixel) if (pixel.iter().sum::<i32>() > 3 * 128) == dark => {
            values_drawn.badge_outline_ink(false)
        }
        _ => tessera_ui::toolkit::names::Color::Danger,
    };
    let inked = (badge.rect.left..badge.rect.right)
        .flat_map(|x| (badge.rect.top..badge.rect.bottom).map(move |y| (x, y)))
        .any(|(x, y)| near(shot.at(x, y), ink, 10));
    let bytes = |c: [i32; 3]| c.map(|c| c as u8);
    let heard = items(window)
        .into_iter()
        .flatten()
        .find_map(|f| {
            f.name
                .strip_prefix(&format!("{shortcuts}, "))
                .map(str::to_owned)
        })
        .unwrap_or_default();
    assert_badge_is_core(
        &values_drawn,
        dark,
        &spoken,
        &BadgeDrawn {
            fill: bytes(shot.at(badge.rect.left - pad_x / 2 - 1, mid)),
            ink: bytes(if inked { ink } else { background }),
            outline: outlined.map(|_| (1, role)),
            spoken: heard,
            emphasized: false,
        },
    );
}

/// The window as `PrintWindow` composes it, read in screen coordinates.
struct Printed {
    bounds: RECT,
    pixels: Vec<u32>,
    dpi: u32,
}

impl Printed {
    fn of(window: HWND) -> Self {
        use windows::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
            DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
        };
        use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

        #[link(name = "user32")]
        unsafe extern "system" {
            fn PrintWindow(hwnd: HWND, dc: windows::Win32::Graphics::Gdi::HDC, flags: u32) -> i32;
            fn GetDpiForWindow(hwnd: HWND) -> u32;
        }
        // SAFETY: GDI and window queries target the live window and a bitmap owned here.
        unsafe {
            let mut bounds = RECT::default();
            GetWindowRect(window, &mut bounds).expect("window bounds");
            let (width, height) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width,
                    biHeight: -height,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let bitmap =
                CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).expect("DIB");
            let dc = CreateCompatibleDC(None);
            assert!(!dc.is_invalid() && !bits.is_null());
            let old = SelectObject(dc, bitmap.into());
            let printed = PrintWindow(window, dc, 2) != 0;
            let pixels =
                std::slice::from_raw_parts(bits.cast::<u32>(), (width * height) as usize).to_vec();
            SelectObject(dc, old);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(bitmap.into());
            assert!(printed, "PrintWindow failed");
            Self {
                bounds,
                pixels,
                dpi: GetDpiForWindow(window),
            }
        }
    }

    /// The (r, g, b) at screen point (`x`, `y`).
    fn at(&self, x: i32, y: i32) -> [i32; 3] {
        let width = self.bounds.right - self.bounds.left;
        let p = self.pixels[((y - self.bounds.top) * width + x - self.bounds.left) as usize];
        [(p >> 16) & 0xff, (p >> 8) & 0xff, p & 0xff].map(|c| c as i32)
    }
}

#[test]
fn the_badge_goes_when_the_last_conflict_is_resolved_on_the_page() {
    let _live = crate::common::uia::live_window();
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Localizer::with_locale("en");
    let (model, count) = conflicted(&localizer);
    let command: String = ShortcutAction::CycleLayoutForward.action_id().into();
    let held = Rc::new(RefCell::new(model.clone()));
    let (getter, resolver) = (held.clone(), held);
    // The session answers a change by re-registering: turning the shortcut off leaves nothing
    // in conflict.
    let resolved = command.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || getter.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(move |change| {
            let cleared = match change {
                PreferencesChange::SetShortcut {
                    shortcut,
                    accelerator,
                } => accelerator.is_empty() && shortcut.action_id() == resolved,
                PreferencesChange::SetCommandShortcut {
                    command,
                    accelerator,
                } => accelerator.is_empty() && command == resolved,
                _ => false,
            };
            if cleared {
                resolver.borrow_mut().shortcuts.collisions.clear();
            }
            Ok(())
        }),
    );
    adapter.activate_action(PREFERENCES_ACTION);
    let window =
        wait_until(APPEAR, process_window).expect("the preferences window appears in the session");
    wait_until(APPEAR, || {
        items(window).filter(|found| found.iter().any(|f| f.name == count && f.text))
    })
    .expect("the conflict count is a text element of the navigation");

    adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
    let more = localizer.text_with_pairs(
        "ui-shortcut-more-for",
        &[("action", command_label(&command, &localizer))],
    );
    let disable = localizer.text("ui-shortcut-disable");
    wait_until(APPEAR, || has_named_element(window, &more).then_some(()))
        .expect("the conflicted shortcut's row exposes its More button");
    // A flyout closes when another window takes the foreground (light dismiss), as one of a
    // parallel run may: the wait opens the menu again until it shows Disable.
    let expand = || {
        with_uia(window, |automation, root| {
            // SAFETY: `Expand` is a COM call on the pattern queried from the live `more` element;
            // `automation` and `root` outlive it and `with_uia` keeps COM initialized.
            unsafe {
                named_element(automation, root, &more)?
                    .GetCurrentPattern(UIA_ExpandCollapsePatternId)?
                    .cast::<IUIAutomationExpandCollapsePattern>()?
                    .Expand()?;
            }
            Ok(())
        })
    };
    assert!(expand().is_some(), "More opens its menu");
    wait_until(APPEAR, || {
        if has_named_element(window, &disable) {
            return Some(());
        }
        expand();
        None
    })
    .expect("the menu offers Disable");

    // The pick's change waits for the session, which this thread answers while it pumps: the
    // invoke runs on a thread of its own.
    let (raw, name) = (window.0 as isize, disable.clone());
    let invoked = std::thread::spawn(move || invoke_named(HWND(raw as _), &name));
    assert!(
        wait_until(APPEAR, || invoked.is_finished().then_some(())).is_some(),
        "Disable invokes"
    );
    assert!(invoked.join().unwrap(), "Disable invokes");

    let shortcuts = SectionId::Shortcuts.title(&localizer);
    let found = wait_until(APPEAR, || {
        items(window).filter(|found| !found.iter().any(|f| f.name == count && f.text))
    })
    .expect("the conflict count leaves the navigation once nothing is in conflict");
    let item = found
        .iter()
        .find(|f| f.name == shortcuts && !f.text)
        .expect("the Shortcuts navigation item stays");
    assert!(
        found
            .iter()
            .any(|f| f.name == shortcuts && f.text && inside(&f.rect, &item.rect)),
        "the item keeps its label"
    );
}
