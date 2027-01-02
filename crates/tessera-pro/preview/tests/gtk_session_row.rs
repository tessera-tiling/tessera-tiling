// SPDX-License-Identifier: Elastic-2.0
#![cfg(target_os = "linux")]
//! The Window sessions page with the longest row a session can have, in both GTK looks.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_pro::preferences::window_sessions;
use tessera_pro::preferences::window_sessions_pane::{WindowSessionRow, WindowSessionsPaneModel};
use tessera_ui::PreferencesChange;
use tessera_ui::extension::set_page_state;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook, hold_width, show_section};
use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
use tessera_ui_linux_test_support::gtk::{
    OpenPreferences, button_label, click_widget, find_named, is_shown, settle_page_layout, synced,
    wait_until, widgets_under,
};

const NAME: &str = "Quarterly planning with the finance team";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Restore,
    Change,
    Remove,
    Rename,
    Delete,
    Choose,
    Launch,
    Cancel,
}

const PRESSES: [Press; 8] = [
    Press::Restore,
    Press::Change,
    Press::Remove,
    Press::Rename,
    Press::Delete,
    Press::Choose,
    Press::Launch,
    Press::Cancel,
];

/// The shown buttons with the label `label`.
fn buttons(open: &OpenPreferences, label: &str) -> Vec<gtk4::Button> {
    widgets_under(open.window.upcast_ref())
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Button>().ok())
        .filter(|button| {
            is_shown(button.upcast_ref()) && button_label(button).as_deref() == Some(label)
        })
        .collect()
}

fn label(open: &OpenPreferences, text: &str) -> gtk4::Widget {
    widgets_under(open.window.upcast_ref())
        .into_iter()
        .find(|widget| {
            is_shown(widget)
                && widget
                    .downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.text() == text)
        })
        .unwrap_or_else(|| panic!("missing the text {text}"))
}

/// The column that holds the session's name: the outermost ancestor of the name that does not
/// hold the row's Restore button.
fn name_column(name: &gtk4::Widget, restore: &gtk4::Button) -> gtk4::Widget {
    let mut column = name.clone();
    while let Some(parent) = column.parent() {
        if restore.is_ancestor(&parent) {
            return column;
        }
        column = parent;
    }
    panic!("the name and Restore share no row");
}

/// The window keeps the width asked of it, and every text and control of the page is whole
/// inside it.
fn assert_page_fits(open: &OpenPreferences, width: i32, context: &str) {
    let page = find_named(open.window.upcast_ref(), "launch")
        .and_then(|launch| launch.ancestor(gtk4::ScrolledWindow::static_type()))
        .expect("the page's scroller");
    assert_whole(open, &page, width, context);
}

/// The window keeps the width asked of it, and every text and control under `root` is whole
/// inside it.
fn assert_whole(open: &OpenPreferences, root: &gtk4::Widget, width: i32, context: &str) {
    settle_page_layout();
    assert!(
        open.window.width() <= width,
        "{context}: the window grew to {}",
        open.window.width()
    );
    for widget in widgets_under(root) {
        let text = widget.downcast_ref::<gtk4::Label>();
        if !is_shown(&widget)
            || !(text.is_some()
                || widget.is::<gtk4::Button>()
                || widget.is::<gtk4::Switch>()
                || widget.is::<gtk4::Entry>())
        {
            continue;
        }
        let what = text.map_or_else(|| widget.widget_name(), gtk4::Label::text);
        let bounds = widget
            .compute_bounds(&open.window)
            .expect("widget in window");
        assert!(
            bounds.x() >= 0.0 && bounds.x() + bounds.width() <= width as f32,
            "{context}: {what} outside the window: {bounds:?}"
        );
        assert!(
            !text.is_some_and(|label| label.layout().is_ellipsized()),
            "{context}: {what} is cut"
        );
    }
}

/// Whether the row's buttons stand under its name column.
fn buttons_under_name(open: &OpenPreferences, restore: &str) -> bool {
    let restore = buttons(open, restore).remove(0);
    let column = name_column(&label(open, NAME), &restore);
    let button = restore.compute_bounds(&open.window).expect("button");
    let column = column.compute_bounds(&open.window).expect("name column");
    button.y() >= column.y() + column.height()
}

/// Scrolls the page until `control` is in its middle, and presses it with the pointer.
fn press(open: &OpenPreferences, control: &impl IsA<gtk4::Widget>) {
    let scroller = control
        .ancestor(gtk4::ScrolledWindow::static_type())
        .and_downcast::<gtk4::ScrolledWindow>()
        .expect("the page's scroller");
    let rect = control
        .compute_bounds(&scroller)
        .expect("control in scroller");
    let adjustment = scroller.vadjustment();
    adjustment
        .set_value(adjustment.value() + f64::from(rect.y()) - f64::from(scroller.height()) / 2.0);
    settle_page_layout();
    assert!(
        control.is_sensitive(),
        "{} is off",
        control.as_ref().widget_name()
    );
    click_widget(&open.window, control);
}

