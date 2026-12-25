// SPDX-License-Identifier: Elastic-2.0
#![cfg(target_os = "linux")]
//! The Window sessions page with the longest row a session can have, in both GTK looks.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_pro::preferences::window_sessions;
use tessera_pro::preferences::window_sessions_pane::{WindowSessionRow, WindowSessionsPaneModel};
use tessera_ui::extension::set_page_state;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook, show_section};
use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_ui_linux_test_support::gtk::{
    OpenPreferences, ancestors, button_label, click_widget, find_named, find_widget, is_shown,
    press_keys, settle, settle_page_layout, synced, widgets_under,
};

const NAME: &str = "Quarterly planning with the finance team";

fn assert_inside(control: &impl IsA<gtk4::Widget>, window: &gtk4::ApplicationWindow, width: i32) {
    let widget = control.upcast_ref::<gtk4::Widget>();
    let bounds = widget.compute_bounds(window).expect("control in window");
    assert!(
        bounds.x() >= 0.0
            && bounds.y() >= 0.0
            && bounds.x() + bounds.width() <= width as f32
            && bounds.y() + bounds.height() <= window.height() as f32,
        "{} outside window: {bounds:?}",
        widget.widget_name()
    );
    for ancestor in ancestors(widget).filter(|ancestor| {
        ancestor.overflow() == gtk4::Overflow::Hidden || ancestor.is::<gtk4::Viewport>()
    }) {
        let clip = ancestor.compute_bounds(window).expect("ancestor in window");
        assert!(
            bounds.x() >= clip.x()
                && bounds.y() >= clip.y()
                && bounds.x() + bounds.width() <= clip.x() + clip.width()
                && bounds.y() + bounds.height() <= clip.y() + clip.height(),
            "{} clipped: {bounds:?}",
            widget.widget_name()
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_control_beside_the_longest_session_is_inside_the_window() {
    synced(|| {
        gtk4::init().expect("GTK display is available");
        if !libadwaita_or_unrun("every_control_beside_the_longest_session_is_inside_the_window") {
            return;
        }
        let looks: [(&str, Rc<dyn GtkLook>); 2] =
            [("gtk", Rc::new(PlainLook)), ("adwaita", adwaita_look())];
        let narrow = i32::try_from(WindowSpec::PREFERENCES.narrow_width()).expect("narrow width");
        for (style, look) in looks {
            for locale in ["en", "de", "ru"] {
                for width in [1120, 430, narrow] {
                    for selected in 0..7 {
                        let preview = tessera_pro_preview::for_capture_page("window-sessions");
                        let reference = preview.reference;
                        let open = OpenPreferences::builder(Rc::clone(&look))
                            .id(&format!("session-row.{style}.{locale}.w{width}"))
                            .locale(locale)
                            .sections(preview.sections)
                            .model(reference)
                            .model(|model| {
                                let state = WindowSessionsPaneModel {
                                    sessions: vec![WindowSessionRow {
                                        name: NAME.to_owned(),
                                        entries: 12,
                                        saved_at: "12/12 09:14".to_owned(),
                                    }],
                                    shortcuts: [(
                                        NAME.to_owned(),
                                        "<Super><Control><Alt><Shift>F12".to_owned(),
                                    )]
                                    .into(),
                                    refused: vec![NAME.to_owned()],
                                    windows: vec![(1, "Editor".to_owned())],
                                    ..WindowSessionsPaneModel::default()
                                };
                                set_page_state(model, window_sessions::SECTION, &state);
                            })
                            .size(width, 900)
                            .open();
                        assert!(show_section(&open.window, window_sessions::SECTION));
                        settle_page_layout();
                        let localizer = tessera_i18n::Localizer::with_locale(locale);
                        if selected == 6 {
                            let switches: Vec<gtk4::Switch> =
                                widgets_under(open.window.upcast_ref())
                                    .into_iter()
                                    .filter_map(|widget| widget.downcast::<gtk4::Switch>().ok())
                                    .filter(|switch| {
                                        is_shown(switch.upcast_ref())
                                            && switch
                                                .ancestor(gtk4::ScrolledWindow::static_type())
                                                .is_some()
                                    })
                                    .collect();
                            assert!(
                                !switches.is_empty(),
                                "{style} {locale} {width}: no switch on the page"
                            );
                            for switch in &switches {
                                if let Some(scroller) = switch
                                    .ancestor(gtk4::ScrolledWindow::static_type())
                                    .and_downcast::<gtk4::ScrolledWindow>()
                                {
                                    let rect = switch
                                        .compute_bounds(&scroller)
                                        .expect("switch in scroller");
                                    let adjustment = scroller.vadjustment();
                                    adjustment.set_value(
                                        adjustment.value() + f64::from(rect.y())
                                            - f64::from(scroller.height()) / 2.0,
                                    );
                                    settle_page_layout();
                                }
                                assert!(
                                    switch.is_sensitive(),
                                    "{style} {locale} {width}: switch is not sensitive"
                                );
                                assert_inside(switch, &open.window, width);
                                let bounds =
                                    switch.compute_bounds(&open.window).expect("switch bounds");
                                let hit = open
                                    .window
                                    .pick(
                                        f64::from(bounds.x() + bounds.width() / 2.0),
                                        f64::from(bounds.y() + bounds.height() / 2.0),
                                        gtk4::PickFlags::DEFAULT,
                                    )
                                    .expect("a widget under the centre of the switch");
                                assert!(
                                    hit == *switch.upcast_ref::<gtk4::Widget>()
                                        || switch.is_ancestor(&hit)
                                        || hit.is_ancestor(switch),
                                    "{style} {locale} {width}: {} covers the switch {} at {bounds:?}",
                                    hit.type_().name(),
                                    switch.widget_name()
                                );
                            }
                            let switch = find_named(open.window.upcast_ref(), "launch")
                                .and_downcast::<gtk4::Switch>()
                                .expect("the launch missing applications switch");
                            switch.grab_focus();
                            settle();
                            let before = switch.is_active();
                            press_keys(&open.window, &["space"]);
                            assert!(
                                open.changes.borrow().contains(
                                    &tessera_ui::PreferencesChange::SetWindowSessionsLaunch(
                                        !before
                                    )
                                ),
                                "{style} {locale} {width}: the keyboard did not reach the page"
                            );
                            continue;
                        }
                        let messages = [
                            tessera_pro::i18n::ids::UI_WORKING_OPEN,
                            tessera_pro::i18n::ids::UI_WORKING_CHANGE,
                            tessera_pro::i18n::ids::UI_WORKING_REMOVE,
                            tessera_i18n::ids::UI_WINDOW_SESSIONS_RENAME,
                            tessera_i18n::ids::UI_WINDOW_SESSIONS_DELETE,
                            tessera_pro::i18n::ids::UI_WORKING_CHOOSE,
                        ];
                        let buttons: Vec<gtk4::Button> = messages
                            .into_iter()
                            .map(|message| {
                                let label = localizer.text(message.as_str());
                                widgets_under(open.window.upcast_ref())
                                    .into_iter()
                                    .find_map(|widget| {
                                        widget.downcast::<gtk4::Button>().ok().filter(|button| {
                                            is_shown(button.upcast_ref())
                                                && button_label(button).as_deref()
                                                    == Some(label.as_str())
                                        })
                                    })
                                    .unwrap_or_else(|| {
                                        panic!("{style} {locale} {width}: missing {label}")
                                    })
                            })
                            .collect();
                        let button = &buttons[selected];
                        if let Some(scroller) = button
                            .ancestor(gtk4::ScrolledWindow::static_type())
                            .and_downcast::<gtk4::ScrolledWindow>()
                        {
                            let rect = button
                                .compute_bounds(&scroller)
                                .expect("button in scroller");
                            let adjustment = scroller.vadjustment();
                            adjustment.set_value(
                                adjustment.value() + f64::from(rect.y())
                                    - f64::from(scroller.height()) / 2.0,
                            );
                            settle_page_layout();
                        }
                        assert_inside(button, &open.window, width);
                        let pressed = Rc::new(Cell::new(false));
                        let observed = Rc::clone(&pressed);
                        button.connect_clicked(move |_| observed.set(true));
                        click_widget(&open.window, button);
                        assert!(
                            pressed.get(),
                            "{style} {locale} {width}: press did not reach the button"
                        );
                    }
                }
            }
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn slider_row_wraps_below_its_title_in_a_narrow_wide_window() {
    synced(|| {
        gtk4::init().expect("GTK display is available");
        if !libadwaita_or_unrun("slider_row_wraps_below_its_title_in_a_narrow_wide_window") {
            return;
        }
        let looks: [(&str, Rc<dyn GtkLook>); 2] =
            [("gtk", Rc::new(PlainLook)), ("adwaita", adwaita_look())];
        for (style, look) in looks {
            let open = OpenPreferences::builder(look)
                .id(&format!("slider-wrap.{style}"))
                .model(|model| {
                    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
                })
                .size(700, 900)
                .open();
            assert!(show_section(
                &open.window,
                tessera_ui::preferences::navigation::SectionId::Application
            ));
            settle();
            let root = open.window.upcast_ref::<gtk4::Widget>();
            let slider =
                find_named(root, "application.hud-duration-slider").expect("duration slider");
            let title = find_widget(root, &|widget| {
                widget
                    .downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.text() == "Display duration")
            })
            .expect("duration title");
            let slider = slider
                .compute_bounds(&open.window)
                .expect("slider position");
            let title = title.compute_bounds(&open.window).expect("title position");
            assert!(
                slider.y() >= title.y() + title.height(),
                "{style}: slider must wrap below its title at 700 px"
            );
        }
    });
}
