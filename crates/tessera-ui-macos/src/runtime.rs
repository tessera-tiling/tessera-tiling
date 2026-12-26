// SPDX-License-Identifier: GPL-3.0-or-later
//! AppKitRuntimeAdapter: the AppKit run loop, actions, clipboard, timers and the hosts of the Preferences window, the HUD and the tray, over the services of tessera-ui-platform-macos.

use crate::platform::fault::{FaultSource, NoFaults};
use crate::preferences::window;
use crate::{AppKitHudSurface, AppKitUiProvider, UserNotificationCenterBackend};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, WindowPicker,
    navigation::{SectionId, preferences_page_action},
};
use tessera_ui::stacking::Presentation;
use tessera_ui::view_model::UiModel;
use tessera_ui::{
    ActionBus, AppLifecycle, Clipboard, HudHost, HudSurface, PreferencesHost, Timers, TrayHost,
    UiApplicationHold,
};

struct AppKitHold;

impl UiApplicationHold for AppKitHold {}

/// A fresh view model for `preferences`, in the language its snapshot was built for.
pub(crate) fn preferences_ui_model(preferences: PreferencesModel) -> UiModel {
    // The diagrams and pictures read `drawn`, so the system accent reaches them here.
    #[cfg(target_os = "macos")]
    let preferences = {
        let mut preferences = preferences;
        preferences.drawn = preferences.drawn.with_accent(system_accent());
        preferences
    };
    let mut ui_model = UiModel::for_locale(preferences.locale);
    ui_model.preferences = preferences;
    ui_model
}

/// The accent the window paints (the user accent, else `NSColor.controlAccentColor`) in sRGB, as the pictures take an accent.
#[cfg(target_os = "macos")]
fn system_accent() -> tessera_ui::preview::PreviewColor {
    use objc2_app_kit::NSColorSpace;
    let srgb = crate::peers::accent_color()
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        .expect("the accent has an sRGB form");
    tessera_ui::preview::PreviewColor(
        (srgb.redComponent() * 255.0).round() as u8,
        (srgb.greenComponent() * 255.0).round() as u8,
        (srgb.blueComponent() * 255.0).round() as u8,
    )
}

/// The macOS appearance behind the core port: `NSColor.controlAccentColor` and the
/// `NSSystemColorsDidChangeNotification` that announces a change of it.
#[cfg(target_os = "macos")]
pub struct MacSystemAppearance;

#[cfg(target_os = "macos")]
impl tessera_ui::system_appearance::SystemAppearanceSource for MacSystemAppearance {
    fn accent(&self) -> Option<[u8; 3]> {
        crate::peers::system_accent_rgb()
    }

    fn watch(&self, changed: Rc<dyn Fn()>) -> tessera_ui::system_appearance::AppearanceWatch {
        observe_system_colors(move || changed());
        tessera_ui::system_appearance::AppearanceWatch::Watching
    }
}

/// Runs `changed` on the main thread each time the system colours change (the accent among
/// them); the observer of an earlier call is removed.
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn observe_system_colors(changed: impl Fn() + 'static) {
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol};

    thread_local! {
        static OBSERVER: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>> =
            const { RefCell::new(None) };
    }
    let block = block2::RcBlock::new(move |_: std::ptr::NonNull<NSNotification>| changed());
    let center = NSNotificationCenter::defaultCenter();
    // SAFETY: `NSSystemColorsDidChangeNotification` is an AppKit constant; the block is `'static`
    // and runs on the main queue, where the window lives.
    let observer = unsafe {
        center.addObserverForName_object_queue_usingBlock(
            Some(objc2_app_kit::NSSystemColorsDidChangeNotification),
            None,
            Some(&objc2_foundation::NSOperationQueue::mainQueue()),
            &block,
        )
    };
    if let Some(old) = OBSERVER.with_borrow_mut(|held| held.replace(observer)) {
        // SAFETY: `old` came from `addObserverForName:...` on the default center.
        unsafe { center.removeObserver(AsRef::<objc2::runtime::AnyObject>::as_ref(&*old)) };
    }
}

/// Run by the provider itself once a language chosen in the window was saved: the window words
/// its texts again in the language the snapshot now speaks, with the same window and peers.
const LANGUAGE_CHOSEN_ACTION: &str = "preferences-language-chosen";

/// Destination for native clipboard writes.
#[derive(Clone, Default)]
pub enum PasteboardTarget {
    #[default]
    General,
    Named(String),
}