/// A press on a button reaches it.
fn press_button(open: &OpenPreferences, button: &gtk4::Button, context: &str) {
    let pressed = Rc::new(Cell::new(false));
    let observed = Rc::clone(&pressed);
    button.connect_clicked(move |_| observed.set(true));
    press(open, button);
    assert!(
        pressed.get(),
        "{context}: the press did not reach the button"
    );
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
                    for pressed in PRESSES {
                        let context = format!("{style} {locale} {width} {pressed:?}");
                        let preview = tessera_pro_preview::for_capture_page("window-sessions");
                        let reference = preview.reference;
                        let open = OpenPreferences::builder(Rc::clone(&look))
                            .id(&format!("session-row.{style}.{locale}.w{width}"))
                            .locale(locale)
                            .sections(preview.sections)
                            .model(reference)
                            .model(move |model| {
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
                                    restoring: pressed == Press::Cancel,
                                    ..WindowSessionsPaneModel::default()
                                };
                                set_page_state(model, window_sessions::SECTION, &state);
                            })
                            .size(width, 900)
                            .open();
                        assert!(show_section(&open.window, window_sessions::SECTION));
                        settle_page_layout();
                        let localizer = tessera_i18n::Localizer::with_locale(locale);
                        let core = |id: tessera_i18n::Message| localizer.text(id.as_str());
                        let restore = core(tessera_pro::i18n::ids::UI_WORKING_OPEN);
                        assert_page_fits(&open, width, &context);
                        label(&open, &core(tessera_pro::i18n::ids::UI_WORKING_REFUSED));
                        if width <= 430 {
                            assert!(
                                buttons_under_name(&open, &restore),
                                "{context}: the buttons stand beside the name"
                            );
                        }

                        if pressed == Press::Launch {
                            let launch = find_named(open.window.upcast_ref(), "launch")
                                .and_downcast::<gtk4::Switch>()
                                .expect("the launch missing applications switch");
                            let before = launch.is_active();
                            press(&open, &launch);
                            // A switch reports its new state when its animation ends.
                            assert!(
                                wait_until(|| open.changes.borrow().contains(
                                    &PreferencesChange::SetWindowSessionsLaunch(!before)
                                )),
                                "{context}: the press did not reach the page"
                            );
                            continue;
                        }
                        let message = match pressed {
                            Press::Restore => tessera_pro::i18n::ids::UI_WORKING_OPEN,
                            Press::Change => tessera_pro::i18n::ids::UI_WORKING_CHANGE,
                            Press::Remove => tessera_pro::i18n::ids::UI_WORKING_REMOVE,
                            Press::Rename => tessera_i18n::ids::UI_WINDOW_SESSIONS_RENAME,
                            Press::Delete => tessera_i18n::ids::UI_WINDOW_SESSIONS_DELETE,
                            Press::Choose => tessera_pro::i18n::ids::UI_WORKING_CHOOSE,
                            Press::Cancel | Press::Launch => tessera_i18n::ids::UI_WORKING_CANCEL,
                        };
                        // "Remove" and "Delete" read the same in Russian: the shortcut's
                        // button is in the name column, the session's is not.
                        let shortcut = matches!(pressed, Press::Change | Press::Remove);
                        let column = name_column(&label(&open, NAME), &buttons(&open, &restore)[0]);
                        let button = buttons(&open, &core(message))
                            .into_iter()
                            .find(|button| button.is_ancestor(&column) == shortcut)
                            .unwrap_or_else(|| panic!("{context}: missing the button"));
                        press_button(&open, &button, &context);

                        // What the press opens is whole too.
                        assert_page_fits(&open, width, &context);
                        if pressed == Press::Choose {
                            let pick = find_named(open.window.upcast_ref(), "window-1")
                                .and_downcast::<gtk4::Switch>()
                                .expect("the switch of the open window");
                            let before = pick.is_active();
                            press(&open, &pick);
                            assert!(
                                wait_until(|| pick.is_active() != before),
                                "{context}: the press did not flip the pick"
                            );
                            assert_page_fits(&open, width, &context);
                        }
                    }
                }
            }
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_buttons_leave_the_name_in_a_narrowed_window_and_come_back_in_a_wide_one() {
    synced(|| {
        gtk4::init().expect("GTK display is available");
        let preview = tessera_pro_preview::for_capture_page("window-sessions");
        let reference = preview.reference;
        let open = OpenPreferences::builder(Rc::new(PlainLook))
            .id("session-row.resize")
            .sections(preview.sections)
            .model(reference)
            .model(move |model| {
                let state = WindowSessionsPaneModel {
                    sessions: vec![WindowSessionRow {
                        name: NAME.to_owned(),
                        entries: 12,
                        saved_at: "12/12 09:14".to_owned(),
                    }],
                    ..WindowSessionsPaneModel::default()
                };
                set_page_state(model, window_sessions::SECTION, &state);
            })
            .size(1120, 900)
            .open();
        assert!(show_section(&open.window, window_sessions::SECTION));
        settle_page_layout();
        let restore = tessera_i18n::Localizer::with_locale("en")
            .text(tessera_pro::i18n::ids::UI_WORKING_OPEN.as_str());
        let narrow = i32::try_from(WindowSpec::PREFERENCES.narrow_width()).expect("narrow width");
        for (width, under) in [(1120, false), (narrow, true), (1120, false)] {
            // The window is held at its width, as on a monitor that narrow: hold the new one.
            // Asked again until the window is on screen at the width: under a display with no
            // window manager, a configure of the earlier size can win over one request.
            assert!(
                wait_until(|| {
                    open.window.set_default_size(width, 900);
                    hold_width(&open.window, width);
                    open.window.width() == width
                }),
                "the window is {} px wide, not {width}; its least width is {}",
                open.window.width(),
                open.window.measure(gtk4::Orientation::Horizontal, -1).0
            );
            settle_page_layout();
            // The session's row alone: the page's own header does not follow a resize.
            let row = name_column(&label(&open, NAME), &buttons(&open, &restore)[0])
                .parent()
                .expect("the session's row");
            assert_whole(&open, &row, width, &format!("resized to {width}"));
            assert_eq!(
                buttons_under_name(&open, &restore),
                under,
                "resized to {width}"
            );
        }
    });
}
