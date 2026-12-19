// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Widget-level proof of the interface-language selector in Preferences →
//! General.
//!
//! The selector is a choice row of the widget factory, so every provider draws
//! it; each test runs once per available look (the desktop GTK look, and the
//! libadwaita look where libadwaita loads). The controls live in
//! a GTK stack, so the widget tests need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_language`.

use crate::support;

use support::{find_named, find_stack, looks, texts_under};

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::{Localizer, language_name, shipped_locales};
use tessera_settings::Settings;
use tessera_ui::preferences::DecorationsSupport;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::{ChromeParts, GtkLook};

/// The anchor the selector registers under, which the search names.
const LANGUAGE_ANCHOR: &str = "application.language";
/// A height the reader drags the window to: shorter than the opening one, so the resize fits
/// the 800 px test screen on Wayland (which caps windows at the work area), yet stays above
/// the content minimum, so the rebuild still proves it carried the size over.
const SHORTER: i32 = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.height() as i32 - 80;
const WIDTH: i32 = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width() as i32;

/// The width of the window without the client-side shadow around its surface: the surface holds
/// the shadow on both sides, whether or not a compositor draws it.
fn width_without_shadow(window: &impl IsA<gtk4::Window>) -> i32 {
    window.upcast_ref::<gtk4::Window>().width()
}

fn selector(window: &gtk4::Window) -> gtk4::Widget {
    find_named(window.upcast_ref(), LANGUAGE_ANCHOR)
        .expect("the language selector is in the General tab")
}

/// The labels of the options a choice row offers, in order. A drop-down and a
/// libadwaita combo row both expose them as the `model` property.
fn options_of(choice: &gtk4::Widget) -> Vec<String> {
    let model = choice
        .property::<Option<gtk4::gio::ListModel>>("model")
        .expect("the choice row has a model");

    (0..model.n_items())
        .map(|position| {
            model
                .item(position)
                .and_downcast::<gtk4::StringObject>()
                .expect("every option is a string")
                .string()
                .to_string()
        })
        .collect()
}

fn selected_of(choice: &gtk4::Widget) -> u32 {
    choice.property::<u32>("selected")
}

use support::{settle, settle_until};

fn application(id: &str) -> gtk4::Application {
    gtk4::init().expect("GTK display is available");
    support::application(format!("app.tesseratiling.test.preferences_language.{id}"))
}

/// A snapshot in `locale`'s catalog with the given stored language.
fn model_with(language: Option<&'static str>, locale: &str) -> PreferencesModel {
    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    model.general.language = language;
    model.active_tab = tessera_ui::SectionId::Application;

    model
}

fn preferences_window(app: &gtk4::Application) -> gtk4::Window {
    let windows = app.windows();
    assert_eq!(windows.len(), 1, "exactly one preferences window is open");

    windows[0].clone()
}

/// Whether the display is a Wayland compositor: Mutter does not apply a default-size request
/// to a mapped toplevel, so on Wayland a window must open at its size instead of being resized
/// after the map.
fn wayland() -> bool {
    gtk4::gdk::Display::default()
        .expect("display")
        .type_()
        .name()
        .contains("Wayland")
}

/// Overrides the initial size while retaining the real look and its chrome, once: the first
/// window built through it opens at `size`; later rebuilds keep the size the product carries
/// over, so the test still proves the carry-over instead of the wrapper forcing it.
struct SizedLook {
    inner: Rc<dyn GtkLook>,
    size: (i32, i32),
    primed: Cell<bool>,
}

impl SizedLook {
    fn sized(inner: Rc<dyn GtkLook>, size: (i32, i32)) -> Rc<dyn GtkLook> {
        Rc::new(Self {
            inner,
            size,
            primed: Cell::new(true),
        })
    }
}

