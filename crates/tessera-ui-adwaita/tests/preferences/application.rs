// SPDX-License-Identifier: GPL-3.0-or-later
//! The Application page in a real preferences window, once per compiled look:
//! the controls it gathers, the test notice button, and the tray-icon help.
//!
//! It needs a display, never `:0`:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_application -- --test-threads=1`.

use crate::support;

use std::cell::RefCell;
use std::rc::Rc;

use crate::support::{
    OpenPreferences, find_named, find_stack_with, find_typed, find_widget, looks, offered_looks,
    settle, settle_until, wait_until,
};
use gtk4::prelude::*;
use tessera_settings::{HUD_DURATION_MS_MAX, HUD_DURATION_MS_MIN, Settings};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::names::Measure;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::{GtkLook, hold_width};

struct Open {
    window: gtk4::ApplicationWindow,
    changes: Rc<RefCell<Vec<PreferencesChange>>>,
    _open: OpenPreferences,
}

impl Open {
    fn application(id: &str, look: &Rc<dyn GtkLook>) -> Self {
        let mut model =
            PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
        model.active_tab = SectionId::Application;
        model.general.ui_styles = offered_looks();
        Self::with_model(id, look, &model)
    }

    fn with_model(id: &str, look: &Rc<dyn GtkLook>, model: &PreferencesModel) -> Self {
        let mut model = model.clone();
        model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        let open = OpenPreferences::builder(Rc::clone(look))
            .id(&format!("application.{id}"))
            .model(move |shown| *shown = model.clone())
            .open();
        Self {
            window: open.window.clone(),
            changes: Rc::clone(&open.changes),
            _open: open,
        }
    }

    fn root(&self) -> gtk4::Widget {
        self.window.clone().upcast()
    }

    fn named(&self, name: &str) -> gtk4::Widget {
        find_named(&self.root(), name).unwrap_or_else(|| panic!("no widget named {name}"))
    }

    /// The button of the control named `name`: a button is its own, a row holds its one.
    fn button(&self, name: &str) -> gtk4::Button {
        let control = self.named(name);
        control
            .clone()
            .downcast::<gtk4::Button>()
            .ok()
            .or_else(|| find_typed::<gtk4::Button>(&control))
            .unwrap_or_else(|| panic!("{name} is a button or holds one"))
    }
}

/// The drawn card that holds `widget`.
fn card_of(widget: &gtk4::Widget) -> gtk4::Widget {
    let mut up = widget.parent();
    while let Some(current) = up {
        if current.has_css_class("tessera-drawn-card") {
            return current;
        }
        up = current.parent();
    }
    panic!("the widget is in no card")
}

