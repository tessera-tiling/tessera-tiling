// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK 4 runtime ([`GtkRuntimeAdapter`]) the plain GTK provider of
//! `tessera-ui-gtk` and the libadwaita provider of `tessera-ui-adwaita` share.

use std::cell::{Cell, RefCell};
use std::os::fd::OwnedFd;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gtk4::gio;
use gtk4::gio::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::{OpenWindows, WindowPicker};
use tessera_ui::stacking::{WindowBackground, WindowStacking};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{TrayActionCallback, TrayError, TrayHandle, TrayIcon, TrayProvider};
use tessera_ui::{
    ActionBus, AppLifecycle, ChangeFailure, Clipboard, HudHost, HudSurface, NotificationStrategy,
    Opener, PreferencesChange, PreferencesHost, PreferencesModel, Timers, TrayHost,
    UiApplicationHold, UnsupportedOpener,
};
use tessera_ui_platform_freedesktop::FreedesktopTrayHost;

use crate::preferences::GtkLook;

struct GtkHold {
    _guard: gio::ApplicationHoldGuard,
}
impl UiApplicationHold for GtkHold {}

/// The GTK 4 runtime of a GTK-family provider. GTK types remain private to
/// this crate.
///
/// The look is the provider's, injected: every preferences window the runtime
/// draws takes it, whatever the snapshot carries.
pub struct GtkRuntimeAdapter {
    app: gtk4::Application,
    look: Rc<dyn GtkLook>,
    /// Set when a startup step failed: `run` then returns a failure code and
    /// `activate` handlers stay silent on the half-initialized toolkit.
    startup_failed: Rc<Cell<bool>>,
    /// The port that realizes the HUD's declared stacking, set by the composition root.
    hud_stacking: crate::hud::StackingSlot,
    /// The port the preferences links open through, set by the composition root.
    opener: RefCell<Rc<dyn Opener>>,
    /// The pages of the contributed sections, set by the composition root.
    sections: RefCell<Vec<std::sync::Arc<dyn SectionContribution>>>,
    /// The port that colours the HUD window before it maps, set by the composition root.
    hud_background: crate::hud::BackgroundSlot,
    /// The StatusNotifierItem tray and the system notification of the session.
    tray: FreedesktopTrayHost,
}

impl GtkRuntimeAdapter {
    /// The single-instance GTK application, drawing its preferences windows
    /// with `look`.
    ///
    /// Provider-facing: a provider outside this crate opens its runtime here
    /// with its own look.
    pub fn new(look: Rc<dyn GtkLook>) -> Self {
        Self::with_application(look, crate::platform::new_gtk_application())
    }

    /// The runtime of a test fixture: an application of its own, never the desktop's name, so
    /// a running Tessera daemon on the session bus cannot make the fixture remote and skip its
    /// startup.
    #[must_use]
    pub fn new_isolated(look: Rc<dyn GtkLook>) -> Self {
        Self::with_application(look, crate::platform::new_isolated_gtk_application())
    }

    fn with_application(look: Rc<dyn GtkLook>, app: gtk4::Application) -> Self {
        Self {
            app,
            look,
            startup_failed: Rc::default(),
            opener: RefCell::new(Rc::new(UnsupportedOpener)),
            sections: RefCell::default(),
            hud_background: Rc::default(),
            hud_stacking: Rc::default(),
            tray: FreedesktopTrayHost::default(),
        }
    }

    /// Runs `callback` when the application starts, after GTK initializes
    /// and before any window: where a provider sets up its toolkit. On `Err`
    /// the error's message goes to stderr, the application quits and
    /// [`run`](AppLifecycle::run) returns a failure code.
    pub fn connect_startup_fallible<E: std::error::Error>(
        &self,
        callback: impl Fn() -> Result<(), E> + 'static,
    ) {
        let failed = Rc::clone(&self.startup_failed);
        self.app.connect_startup(move |app| {
            if let Err(error) = callback() {
                eprintln!("{error}");
                failed.set(true);
                app.quit();
            }
        });
    }
}

