// SPDX-License-Identifier: GPL-3.0-or-later
//! Win32 implementation of the runtime duty traits: actions, clipboard, lifecycle, timers, and the
//! HUD, tray and Preferences hosts, delegating OS services to `tessera-ui-platform-windows`.

use std::rc::Rc;
use std::time::Duration;
#[cfg(windows)]
use std::{cell::RefCell, sync::mpsc};
use tessera_ui_platform_windows::runtime::Runtime as PlatformRuntime;

use tessera_ui::preferences::{
    ClickPickOutcome, OpenWindows, PickStartError, PreferencesChange, PreferencesModel,
    WindowPicker,
};
use tessera_ui::{
    ActionBus, AppLifecycle, Clipboard, HudHost, HudSurface, PreferencesHost, Timers, TrayHost,
    UiApplicationHold,
};

mod preferences;
mod winui;
pub use preferences::*;
pub use winui::*;

/// Win32 implementation of the runtime duty traits ([`AppLifecycle`], ...).
#[derive(Default)]
pub struct Win32RuntimeAdapter {
    actions: Rc<tessera_ui::ActionRegistry>,
    errors: tessera_ui_platform_windows::ErrorLog,
    runtime: PlatformRuntime,
    picture_directory: Option<std::path::PathBuf>,
    #[cfg(windows)]
    opener: Rc<RefCell<Option<Rc<dyn tessera_ui::Opener>>>>,
    /// The pages of the contributed sections, set by the composition root.
    #[cfg(windows)]
    sections: RefCell<Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>>,
    #[cfg(windows)]
    tiling_wake: RefCell<Option<tessera_ui::WakeRegistration>>,
    /// Keeps the wake that carries system appearance changes to this loop.
    #[cfg(windows)]
    appearance_wake: RefCell<Option<tessera_ui::WakeRegistration>>,
    /// Shows a failed start of Preferences; `None` is the native error box.
    fatal_alert: Option<Rc<dyn tessera_ui::FatalAlert>>,
}

impl Win32RuntimeAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reports a failed start of Preferences through `alert` instead of the native error box.
    pub fn with_fatal_alert(mut self, alert: Rc<dyn tessera_ui::FatalAlert>) -> Self {
        self.fatal_alert = Some(alert);
        self
    }

    fn fatal_alert(&self) -> Rc<dyn tessera_ui::FatalAlert> {
        self.fatal_alert
            .clone()
            .unwrap_or_else(|| Rc::new(tessera_ui_platform_windows::WindowsFatalAlert))
    }

    /// Follows the Windows system appearance on this loop's thread: the core reads its accent
    /// and hears its changes, and the open windows hear the core.
    #[cfg(windows)]
    fn follow_system_appearance(&self) {
        let source = tessera_ui_platform_windows::WindowsSystemAppearance::new(|callback| {
            self.runtime.register_wake(callback)
        });
        match source {
            Ok((source, registration)) => {
                *self.appearance_wake.borrow_mut() = Some(registration);
                tessera_ui::system_appearance::follow_system_appearance(Rc::new(source));
            }
            Err(error) => {
                tracing::warn!(reason = %error, "the system appearance is not followed");
            }
        }
        crate::platform::accent::install();
    }
}

impl AppLifecycle for Win32RuntimeAdapter {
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
        Box::new(Win32Hold)
    }

    fn run(&self, _args: &[&str]) -> u8 {
        #[cfg(windows)]
        self.follow_system_appearance();
        // The controller's first activation opens the requested Win32 UI.
        self.activate();
        self.runtime.run();
        0
    }

    fn quit(&self) {
        self.runtime.quit();
    }

    fn take_failures(&self) -> Vec<tessera_ui::UiRuntimeFailure> {
        #[cfg_attr(not(windows), allow(unused_mut))]
        let mut failures: Vec<tessera_ui::UiRuntimeFailure> = self
            .errors
            .take()
            .into_iter()
            .map(|error| tessera_ui::UiRuntimeFailure {
                message_id: error.message_id(),
                reason: error.reason().to_owned(),
            })
            .collect();
        failures.extend(
            tessera_ui_platform_windows::guard::take_winui_failures()
                .into_iter()
                .map(|failure| tessera_ui::UiRuntimeFailure {
                    message_id: failure.message_id(),
                    reason: failure.reason(),
                }),
        );
        // The WinUI start fails on its own thread, where no result can carry it.
        #[cfg(windows)]
        failures.extend(
            tessera_ui_platform_windows::shell::take_failures()
                .into_iter()
                .map(|error| tessera_ui::UiRuntimeFailure {
                    message_id: error.message_id(),
                    reason: error.reason().to_owned(),
                }),
        );
        failures
    }
}

impl ActionBus for Win32RuntimeAdapter {
    fn activate_action(&self, name: &str) {
        self.actions.run(name);
    }

