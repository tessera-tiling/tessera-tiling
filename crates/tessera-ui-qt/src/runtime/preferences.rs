// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window of the Qt runtime: the QML it loads, the window it keeps, and the scheme and accent it follows.

use super::*;

/// Where the QML module's window file is in the resources the build embeds
/// (`/qt/qml/<module path>/<file>`).
pub const PREFERENCES_URL: &str = "qrc:/qt/qml/app/tesseratiling/tessera/qml/PreferencesWindow.qml";

/// Loads the preferences window sized by [`WindowSpec::PREFERENCES`] (fixed width, free height
/// from its opening and minimum heights, the compact form at or under its compact width): the
/// QML holds no measure of its own. The window reports the work area of its screen; the size it
/// opens with is the spec's [`WindowSpec::fit`] of it.
pub fn load_preferences() -> Result<shim::Root, shim::ShimError> {
    let spec = WindowSpec::PREFERENCES;
    let measure = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
    let root = shim::load_with(
        PREFERENCES_URL,
        &[
            ("fixedWidth", measure(spec.width())),
            ("openHeight", measure(spec.height())),
            ("minHeight", measure(spec.min_height())),
            ("compactWidth", measure(spec.compact_width())),
        ],
    )?;
    // A screen not yet known reports 0: no room is known, so none caps the window.
    let work_area = |property: &str| {
        root.text_of("preferences", property)
            .and_then(|text| text.parse::<u32>().ok())
            .filter(|&room| room > 0)
            .unwrap_or(u32::MAX)
    };
    let size = spec.fit(Size {
        width: work_area("workAreaWidth"),
        height: work_area("workAreaHeight"),
    });
    root.set_text("preferences", "fixedWidth", &size.width.to_string());
    root.set_text("preferences", "openHeight", &size.height.to_string());
    let room = Size {
        width: size.width,
        height: work_area("workAreaHeight"),
    };
    root.set_text(
        "preferences",
        "minHeight",
        &spec.fit_min_height(room).to_string(),
    );
    // The controller focused its opening row before this window existed to hear it.
    if let Some(app) = bridge::app() {
        let focus = app.controller().carried().focus;
        if let Some(node) = focus {
            app.focus_sidebar_row(&node);
        }
    }
    Ok(root)
}

/// The preferences window: built when asked for, kept (hidden) when closed.
pub(super) struct Preferences {
    pub(super) welcome: Rc<super::welcome::Welcome>,
    pub(super) services: RefCell<Option<Services>>,
    pub(super) root: Cell<Option<shim::Root>>,
    pub(super) failures: Failures,
    /// A language switch queued a rebuild of the open window that has not run yet; a reload
    /// that rebuilds first takes it, so a reload that also switched the language rebuilds once.
    pub(super) language_rebuild: Cell<bool>,
    /// The language the window speaks; replaced on every language switch.
    pub(super) localizer: RefCell<tessera_i18n::Localizer>,
}

impl Preferences {
    /// The state the window reads: a fresh snapshot, so the controls show what the
    /// application holds now. `section` is the page the window shows (the one the snapshot
    /// names when `None`); the answer is the position of the page the window opens on.
    pub(super) fn refresh_state(&self, section: Option<SectionId>) -> Option<usize> {
        let mut services = self.services.borrow().clone()?;
        // The previews and diagrams the core draws, and the pictures the window draws from
        // `model.drawn`, take the accent in force the core resolved.
        services.drawn = services.drawn.with_accent_in_force();
        let mut model = (services.snapshot)();
        model.drawn = model.drawn.with_accent_in_force();
        if let Some(section) = section {
            model.active_tab = section;
        }
        // The window is built when asked for, so a language switched since speaks.
        Some(bridge::open_window(
            &services,
            &self.localizer.borrow(),
            &model,
        ))
    }

    /// Opens the window, or brings the open one up with the current state. With a `section`
    /// the window shows that page, an open one included.
    pub(super) fn open(&self, section: Option<SectionId>) {
        if section.is_none()
            && let Some(s) = self.services.borrow().clone()
            && self.welcome.show(s, true)
        {
            return;
        }
        let was_shown = self.is_shown();
        let Some(position) = self.refresh_state(section) else {
            return;
        };
        // A window that is on screen goes to the page asked for; a closed one opened on it
        // already (`bridge::open_window`).
        if let (Some(section), true, Some(app)) = (section, was_shown, bridge::app()) {
            app.post(WindowInput::Open {
                page: Some(section.id().to_owned()),
            });
        }
        let show = |root: shim::Root| {
            if section.is_some() {
                root.invoke_text("selectSection", "", i32::try_from(position).unwrap_or(0));
            }
            root.invoke("present");
        };
        if let Some(root) = self.root.get() {
            bridge::announce(Announcement::Refresh);
            show(root);
            return;
        }
        match load_preferences() {
            Ok(root) => {
                self.root.set(Some(root));
                show(root);
            }
            Err(error) => self.failures.record(
                tessera_i18n::ids::ERROR_UI_QT_PREFERENCES_OPEN,
                &error.text(&self.localizer.borrow()),
            ),
        }
    }

