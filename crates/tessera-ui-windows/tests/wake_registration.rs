// SPDX-License-Identifier: GPL-3.0-or-later
//! A wake trigger posted from another thread runs the callback on the UI thread once the
//! message loop pumps, never inline and never on the posting thread; a trigger before the
//! loop starts, after it ended, or after the registration dropped neither panics nor runs it
//! off the UI thread; a callback returning `false` unregisters. Needs a Windows host: off
//! Windows this file is empty (UNRUN).
#![cfg(windows)]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::thread::ThreadId;
use std::time::Duration;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{
    ActionBus, AppLifecycle, Clipboard, FatalAlert, FatalAlertError, PREFERENCES_ACTION,
    PreferencesHost, RESET_LAYOUTS_ACTION, Timers,
};
use tessera_ui_windows::Win32RuntimeAdapter;
use tessera_ui_windows::platform;
use windows::Win32::Foundation::{GENERIC_ALL, LPARAM, WPARAM};
use windows::Win32::System::StationsAndDesktops::{
    CloseWindowStation, CreateWindowStationW, GetProcessWindowStation, HWINSTA,
    SetProcessWindowStation,
};
use windows::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible, PostMessageW, WM_CLOSE};
use windows::core::PCWSTR;

#[path = "common/uia.rs"]
mod uia;
#[allow(dead_code)]
#[path = "common/work_area.rs"]
mod work_area;

/// Keeps what a failed start of Preferences reports: the native error box would wait for a person.
#[derive(Default)]
struct RecordedAlert(RefCell<Vec<String>>);

impl FatalAlert for RecordedAlert {
    fn show_fatal_alert(&self, title: &str, message: &str) -> Result<(), FatalAlertError> {
        self.0.borrow_mut().push(format!("{title}: {message}"));
        Ok(())
    }
}

impl RecordedAlert {
    /// The action guard catches a panic, so the test asserts here, after the action returned.
    fn assert_silent(&self) {
        let shown = self.0.borrow();
        assert!(shown.is_empty(), "Preferences did not open: {shown:?}");
    }
}