impl AppLifecycle for GtkRuntimeAdapter {
    fn application_id(&self) -> Option<String> {
        self.app.application_id().map(|id| id.to_string())
    }
    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        self.app
            .register(None::<&gio::Cancellable>)
            .map_err(|e| tessera_ui::UiRuntimeError::Provider(e.to_string()))
    }
    fn is_remote(&self) -> bool {
        self.app.is_remote()
    }
    fn activate(&self) {
        self.app.activate();
    }
    fn connect_activate(&self, callback: Rc<dyn Fn()>) {
        let failed = Rc::clone(&self.startup_failed);
        self.app.connect_activate(move |_| {
            if !failed.get() {
                callback();
            }
        });
    }
    fn hold(&self) -> Box<dyn UiApplicationHold> {
        Box::new(GtkHold {
            _guard: self.app.hold(),
        })
    }
    fn run(&self, args: &[&str]) -> u8 {
        let code = u8::from(self.app.run_with_args(args));
        if self.startup_failed.get() {
            code.max(1)
        } else {
            code
        }
    }
    fn quit(&self) {
        self.app.quit();
    }
}

impl ActionBus for GtkRuntimeAdapter {
    fn activate_action(&self, name: &str) {
        self.app.activate_action(name, None);
    }
    fn add_action(&self, name: &str, callback: Rc<dyn Fn()>) {
        let action = gio::SimpleAction::new(name, None);
        action.connect_activate(move |_, _| callback());
        self.app.add_action(&action);
    }
    fn has_action(&self, name: &str) -> bool {
        self.app.lookup_action(name).is_some()
    }
}

impl Clipboard for GtkRuntimeAdapter {
    fn copy_to_clipboard(
        &self,
        text: &str,
        done: Box<dyn FnOnce(Result<(), tessera_ui::UiRuntimeFailure>)>,
    ) {
        let clipboard = gtk4::gdk::Display::default()
            .map(|display| gtk4::prelude::DisplayExt::clipboard(&display));
        copy_text(clipboard, text, move |kept| {
            done(kept.map_err(|failure| failure.failure(String::new())));
        });
    }
}

/// Puts `text` on `clipboard` (`None` when the session has no display) and calls `done` once
/// with whether the clipboard kept it: the one copy path of the GTK family.
pub(crate) fn copy_text(
    clipboard: Option<gtk4::gdk::Clipboard>,
    text: &str,
    done: impl FnOnce(Result<(), tessera_ui::ClipboardFailure>) + 'static,
) {
    let Some(clipboard) = clipboard else {
        done(Err(tessera_ui::ClipboardFailure::NoDisplay));
        return;
    };
    clipboard.set_text(text);
    // `set_text` only offers the text. A Wayland compositor cancels an
    // offer made without a recent input serial (a tray click or an unfocused
    // window carries none) a round trip later, and another client may take
    // the clipboard: GDK then stops owning it, so confirm only what is still
    // ours after that.
    gtk4::glib::timeout_add_local_once(tessera_ui::application::CLIPBOARD_SETTLE, move || {
        done(if clipboard.is_local() {
            Ok(())
        } else {
            Err(tessera_ui::ClipboardFailure::NotKept)
        });
    });
}

impl PreferencesHost for GtkRuntimeAdapter {
    fn set_opener(&self, opener: Rc<dyn Opener>) {
        *self.opener.borrow_mut() = opener;
    }
    fn set_sections(&self, sections: Vec<std::sync::Arc<dyn SectionContribution>>) {
        *self.sections.borrow_mut() = sections;
    }
    fn configure_preferences(
        &self,
        model: PreferencesModel,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        open_windows: Rc<dyn Fn() -> OpenWindows>,
        click_picker: Option<Rc<dyn WindowPicker>>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    ) {
        let mut services = crate::PreferencesServices::new(snapshot, on_change)
            .with_open_windows(open_windows)
            .with_opener(self.opener.borrow().clone())
            .with_sections(self.sections.borrow().clone());
        if let Some(click_picker) = click_picker {
            services = services.with_click_picker(click_picker);
        }
        crate::configure_application_with_look(&self.app, Rc::clone(&self.look), model, services);
    }
}