    /// The About page, forward, asking whether to restore the layouts; nothing is restored
    /// before the reader confirms. The window controller asks.
    pub(super) fn ask_reset_layouts(&self) {
        self.open(Some(SectionId::About));
        if let Some(app) = bridge::app() {
            app.post(WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            });
        }
    }

    pub(super) fn ask_integration_install(&self) {
        self.open(Some(SectionId::Session));
        if let Some(app) = bridge::app() {
            app.post(WindowInput::AskIntegrationInstall);
        }
    }

    /// Kirigami's catalog follows `tag`; the open window is rebuilt in it (`language_changed`).
    pub(super) fn set_language(self: &Rc<Self>, tag: &str) {
        self.set_localizer(tessera_i18n::Localizer::with_locale(tag));
    }

    /// Kirigami's catalog follows `localizer`; the open window is rebuilt in it (`language_changed`).
    pub(super) fn set_localizer(self: &Rc<Self>, localizer: tessera_i18n::Localizer) {
        let locale = localizer.locale();
        shim::set_language(locale);
        bridge::set_no_window_locale(Some(locale));
        if let Some(app) = bridge::app() {
            app.post(WindowInput::LanguageChanged(Rc::new(
                tessera_i18n::Localizer::with_locale(locale),
            )));
        }
        *self.localizer.borrow_mut() = localizer;
        self.language_changed();
    }

    /// The language changed: an open window is rebuilt in it, once the control that asked
    /// for the switch has returned. One rebuild answers any number of switches queued before
    /// it runs, and none when a reload already rebuilt the window.
    pub(super) fn language_changed(self: &Rc<Self>) {
        if self.language_rebuild.replace(true) {
            return;
        }
        let rebuilding = Rc::clone(self);
        // Deferred: the switch comes from a control of the window being rebuilt, which
        // must not be reset inside its own handler.
        shim::once(
            Duration::ZERO,
            Box::new(move || {
                if rebuilding.language_rebuild.take() {
                    rebuilding.rebuild_open(true);
                }
            }),
        );
    }

    /// A reload was applied: a shown window is rebuilt from the configuration now held, on the
    /// page it shows and without coming forward. Nothing opens when none is shown.
    pub(super) fn reloaded(&self) {
        // A switch queued before the reload rebuilds with it: the language changed too.
        self.rebuild_open(self.language_rebuild.replace(false));
    }

    /// Refreshes the shown window from a fresh snapshot; its page stays where it was. A closed
    /// window is left alone, as GTK does: `open` takes a fresh snapshot when it comes back.
    /// `language`: the window speaks another language now, which a hidden window learns too:
    /// the text its pages hold is stale when it comes back.
    pub(super) fn rebuild_open(&self, language: bool) {
        if language {
            bridge::announce(Announcement::Language);
        }
        if self.is_shown() && self.refresh_state(None).is_some() {
            bridge::announce(Announcement::Refresh);
        }
    }

    /// Whether the window is on screen (a closed one is only hidden).
    pub(super) fn is_shown(&self) -> bool {
        self.root
            .get()
            .is_some_and(|root| root.text_of("preferences", "visible").as_deref() == Some("true"))
    }

    /// The core resolved the accent in force again (a saved user accent, a platform change): a
    /// shown window is rebuilt with it, on the page it shows. Nothing opens when none is shown.
    pub(super) fn accent_changed(&self) {
        self.rebuild_open(false);
    }

    /// The colour scheme changed: the palette follows it, and a shown window is rebuilt in it.
    pub(super) fn set_scheme(&self, choice: SchemeChoice) {
        apply_scheme(choice);
        self.rebuild_open(false);
    }

    /// The session changed on its own (a window, the licence): a shown window draws its page and
    /// its sidebar from it, whatever page is open. No new state is built, so a search or a field
    /// being typed in stays. Nothing opens when none is shown.
    pub(super) fn session_changed(&self) {
        if let Some(s) = self.services.borrow().clone() {
            self.welcome.show(s, false);
        }
        if self.is_shown()
            && let Some(app) = bridge::app()
        {
            app.post(WindowInput::ModelChanged);
        }
    }
}