/// AppKit implementation of the application duty traits of `tessera_ui`.
#[derive(Default)]
pub struct AppKitRuntimeAdapter {
    actions: Rc<tessera_ui::ActionRegistry>,
    provider: Rc<RefCell<AppKitUiProvider>>,
    failures: Rc<RefCell<Vec<tessera_ui::UiRuntimeFailure>>>,
    pasteboard: PasteboardTarget,
    /// The native calls that fail on purpose, injected by a harness; `None` is a healthy Mac.
    faults: Option<Rc<dyn FaultSource>>,
    /// The work-area width the preferences window caps to, when not the main screen's: a
    /// native test stands in for a narrow screen with it (no Mac offers one).
    work_area_width: Rc<Cell<Option<u32>>>,
    /// The port the preferences links open through, set by the composition root; without one
    /// every link fails as unsupported.
    opener: RefCell<Option<Rc<dyn tessera_ui::Opener>>>,
    /// The pages of the contributed sections, set by the composition root.
    sections: RefCell<Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>>,
    /// The probe behind the Accessibility grant, set only by native tests so they never reach
    /// the OS call; `None` is the system's.
    accessibility_probe:
        RefCell<Option<Rc<dyn tessera_ui::preferences::pages::permission::PermissionProbe>>>,
}

impl AppKitRuntimeAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an adapter that writes to the given pasteboard.
    pub fn with_pasteboard(pasteboard: PasteboardTarget) -> Self {
        Self {
            pasteboard,
            ..Self::default()
        }
    }

    /// Makes the native calls this adapter owns (the pasteboard write, the run-loop descriptor)
    /// ask `faults` whether they must fail, so a harness can prove the failure reaches the user
    /// as a catalog id.
    #[must_use]
    pub fn with_faults(mut self, faults: Rc<dyn FaultSource>) -> Self {
        self.faults = Some(faults);
        self
    }

    fn faults(&self) -> &dyn FaultSource {
        self.faults.as_deref().unwrap_or(&NoFaults)
    }

    /// Makes the preferences window cap its width to `width` px, as a narrow work area would.
    pub fn set_work_area_width_for_test(&self, width: Option<u32>) {
        self.work_area_width.set(width);
    }

    /// Answers the Accessibility grant from `probe` instead of the OS, for the native runner.
    pub fn set_accessibility_probe_for_test(
        &self,
        probe: Rc<dyn tessera_ui::preferences::pages::permission::PermissionProbe>,
    ) {
        *self.accessibility_probe.borrow_mut() = Some(probe);
    }
}

impl AppLifecycle for AppKitRuntimeAdapter {
    fn application_id(&self) -> Option<String> {
        Some(tessera_ui::APPLICATION_ID.to_owned())
    }

    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        Ok(())
    }

    fn is_remote(&self) -> bool {
        false
    }

    fn activate(&self) {
        self.actions.activate();
    }

    fn connect_activate(&self, callback: Rc<dyn Fn()>) {
        self.actions.connect(callback);
    }

    fn hold(&self) -> Box<dyn UiApplicationHold> {
        Box::new(AppKitHold)
    }

    fn run(&self, _args: &[&str]) -> u8 {
        let reopen = Rc::clone(&self.actions);
        let first = Rc::clone(&self.actions);
        let localizer = Localizer::with_locale(self.provider.borrow().model().locale);
        crate::platform::runloop::run(
            &localizer,
            Rc::new(move || reopen.run(tessera_ui::PREFERENCES_ACTION)),
            // The first activation `GApplication` gives GTK; the controller decides what it shows.
            Rc::new(move || first.activate()),
        )
    }

    fn quit(&self) {
        crate::platform::runloop::quit();
    }

    fn take_failures(&self) -> Vec<tessera_ui::UiRuntimeFailure> {
        std::mem::take(&mut *self.failures.borrow_mut())
    }
}

impl ActionBus for AppKitRuntimeAdapter {
    fn activate_action(&self, name: &str) {
        self.actions.run(name);
    }

    fn add_action(&self, name: &str, callback: Rc<dyn Fn()>) {
        self.actions.add(name, callback);
    }

    fn has_action(&self, name: &str) -> bool {
        self.actions.has(name)
    }
}