impl GtkLook for SizedLook {
    fn chrome(&self) -> Rc<dyn tessera_ui_gtk_toolkit::preferences::WindowChrome> {
        let size = self.primed.take().then_some(self.size);
        Rc::new(SizedChrome(self.inner.chrome(), size))
    }
    fn page(&self) -> Box<dyn tessera_ui_gtk_toolkit::preferences::PageFrame> {
        self.inner.page()
    }
    fn dialogs(&self) -> Rc<dyn tessera_ui_gtk_toolkit::preferences::DialogHost> {
        self.inner.dialogs()
    }
    fn design(&self) -> tessera_ui::Design {
        self.inner.design()
    }
    fn draws_page_title(&self) -> bool {
        self.inner.draws_page_title()
    }
    fn realizer(
        &self,
        app: &gtk4::Application,
        localizer: Rc<Localizer>,
        sink: tessera_ui::toolkit::event::EventSink,
    ) -> Box<dyn tessera_ui_gtk_toolkit::preferences::TreeRealizer> {
        self.inner.realizer(app, localizer, sink)
    }
}

struct SizedChrome(
    Rc<dyn tessera_ui_gtk_toolkit::preferences::WindowChrome>,
    Option<(i32, i32)>,
);

impl tessera_ui_gtk_toolkit::preferences::WindowChrome for SizedChrome {
    fn build(
        &self,
        app: &gtk4::Application,
        mut parts: ChromeParts,
    ) -> tessera_ui_gtk_toolkit::preferences::ChromeWindow {
        if let Some(size) = self.1 {
            parts.size = size;
        }
        self.0.build(app, parts)
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_language_choices_are_auto_plus_every_shipped_locale_by_autonym() {
    crate::support::synced(|| {
        let autonyms: Vec<String> = shipped_locales().into_iter().map(language_name).collect();
        assert!(
            autonyms.contains(&"English".to_owned())
                && autonyms.contains(&"Português (Brasil)".to_owned()),
            "the shipped locales name themselves: {autonyms:?}"
        );

        for (style, look) in looks() {
            for ui_locale in shipped_locales() {
                let localizer = Localizer::with_locale(ui_locale);
                let app = application(&format!("choices.{style}.{ui_locale}"));
                let model = model_with(None, ui_locale);
                let window = tessera_ui_gtk_toolkit::present_preferences(
                    &app,
                    look.as_ref(),
                    &model,
                    Rc::new(|_| {}),
                );

                let choice = selector(window.upcast_ref());
                let mut expected = vec![localizer.text("ui-language-auto")];
                expected.extend(autonyms.iter().cloned());
                assert_eq!(
                    options_of(&choice),
                    expected,
                    "{style} look, {ui_locale} window: `auto` first, then every shipped \
                     locale by its own name"
                );
                assert_eq!(
                    selected_of(&choice),
                    0,
                    "{style} look, {ui_locale} window: no stored language shows `auto`"
                );
                window.destroy();
            }

            // The stored locale is the one that is shown as chosen.
            for (position, locale) in shipped_locales().into_iter().enumerate() {
                let app = application(&format!("selected.{style}.{locale}"));
                let model = model_with(Some(locale), "en");
                let window = tessera_ui_gtk_toolkit::present_preferences(
                    &app,
                    look.as_ref(),
                    &model,
                    Rc::new(|_| {}),
                );

                assert_eq!(
                    selected_of(&selector(window.upcast_ref())),
                    u32::try_from(position + 1).expect("a small list"),
                    "{style} look: `{locale}` is chosen after `auto`"
                );
                window.destroy();
            }
        }
    })
}

/// Two windows open at once, one built in English and one in Portuguese, each
/// speak the language of their own model: nothing process-wide decides it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn two_windows_open_at_once_each_speak_the_language_of_their_model() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let windows = ["en", "pt-BR"].map(|locale| {
                let app = application(&format!("side_by_side.{style}.{locale}"));
                let window = tessera_ui_gtk_toolkit::present_preferences(
                    &app,
                    look.as_ref(),
                    &model_with(None, locale),
                    Rc::new(|_| {}),
                );
                (locale, window)
            });
            settle();
            for (locale, window) in &windows {
                let localizer = Localizer::with_locale(locale);
                let mut texts = Vec::new();
                texts_under(window.upcast_ref(), &mut texts);
                assert_eq!(
                    window.title().as_deref(),
                    Some(localizer.text("ui-preferences-title").as_str()),
                    "{style}: the {locale} window has its own title"
                );
                assert!(
                    texts.contains(&localizer.text("ui-label-language")),
                    "{style}: the {locale} window labels the selector in {locale}"
                );
            }
            for (_, window) in windows {
                window.destroy();
            }
        }
    })
}