    fn add_action(&self, name: &str, callback: Rc<dyn Fn()>) {
        self.actions.add(
            name,
            Rc::new(move || {
                tessera_ui_platform_windows::guard::guarded_winui("winui action", (), || {
                    callback()
                });
            }),
        );
    }

    fn has_action(&self, name: &str) -> bool {
        self.actions.has(name)
    }
}

impl Clipboard for Win32RuntimeAdapter {
    fn copy_to_clipboard(
        &self,
        text: &str,
        done: Box<dyn FnOnce(Result<(), tessera_ui::UiRuntimeFailure>)>,
    ) {
        // The clipboard takes the text synchronously: the result is final.
        let copied = self.runtime.copy_text(text);
        done(
            copied.map_err(|reason| {
                tessera_ui::ClipboardFailure::Refused.failure(reason.to_string())
            }),
        );
    }
}

impl PreferencesHost for Win32RuntimeAdapter {
    #[cfg_attr(not(windows), allow(unused_variables))]
    fn set_opener(&self, opener: Rc<dyn tessera_ui::Opener>) {
        #[cfg(windows)]
        {
            *self.opener.borrow_mut() = Some(opener);
        }
    }

    #[cfg_attr(not(windows), allow(unused_variables))]
    fn set_sections(
        &self,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    ) {
        #[cfg(windows)]
        {
            *self.sections.borrow_mut() = sections;
        }
    }

    // Off Windows no window opens, so the sources are never read.
    #[cfg_attr(not(windows), allow(unused_variables))]
    fn configure_preferences(
        &self,
        _model: PreferencesModel,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        open_windows: Rc<dyn Fn() -> OpenWindows>,
        click_picker: Option<Rc<dyn WindowPicker>>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
    ) {
        #[cfg(windows)]
        {
            crate::platform::accent::install();
            let (requests, receiver) = mpsc::channel();
            let read_model: Rc<dyn Fn() -> PreferencesModel> = {
                let snapshot = Rc::clone(&snapshot);
                Rc::new(move || {
                    let mut preferences = snapshot();
                    preferences.drawn = preferences
                        .drawn
                        .with_accent(tessera_ui_platform_windows::preview_accent());
                    preferences
                })
            };
            let follow_model = Rc::clone(&read_model);
            let read_windows = Rc::clone(&open_windows);
            let apply = Rc::clone(&on_change);
            let opener_slot = Rc::clone(&self.opener);
            let sections = self.sections.borrow().clone();
            let (registration, trigger) = match self.runtime.register_wake(Box::new(move || {
                while let Ok(request) = receiver.try_recv() {
                    tessera_ui_platform_windows::guard::guarded_winui(
                        "winui preferences change",
                        (),
                        || match request {
                            OwnerRequest::Change(request) => process_change_request(
                                request,
                                &*apply,
                                &*read_model,
                                &*read_windows,
                            ),
                            OwnerRequest::BeginPick(reply) => {
                                begin_pick(click_picker.as_deref(), reply, read_model().locale);
                            }
                            OwnerRequest::CancelPick => {
                                if let Some(picker) = &click_picker {
                                    picker.cancel();
                                }
                            }
                            OwnerRequest::Open(request, reply) => {
                                let opener = opener_slot.borrow().clone();
                                let outcome = open_with_fallback(opener.as_deref(), request);
                                let _ = reply.send(outcome);
                            }
                        },
                    );
                }
                true
            })) {
                Ok(wake) => wake,
                Err(error) => {
                    tracing::error!(reason = %error, "the WinUI preferences wake is unavailable");
                    return;
                }
            };
            *self.tiling_wake.borrow_mut() = Some(registration);
            // A page that follows the session (the MCP listener line, the Mouse shortcut) reads it
            // again while it is shown: the session gives no event, so an open window is handed
            // the snapshot once a second and reads it when its page follows what changed.
            self.runtime
                .every(tessera_ui::application::FOLLOW_REFRESH, {
                    let open_windows = Rc::clone(&open_windows);
                    let requests = requests.clone();
                    let trigger = trigger.clone();
                    Box::new(move || {
                        crate::platform::follow(
                            &follow_model(),
                            open_windows(),
                            requests.clone(),
                            trigger.clone(),
                        );
                        true
                    })
                });
            let alert = self.fatal_alert();
            self.add_action(tessera_ui::PREFERENCES_ACTION, {
                let alert = Rc::clone(&alert);
                let snapshot = Rc::clone(&snapshot);
                let open_windows = Rc::clone(&open_windows);
                let sections = sections.clone();
                let requests = requests.clone();
                let trigger = trigger.clone();
                Rc::new(move || {
                    open_preferences(
                        &*snapshot,
                        &*open_windows,
                        &sections,
                        tessera_ui::SectionId::Application,
                        requests.clone(),
                        trigger.clone(),
                        &*alert,
                    )
                })
            });
            for section in tessera_ui::SectionId::all().iter().copied() {
                let alert = Rc::clone(&alert);
                let snapshot = Rc::clone(&snapshot);
                let open_windows = Rc::clone(&open_windows);
                let sections = sections.clone();
                let requests = requests.clone();
                let trigger = trigger.clone();
                self.add_action(
                    &tessera_ui::preferences::navigation::preferences_page_action(section),
                    Rc::new(move || {
                        open_preferences(
                            &|| {
                                let mut page = snapshot();
                                page.welcome = None;
                                page
                            },
                            &*open_windows,
                            &sections,
                            section,
                            requests.clone(),
                            trigger.clone(),
                            &*alert,
                        )
                    }),
                );
            }
            // An applied `tessera service reload`: an open window reads the new model on its page.
            self.add_action(tessera_ui::PREFERENCES_RELOADED_ACTION, {
                let snapshot = Rc::clone(&snapshot);
                let open_windows = Rc::clone(&open_windows);
                let requests = requests.clone();
                let trigger = trigger.clone();
                Rc::new(move || {
                    crate::platform::reload(
                        &snapshot(),
                        open_windows(),
                        requests.clone(),
                        trigger.clone(),
                    )
                })
            });
            self.add_action(tessera_ui::RESET_LAYOUTS_ACTION, {
                Rc::new(move || {
                    let model = (snapshot)();
                    let localizer = tessera_i18n::Localizer::with_locale(model.locale);
                    let on_change = Rc::clone(&on_change);
                    let result = tessera_ui_platform_windows::tray::menu::reset_layouts(
                        Box::new(move |change| on_change(change)),
                        |question| {
                            crate::platform::ask(
                                &localizer,
                                &model,
                                open_windows(),
                                sections.clone(),
                                requests.clone(),
                                trigger.clone(),
                                question,
                            )
                        },
                    );
                    let failure = match result {
                        Err(error) => Some(error.to_string()),
                        Ok(Err(error)) => Some(error.message().to_owned()),
                        Ok(Ok(_)) => None,
                    };
                    if let Some(reason) = failure {
                        tracing::error!(%reason, "restore layouts failed");
                        let _ = alert.show_fatal_alert(
                            &localizer.text("ui-reset-layouts-confirm-title"),
                            &reason,
                        );
                    }
                })
            });
        }
    }
}