impl Clipboard for AppKitRuntimeAdapter {
    fn copy_to_clipboard(
        &self,
        text: &str,
        done: Box<dyn FnOnce(Result<(), tessera_ui::UiRuntimeFailure>)>,
    ) {
        // The pasteboard takes the text synchronously: the result is final.
        #[cfg(target_os = "macos")]
        done(
            // Before touching the pasteboard, so a forced refusal never clears the user's clipboard.
            if self
                .faults()
                .take(crate::platform::fault::NativeFault::PasteboardRefused)
            {
                Err(crate::error::NativeError::PasteboardRefused)
            } else {
                crate::clipboard::copy_text(&self.pasteboard, text)
            }
            .map_err(|reason| tessera_ui::ClipboardFailure::Refused.failure(reason.to_string())),
        );
        #[cfg(not(target_os = "macos"))]
        {
            let _ = text;
            done(Err(tessera_ui::ClipboardFailure::Refused.failure(
                crate::error::NativeError::PasteboardUnavailable.to_string(),
            )));
        }
    }
}

impl PreferencesHost for AppKitRuntimeAdapter {
    fn set_opener(&self, opener: Rc<dyn tessera_ui::Opener>) {
        *self.opener.borrow_mut() = Some(opener);
    }
    fn set_sections(
        &self,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    ) {
        *self.sections.borrow_mut() = sections;
    }

    fn configure_preferences(
        &self,
        model: PreferencesModel,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        open_windows: Rc<dyn Fn() -> OpenWindows>,
        click_picker: Option<Rc<dyn WindowPicker>>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
    ) {
        let pane = model.permission_pane;
        self.provider
            .borrow_mut()
            .set_model(preferences_ui_model(model));
        // A language chosen in the window and saved is the window's own business: it words its
        // texts again in the language the snapshot now speaks.
        let chosen = Rc::clone(&self.actions);
        let on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>> =
            Rc::new(move |change| {
                let language = matches!(change, PreferencesChange::SetLanguage(_));
                let result = on_change(change);
                if language && result.is_ok() {
                    chosen.run(LANGUAGE_CHOSEN_ACTION);
                }
                result
            });
        let menu_snapshot = Rc::clone(&snapshot);
        let permission = match self.accessibility_probe.borrow().clone() {
            Some(probe) => crate::preferences::permission::permission_with(probe),
            None => crate::preferences::permission::system_permission(),
        };
        permission.borrow_mut().set_pane(pane);
        let host = window::PrefsHost {
            snapshot,
            on_change,
            open_windows,
            click_picker,
            work_area_width: Rc::clone(&self.work_area_width),
            pasteboard: self.pasteboard.clone(),
            opener: self
                .opener
                .borrow()
                .clone()
                .unwrap_or_else(|| Rc::new(tessera_ui::UnsupportedOpener)),
            sections: self.sections.borrow().clone(),
            permission,
        };
        let controller = Rc::new(crate::preferences::PrefsController::new(
            Rc::clone(&self.failures),
            host,
        ));
        self.add_action(tessera_ui::PREFERENCES_ACTION, {
            let controller = Rc::clone(&controller);
            Rc::new(move || {
                #[cfg(target_os = "macos")]
                if controller.welcome(true) {
                    return;
                }
                controller.open(None, Presentation::user_requested());
            })
        });
        for section in SectionId::all().iter().copied() {
            let controller = Rc::clone(&controller);
            self.add_action(
                &preferences_page_action(section),
                Rc::new(move || {
                    controller.open(Some(section.id()), Presentation::user_requested())
                }),
            );
        }
        self.add_action(tessera_ui::PERMISSIONS_ACTION, {
            let controller = Rc::clone(&controller);
            Rc::new(move || {
                controller.open(
                    Some(tessera_ui::PERMISSIONS_PAGE),
                    Presentation::user_requested(),
                )
            })
        });
        #[cfg(target_os = "macos")]
        self.add_action(tessera_ui::ASK_PERMISSION_ACTION, {
            let controller = Rc::clone(&controller);
            Rc::new(move || controller.ask_permission())
        });
        // The tray's "Restore layouts…": the About page asks, as its own button does.
        self.add_action(tessera_ui::RESET_LAYOUTS_ACTION, {
            let controller = Rc::clone(&controller);
            Rc::new(move || {
                controller.open(Some(SectionId::About.id()), Presentation::user_requested());
                controller.act(
                    tessera_ui::preferences::window_chrome::WindowAction::AskResetLayouts,
                    None,
                );
            })
        });
        // A reload of the configuration (`tessera service reload`) replaced what an open window
        // shows: it reads the new snapshot, on its page, in the language the snapshot speaks.
        // The reload comes from outside, so the window stays where it is, as key as it was, and
        // Tessera is not activated.
        let relocalize_menu: Rc<dyn Fn()> = Rc::new(move || {
            crate::platform::runloop::install_main_menu(&menu_snapshot().localizer())
        });
        self.add_action(tessera_ui::PREFERENCES_RELOADED_ACTION, {
            let controller = Rc::clone(&controller);
            let relocalize_menu = Rc::clone(&relocalize_menu);
            Rc::new(move || {
                #[cfg(target_os = "macos")]
                controller.welcome(false);
                controller.reloaded();
                relocalize_menu();
            })
        });
        // A new accent in force: the user saved one, or the core heard the system accent change.
        let weak = Rc::downgrade(&controller);
        tessera_ui::plugin::connect_accent_changed(move |_| {
            if let Some(controller) = weak.upgrade() {
                controller.accent_changed();
            }
        });
        #[cfg(target_os = "macos")]
        tessera_ui::system_appearance::follow_system_appearance(Rc::new(MacSystemAppearance));
        // A window opened or closed on its own: an open window reads the session again, as
        // after one of its own commands.
        self.add_action(tessera_ui::SESSION_CHANGED_ACTION, {
            let controller = Rc::clone(&controller);
            Rc::new(move || {
                #[cfg(target_os = "macos")]
                controller.welcome(false);
                controller.act(
                    tessera_ui::preferences::window_chrome::WindowAction::FollowSession,
                    None,
                );
            })
        });
        // A language chosen in the window: the window and its peers stay, each text is worded
        // again in the new language. Deferred: the choice comes from a control of the page,
        // which is still inside its own action handler.
        self.add_action(
            LANGUAGE_CHOSEN_ACTION,
            Rc::new(move || {
                let controller = Rc::clone(&controller);
                let relocalize_menu = Rc::clone(&relocalize_menu);
                crate::platform::runloop::once_after(
                    Duration::ZERO,
                    Box::new(move || {
                        controller.language_changed();
                        relocalize_menu();
                    }),
                );
            }),
        );
    }
}