/// Choosing a language reports it, the application stores it, and the open
/// window is rebuilt in it: the same process, the same application, no restart.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn choosing_a_language_relabels_the_open_window_without_restart() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let app = application(&format!("relabel.{style}"));

            // The application stores the confirmed choice, and the next snapshot
            // is worded in it.
            let stored: Rc<Cell<Option<&'static str>>> = Rc::new(Cell::new(None));
            let reported = Rc::new(RefCell::new(Vec::new()));
            let snapshot = {
                let stored = Rc::clone(&stored);
                move || model_with(stored.get(), stored.get().unwrap_or("en"))
            };
            crate::support::configure_with_snapshot(
                &app,
                Rc::clone(&look),
                snapshot(),
                snapshot,
                {
                    let stored = Rc::clone(&stored);
                    let reported = Rc::clone(&reported);
                    move |change| {
                        let PreferencesChange::SetLanguage(choice) = change else {
                            return Ok(());
                        };
                        stored.set(choice);
                        reported.borrow_mut().push(choice);
                        Ok(())
                    }
                },
            );

            let english = crate::support::en_localizer();
            let portuguese = Localizer::with_locale("pt-BR");
            let titled = |window: &gtk4::Window, localizer: &Localizer| {
                let mut texts = Vec::new();
                texts_under(window.upcast_ref(), &mut texts);

                (
                    window.title().map(|title| title.to_string()),
                    texts.contains(&localizer.text("ui-label-language")),
                )
            };

            app.activate_action("preferences", None);
            settle();
            let opened = preferences_window(&app);
            assert_eq!(
                titled(&opened, &english),
                (Some(english.text("ui-preferences-title")), true),
                "{style}: the window opens in English"
            );
            assert_ne!(
                english.text("ui-label-language"),
                portuguese.text("ui-label-language"),
                "the two catalogs word the selector differently"
            );

            let position = shipped_locales()
                .iter()
                .position(|locale| *locale == "pt-BR")
                .expect("pt-BR is shipped")
                + 1;
            selector(&opened).set_property("selected", u32::try_from(position).unwrap());
            settle();
            assert_eq!(*reported.borrow(), [Some("pt-BR")]);
            let relabeled = preferences_window(&app);
            assert_ne!(relabeled, opened, "{style}: the window is rebuilt");
            assert_eq!(
                titled(&relabeled, &portuguese),
                (Some(portuguese.text("ui-preferences-title")), true),
                "{style}: every label of the open window is now Portuguese"
            );
            assert_eq!(
                selected_of(&selector(&relabeled)),
                u32::try_from(position).unwrap(),
                "{style}: the rebuilt window shows the language that was chosen"
            );
            assert_eq!(
                options_of(&selector(&relabeled))[0],
                portuguese.text("ui-language-auto"),
                "{style}: the `auto` label follows the new language"
            );

            // Back to `auto`: the application falls back to the system
            // language, English here, and the window follows.
            selector(&relabeled).set_property("selected", 0u32);
            settle();
            assert_eq!(*reported.borrow(), [Some("pt-BR"), None]);
            let restored = preferences_window(&app);
            assert_ne!(restored, relabeled, "{style}: the window is rebuilt again");
            assert_eq!(
                titled(&restored, &english),
                (Some(english.text("ui-preferences-title")), true),
                "{style}: `auto` brings the window back to English"
            );
            assert_eq!(selected_of(&selector(&restored)), 0);

            for window in app.windows() {
                window.destroy();
            }
        }
    })
}

