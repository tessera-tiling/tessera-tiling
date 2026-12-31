// SPDX-License-Identifier: GPL-3.0-or-later
//! Every control that the keyboard reaches in Preferences has a name for a screen reader, on every
//! page. The run prints how long the window took to show its first page and the working set of the
//! process then. The case at 200 % is UNRUN on a monitor at another scale.

use std::rc::Rc;
use std::time::{Duration, Instant};

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    HeadingLevel1, TreeScope_Descendants, UIA_HeadingLevelPropertyId,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;

use crate::common::uia;

const APPEAR: Duration = Duration::from_secs(30);
/// 200 %.
const DOUBLE: u32 = 192;

/// The WinUI elements of the window that take the keyboard focus.
struct Focusable {
    count: usize,
    /// Control type, class and automation id of each one without a name.
    unnamed: Vec<String>,
}

/// Reads the window once the page with the heading `title` is up.
fn focusable(window: HWND, title: &str) -> Option<Focusable> {
    uia::with_uia(window, |automation, root| {
        let mut found = Focusable {
            count: 0,
            unnamed: Vec::new(),
        };
        let mut shown = false;
        // SAFETY: plain reads over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            for index in 0..all.Length()? {
                let element = all.GetElement(index)?;
                let name = element.CurrentName()?.display().to_string();
                let level = element.GetCurrentPropertyValue(UIA_HeadingLevelPropertyId)?;
                shown |= name == title && i32::try_from(&level).ok() == Some(HeadingLevel1.0);
                // The frame around the content belongs to Windows and has another framework.
                if !element.CurrentIsKeyboardFocusable()?.as_bool()
                    || element.CurrentFrameworkId()?.display().to_string() != "XAML"
                {
                    continue;
                }
                found.count += 1;
                if name.trim().is_empty() {
                    found.unnamed.push(format!(
                        "type {} class {:?} id {:?}",
                        element.CurrentControlType()?.0,
                        element.CurrentClassName()?.display().to_string(),
                        element.CurrentAutomationId()?.display().to_string()
                    ));
                }
            }
        }
        Ok(shown.then_some(found))
    })
    .flatten()
}

/// The working set of this process, in bytes.
fn working_set() -> u64 {
    let script = format!("(Get-Process -Id {}).WorkingSet64", std::process::id());
    let output = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", &script])
        .output()
        .expect("powershell.exe");
    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .expect("PowerShell reads the working set")
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn every_control_the_keyboard_reaches_has_a_name() {
    check(None);
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session at 200 %"]
fn every_control_the_keyboard_reaches_has_a_name_at_200_percent() {
    check(Some(DOUBLE));
}

fn check(scale: Option<u32>) {
    let _live = uia::live_window();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model.clone(),
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    let mut faults = Vec::new();
    let mut cost = None;
    for &section in SectionId::all() {
        if !section.offered(&model) {
            continue;
        }
        let title = localizer.text(section.heading_id().as_str());
        let asked = Instant::now();
        adapter.activate_action(&preferences_page_action(section));
        let window = uia::wait_until(APPEAR, uia::process_window).expect("the window appears");
        // SAFETY: a plain query about the live window.
        let dpi = unsafe { GetDpiForWindow(window) };
        if let Some(scale) = scale.filter(|&scale| scale != dpi) {
            tessera_ui_test_support::test_support::test_env::exit_unrun(
                "every_control_the_keyboard_reaches_has_a_name_at_200_percent",
                "a primary monitor at 200 %",
                &format!("the window has {dpi} dpi, not {scale}"),
            );
        }
        let found = uia::wait_until(APPEAR, || focusable(window, &title))
            .unwrap_or_else(|| panic!("{title:?} opens: {}", uia::tree_dump(window)));
        cost.get_or_insert_with(|| (dpi, asked.elapsed(), working_set()));
        assert!(found.count > 0, "{title:?} has no control for the keyboard");
        faults.extend(
            found
                .unnamed
                .into_iter()
                .map(|control| format!("{title}: {control}")),
        );
    }
    let (dpi, start, bytes) = cost.expect("Preferences has a page");
    println!(
        "EVIDENCE Preferences at {dpi} dpi: first page after {} ms, working set {} MiB",
        start.as_millis(),
        bytes / (1024 * 1024)
    );
    assert!(faults.is_empty(), "controls without a name: {faults:#?}");
}