/// An adapter with its Preferences actions, which reports a failed start to `alert`.
fn preferences_adapter(
    alert: &Rc<RecordedAlert>,
    localizer: &Localizer,
) -> Rc<Win32RuntimeAdapter> {
    let adapter = Rc::new(Win32RuntimeAdapter::new().with_fatal_alert(alert.clone()));
    let mut model = PreferencesModel::new(localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter
}

/// While it lives, the window station of this process is not visible, so the WinUI shell refuses
/// to start at its first probe. Dropping it, also by a panic, gives the process its station back.
/// Only this process changes station: its session keeps its desktop, input and access rights.
struct HiddenStation {
    before: HWINSTA,
    hidden: HWINSTA,
}

impl HiddenStation {
    /// Panics when the computer refuses the station: the test then fails, it is never skipped.
    fn enter() -> Self {
        // SAFETY: the query has no preconditions; the handle it gives is never closed here.
        let before =
            unsafe { GetProcessWindowStation() }.expect("the process has a window station");
        // SAFETY: a null name asks for the unnamed station of this logon session.
        let hidden = unsafe { CreateWindowStationW(PCWSTR::null(), 0, GENERIC_ALL.0, None) }
            .expect("this computer lets the test create a window station");
        let station = Self { before, hidden };
        // SAFETY: `hidden` is the live handle created above.
        unsafe { SetProcessWindowStation(hidden) }.expect("the process takes the hidden station");
        station
    }
}

impl Drop for HiddenStation {
    fn drop(&mut self) {
        // SAFETY: `before` is still open, and `hidden` is closed once, after the process left it.
        unsafe {
            SetProcessWindowStation(self.before).expect("the process takes its station back");
            let _ = CloseWindowStation(self.hidden);
        }
    }
}

/// Runs the loop until something calls `quit`; a missed wake trips the watchdog instead of
/// hanging. The timer cannot be cancelled, so `done` turns a stale one into a no-op.
fn run_until_quit(adapter: &Rc<Win32RuntimeAdapter>) {
    let done = Rc::new(Cell::new(false));
    let timed_out = Rc::new(Cell::new(false));
    let (flag, expired, quitter) = (Rc::clone(&done), Rc::clone(&timed_out), Rc::clone(adapter));
    adapter.once_after(
        Duration::from_secs(5),
        Box::new(move || {
            if !flag.get() {
                expired.set(true);
                quitter.quit();
            }
        }),
    );
    adapter.run(&[]);
    done.set(true);
    assert!(!timed_out.get(), "the wake never ran before the watchdog");
}

#[test]
fn wake_posts_to_the_ui_loop_and_a_false_callback_unregisters() {
    let adapter = Rc::new(Win32RuntimeAdapter::new());
    let ui_thread = std::thread::current().id();
    let calls = Rc::new(Cell::new(0_u32));
    // Asserting inside the callback would be swallowed by the runtime's panic guard.
    let threads: Rc<RefCell<Vec<ThreadId>>> = Rc::default();
    let (seen, on, quitter) = (Rc::clone(&calls), Rc::clone(&threads), Rc::clone(&adapter));
    let (registration, trigger) = adapter
        .register_wake(Box::new(move || {
            on.borrow_mut().push(std::thread::current().id());
            seen.set(seen.get() + 1);
            quitter.quit();
            true
        }))
        .expect("wake registers");

    // Before the loop starts, from another thread: queued, never inline.
    let posted = trigger.clone();
    std::thread::spawn(move || posted.trigger())
        .join()
        .expect("posting does not panic off the UI thread");
    assert_eq!(
        calls.get(),
        0,
        "posting never runs the callback off the loop"
    );
    trigger.trigger();
    assert_eq!(calls.get(), 0, "trigger() never runs the callback inline");

    // Each queued post runs once; the quit flag only ends the loop after both are delivered.
    run_until_quit(&adapter);
    assert_eq!(calls.get(), 2, "each queued post runs once");
    assert_eq!(
        *threads.borrow(),
        vec![ui_thread; 2],
        "runs on the UI thread"
    );

    // After the loop ended and after the registration dropped: no panic, no run.
    trigger.trigger();
    drop(registration);
    trigger.trigger();
    assert_eq!(calls.get(), 2);

    let run_briefly = || {
        let quitter = Rc::clone(&adapter);
        adapter.once_after(Duration::from_millis(150), Box::new(move || quitter.quit()));
        adapter.run(&[]);
    };
    run_briefly();
    assert_eq!(calls.get(), 2, "a wake after unregistering never runs");

    // A callback returning false unregisters: the second post finds nothing.
    let once = Rc::new(Cell::new(0_u32));
    let (seen, quitter) = (Rc::clone(&once), Rc::clone(&adapter));
    let (_registration, trigger) = adapter
        .register_wake(Box::new(move || {
            seen.set(seen.get() + 1);
            quitter.quit();
            false
        }))
        .expect("wake registers");
    trigger.trigger();
    run_until_quit(&adapter);
    assert_eq!(once.get(), 1);
    trigger.trigger();
    run_briefly();
    assert_eq!(once.get(), 1, "a callback returning false is unregistered");
}

/// Task 8 cutover guard: timers, wakes and clipboard completion keep working
/// across a Preferences close, and the tray action reopens the one hidden
/// window instead of a second. Passes before the cutover and must keep
/// passing after the services move to the WinUI loop, so a regression fails
/// here first.
#[test]
fn wake_and_timer_still_run_after_preferences_closes() {
    let alert = Rc::new(RecordedAlert::default());
    let localizer = Localizer::with_locale("en");
    let adapter = preferences_adapter(&alert, &localizer);
    let ui_thread = std::thread::current().id();
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    alert.assert_silent();

    let timeout = Duration::from_secs(30);
    let window = uia::wait_until(timeout, uia::process_window).expect("Preferences window appears");
    let add_label = localizer.text("ui-layouts-add-layout");
    uia::wait_until(timeout, || {
        uia::has_named_element(window, &add_label).then_some(())
    })
    .expect("the Layouts page shows Add to cycle");

    // SAFETY: `window` is the live Preferences HWND this test just found; the
    // message carries no pointer.
    unsafe {
        PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)).expect("the close is posted");
    }
    uia::wait_until(timeout, || {
        // SAFETY: reads the visibility of the live window handle above.
        (!unsafe { IsWindowVisible(window) }.as_bool()).then_some(())
    })
    .expect("closing Preferences hides it for the tray");

    let once_fired = Rc::new(Cell::new(0_u32));
    let repeat_fired = Rc::new(Cell::new(0_u32));
    {
        let seen = Rc::clone(&once_fired);
        adapter.once_after(
            Duration::from_millis(200),
            Box::new(move || {
                seen.set(seen.get() + 1);
            }),
        );
    }
    {
        let seen = Rc::clone(&repeat_fired);
        adapter.every(
            Duration::from_millis(100),
            Box::new(move || {
                let count = seen.get() + 1;
                seen.set(count);
                count < 2
            }),
        );
    }

    // Asserting inside the callback would be swallowed by the runtime's panic guard.
    let wake_calls = Rc::new(Cell::new(0_u32));
    let threads: Rc<RefCell<Vec<ThreadId>>> = Rc::default();
    let (seen, on) = (Rc::clone(&wake_calls), Rc::clone(&threads));
    let (registration, trigger) = adapter
        .register_wake(Box::new(move || {
            on.borrow_mut().push(std::thread::current().id());
            seen.set(seen.get() + 1);
            true
        }))
        .expect("wake registers");

    // From another thread: queued, never inline and never on that thread.
    let posted = trigger.clone();
    std::thread::spawn(move || posted.trigger())
        .join()
        .expect("posting does not panic off the UI thread");
    trigger.trigger();
    assert_eq!(
        wake_calls.get(),
        0,
        "trigger() never runs the callback inline"
    );

    let clipboard_done = Rc::new(Cell::new(0_u32));
    {
        let done_flag = Rc::clone(&clipboard_done);
        adapter.copy_to_clipboard(
            "tessera-cutover-guard",
            Box::new(move |_| {
                done_flag.set(done_flag.get() + 1);
            }),
        );
    }
    assert_eq!(
        clipboard_done.get(),
        1,
        "clipboard completion fires exactly once"
    );

    // Quit once every service has answered; the watchdog fails instead of hanging.
    {
        let (once, repeat, wakes, quitter) = (
            Rc::clone(&once_fired),
            Rc::clone(&repeat_fired),
            Rc::clone(&wake_calls),
            Rc::clone(&adapter),
        );
        adapter.every(
            Duration::from_millis(100),
            Box::new(move || {
                let ready = once.get() == 1 && repeat.get() == 2 && wakes.get() == 2;
                if ready {
                    quitter.quit();
                }
                !ready
            }),
        );
    }
    run_until_quit(&adapter);
    assert_eq!(
        once_fired.get(),
        1,
        "the one-shot fires once across the close"
    );
    assert_eq!(
        repeat_fired.get(),
        2,
        "the repeating timer stops after returning false"
    );
    assert_eq!(
        wake_calls.get(),
        2,
        "each queued wake runs once on the owner loop"
    );
    assert_eq!(
        *threads.borrow(),
        vec![ui_thread; 2],
        "wakes run on the owner thread"
    );
    assert_eq!(
        clipboard_done.get(),
        1,
        "clipboard completion fires exactly once"
    );

    // Dropping the guard suppresses later triggers.
    drop(registration);
    trigger.trigger();
    {
        let quitter = Rc::clone(&adapter);
        adapter.once_after(Duration::from_millis(150), Box::new(move || quitter.quit()));
        adapter.run(&[]);
    }
    assert_eq!(wake_calls.get(), 2, "a wake after unregistering never runs");

    // Reopen through the existing action: the same hidden window comes back,
    // not a second one.
    adapter.activate_action(PREFERENCES_ACTION);
    alert.assert_silent();
    let reopened = uia::wait_until(timeout, uia::process_window);
    // SAFETY: `window` is the handle found above; the query only asks if it exists.
    let still_alive = unsafe { IsWindow(Some(window)) }.as_bool();
    let reopened = reopened.unwrap_or_else(|| {
        panic!("Preferences reopens (original window alive afterwards: {still_alive})")
    });
    assert!(
        reopened == window,
        "reopen shows the one hidden window, not a duplicate"
    );
    // SAFETY: `reopened` is the live window handle found above.
    let visible = unsafe { IsWindowVisible(reopened) }.as_bool();
    assert!(visible, "the reopened window is visible");
    adapter.quit();
}

/// The reason is with the alert when the action returns, for each action that opens Preferences.
/// It is the refusal of the first probe, not the end of the wait for a slow shell.
#[test]
fn a_refused_preferences_start_reaches_the_alert_before_the_action_returns() {
    let alert = Rc::new(RecordedAlert::default());
    let localizer = Localizer::with_locale("en");
    let adapter = preferences_adapter(&alert, &localizer);
    let layouts_page = preferences_page_action(SectionId::Layouts);

    for (action, title) in [
        (PREFERENCES_ACTION, "ui-nav-brand"),
        (layouts_page.as_str(), "ui-nav-brand"),
        (RESET_LAYOUTS_ACTION, "ui-reset-layouts-confirm-title"),
    ] {
        {
            let _hidden = HiddenStation::enter();
            adapter.activate_action(action);
        }

        let shown = alert.0.take();
        assert_eq!(shown.len(), 1, "{action}: {shown:?}");
        assert!(
            shown[0].starts_with(&localizer.text(title))
                && shown[0].contains("the WinUI shell cannot start"),
            "{action}: {shown:?}"
        );
    }
}