/// A choice the application refuses (the save failed) goes back to the
/// confirmed one, and the window keeps the language it had.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_language_goes_back_to_the_confirmed_choice() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let app = application(&format!("refused.{style}"));
            let attempts = Rc::new(RefCell::new(Vec::new()));
            let snapshot = move || model_with(None, "en");
            crate::support::configure_with_snapshot(
                &app,
                Rc::clone(&look),
                snapshot(),
                snapshot,
                {
                    let attempts = Rc::clone(&attempts);
                    move |change| {
                        attempts.borrow_mut().push(change);
                        Err(tessera_ui::ChangeFailure::Rejected("disk full".to_owned()))
                    }
                },
            );

            app.activate_action("preferences", None);
            settle();
            let window = preferences_window(&app);
            let choice = selector(&window);
            assert_eq!(selected_of(&choice), 0);

            match choice.downcast_ref::<gtk4::DropDown>() {
                Some(dropdown) => dropdown.set_selected(1),
                None => choice.set_property("selected", 1u32),
            }
            settle();
            assert_eq!(
                *attempts.borrow(),
                [PreferencesChange::SetLanguage(Some(shipped_locales()[0]))],
                "{style}: the choice was reported once"
            );
            assert_eq!(
                selected_of(&choice),
                0,
                "{style}: the refused choice is put back"
            );
            assert_eq!(
                preferences_window(&app),
                window,
                "{style}: a refused choice does not rebuild the window"
            );
            assert_eq!(
                window.title().as_deref(),
                Some(
                    crate::support::en_localizer()
                        .text("ui-preferences-title")
                        .as_str()
                ),
                "{style}: the window keeps its language"
            );

            for window in app.windows() {
                window.destroy();
            }
        }
    })
}

/// Whether the keyboard focus of `window` is on `control` or inside it: a
/// drop-down hands its focus to the button it draws.
fn focus_is_on(window: &gtk4::Window, control: &gtk4::Widget) -> bool {
    gtk4::prelude::GtkWindowExt::focus(window)
        .is_some_and(|focus| focus == *control || focus.is_ancestor(control))
}

/// The window rebuilt for a new language keeps the size the reader gave the
/// old one, and the keyboard focus goes back to the language row, so a
/// keyboard or screen-reader user stays where they were.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_rebuilt_window_keeps_its_size_and_the_focus_on_the_language_row() {
    if !crate::support::test_env::require_profile(
        "a_rebuilt_window_keeps_its_size_and_the_focus_on_the_language_row",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            // Mutter ignores a default-size request on a mapped toplevel: on Wayland the
            // window opens at the carried size, and the rebuild must carry it on its own.
            let look: Rc<dyn GtkLook> = if wayland() {
                SizedLook::sized(look, (WIDTH, SHORTER))
            } else {
                look
            };
            let app = application(&format!("carried.{style}"));
            // The window opens in Portuguese, so choosing English is a change of language.
            let stored: Rc<Cell<Option<&'static str>>> = Rc::new(Cell::new(Some("pt-BR")));
            let snapshot = {
                let stored = Rc::clone(&stored);
                move || model_with(stored.get(), stored.get().unwrap_or("en"))
            };
            crate::support::configure_with_snapshot(
                &app,
                Rc::clone(&look),
                snapshot(),
                snapshot,
                {
                    let stored = Rc::clone(&stored);
                    move |change| {
                        if let PreferencesChange::SetLanguage(choice) = change {
                            stored.set(choice);
                        }
                        Ok(())
                    }
                },
            );

            app.activate_action("preferences", None);
            settle();
            let opened = preferences_window(&app);
            // The reader resized the window. GTK keeps the default size in
            // step with the size on screen, so it is the size to carry over.
            // On Wayland the window opened at that size above (a post-map resize is ignored).
            if !wayland() {
                opened.set_default_size(opened.default_width(), SHORTER);
            }
            // The width on screen is settled, without the client-side shadow the surface
            // holds: the height to carry over is the default size.
            settle_until("the resized window on screen", || {
                width_without_shadow(&opened) == opened.default_width()
                    && opened.default_size().1 == SHORTER
            });
            let resized = opened.default_size();
            assert_eq!(
                (width_without_shadow(&opened), resized.1),
                (WIDTH, SHORTER),
                "{style}: the height changed, not the width"
            );

            // English, as the reader's width may not fit a longer catalog.
            let en_position = shipped_locales()
                .iter()
                .position(|locale| *locale == "en")
                .expect("en is shipped")
                + 1;
            selector(&opened).set_property("selected", u32::try_from(en_position).unwrap());
            settle();
            let rebuilt = preferences_window(&app);
            assert_ne!(rebuilt, opened, "{style}: the window is rebuilt");
            settle_until("the rebuilt window with the carried size and focus", || {
                rebuilt.default_size() == resized
                    && (width_without_shadow(&rebuilt), rebuilt.height()) == resized
                    && focus_is_on(&rebuilt, &selector(&rebuilt))
            });
            assert_eq!(rebuilt.default_size(), resized);
            assert!(focus_is_on(&rebuilt, &selector(&rebuilt)));

            for window in app.windows() {
                window.destroy();
            }
        }
    })
}

