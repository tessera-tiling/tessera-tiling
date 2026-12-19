// SPDX-License-Identifier: GPL-3.0-or-later
//! The call-to-action button of a status banner on the WinUI Application page, as a reader
//! meets it: the core marks the button `prominent` and its banner `layout.buttons`, so the
//! window fills the button with the accent in force and stands it at the end of the bar,
//! narrower than the bar. The state is the one that makes the core offer the banner (the
//! autostart waits for approval, the system refuses notifications), the window the real one,
//! the reader's eye UI Automation geometry and the pixel the screen shows. Needs a Windows
//! desktop session. Off Windows this file is empty (UNRUN).
#![cfg(windows)]

mod common;

use std::rc::Rc;
use std::time::Duration;

use common::uia::{named_element, process_window, wait_until, with_uia};
use tessera_i18n::Localizer;
use tessera_ui::autostart::{AutostartError, AutostartState};
use tessera_ui::notification::NotificationAccess;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Align;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::platform;
use tessera_ui_windows::{Win32RuntimeAdapter, WinUiProfile};
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, TreeScope_Descendants,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SWP_NOMOVE, SWP_NOZORDER, SetForegroundWindow, SetWindowPos,
};

const APPEAR: Duration = Duration::from_secs(30);
/// A wide window, so no banner takes its narrow (stacked) form.
const WIDE_WIDTH: i32 = 1100;
const WIDE_HEIGHT: i32 = 760;
/// Device pixels between two edges the layout makes equal (rounding of fractional sizes).
const EDGE_SLACK: i32 = 2;
/// Summed channel distance within which the painted fill is the accent in force.
const FILL_TOLERANCE: i32 = 24;

/// What the core declares of one banner that offers a button.
struct Declared {
    /// The first line of the banner (its title or its message): the text inside the bar.
    line: String,
    /// The button's words.
    button: String,
    /// Where the core stands the button across the bar.
    buttons: Option<Align>,
}

/// The Application page's banners with a prominent button, as the core builds them for `model`.
fn declared_banners(localizer: &Rc<Localizer>, model: &PreferencesModel) -> Vec<Declared> {
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model.clone();
    let draft = PreferencesDraft::from_model(ui);
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let state = SettingsState::<WinUiProfile>::new(
        content,
        SectionId::Application,
        Rc::clone(localizer),
        Box::new(move || draft.clone()),
    )
    .expect("the Application page builds");
    let tree: &Tree = state.tree();
    tree.nodes()
        .filter(|node| node.kind == NodeKind::Banner)
        .filter_map(|banner| {
            let button = banner
                .children
                .iter()
                .find(|child| child.kind == NodeKind::Button && child.prominent)?;
            let line = banner.children.first()?.children.first()?;
            Some(Declared {
                line: line.text.as_ref()?.resolve(localizer),
                button: button.text.as_ref()?.resolve(localizer),
                buttons: banner.layout.buttons,
            })
        })
        .collect()
}

#[test]
fn a_banner_button_is_accent_filled_and_ends_the_bar_unstretched() {
    let adapter = Win32RuntimeAdapter::new();
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    // The system waits for the person to approve the login entry, and refuses notifications.
    model.application.autostart = AutostartState::Unavailable {
        reason: AutostartError::ApprovalRequired,
    };
    model.general.notification_access = NotificationAccess::Denied;
    let declared = declared_banners(&localizer, &model);
    assert_eq!(
        declared.len(),
        2,
        "the core offers the autostart-approval and the notification-access banners"
    );

    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Application));
    let window =
        wait_until(APPEAR, process_window).expect("the Application preferences window appears");
    // SAFETY: `window` is the live top-level window this test just found.
    unsafe {
        SetWindowPos(
            window,
            None,
            0,
            0,
            WIDE_WIDTH,
            WIDE_HEIGHT,
            SWP_NOMOVE | SWP_NOZORDER,
        )
        .expect("the window takes a wide size");
        let _ = SetForegroundWindow(window);
    }

    for banner in &declared {
        assert_eq!(
            banner.buttons,
            Some(Align::End),
            "the core ends the button of `{}` across the bar",
            banner.line
        );
        // The button is laid out a frame or more before its accent fill reaches the screen, so
        // the wait holds out for the fill; the last frame seen answers when it never comes.
        let mut last = None;
        let painted = wait_until(APPEAR, || {
            let seen = with_uia(window, |automation, root| {
                // The page is taller than the window: a banner below the fold has no geometry
                // until the reader scrolls to it.
                common::uia::scroll_to_end(automation, root)?;
                // SAFETY: plain queries over the live UI Automation tree; once scrolled, the
                // focus brings the button into view.
                unsafe { named_element(automation, root, &banner.button)?.SetFocus()? };
                measure(automation, root, banner)
            })
            .flatten()?;
            last = Some(seen);
            (seen.accent_distance <= FILL_TOLERANCE).then_some(seen)
        });
        let seen = painted
            .or(last)
            .unwrap_or_else(|| panic!("the banner of `{}` is on screen", banner.line));

        let (bar, button) = (seen.bar, seen.button);
        assert!(
            (bar.right - button.right).abs() <= EDGE_SLACK,
            "`{}` ends the bar: bar {bar:?}, button {button:?}",
            banner.button
        );
        assert!(
            button.left > bar.left && button.right - button.left < bar.right - bar.left,
            "`{}` keeps its own width instead of stretching: bar {bar:?}, button {button:?}",
            banner.button
        );
        assert!(
            seen.accent_distance <= FILL_TOLERANCE,
            "`{}` is filled with the accent in force: its pixel {:?} is {} away (window in front: \
             {})",
            banner.button,
            seen.fill,
            seen.accent_distance,
            seen.in_front
        );
    }
}

