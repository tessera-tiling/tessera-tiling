// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt implementation of the runtime duty traits ([`AppLifecycle`], …): the application object, the single instance
//! on the session bus, the actions, the timers and descriptor watches of the composition
//! root's poll loop, the clipboard, the preferences window and the HUD.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::Duration;

use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, WindowPicker,
    navigation::{SectionId, preferences_page_action},
};
use tessera_ui::system_appearance::{follow_system_appearance, stop_following_system_appearance};
use tessera_ui::toolkit::layout::{Size, WindowSpec};
use tessera_ui::tray::{TrayActionCallback, TrayError, TrayHandle, TrayIcon, TrayProvider};
use tessera_ui::{
    ActionBus, AppLifecycle, ChangeFailure, Clipboard, HudHost, HudSurface, NotificationStrategy,
    Opener, PreferencesHost, Timers, TrayHost, UiApplicationHold, UiRuntimeFailure,
    UiUnavailableReason, UnsupportedOpener,
};
use tessera_ui_platform_freedesktop::FreedesktopTrayHost;

use crate::hud::QtHud;
use crate::platform::QtSystemAppearance;
use crate::platform::bridge::{self, Announcement};
use crate::platform::instance::{self, Claim, Instance, Request};
use crate::platform::shim;
use crate::preferences::window::Services;
use tessera_ui::preferences::pages::dialogs::DialogRequest;
use tessera_ui::preferences::window_controller::WindowInput;

mod preferences;
mod services;
mod welcome;
pub use preferences::*;
#[doc(hidden)]
pub use welcome::open_first_start;

/// The actions and activation listeners; shared with the closure that serves the bus.
#[derive(Default)]
struct Core {
    registry: tessera_ui::ActionRegistry,
}

impl Core {
    /// Runs the loop. The primary is activated once the loop is up, as `GApplication` does on
    /// `run`: the composition root presents the preferences window from that activation. A
    /// remote forwarded its own and has nothing to present.
    fn start(
        self: &Rc<Self>,
        remote: bool,
        schedule: impl FnOnce(Box<dyn FnOnce()>),
        exec: impl FnOnce() -> i32,
    ) -> i32 {
        if !remote {
            let core = Rc::clone(self);
            schedule(Box::new(move || core.registry.activate()));
        }
        exec()
    }

    fn serve(&self, request: Request) {
        match request {
            Request::Activate => self.registry.activate(),
            Request::Action(name) => self.registry.run(&name),
        }
    }
}

/// Failures of the shell that no result could carry (a window that failed to load inside an
/// action), drained through [`AppLifecycle::take_failures`].
#[derive(Clone, Default)]
pub(crate) struct Failures(Rc<RefCell<Vec<UiRuntimeFailure>>>);

impl Failures {
    pub(crate) fn record(&self, message_id: tessera_i18n::Message, reason: &str) {
        self.0.borrow_mut().push(UiRuntimeFailure {
            message_id,
            reason: reason.to_owned(),
        });
    }

    fn take(&self) -> Vec<UiRuntimeFailure> {
        self.0.take()
    }
}

/// Keeps the controller alive without a window: the loop never quits on the last window
/// (`setQuitOnLastWindowClosed(false)`), so the guard has nothing to hold.
struct QtHold;

impl UiApplicationHold for QtHold {}

/// The Qt application behind the toolkit-neutral contract.
pub struct QtRuntime {
    core: Rc<Core>,
    instance: RefCell<Option<Instance>>,
    remote: Cell<bool>,
    preferences: Rc<Preferences>,
    failures: Failures,
    /// The port the preferences links open through, set by the composition root.
    opener: RefCell<Option<Rc<dyn Opener>>>,
    /// The pages of the contributed sections, set by the composition root.
    sections: RefCell<Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>>,
    /// The StatusNotifierItem tray and the system notification of the session.
    tray: FreedesktopTrayHost,
}

thread_local! {
    /// The preferences the scheme listener rebuilds: the latest runtime on this thread. The
    /// listener is connected once, so a repeated start replaces this instead of stacking another.
    static FOLLOWING: RefCell<Option<Weak<Preferences>>> = const { RefCell::new(None) };
}

