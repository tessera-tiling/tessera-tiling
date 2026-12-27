// SPDX-License-Identifier: GPL-3.0-or-later
//! The unreadable-windows warning in the title bar follows the session while the Preferences
//! window is ALREADY OPEN: when the windows stop being readable (the model's
//! `window_lists_unreadable` turns on) the header swaps "Organization active" for the warning,
//! and back when they can be read again. Two paths are checked on one open window: the 1 s
//! visible-window run-loop timer of the window itself (nothing is sent: the run loop runs and
//! the timer reads the model again), and the `SESSION_CHANGED_ACTION` the app sends when a
//! window opens or closes.
//!
//! `harness = false`: the header is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it and closed at
//! the end. Needs a macOS session with a window server.

#[cfg(target_os = "macos")]
mod native {
    use crate::common::spin_for;
    use std::cell::Cell;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use objc2::MainThreadMarker;
    use objc2::rc::{Retained, autoreleasepool};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSTextField, NSView, NSWindow,
    };

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::permission::PermissionProbe;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    const ACTIVE: &str = "ui-header-tiling-on";
    const WARNING: &str = "ui-header-window-lists-unreadable";

    fn collect(view: &NSView, found: &mut Vec<String>) {
        if let Some(label) = view.downcast_ref::<NSTextField>() {
            found.push(label.stringValue().to_string());
        }
        for child in view.subviews() {
            collect(&child, found);
        }
    }

    /// Every text a label shows anywhere in the window: the page and the title bar (the strip
    /// sits in a title-bar accessory).
    fn texts(window: &NSWindow) -> Vec<String> {
        let mut found = Vec::new();
        let content = window.contentView().expect("the window has content");
        collect(&content, &mut found);
        for accessory in window.titlebarAccessoryViewControllers() {
            collect(&accessory.view(), &mut found);
        }
        found
    }

    /// What the header says about the organization: the one of `texts` that is one of its
    /// three states, `None` when no state text is drawn.
    fn header(window: &NSWindow, localizer: &Localizer) -> Option<String> {
        let states = [
            localizer.text(ACTIVE),
            localizer.text("ui-header-tiling-off"),
            localizer.text(WARNING),
        ];
        let shown: Vec<String> = texts(window)
            .into_iter()
            .filter(|text| states.contains(text))
            .collect();
        assert!(shown.len() <= 1, "two header states drawn: {shown:?}");
        shown.into_iter().next()
    }

    /// Longest the run loop may go without the window's timer reading the model: only a timer
    /// that is gone (or a window that is not visible) is silent this long, however loaded the
    /// machine is.
    const TIMER_SILENT: Duration = Duration::from_secs(30);

    /// Runs the loop until the header shows `want`, two permission polls complete, or the polls
    /// stop. Startup can read the model several times before the first timer tick.
    fn wait_until(
        window: &NSWindow,
        localizer: &Localizer,
        reads: &Cell<usize>,
        want: &str,
    ) -> String {
        let first = reads.get();
        let (mut seen, mut heard) = (first, Instant::now());
        loop {
            autoreleasepool(|_| spin_for(0.1));
            let shown = header(window, localizer).unwrap_or_default();
            if reads.get() != seen {
                (seen, heard) = (reads.get(), Instant::now());
            }
            let polls = seen - first;
            if shown == want {
                return shown;
            }
            if polls >= 2 || heard.elapsed() >= TIMER_SILENT {
                panic!(
                    "header shows {shown:?}, expected {want:?} after {polls} polls; visible={}",
                    window.isVisible()
                );
            }
        }
    }

    #[derive(Default)]
    struct Polls(Cell<usize>);

    impl PermissionProbe for Polls {
        fn is_trusted(&self) -> bool {
            self.0.set(self.0.get() + 1);
            true
        }

        fn is_trusted_prompting(&self) -> bool {
            panic!("refresh must not ask for permission")
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let localizer = Localizer::with_locale("en");
        let (active, warning) = (localizer.text(ACTIVE), localizer.text(WARNING));
        assert_ne!(active, warning, "the two states read differently");

        let unreadable = Rc::new(Cell::new(false));
        let model = {
            let unreadable = Rc::clone(&unreadable);
            move || {
                let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
                model.tiling_enabled = true;
                model.window_lists_unreadable = unreadable.get();
                model
            }
        };
        let adapter = AppKitRuntimeAdapter::new();
        let polls = Rc::new(Polls::default());
        adapter.set_accessibility_probe_for_test(polls.clone());
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Application);
        let window: Retained<NSWindow> = window;

        assert_eq!(
            header(&window, &localizer).as_deref(),
            Some(active.as_str()),
            "the window opens with the windows readable"
        );

        // The timer: the windows stop being readable; nothing tells the window.
        unreadable.set(true);
        assert_eq!(
            wait_until(&window, &localizer, &polls.0, &warning),
            warning,
            "the open window's own timer shows the warning"
        );
        unreadable.set(false);
        assert_eq!(
            wait_until(&window, &localizer, &polls.0, &active),
            active,
            "the open window's own timer goes back to the active text on recovery"
        );

        // The session-changed notification, read at once (no run-loop turn in between).
        unreadable.set(true);
        adapter.activate_action(tessera_ui::SESSION_CHANGED_ACTION);
        assert_eq!(
            header(&window, &localizer).as_deref(),
            Some(warning.as_str()),
            "the session-changed action shows the warning at once"
        );
        unreadable.set(false);
        adapter.activate_action(tessera_ui::SESSION_CHANGED_ACTION);
        assert_eq!(
            header(&window, &localizer).as_deref(),
            Some(active.as_str()),
            "the session-changed action goes back to the active text at once"
        );
        assert!(adapter.take_failures().is_empty());
        window.close();
        println!("test header_unreadable_refresh ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