impl Timers for GtkRuntimeAdapter {
    fn every(&self, interval: Duration, mut callback: Box<dyn FnMut() -> bool>) {
        // Just below GDK's redraw priority (120) so a slow poll never starves
        // the frame clock, while remaining above DEFAULT_IDLE (200) so it is
        // not starved by background idle work.
        let below_redraw = gtk4::glib::Priority::from(gtk4::gdk::PRIORITY_REDRAW as i32 + 1);
        gtk4::glib::timeout_add_local_full(interval, below_redraw, move || {
            if callback() {
                gtk4::glib::ControlFlow::Continue
            } else {
                gtk4::glib::ControlFlow::Break
            }
        });
    }
    fn register_wake(
        &self,
        mut callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixStream;
        use std::sync::Arc;

        // A provider-owned socket pair: a trigger is one nonblocking byte, so the
        // callback only ever runs from the GLib source on the UI thread.
        let (reader, writer) = UnixStream::pair()?;
        reader.set_nonblocking(true)?;
        writer.set_nonblocking(true)?;
        let mut drain = reader.try_clone()?;
        let socket = gio::Socket::from_fd(OwnedFd::from(reader))
            .map_err(|error| tessera_ui::UiRuntimeError::Provider(error.to_string()))?;
        let source = gio::prelude::SocketExtManual::create_source(
            &socket,
            gtk4::glib::IOCondition::IN,
            None::<&gio::Cancellable>,
            Some("tessera-wake"),
            gtk4::glib::Priority::DEFAULT,
            move |_, _| {
                let mut bytes = [0_u8; 64];
                loop {
                    match drain.read(&mut bytes) {
                        Ok(0) => return gtk4::glib::ControlFlow::Break, // no writer left: level-readable forever
                        Ok(_) => {}
                        Err(_) => break,
                    }
                }
                if callback() {
                    gtk4::glib::ControlFlow::Continue
                } else {
                    gtk4::glib::ControlFlow::Break
                }
            },
        );
        source.attach(None);
        let writer = Arc::new(writer);
        // The registration holds a writer too: the socket never reads EOF while it lives.
        let alive = Arc::clone(&writer);
        Ok(tessera_ui::WakeRegistration::new(
            move || {
                // A full or closed socket already holds a wake-up or has no loop left.
                let _ = (&*writer).write(&[1]);
            },
            move || {
                source.destroy();
                drop(alive);
            },
        ))
    }
    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        // A one-shot deadline (such as the daemon wakeup and systemd watchdog
        // tick) runs once and cannot starve redraws, so it uses default priority.
        gtk4::glib::timeout_add_local_once(delay, callback);
    }
}

impl HudHost for GtkRuntimeAdapter {
    fn create_panel(&self) -> Option<Box<dyn tessera_ui::panel::PanelSurface>> {
        Some(Box::new(crate::panel::Guide::new(&self.app)))
    }
    fn create_hud(
        &self,
        timeout: Duration,
        localizer: Arc<Localizer>,
        drawn: DrawnValues,
    ) -> Box<dyn HudSurface> {
        let hud = crate::hud::GtkHud::with_options(&self.app, drawn, timeout, &localizer);
        hud.set_background_slot(Rc::clone(&self.hud_background));
        hud.set_stacking_slot(Rc::clone(&self.hud_stacking));
        Box::new(hud)
    }
    fn set_window_stacking(&self, stacking: Rc<dyn WindowStacking>) {
        *self.hud_stacking.borrow_mut() = Some(stacking);
    }
    fn set_hud_background(&self, background: Rc<dyn WindowBackground>) {
        *self.hud_background.borrow_mut() = Some(background);
    }
}

impl TrayHost for GtkRuntimeAdapter {
    fn set_tray_backend(&self, backend: Rc<dyn TrayProvider>) {
        self.tray.set_tray_backend(backend);
    }
    fn create_tray(
        &self,
        icon: TrayIcon,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: Arc<Localizer>,
        on_action: TrayActionCallback,
        drawn: DrawnValues,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        self.tray
            .create_tray(icon, tree, localizer, on_action, drawn)
    }
    fn create_notifier(
        &self,
        drawn: DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn NotificationStrategy> {
        self.tray.create_notifier(drawn, callback)
    }
}

#[cfg(test)]
mod tests {
    use tessera_ui::provider::Platform;

    use crate::platform::on_display;
    use tessera_ui::provider::{UiProbe, UiSessionFacts, UiUnavailableReason};

    /// Without a display the probe is typed unavailable and `probe` never runs; with one,
    /// `probe` decides.
    #[test]
    fn the_display_probe_runs_only_with_a_display() {
        let facts = |display| UiSessionFacts::new(Platform::Linux).with_display(display);
        let refused = || UiProbe::Unavailable {
            reason: UiUnavailableReason::NotCompiled,
        };

        for display in [None, Some("")] {
            let UiProbe::Unavailable { reason } =
                on_display(&facts(display), || panic!("probe ran without a display"))
            else {
                panic!("no display is unavailable");
            };
            assert_eq!(reason, UiUnavailableReason::NoDisplay);
        }

        assert_eq!(
            on_display(&facts(Some(":97")), || UiProbe::Available),
            UiProbe::Available
        );
        assert_eq!(on_display(&facts(Some(":97")), refused), refused());
    }
}