/// The names among `wanted` that `widget` and its descendants carry, in tree order.
fn names_in_tree_order<'a>(widget: &gtk4::Widget, wanted: &[&'a str], found: &mut Vec<&'a str>) {
    if let Some(name) = wanted.iter().find(|name| widget.widget_name() == **name) {
        found.push(name);
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        names_in_tree_order(&current, wanted, found);
        child = current.next_sibling();
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_opens_on_areas_and_windows_and_holds_language_startup_tray_then_notifications() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            // The model as the application builds it: no page is chosen here.
            let mut model =
                PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
            model.general.ui_styles = offered_looks();
            let open = Open::with_model(&format!("holds.{style}"), &look, &model);
            let stack = find_stack_with(&open.root(), SectionId::Application.id())
                .expect("the sections stack exists");
            assert_eq!(
                stack.visible_child_name().as_deref(),
                Some(SectionId::Session.id()),
                "{style}: the window opens on Areas and windows"
            );
            // Only the shown page is realized: show the Application page to read its rows.
            stack.set_visible_child_name(SectionId::Application.id());
            settle();
            let anchors = [
                "application.language",
                "application.theme",
                "application.autostart",
                "application.show-tray-icon",
                "application.notification-style",
                "application.test-notification",
            ];
            let mut in_tree = Vec::new();
            names_in_tree_order(&open.root(), &anchors, &mut in_tree);
            assert_eq!(
                in_tree, anchors,
                "{style}: language, startup, tray, then the notices"
            );
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_autostart_switch_is_on_by_default_and_turns_off() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::application(&format!("autostart.{style}"), &look);
            let switch = open.named("application.autostart");
            assert!(
                switch.property::<bool>("active"),
                "{style}: start at login is on by default"
            );
            switch.set_property("active", false);
            assert_eq!(
                *open.changes.borrow(),
                [PreferencesChange::SetAutostart(false)],
                "{style}: turning it off sends SetAutostart(false)"
            );
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_theme_row_follows_language_and_sends_set_theme() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::application(&format!("theme.{style}"), &look);
            let selector = open.named("application.theme");
            assert_eq!(
                selector.property::<u32>("selected"),
                0,
                "{style}: default auto"
            );
            selector.set_property("selected", 2u32);
            // A drop-down reports its choice from an idle, after its own selection returns.
            settle();
            assert_eq!(
                *open.changes.borrow(),
                [PreferencesChange::SetTheme(
                    tessera_settings::ThemePreference::Dark
                )],
                "{style}: selecting Dark sends SetTheme(Dark)"
            );
        }
    })
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn test_notice_sends_the_test_change() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::application(&format!("test-notice.{style}"), &look);
            let button = open.button("application.test-notification");
            button.emit_clicked();
            assert!(
                wait_until(|| !open.changes.borrow().is_empty()),
                "{style}: the click is reported"
            );
            assert_eq!(
                *open.changes.borrow(),
                [PreferencesChange::TestNotification],
                "{style}: exactly one test notice"
            );
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_test_notice_is_a_row_of_the_notifications_group_with_its_own_button_text() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::application(&format!("in-group.{style}"), &look);
            let button = open.button("application.test-notification");
            assert_eq!(
                card_of(button.upcast_ref()),
                card_of(&open.named("application.notification-style")),
                "{style}: same card as the channel"
            );
            let english = crate::support::en_localizer();
            assert_eq!(
                button.label().as_deref(),
                Some(english.text("ui-button-test-notification").as_str()),
                "{style}: the button names the action"
            );
            // The card says what the test does, in a line of its own beside the title.
            let mut labels = Vec::new();
            support::collect_labels(&card_of(button.upcast_ref()), &mut labels);
            assert!(
                labels
                    .iter()
                    .any(|label| label.text() == english.text("ui-help-test-notification")),
                "{style}: the card says what the test does"
            );
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_test_notice_is_exposed_as_a_push_button_named_by_its_title() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::application(&format!("notice-role.{style}"), &look);
            // The role: the control is a push button of its own, never an action row's list item.
            let control = open.named("application.test-notification");
            assert_eq!(
                control.type_().name(),
                "GtkButton",
                "{style}: the test notice keeps its button identity"
            );
            assert_eq!(
                control.accessible_role(),
                gtk4::AccessibleRole::Button,
                "{style}: its role is the control role of a push button"
            );
            // The name: its title names the action.
            let english = crate::support::en_localizer();
            let mut labels = Vec::new();
            support::collect_labels(&card_of(&control), &mut labels);
            assert!(
                labels
                    .iter()
                    .any(|label| label.text() == english.text("ui-label-test-notification")),
                "{style}: its title names the action"
            );
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_duration_row_sends_set_hud_duration() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let mut model =
                PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
            model.active_tab = SectionId::Application;
            model.general.notification_style = tessera_settings::NotificationStyle::Hud;
            let open = Open::with_model(&format!("duration.{style}"), &look, &model);
            support::confirm_number(&open.named("application.hud-duration"), "1500");
            assert_eq!(
                *open.changes.borrow(),
                [PreferencesChange::SetHudDuration(1500)],
                "{style}: the time on screen is saved in milliseconds"
            );
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_notice_time_has_a_slider_and_a_field() {
    if !crate::support::test_env::require_profile(
        "the_notice_time_has_a_slider_and_a_field",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let mut model =
                PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
            model.general.notification_style = tessera_settings::NotificationStyle::Hud;
            model.active_tab = SectionId::Application;
            let open = Open::with_model(&format!("duration-slider.{style}"), &look, &model);
            open.window.set_default_size(1000, 900);
            hold_width(&open.window, 1000);
            open.window.present();
            support::settle_for(60, std::time::Duration::from_millis(10));
            let field = open.named("application.hud-duration");
            let slider = open
                .named("application.hud-duration-slider")
                .downcast::<gtk4::Scale>()
                .expect("the time on screen has a slider");
            let adjustment = slider.adjustment();
            assert_eq!(
                (adjustment.lower(), adjustment.upper()),
                (
                    f64::from(HUD_DURATION_MS_MIN),
                    f64::from(HUD_DURATION_MS_MAX),
                ),
                "{style}: the slider travels the accepted range"
            );
            let table_width = {
                use tessera_ui::toolkit::layout::TranslationTable;
                use tessera_ui::toolkit::names::Measure;
                if style == "adwaita" {
                    tessera_ui_tables::adwaita::Libadwaita.metric(Measure::SliderWidth)
                } else {
                    tessera_ui_tables::gtk::GnomeHig.metric(Measure::SliderWidth)
                }
            };
            assert!(
                u32::try_from(slider.width_request()).expect("a width") >= table_width,
                "{style}: the slider asks for {} px in a {} px window ({} px allocated), the table's is {table_width}",
                slider.width_request(),
                open.window.width(),
                slider.width()
            );
            if style == "adwaita" {
                let number = find_typed::<gtk4::SpinButton>(&field).expect("the number box");
                let least = number.measure(gtk4::Orientation::Horizontal, -1).0;
                assert!(least < 100, "the box of a number asks for {least} px");
            }

            slider.set_value(2000.0);
            assert_eq!(
                open.changes.borrow().last(),
                Some(&PreferencesChange::SetHudDuration(2000)),
                "{style}: the slider saves the time in milliseconds"
            );
            support::confirm_number(&field, "1500");
            assert!(
                (slider.value() - 1500.0).abs() < f64::EPSILON,
                "{style}: the slider follows the field"
            );
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_notice_time_slider_has_a_line_of_its_own_under_the_title_when_narrow() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let open = OpenPreferences::builder(look)
                .id(&format!("narrowSlider.{style}"))
                .model(|model| {
                    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
                    model.active_tab = SectionId::Application;
                })
                .size(400, 900)
                .open();
            let window = open.window.clone();
            settle_until("the window to be mapped", || {
                window.is_mapped() && window.width() > 0
            });
            support::settle_for(60, std::time::Duration::from_millis(10));
            let root: gtk4::Widget = window.clone().upcast();

            let title_text = crate::support::en("ui-label-hud-duration");
            let title = find_widget(&root, &|widget| {
                widget.is_mapped()
                    && widget
                        .downcast_ref::<gtk4::Label>()
                        .is_some_and(|label| label.text() == title_text)
            })
            .expect("the title of the row");
            let slider = find_named(&root, "application.hud-duration-slider").expect("the slider");
            let field = find_named(&root, "application.hud-duration").expect("the field");
            let field = find_widget(&field, &|widget| {
                widget.is::<gtk4::Entry>() || widget.is::<gtk4::SpinButton>()
            })
            .expect("the number field");
            let at = |widget: &gtk4::Widget| widget.compute_bounds(&root).expect("laid out");
            let (title, slider, field) = (at(&title), at(&slider), at(&field));

            assert!(
                slider.y() >= title.y() + title.height() - 0.5,
                "{style}: the slider ({slider:?}) is not under the title ({title:?})"
            );
            assert!(
                (slider.y() - field.y()).abs() < slider.height().max(field.height()),
                "{style}: the slider ({slider:?}) and the field ({field:?}) share the second line"
            );
            assert!(
                slider.x() < field.x() && field.x() + field.width() <= 400.0,
                "{style}: the slider comes before the field, inside the window"
            );
            let narrow_width = {
                use tessera_ui::toolkit::layout::TranslationTable;
                if style == "adwaita" {
                    tessera_ui_tables::adwaita::Libadwaita.metric(Measure::SliderNarrowWidth)
                } else {
                    tessera_ui_tables::gtk::GnomeHig.metric(Measure::SliderNarrowWidth)
                }
            };
            assert!(
                f64::from(slider.width()) >= f64::from(narrow_width),
                "{style}: the slider keeps room to be used ({} px)",
                slider.width()
            );
            window.destroy();
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn changing_the_look_says_next_start_and_offers_relaunch() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::application(&format!("look.{style}"), &look);
            assert!(
                find_named(&open.root(), "application.ui-style-relaunch").is_none(),
                "{style}: nothing to say before a change"
            );

            let current = offered_looks()
                .iter()
                .position(|choice| choice.style == tessera_settings::UiStyle::default())
                .unwrap_or(0);
            let other = u32::try_from(1 - current.min(1)).expect("a position");
            // A `DropDown` in the plain look, an `AdwComboRow` in libadwaita: both answer to
            // `selected`.
            open.named("application.ui-style")
                .set_property("selected", other);
            settle();
            assert!(
                matches!(
                    open.changes.borrow().last(),
                    Some(PreferencesChange::SetUiStyle(_))
                ),
                "{style}: the look is saved"
            );
            let relaunch = open.button("application.ui-style-relaunch");

            let en = crate::support::en_localizer();
            let mut labels = Vec::new();
            support::collect_labels(&card_of(relaunch.upcast_ref()), &mut labels);
            assert!(
                labels
                    .iter()
                    .any(|label| label.text() == en.text("ui-style-next-start")),
                "{style}: it says it takes effect at the next start, labels: {:?}",
                labels.iter().map(|label| label.text()).collect::<Vec<_>>()
            );
            assert_eq!(
                relaunch.label().as_deref(),
                Some(en.text("ui-button-relaunch-now").as_str()),
                "{style}: the button offers to restart now"
            );
            relaunch.emit_clicked();
            assert_eq!(
                open.changes.borrow().last(),
                Some(&PreferencesChange::Relaunch),
                "{style}: the button relaunches"
            );
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_tray_icon_switch_is_absent_when_the_session_has_no_tray_area() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let mut model =
                PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
            model.active_tab = SectionId::Application;
            model.general.unavailable.insert(
                "application.show-tray-icon".to_owned(),
                "No tray area".to_owned(),
            );
            let open = Open::with_model(&format!("noTray.{style}"), &look, &model);
            assert!(
                find_named(&open.root(), "application.show-tray-icon").is_none(),
                "{style}: a session without a tray area offers no icon switch"
            );
            assert!(find_named(&open.root(), "application.autostart").is_some());
        }
    })
}