/// What the live window shows of one banner.
#[derive(Clone, Copy)]
struct Seen {
    bar: RECT,
    button: RECT,
    /// Summed channel distance of the button's fill to the accent in force.
    accent_distance: i32,
    /// The button's fill as read from the screen, red, green and blue.
    fill: [i32; 3],
    /// Whether the window was the foreground window when the fill was read.
    in_front: bool,
}

/// The bar that holds the banner's first line, its button and the button's fill; `None` while
/// either is off screen or not laid out yet.
fn measure(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    banner: &Declared,
) -> windows::core::Result<Option<Seen>> {
    // SAFETY: plain queries over the live UI Automation tree and the screen's pixels.
    unsafe {
        let text = named_element(automation, root, &banner.line)?;
        let button = named_element(automation, root, &banner.button)?;
        if text.CurrentIsOffscreen()?.as_bool() || button.CurrentIsOffscreen()?.as_bool() {
            return Ok(None);
        }
        let (text_rect, button_rect) = (
            text.CurrentBoundingRectangle()?,
            button.CurrentBoundingRectangle()?,
        );
        // The bar is the smallest InfoBar around the text.
        let everything = automation.CreateTrueCondition()?;
        let elements = root.FindAll(TreeScope_Descendants, &everything)?;
        let mut bar: Option<RECT> = None;
        for index in 0..elements.Length()? {
            let element = elements.GetElement(index)?;
            if element.CurrentClassName()? != "Microsoft.UI.Xaml.Controls.InfoBar" {
                continue;
            }
            let rect = element.CurrentBoundingRectangle()?;
            let around = rect.left <= text_rect.left
                && rect.right >= text_rect.right
                && rect.top <= text_rect.top
                && rect.bottom >= text_rect.bottom;
            let smaller = bar.is_none_or(|best| {
                (rect.right - rect.left) * (rect.bottom - rect.top)
                    < (best.right - best.left) * (best.bottom - best.top)
            });
            if around && smaller {
                bar = Some(rect);
            }
        }
        let Some(bar) = bar else { return Ok(None) };
        // Between the button's left edge and its padding, where only the fill is drawn.
        let height = button_rect.bottom - button_rect.top;
        let probe = (
            button_rect.left + height / 4,
            (button_rect.top + button_rect.bottom) / 2,
        );
        let in_front = windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow()
            == windows::Win32::UI::WindowsAndMessaging::GetAncestor(
                windows::Win32::UI::WindowsAndMessaging::WindowFromPoint(
                    windows::Win32::Foundation::POINT {
                        x: probe.0,
                        y: probe.1,
                    },
                ),
                windows::Win32::UI::WindowsAndMessaging::GA_ROOT,
            );
        let screen = GetDC(None);
        let pixel = GetPixel(screen, probe.0, probe.1).0;
        ReleaseDC(None, screen);
        let channels = [
            (pixel & 0xff) as i32,
            ((pixel >> 8) & 0xff) as i32,
            ((pixel >> 16) & 0xff) as i32,
        ];
        // The core's accent in force (the system accent kept legible in the scheme in force), the
        // value every Windows paint path fills with; not a raw `UISettings` shade.
        let accent = tessera_ui_platform_windows::system_accent();
        let distance = (channels[0] - i32::from(accent.0)).abs()
            + (channels[1] - i32::from(accent.1)).abs()
            + (channels[2] - i32::from(accent.2)).abs();
        Ok(Some(Seen {
            bar,
            button: button_rect,
            accent_distance: distance,
            fill: channels,
            in_front,
        }))
    }
}