/// Proves that when autostart/tray background services are not running and
/// platform capabilities report unsupported states, the
/// preferences window builds cleanly, displays localized explanation notes,
/// and allows editing other controls (e.g. window margins) while preserving
/// keyboard focus, active section selection, and window size across language
/// switches (`en` <-> `pt-BR`).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_operates_without_tray_autostart_preserving_focus_selection_and_size_across_language_switch()
 {
    if !crate::support::test_env::require_profile(
        "preferences_operates_without_tray_autostart_preserving_focus_selection_and_size_across_language_switch",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            // Mutter ignores a default-size request on a mapped toplevel: on Wayland the
            // window opens at the carried size, and the rebuild must carry it on its own.
            let look: Rc<dyn GtkLook> = if wayland() {
                SizedLook::sized(look, (WIDTH, SHORTER))
            } else {
                look
            };
            let app = application(&format!("no_tray_autostart.{style}"));

            let stored: Rc<Cell<Option<&'static str>>> = Rc::new(Cell::new(Some("en")));
            let reported_changes: Rc<RefCell<Vec<PreferencesChange>>> =
                Rc::new(RefCell::new(Vec::new()));
            // The session keeps what it confirmed, and the snapshot the page is built from holds it.
            let margins = Rc::new(Cell::new(false));

            let snapshot = {
                let stored = Rc::clone(&stored);
                let margins = Rc::clone(&margins);
                move || {
                    let mut model = model_with(stored.get(), stored.get().unwrap_or("en"));
                    model.general.window_margins = margins.get();
                    // Session capability unsupported (e.g. window manager cannot hide decorations):
                    // preferences must run cleanly without tray or autostart.
                    model.general.decorations_support = DecorationsSupport::Unsupported;
                    // The session cannot back autostart in this run, so the tree leaves its row
                    // out (`GeneralPaneModel::unavailable`) instead of showing it disabled.
                    model
                        .general
                        .unavailable
                        .insert("application.autostart".to_owned(), "unsupported".to_owned());
                    model
                }
            };

            crate::support::configure_with_snapshot(
                &app,
                Rc::clone(&look),
                snapshot(),
                snapshot,
                {
                    let stored = Rc::clone(&stored);
                    let reported = Rc::clone(&reported_changes);
                    move |change| {
                        reported.borrow_mut().push(change.clone());
                        match change {
                            PreferencesChange::SetLanguage(choice) => stored.set(choice),
                            PreferencesChange::SetWindowMargins(on) => margins.set(on),
                            _ => {}
                        }
                        Ok(())
                    }
                },
            );

            let english = crate::support::en_localizer();
            let portuguese = Localizer::with_locale("pt-BR");

            app.activate_action("preferences", None);
            settle();
            let opened = preferences_window(&app);

            // 1. Builds cleanly without tray/autostart in English.
            assert_eq!(
                opened.title().as_deref(),
                Some(english.text("ui-preferences-title").as_str()),
                "{style}: opens with English title"
            );
            // The session cannot back autostart, so the tree leaves its row out.
            assert!(
                find_named(opened.upcast_ref(), "application.autostart").is_none(),
                "{style}: no autostart switch in application preferences"
            );

            // 2. A capability the adapter lacks leaves its whole section out: no note.
            let stack = find_stack(opened.upcast_ref()).expect("section stack is present");
            stack.set_visible_child_name(tessera_ui::SectionId::Spacing.id());
            settle();
            assert!(
                find_named(
                    opened.upcast_ref(),
                    "spacing.window-decorations-unsupported",
                )
                .is_none(),
                "{style}: no explanation note for the omitted title-bars section"
            );
            let mut en_texts = Vec::new();
            texts_under(opened.upcast_ref(), &mut en_texts);
            assert!(
                !en_texts.contains(&english.text("ui-section-spacing-title-bars")),
                "{style}: the title-bars heading is not shown"
            );

            // 3. Modifying other preference controls (e.g. window_margins) dispatches without error.
            let margins_switch = find_named(opened.upcast_ref(), "spacing.window-margins")
                .expect("window margins switch is present");
            assert!(
                !find_named(opened.upcast_ref(), "spacing.margin-size")
                    .expect("margin size")
                    .is_sensitive(),
                "{style}: margin size starts insensitive while margins are off"
            );
            margins_switch.set_property("active", true);
            settle();
            assert!(
                reported_changes
                    .borrow()
                    .contains(&PreferencesChange::SetWindowMargins(true)),
                "{style}: toggling window margins reported the change"
            );
            let margin_size = find_named(opened.upcast_ref(), "spacing.margin-size")
                .expect("margin size entry is present");
            assert!(
                margin_size.is_sensitive(),
                "{style}: margin size became sensitive when margins enabled"
            );
            stack.set_visible_child_name(tessera_ui::SectionId::Application.id());
            settle();
            // 4. Custom window size, active section, and focus.
            // On Wayland the window opened at that size above (a post-map resize is ignored).
            if !wayland() {
                opened.set_default_size(opened.default_width(), SHORTER);
            }
            settle_until("the resized window on screen", || {
                width_without_shadow(&opened) == opened.default_width()
                    && opened.default_size().1 == SHORTER
            });
            let resized = opened.default_size();
            assert_eq!(
                (width_without_shadow(&opened), resized.1),
                (WIDTH, SHORTER),
                "{style}: the height changed, not the width"
            );
            // Focus the language selector. The collapsed layout re-chains focus
            // on a later frame, so one grab can miss; retry until it lands.
            settle_until("focus on the language selector", || {
                selector(&opened).grab_focus();
                focus_is_on(&opened, &selector(&opened))
            });
            assert!(
                focus_is_on(&opened, &selector(&opened)),
                "{style}: focus placed on language selector"
            );
            let stack = find_stack(opened.upcast_ref()).expect("section stack is present");
            assert_eq!(
                stack.visible_child_name().as_deref(),
                Some("application"),
                "{style}: active section is Application"
            );

            // 5. Switch language en -> pt-BR.
            let pt_position = shipped_locales()
                .iter()
                .position(|locale| *locale == "pt-BR")
                .expect("pt-BR is shipped")
                + 1;
            selector(&opened).set_property("selected", u32::try_from(pt_position).unwrap());
            settle();

            let pt_window = preferences_window(&app);
            assert_ne!(pt_window, opened, "{style}: window rebuilt on en -> pt-BR");

            settle_until("the rebuilt window in pt-BR with carried state", || {
                pt_window.default_size() == resized
                    && (width_without_shadow(&pt_window), pt_window.height()) == resized
                    && focus_is_on(&pt_window, &selector(&pt_window))
                    && find_stack(pt_window.upcast_ref())
                        .is_some_and(|s| s.visible_child_name().as_deref() == Some("application"))
            });

            assert_eq!(
                pt_window.title().as_deref(),
                Some(portuguese.text("ui-preferences-title").as_str()),
                "{style}: rebuilt window title is Portuguese"
            );
            assert_eq!(
                pt_window.default_size(),
                resized,
                "{style}: size preserved on en -> pt-BR"
            );
            assert!(
                focus_is_on(&pt_window, &selector(&pt_window)),
                "{style}: focus preserved on language selector on en -> pt-BR"
            );
            assert_eq!(
                find_stack(pt_window.upcast_ref())
                    .unwrap()
                    .visible_child_name()
                    .as_deref(),
                Some("application"),
                "{style}: active section preserved on en -> pt-BR"
            );

            // The rebuilt window still omits the title-bars section.
            let pt_stack = find_stack(pt_window.upcast_ref()).expect("section stack is present");
            pt_stack.set_visible_child_name(tessera_ui::SectionId::Spacing.id());
            settle();
            let mut pt_texts = Vec::new();
            texts_under(pt_window.upcast_ref(), &mut pt_texts);
            assert!(
                !pt_texts.contains(&portuguese.text("ui-section-spacing-title-bars")),
                "{style}: the title-bars heading is not shown in pt-BR"
            );
            pt_stack.set_visible_child_name(tessera_ui::SectionId::Application.id());
            settle();

            // 6. Switch language pt-BR -> en.
            let en_position = shipped_locales()
                .iter()
                .position(|locale| *locale == "en")
                .expect("en is shipped")
                + 1;
            selector(&pt_window).set_property("selected", u32::try_from(en_position).unwrap());
            settle();

            let en_window = preferences_window(&app);
            assert_ne!(
                en_window, pt_window,
                "{style}: window rebuilt on pt-BR -> en"
            );

            settle_until("the rebuilt window in en with carried state", || {
                en_window.default_size() == resized
                    && (width_without_shadow(&en_window), en_window.height()) == resized
                    && focus_is_on(&en_window, &selector(&en_window))
                    && find_stack(en_window.upcast_ref())
                        .is_some_and(|s| s.visible_child_name().as_deref() == Some("application"))
            });

            assert_eq!(
                en_window.title().as_deref(),
                Some(english.text("ui-preferences-title").as_str()),
                "{style}: restored window title is English"
            );
            assert_eq!(
                en_window.default_size(),
                resized,
                "{style}: size preserved on pt-BR -> en"
            );
            assert!(
                focus_is_on(&en_window, &selector(&en_window)),
                "{style}: focus preserved on language selector on pt-BR -> en"
            );
            assert_eq!(
                find_stack(en_window.upcast_ref())
                    .unwrap()
                    .visible_child_name()
                    .as_deref(),
                Some("application"),
                "{style}: active section preserved on pt-BR -> en"
            );

            for window in app.windows() {
                window.destroy();
            }
        }
    })
}