impl Drop for Preferences {
    fn drop(&mut self) {
        if let Some(root) = self.root.take() {
            let _ = root.invoke("deleteLater");
            // A runtime dropped after its loop ended (or at exit) has no loop left to run it.
            shim::flush_deferred_deletes();
        }
    }
}

/// Puts the appearance `choice` names in force: the platform theme is asked for its palette in
/// that appearance (the core's colours when it has none), then the accent is resolved in the
/// scheme that palette shows.
pub(super) fn apply_scheme(choice: SchemeChoice) {
    shim::apply_scheme(choice);
    apply_user_accent();
}

/// Paints the application palette with the accent in force the core resolved (the user accent,
/// else the platform accent), kept legible in the scheme the palette shows, or gives it the accent
/// of the platform theme back while the core knows none.
pub(super) fn apply_user_accent() {
    let (red, green, blue) = shim::window_text();
    let ink = [red, green, blue].map(|channel| f32::from(channel) / 255.0);
    let dark = tessera_ui::color_scheme::EffectiveScheme::from_foreground_rgb(ink)
        == tessera_ui::color_scheme::EffectiveScheme::Dark;
    let (r, g, b) = shim::window_background();
    match highlight_pair(dark, [r, g, b]) {
        Some((fill, ink)) => shim::paint_accent(fill, ink),
        None => shim::restore_native_accent(),
    }
}

type Rgb = (u8, u8, u8);

fn highlight_pair(dark: bool, ground: [u8; 3]) -> Option<(Rgb, Rgb)> {
    let accent = tessera_ui::accent::raw_accent_in_force(dark)?;
    let ([r, g, b], [ir, ig, ib]) =
        tessera_ui::accent::AccentPaint::new(accent, dark, ground).action(true);
    Some(((r, g, b), (ir, ig, ib)))
}

impl PreferencesHost for QtRuntime {
    fn set_opener(&self, opener: Rc<dyn Opener>) {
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
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    ) {
        let opener = self
            .opener
            .borrow()
            .clone()
            .unwrap_or_else(|| Rc::new(UnsupportedOpener));
        *self.preferences.services.borrow_mut() = Some(
            Services::new(model.drawn, snapshot, on_change)
                .with_open_windows(open_windows)
                .with_click_picker(click_picker)
                .with_opener(opener)
                .with_sections(self.sections.borrow().clone()),
        );
        let opening = Rc::clone(&self.preferences);
        self.add_action(
            tessera_ui::PREFERENCES_ACTION,
            Rc::new(move || opening.open(None)),
        );
        // One action per page: the tray's "Open <page>" brings the window forward on it.
        for section in SectionId::all().iter().copied() {
            let opening = Rc::clone(&self.preferences);
            self.add_action(
                &preferences_page_action(section),
                Rc::new(move || opening.open(Some(section))),
            );
        }
        // The tray's "Restore layouts…": the About page asks, as its own button does.
        let asking = Rc::clone(&self.preferences);
        self.add_action(
            tessera_ui::RESET_LAYOUTS_ACTION,
            Rc::new(move || asking.ask_reset_layouts()),
        );
        let asking = Rc::clone(&self.preferences);
        self.add_action(
            tessera_ui::ASK_INTEGRATION_INSTALL_ACTION,
            Rc::new(move || asking.ask_integration_install()),
        );
        let reloaded = Rc::clone(&self.preferences);
        self.add_action(
            tessera_ui::PREFERENCES_RELOADED_ACTION,
            Rc::new(move || reloaded.reloaded()),
        );
        let following = Rc::clone(&self.preferences);
        self.add_action(
            tessera_ui::SESSION_CHANGED_ACTION,
            Rc::new(move || following.session_changed()),
        );
    }
}

#[cfg(test)]
mod accent_paint {
    #[test]
    fn accent_highlight_and_text_follow_the_core() {
        for dark in [false, true] {
            let ground = tessera_ui::toolkit::names::Color::WindowBackground.srgb(dark);
            tessera_ui_test_support::conformance::assert_accent_paint(dark, ground, |paint| {
                let ((r, g, b), (ir, ig, ib)) = super::highlight_pair(dark, ground).unwrap();
                let text = tessera_ui::toolkit::names::Color::Text.srgb(dark);
                assert_eq!(([r, g, b], [ir, ig, ib]), paint.permission(true, text));
                [r, g, b]
            });
        }
    }
}