impl Timers for AppKitRuntimeAdapter {
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        crate::platform::runloop::every(interval, callback);
    }

    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        crate::platform::runloop::register_wake(self.faults(), callback)
    }

    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        crate::platform::runloop::once_after(delay, callback);
    }
}

impl HudHost for AppKitRuntimeAdapter {
    #[cfg(target_os = "macos")]
    fn create_panel(&self) -> Option<Box<dyn tessera_ui::panel::PanelSurface>> {
        Some(Box::new(crate::hud::panel::Guide::new()))
    }
    fn create_hud(
        &self,
        timeout: Duration,
        localizer: std::sync::Arc<Localizer>,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn HudSurface> {
        Box::new(AppKitHudSurface::new(timeout, localizer, drawn))
    }
}

impl TrayHost for AppKitRuntimeAdapter {
    fn create_tray(
        &self,
        icon: tessera_ui::tray::TrayIcon,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: std::sync::Arc<Localizer>,
        on_action: tessera_ui::tray::TrayActionCallback,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        use tessera_ui::tray::TrayProvider as _;
        tessera_ui::NativeTrayProvider::with_backend(std::sync::Arc::new(
            crate::tray::NativeStatusBarBackend::new(drawn),
        ))
        .spawn(icon, tree, &drawn, localizer, on_action)
    }

    fn create_notifier(
        &self,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn tessera_ui::NotificationStrategy> {
        // Delivery never opens System Settings, so the backend needs no opener.
        Rc::new(
            tessera_ui::NativeNotificationProvider::with_backend(std::sync::Arc::new(
                UserNotificationCenterBackend::new(std::sync::Arc::new(
                    tessera_ui::UnsupportedOpener,
                )),
            ))
            .with_callback(callback),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The live-reopen model speaks the language its snapshot was built for.
    #[test]
    fn the_preferences_model_uses_the_locale_of_the_snapshot() {
        let snapshot = PreferencesModel::new(&Localizer::with_locale("pt-BR"));
        let model = preferences_ui_model(snapshot);
        let pt_title = Localizer::with_locale("pt-BR").text("ui-preferences-title");
        let en_title = Localizer::with_locale("en").text("ui-preferences-title");
        assert_ne!(
            pt_title, en_title,
            "the catalogs must differ for this test to bite"
        );
        assert_eq!(model.locale, "pt-BR");
        let provider = AppKitUiProvider::new(model);
        assert_eq!(
            provider.model().localizer().text("ui-preferences-title"),
            pt_title
        );
    }

    /// The diagrams take the system accent, not the design's fixed blue.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_ui_model_drawn_values_take_the_system_accent() {
        let model = preferences_ui_model(PreferencesModel::new(&Localizer::with_locale("en")));
        let accent = system_accent();
        assert_eq!(
            model.preferences.drawn.light.preview,
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT
                .light
                .preview
                .with_accent(accent)
        );
    }
}
