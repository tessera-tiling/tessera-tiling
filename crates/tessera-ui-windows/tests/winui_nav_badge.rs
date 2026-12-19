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
use tessera_ui::{ActionBus, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui::{ShortcutAction, ShortcutCollisionRow};
use tessera_ui_windows::Win32RuntimeAdapter;
use tessera_ui_windows::platform;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::{
    IUIAutomationElement, IUIAutomationExpandCollapsePattern, TreeScope_Descendants,
    UIA_ExpandCollapsePatternId, UIA_TextControlTypeId,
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

/// A model whose only conflict is the Cycle layout forward shortcut's, and the nav badge text
/// the core gives it.
fn conflicted(localizer: &Localizer) -> (PreferencesModel, String) {
    let mut model = PreferencesModel::new(localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: ShortcutAction::CycleLayoutForward.action_id().into(),
        accelerator: "<Super>space".to_owned(),
        owner: "org.example.Owner".to_owned(),
    });
    let count = section_badges(&model)[&SectionId::Shortcuts]
        .text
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
        .find(|f| f.name == shortcuts && !f.text)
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
}

#[test]
fn the_badge_goes_when_the_last_conflict_is_resolved_on_the_page() {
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