/// The About hint names the command in the fixed-width family (`.group>.hint code`).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_about_hint_sets_its_command_in_monospace() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::with_model(
                &format!("hint.{style}"),
                &look,
                &PreferencesModel::from_config(
                    Settings::default(),
                    &crate::support::en_localizer(),
                ),
            );
            let stack = find_stack_with(&open.root(), SectionId::About.id())
                .expect("the sections stack exists");
            stack.set_visible_child_name(SectionId::About.id());
            settle();
            let page = stack
                .child_by_name(SectionId::About.id())
                .expect("the About page exists");
            let hint = support::widgets_under(&page)
                .iter()
                .filter_map(|widget| widget.downcast_ref::<gtk4::Label>())
                .find(|label| label.text().contains("tessera --debug-info"))
                .cloned()
                .expect("the hint names the command");
            assert!(
                hint.attributes()
                    .is_some_and(|attrs| attrs.to_string().contains("monospace")),
                "{style}: the command is set in monospace"
            );
        }
    })
}

/// The first window as the application opens it: the line of all shortcuts and the login choice
/// are whole in it, and neither of them scrolls.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_first_window_opens_with_the_line_of_all_shortcuts_whole() {
    use tessera_ui::preferences::{PreferencesModel, Welcome};

    crate::support::synced(|| {
        let app = crate::application("FirstWindowHint");
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut model =
            PreferencesModel::from_config(tessera_settings::Settings::default(), &localizer);
        model.welcome = Some(Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let session = model.clone();
        tessera_ui_gtk_toolkit::configure_application_with_look(
            &app,
            crate::support::adwaita_look(),
            model,
            tessera_ui_gtk_toolkit::preferences::PreferencesServices::new(
                Rc::new(move || session.clone()),
                Rc::new(|_| Ok(())),
            ),
        );
        app.activate_action(tessera_ui::PREFERENCES_ACTION, None);
        let window = app.windows().pop().expect("the first window");
        window.present();
        let all = localizer.text(tessera_i18n::ids::UI_WELCOME_ALL);
        let root = window.clone().upcast::<gtk4::Widget>();
        let hint = find_widget(&root, &|widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text().starts_with(all.as_str()))
        })
        .expect("the line of all shortcuts");
        let login = find_widget(&root, &|widget| widget.is::<gtk4::CheckButton>())
            .expect("the login choice");
        assert!(wait_until(|| hint.height() > 0), "the window is laid out");
        settle();
        let screen = WidgetExt::display(&window)
            .monitors()
            .item(0)
            .and_downcast::<gtk4::gdk::Monitor>()
            .expect("a screen")
            .geometry()
            .height();
        // Nothing hides any part of the two: not the window, not a scrolled part.
        for (what, part) in [("the hint", &hint), ("the login choice", &login)] {
            let line = part.compute_bounds(&root).expect("a part of the window");
            let (end, edge) = (line.y() + line.height(), root.height() as f32);
            assert!(
                line.height() > 0.0 && line.y() >= 0.0 && end <= edge,
                "screen {screen}: {what} ends at {end}, the window at {edge}"
            );
            assert!(
                part.ancestor(gtk4::ScrolledWindow::static_type()).is_none(),
                "screen {screen}: {what} never scrolls"
            );
        }
        // A screen that holds the window holds all of its content: nothing scrolls.
        if window.height() >= tessera_ui::preferences::welcome::HEIGHT as i32 {
            let scrolled = find_widget(&root, &|widget| widget.is::<gtk4::ScrolledWindow>())
                .and_downcast::<gtk4::ScrolledWindow>()
                .expect("the content scrolls");
            let position = scrolled.vadjustment();
            assert!(
                position.upper() <= position.page_size(),
                "screen {screen}: the content is {} high in {}",
                position.upper(),
                position.page_size()
            );
        }
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_stops_only_on_the_controls_of_the_open_first_window() {
    use tessera_ui::preferences::{PreferencesModel, Welcome};
    use tessera_ui_linux_test_support::gtk::audit::stop_labels;

    crate::support::synced(|| {
        let app = crate::application("FirstWindowStops");
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut model =
            PreferencesModel::from_config(tessera_settings::Settings::default(), &localizer);
        model.welcome = Some(Welcome {
            can_arrange: true,
            start_at_login: Some(true),
            needs_permission: false,
        });
        let session = model.clone();
        tessera_ui_gtk_toolkit::configure_application_with_look(
            &app,
            crate::support::adwaita_look(),
            model,
            tessera_ui_gtk_toolkit::preferences::PreferencesServices::new(
                Rc::new(move || session.clone()),
                Rc::new(|_| Ok(())),
            ),
        );
        app.activate_action(tessera_ui::PREFERENCES_ACTION, None);
        crate::support::settle();
        let window = app.windows().pop().expect("the first window");
        window.present();
        assert!(
            crate::support::wait_until(|| window.is_active()),
            "Tab starts in the active window"
        );
        assert_eq!(
            stop_labels(&window, gtk4::DirectionType::TabForward),
            [
                "Open Tessera when I log in",
                "Not now",
                "Arrange my windows"
            ]
        );
        window.destroy();
    });
}