/// Firing `app.set-language` while the preferences window is closed (hidden)
/// must not re-present the window: a closed window is only rebuilt when the
/// reader opens it again.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn set_language_action_does_not_reopen_a_hidden_preferences_window() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let app = application(&format!("hidden_rebuild.{style}"));
            let snapshot = || model_with(None, "en");
            crate::support::configure_with_snapshot(
                &app,
                Rc::clone(&look),
                snapshot(),
                snapshot,
                |_| Ok(()),
            );

            // Open the window, then close it (which hides it via window.rs).
            app.activate_action("preferences", None);
            settle();
            let window = preferences_window(&app);
            assert!(
                window.is_visible(),
                "{style}: window is initially open and visible"
            );
            window.close();
            settle();
            assert!(!window.is_visible(), "{style}: close() hid the window");

            // Runtime language switch while hidden.
            app.activate_action(tessera_ui::SET_LANGUAGE_ACTION, Some(&"pt-BR".to_variant()));
            settle();

            // A visible preferences window must NOT have been re-presented.
            let visible_windows: Vec<_> = app
                .windows()
                .into_iter()
                .filter(|w| w.is_visible())
                .collect();
            assert!(
                visible_windows.is_empty(),
                "{style}: set-language must not re-present a hidden window, but found {} visible window(s)",
                visible_windows.len()
            );

            for w in app.windows() {
                w.destroy();
            }
        }
    });
}