impl Timers for Win32RuntimeAdapter {
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        self.runtime.every(interval, callback);
    }

    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        self.runtime.register_wake(callback)
    }

    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        self.runtime.once_after(delay, callback);
    }
}

impl HudHost for Win32RuntimeAdapter {
    fn create_hud(
        &self,
        timeout: Duration,
        localizer: std::sync::Arc<tessera_i18n::Localizer>,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn HudSurface> {
        // A language switch rebuilds the HUD (tessera-app wiring), so the surface keeps the
        // localizer it was made for.
        Box::new(tessera_ui_platform_windows::Win32HudSurface::with_errors(
            timeout,
            self.errors.clone(),
            localizer,
            drawn,
        ))
    }
}

impl TrayHost for Win32RuntimeAdapter {
    fn create_tray(
        &self,
        icon: tessera_ui::tray::TrayIcon,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: std::sync::Arc<tessera_i18n::Localizer>,
        on_action: tessera_ui::tray::TrayActionCallback,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        use tessera_ui::tray::TrayProvider as _;
        #[cfg(windows)]
        {
            // The tray is the process-wide `Win32TrayHost`; the provider is assembled here.
            tessera_ui::NativeTrayProvider::with_backend(std::sync::Arc::new(
                tessera_ui_platform_windows::Win32TrayHost::shared(),
            ))
            .spawn(icon, tree, &_drawn, localizer, on_action)
        }
        #[cfg(not(windows))]
        {
            tessera_ui::tray::UnsupportedTrayProvider::new("windows")
                .spawn(icon, tree, &_drawn, localizer, on_action)
        }
    }

    fn create_notifier(
        &self,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn tessera_ui::NotificationStrategy> {
        #[cfg(windows)]
        {
            // The notification shares the tray's icon, so it is the same host.
            Rc::new(
                tessera_ui::NativeNotificationProvider::with_backend(std::sync::Arc::new(
                    tessera_ui_platform_windows::Win32TrayHost::shared()
                        .with_picture_directory(self.picture_directory.clone()),
                ))
                .with_callback(callback),
            )
        }
        // Off Windows there is no tray icon to post from: delivery is refused.
        #[cfg(not(windows))]
        {
            Rc::new(tessera_ui::NativeNotificationProvider::default().with_callback(callback))
        }
    }
}

#[cfg(test)]
mod tests;