impl QtRuntime {
    /// Starts Qt on this thread in the language `locale` and the colour scheme `scheme` (the
    /// session's); `NoDisplay` when it cannot (no display, no platform plugin). The plugin is its
    /// own copy of `tessera-ui`, so it receives `locale` and `scheme` on opening and later switches
    /// through `tessera_ui::plugin`.
    pub fn new(locale: &str, scheme: SchemeChoice) -> Result<Self, UiUnavailableReason> {
        crate::init();
        let args: Vec<String> = std::env::args().collect();
        if !shim::app_new(&args, tessera_ui::APPLICATION_ID) {
            return Err(UiUnavailableReason::NoDisplay);
        }
        // The core follows the platform palette's accent from the start: every change repaints
        // through its accent listeners.
        follow_system_appearance(Rc::new(QtSystemAppearance));
        apply_scheme(scheme);
        // Kirigami's own texts follow the language Tessera resolved, now and after a switch.
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        shim::set_language(localizer.locale());
        bridge::set_no_window_locale(Some(localizer.locale()));
        let failures = Failures::default();
        let preferences = Rc::new(Preferences {
            welcome: Rc::default(),
            services: RefCell::new(None),
            root: Cell::new(None),
            language_rebuild: Cell::new(false),
            localizer: RefCell::new(localizer),
            failures: failures.clone(),
        });
        FOLLOWING.with(|following| {
            let first = following.borrow().is_none();
            *following.borrow_mut() = Some(Rc::downgrade(&preferences));
            if first {
                tessera_ui::plugin::connect_language_changed(|localizer| {
                    let current = FOLLOWING
                        .with(|following| following.borrow().as_ref().and_then(Weak::upgrade));
                    if let Some(preferences) = current {
                        preferences.set_language(localizer.locale());
                    }
                });
                tessera_ui::plugin::connect_scheme_changed(|choice| {
                    let current = FOLLOWING
                        .with(|following| following.borrow().as_ref().and_then(Weak::upgrade));
                    if let Some(preferences) = current {
                        preferences.set_scheme(choice);
                    }
                });
                // The core resolved the accent in force again (a saved user accent, a platform
                // change): the palette paints it, and an open window is rebuilt.
                tessera_ui::plugin::connect_accent_changed(|_| {
                    let current = FOLLOWING
                        .with(|following| following.borrow().as_ref().and_then(Weak::upgrade));
                    if let Some(preferences) = current {
                        apply_user_accent();
                        preferences.accent_changed();
                    }
                });
            }
        });
        Ok(Self {
            core: Rc::new(Core::default()),
            instance: RefCell::new(None),
            remote: Cell::new(false),
            preferences,
            failures,
            opener: RefCell::new(None),
            sections: RefCell::default(),
            tray: FreedesktopTrayHost::default(),
        })
    }

    /// Puts `tag` in force for Kirigami's texts and rebuilds an open preferences window in it.
    /// The process-wide language bus runs the same step on every switch.
    pub fn set_language(&self, tag: &str) {
        self.preferences.set_language(tag);
    }

    /// The preferences window once something opened it, `None` before. It is where the host
    /// (and the test of the tray's "open this page") reads which page the window shows.
    pub fn preferences_window(&self) -> Option<shim::Root> {
        self.preferences.root.get()
    }
}

impl Drop for QtRuntime {
    /// The latest runtime on this thread ends: the thread stops following the platform accent,
    /// so no surface opened after it paints the accent it reported.
    fn drop(&mut self) {
        let latest = FOLLOWING.with(|following| {
            following
                .borrow()
                .as_ref()
                .is_some_and(|current| current.ptr_eq(&Rc::downgrade(&self.preferences)))
        });
        if latest {
            stop_following_system_appearance();
        }
    }
}

impl AppLifecycle for QtRuntime {
    fn application_id(&self) -> Option<String> {
        Some(tessera_ui::APPLICATION_ID.to_owned())
    }

    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        match instance::claim(tessera_ui::APPLICATION_ID)
            .map_err(|error| tessera_ui::UiRuntimeError::Provider(error.to_string()))?
        {
            Claim::Remote => {
                self.remote.set(true);
                Ok(())
            }
            Claim::Primary(mut primary) => {
                if let Some((fd, take)) = primary.wake() {
                    let core = Rc::clone(&self.core);
                    let mut take = take;
                    shim::watch(
                        fd,
                        Box::new(move || {
                            for request in take() {
                                core.serve(request);
                            }
                            true
                        }),
                    )?;
                }
                *self.instance.borrow_mut() = Some(primary);
                Ok(())
            }
        }
    }

    fn is_remote(&self) -> bool {
        self.remote.get()
    }

    fn activate(&self) {
        if self.remote.get() {
            // A forward that fails leaves the first process as it was; there is no one
            // else to tell.
            let _ = instance::activate_remote(tessera_ui::APPLICATION_ID);
        } else {
            self.core.registry.activate();
        }
    }

    fn connect_activate(&self, callback: Rc<dyn Fn()>) {
        self.core.registry.connect(callback);
    }

    fn hold(&self) -> Box<dyn UiApplicationHold> {
        Box::new(QtHold)
    }

    fn run(&self, _args: &[&str]) -> u8 {
        let code = self.core.start(
            self.remote.get(),
            |activate| shim::once(Duration::ZERO, activate),
            shim::exec,
        );
        u8::try_from(code).unwrap_or(1)
    }

    fn quit(&self) {
        shim::quit();
    }

    fn take_failures(&self) -> Vec<UiRuntimeFailure> {
        self.failures.take()
    }
}

impl ActionBus for QtRuntime {
    fn activate_action(&self, name: &str) {
        if self.remote.get() {
            let _ = instance::activate_action_remote(tessera_ui::APPLICATION_ID, name);
        } else {
            self.core.registry.run(name);
        }
    }

    fn add_action(&self, name: &str, callback: Rc<dyn Fn()>) {
        self.core.registry.add(name, callback);
    }

    fn has_action(&self, name: &str) -> bool {
        self.core.registry.has(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clipboard_refusal_is_in_the_english_catalog() {
        // Other locales fall back to English, so only `en` is checked here; the other nine are
        // held by `cargo nextest run -p tessera-i18n`.
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let id = tessera_ui::ClipboardFailure::NotKept.message_id();
        assert_ne!(localizer.text(id), id.as_str(), "en lacks {id}");
    }

    type Job = Box<dyn FnOnce()>;

    /// Runs `Core::start` with a loop that fires what was scheduled before it returns, and
    /// reports how many times the activation listener ran.
    fn activations_during_start(remote: bool) -> usize {
        let core = Rc::new(Core::default());
        let count = Rc::new(Cell::new(0));
        let seen = Rc::clone(&count);
        core.registry
            .connect(Rc::new(move || seen.set(seen.get() + 1)));
        let queued: Rc<RefCell<Vec<Job>>> = Rc::default();
        let sink = Rc::clone(&queued);
        let code = core.start(
            remote,
            move |job| sink.borrow_mut().push(job),
            || {
                for job in queued.take() {
                    job();
                }
                0
            },
        );
        assert_eq!(code, 0);
        count.get()
    }

    #[test]
    fn the_primary_is_activated_once_when_the_loop_starts() {
        assert_eq!(activations_during_start(false), 1);
    }

    #[test]
    fn a_remote_does_not_activate_itself_twice() {
        assert_eq!(activations_during_start(true), 0);
    }

    #[test]
    #[ignore = "live session: needs the installed Kirigami catalog, run with --ignored"]
    fn kirigami_follows_the_resolved_locale_at_startup_and_after_switching() {
        const CHILD: &str = "TESSERA_QT_LOCALE_TEST_CHILD";
        const CATALOG: &str = "/usr/share/locale/pt_BR/LC_MESSAGES/libkirigami6_qt.qm";
        if !std::path::Path::new(CATALOG).is_file() {
            tessera_ui_test_support::test_support::test_env::unrun(
                "kirigami_follows_the_resolved_locale_at_startup_and_after_switching",
                "qt",
                &format!("{CATALOG} is not installed"),
            );
            return;
        }
        if std::env::var_os(CHILD).is_none() {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap());
            child
                .args([
                    "--exact",
                    "--include-ignored",
                    "runtime::tests::kirigami_follows_the_resolved_locale_at_startup_and_after_switching",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .env("LANGUAGE", "de");
            // The test checks locale, not drawing; a build with no display (RPM %check) has no Qt platform.
            if std::env::var_os("QT_QPA_PLATFORM").is_none() {
                child.env("QT_QPA_PLATFORM", "offscreen");
            }
            let output = child.output().unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        let runtime = QtRuntime::new("pt-BR", SchemeChoice::System)
            .expect("Qt starts in the private display harness");
        let root = shim::load_with(
            "data:text/plain,import QtQuick; import org.kde.kirigami as Kirigami; \
             Kirigami.SearchField { objectName: \"search\"; text: \"test\"; \
             property string clearText: rightActions[0].text }",
            &[],
        )
        .unwrap_or_else(|error| panic!("native Kirigami SearchField loads: {error}"));
        assert_eq!(
            root.text_of("search", "clearText").as_deref(),
            Some("Limpar pesquisa")
        );
        runtime.set_language("en");
        assert_eq!(
            root.text_of("search", "clearText").as_deref(),
            Some("Clear search")
        );
        runtime.set_language("pt-BR");
        assert_eq!(
            root.text_of("search", "clearText").as_deref(),
            Some("Limpar pesquisa")
        );
    }
}
