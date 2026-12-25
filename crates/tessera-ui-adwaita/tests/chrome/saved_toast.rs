// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices that float over the preferences window, once per compiled look: "Saved." after
//! each saved edit, and the sample notice after the test button, worded for the channel in use.
//! The notice takes no focus. Plain GTK draws its own pill over the sections; libadwaita floats
//! an `AdwToast` unless the band already speaks the failure.
//!
//! These live tests need a private display.

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use crate::support::{
    OpenPreferences, WriteLog, each_look, en, find_named, find_widget, open_with_services, settle,
    wait_until,
};
use gtk4::prelude::*;
use tessera_settings::NotificationStyle;
use tessera_ui::preferences::PreferenceTab;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

fn open(id: &str, look: &Rc<dyn GtkLook>, style: NotificationStyle) -> OpenPreferences {
    OpenPreferences::builder(Rc::clone(look))
        .id(&format!("savedToast.{id}"))
        .model(move |model| {
            model.general.notification_style = style;
            model.active_tab = PreferenceTab::Application;
        })
        .open()
}

/// Whether a label that says `text` is on screen: in the pill, or in the `AdwToast`.
fn says(window: &gtk4::ApplicationWindow, text: &str) -> bool {
    find_widget(&window.clone().upcast(), &|widget| {
        widget
            .downcast_ref::<gtk4::Label>()
            .is_some_and(|label| label.text() == text && label.is_mapped())
    })
    .is_some()
}

/// The contrast of the notice `text`, normal and with high contrast; what is too low goes to
/// `faults`, so one run measures every look and scheme.
fn check_contrast(
    faults: &Mutex<Vec<String>>,
    style: &str,
    dark: bool,
    window: &gtk4::ApplicationWindow,
    text: &str,
) {
    crate::support::settle_layout();
    let label = find_widget(window.upcast_ref(), &|widget| {
        widget
            .downcast_ref::<gtk4::Label>()
            .is_some_and(|l| l.is_mapped() && l.text() == text)
    })
    .expect("visible notice")
    .downcast::<gtk4::Label>()
    .unwrap();
    use tessera_ui_gtk_toolkit::preferences::style::set_provider_high_contrast;
    use tessera_ui_linux_test_support::gtk::badge_contrast::painted_pill_colors;

    let normal = painted_pill_colors(window.upcast_ref(), &label);
    set_provider_high_contrast(true);
    crate::support::settle_layout();
    let strong = painted_pill_colors(window.upcast_ref(), &label);
    set_provider_high_contrast(false);
    if normal.ratio() >= 4.5 && strong.ratio() >= 4.5 {
        return;
    }
    faults.lock().unwrap().push(format!(
        "{style} dark={dark} {text}: {:.2}:1 {normal:?}, high contrast {:.2}:1 {strong:?}, label to window: {:?}",
        normal.ratio(),
        strong.ratio(),
        std::iter::successors(
            Some(label.clone().upcast::<gtk4::Widget>()),
            WidgetExt::parent
        )
        .map(|w| (
            w.css_name(),
            w.css_classes(),
            tessera_ui_gtk_toolkit::platform::rgba_bytes(&w.color())
        ))
        .collect::<Vec<_>>()
    ));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_saved_edit_floats_saved_without_taking_the_focus() {
    let faults = Arc::new(Mutex::new(Vec::new()));
    let found = Arc::clone(&faults);
    each_look(move |style, look| {
        for dark in [false, true] {
            let open = open(&format!("saved.{style}"), look, NotificationStyle::Hud);
            let (window, changes) = (open.window.clone(), Rc::clone(&open.changes));
            crate::appearance::force_scheme(&window, dark);
            let tray = find_named(&window.clone().upcast(), ControlId::ShowTrayIcon.id())
                .unwrap_or_else(|| panic!("{style}: no tray switch"));
            let saved = en("ui-feedback-retry-saved");
            assert!(!says(&window, &saved), "{style}: no notice before an edit");

            let mark = crate::support::warnings::mark();
            tray.grab_focus();
            settle();
            let focus = gtk4::prelude::RootExt::focus(&window);
            tray.set_property("active", !tray.property::<bool>("active"));
            assert!(
                wait_until(|| !changes.borrow().is_empty()),
                "{style}: the edit is reported"
            );
            assert!(
                wait_until(|| says(&window, &saved)),
                "{style}: \"Saved.\" floats after the save"
            );
            assert_eq!(
                gtk4::prelude::RootExt::focus(&window),
                focus,
                "{style}: the notice leaves the focus where it was"
            );
            check_contrast(&found, style, dark, &window, &en("ui-feedback-retry-saved"));
            let criticals = crate::support::warnings::since_matching(mark, |level| {
                level == gtk4::glib::LogLevel::Critical
            });
            assert!(
                criticals.is_empty(),
                "{style}: the notice logged {criticals:#?}"
            );
            window.destroy();
        }
    });
    let faults = faults.lock().unwrap();
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_test_notice_says_what_it_did_on_the_channel_in_use_and_not_saved() {
    each_look(|style, look| {
        for (channel, id) in [
            (NotificationStyle::Hud, "ui-test-notification-shown"),
            (NotificationStyle::System, "ui-test-notification-sent"),
        ] {
            let open = open(&format!("test.{style}.{id}"), look, channel);
            let (window, changes) = (&open.window, &open.changes);
            // The named widget is the libadwaita row (the plain GTK look names the button
            // itself); the row holds its button as the widget it activates.
            let named = find_named(&window.clone().upcast(), ControlId::TestNotification.id())
                .unwrap_or_else(|| panic!("{style}: no test notice control"));
            let button = named
                .clone()
                .downcast::<gtk4::Button>()
                .ok()
                .or_else(|| {
                    named
                        .property::<Option<gtk4::Widget>>("activatable-widget")?
                        .downcast::<gtk4::Button>()
                        .ok()
                })
                .unwrap_or_else(|| panic!("{style}: no test notice button"));
            button.emit_clicked();
            assert!(
                wait_until(|| !changes.borrow().is_empty()),
                "{style}: the press is reported"
            );
            assert!(
                wait_until(|| says(window, &en(id))),
                "{style}/{channel:?}: the notice says {id}"
            );
            assert!(
                !says(window, &en("ui-feedback-retry-saved")),
                "{style}/{channel:?}: a test notice saves nothing"
            );
            window.destroy();
        }
    });
}

/// A mapped label can still lie behind the split view's clip. Check the entire pill,
/// including any action, against each clipping ancestor in window coordinates.
fn assert_unclipped(window: &gtk4::ApplicationWindow, text: &str, case: &str) {
    crate::support::settle_layout();
    let label = find_widget(window.upcast_ref(), &|w| {
        w.downcast_ref::<gtk4::Label>()
            .is_some_and(|l| l.is_mapped() && l.text() == text)
    })
    .expect("mapped notice text");
    let notice = std::iter::successors(label.parent(), WidgetExt::parent)
        .find(|w| w.has_css_class(tessera_ui_tables::gtk::TOAST_CLASS) || w.css_name() == "toast")
        .expect("the label belongs to a notice");
    let bounds = notice.compute_bounds(window).expect("notice in the window");
    assert!(bounds.width() > 0.0 && bounds.height() > 0.0, "{case}");
    let mut child = notice.clone();
    while let Some(parent) = child.parent() {
        let clips_child = parent
            .downcast_ref::<gtk4::Overlay>()
            .is_some_and(|overlay| {
                overlay.child().as_ref() != Some(&child) && overlay.is_clip_overlay(&child)
            });
        if parent.is::<gtk4::Window>() || parent.overflow() == gtk4::Overflow::Hidden || clips_child
        {
            let clip = parent
                .compute_bounds(window)
                .expect("ancestor in the window");
            assert!(
                clip.contains_rect(&bounds),
                "{case}: {} {clip:?} clips {bounds:?}",
                parent.type_().name()
            );
        }
        child = parent;
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn save_notices_fit_every_clipping_ancestor() {
    use tessera_ui::toolkit::layout::WindowSpec;
    let spec = WindowSpec::PREFERENCES;
    each_look(move |style, look| {
        for locale in ["en", "fr"] {
            let catalog = tessera_i18n::Localizer::with_locale(locale);
            for width in [spec.width(), spec.compact_width() + 1, spec.narrow_width()] {
                for failed in [false, true] {
                    let case = format!("{style}.{locale}.w{width}.failed{failed}");
                    let writes = WriteLog::default();
                    writes.unwritable.set(failed);
                    let mut model = tessera_ui::PreferencesModel::from_config(
                        tessera_settings::Settings::default(),
                        &catalog,
                    );
                    model.active_tab = PreferenceTab::Application;
                    let (_app, window) = open_with_services(
                        &format!("app.tesseratiling.test.toastBounds.{case}"),
                        look.as_ref(),
                        &writes.services(move || model.clone()),
                    );
                    let width = width as i32;
                    crate::set_content_size(&window, width, 800);
                    tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
                    assert!(wait_until(|| window.width() == width), "{case}: width");
                    let tray =
                        find_named(window.upcast_ref(), ControlId::ShowTrayIcon.id()).unwrap();
                    tray.set_property("active", !tray.property::<bool>("active"));
                    let text = catalog.text(if failed {
                        "ui-feedback-not-saved-toast"
                    } else {
                        "ui-feedback-retry-saved"
                    });
                    assert!(wait_until(|| says(&window, &text)), "{case}: {text}");
                    assert_unclipped(&window, &text, &case);
                    window.destroy();
                }
            }
        }
    });
}

/// A write that fails floats the notice that the edit stays on screen but is not written, as
/// the banner first shows it; the refused write floats no "Saved.". The notice and the band can
/// be read.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_write_that_failed_floats_the_not_saved_notice() {
    let faults = Arc::new(Mutex::new(Vec::new()));
    let found = Arc::clone(&faults);
    each_look(move |style, look| {
        for dark in [false, true] {
            let writes = WriteLog::default();
            writes.unwritable.set(true);
            let mut model = tessera_ui::PreferencesModel::from_config(
                tessera_settings::Settings::default(),
                &crate::support::en_localizer(),
            );
            model.active_tab = PreferenceTab::Application;
            let (_app, window) = open_with_services(
                &format!("app.tesseratiling.test.savedToast.failed.{style}"),
                &**look,
                &writes.services(move || model.clone()),
            );
            crate::appearance::force_scheme(&window, dark);
            let tray = find_named(&window.clone().upcast(), ControlId::ShowTrayIcon.id())
                .unwrap_or_else(|| panic!("{style}: no tray switch"));
            tray.set_property("active", !tray.property::<bool>("active"));
            assert!(
                wait_until(|| says(&window, &en("ui-feedback-not-saved-toast"))),
                "{style}: the failed write floats the notice"
            );
            assert!(
                !says(&window, &en("ui-feedback-retry-saved")),
                "{style}: a write that failed is not \"Saved.\""
            );
            // The notice, then the title (the cause that `WriteLog` gives) and the line of the band.
            for text in [
                en("ui-feedback-not-saved-toast"),
                "could not save".to_owned(),
                en("ui-feedback-not-saved-detail-hint"),
            ] {
                check_contrast(&found, style, dark, &window, &text);
            }
            window.destroy();
        }
    });
    let faults = faults.lock().unwrap();
    assert!(faults.is_empty(), "{faults:#?}");
}

/// Exercise the bubble handler even when GTK leaves Ctrl+Z unhandled in an empty entry.
fn ctrl_z(window: &gtk4::ApplicationWindow) -> bool {
    let controllers = window.observe_controllers();
    (0..controllers.n_items())
        .filter_map(|i| {
            controllers
                .item(i)?
                .downcast::<gtk4::EventControllerKey>()
                .ok()
        })
        .any(|keys| {
            keys.emit_by_name::<bool>(
                "key-pressed",
                &[
                    &gtk4::gdk::Key::z,
                    &0u32,
                    &gtk4::gdk::ModifierType::CONTROL_MASK,
                ],
            )
        })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn undo_leaves_search_alone_and_restores_the_tray_switch() {
    each_look(|style, look| {
        use tessera_ui::{PreferencesChange::SetHideMenuBarIcon, PreferencesModel};
        let log = WriteLog::default();
        let changes = log.changes.clone();
        let services = log.services(move || {
            let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
            model.active_tab = PreferenceTab::Application;
            model.general.hide_menu_bar_icon =
                matches!(changes.borrow().last(), Some(SetHideMenuBarIcon(true)));
            model
        });
        let (_app, window) = open_with_services(
            &format!("app.tesseratiling.test.undo.{style}"),
            look.as_ref(),
            &services,
        );
        let tray = find_named(window.upcast_ref(), ControlId::ShowTrayIcon.id()).unwrap();
        tray.set_property("active", false);
        assert!(wait_until(|| !log.changes.borrow().is_empty()));
        let search = || {
            find_widget(window.upcast_ref(), &|w| {
                w.is_mapped() && w.is::<gtk4::Text>()
            })
        };
        assert!(
            wait_until(|| search().is_some()),
            "{style}: no search field on the screen, window {} px wide",
            window.width()
        );
        let field = search().unwrap().downcast::<gtk4::Text>().unwrap();
        for text in ["", "tray"] {
            field.set_text(text);
            assert!(field.grab_focus());
            settle();
            assert!(!ctrl_z(&window));
            assert_eq!(log.changes.borrow().len(), 1);
        }
        field.set_text("");
        settle();
        assert!(tray.grab_focus());
        assert!(ctrl_z(&window));
        assert!(wait_until(|| log.changes.borrow().len() == 2));
        assert_eq!(
            *log.changes.borrow(),
            [SetHideMenuBarIcon(true), SetHideMenuBarIcon(false)]
        );
        window.destroy();
    });
}

/// The widget a click at `(x, y)` of `window` reaches.
fn under_the_pointer(window: &gtk4::ApplicationWindow, x: f32, y: f32) -> Option<gtk4::Widget> {
    window.pick(f64::from(x), f64::from(y), gtk4::PickFlags::DEFAULT)
}

/// Whether a click on the centre of `widget` reaches it and nothing that lies over it.
fn takes_the_pointer(window: &gtk4::ApplicationWindow, widget: &gtk4::Widget) -> bool {
    widget.compute_bounds(window).is_some_and(|bounds| {
        let centre = bounds.center();
        under_the_pointer(window, centre.x(), centre.y())
            .is_some_and(|hit| &hit == widget || hit.is_ancestor(widget))
    })
}

/// The points of a grid over `page` where a click does not reach the page.
fn covered(window: &gtk4::ApplicationWindow, page: &gtk4::Widget) -> Vec<gtk4::graphene::Point> {
    let bounds = page.compute_bounds(window).expect("the page is laid out");
    (1..20)
        .flat_map(|column| (1..20).map(move |row| (column as f32 / 20.0, row as f32 / 20.0)))
        .map(|(across, down)| {
            gtk4::graphene::Point::new(
                bounds.x() + bounds.width() * across,
                bounds.y() + bounds.height() * down,
            )
        })
        .filter(|point| {
            under_the_pointer(window, point.x(), point.y())
                .is_none_or(|hit| &hit != page && !hit.is_ancestor(page))
        })
        .collect()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn only_a_notice_on_screen_covers_the_page() {
    each_look(|style, look| {
        use tessera_ui::{PreferencesChange::SetHideMenuBarIcon, PreferencesModel};
        let log = WriteLog::default();
        let changes = log.changes.clone();
        let services = log.services(move || {
            let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
            model.active_tab = PreferenceTab::Application;
            model.general.hide_menu_bar_icon =
                matches!(changes.borrow().last(), Some(SetHideMenuBarIcon(true)));
            model
        });
        let (_app, window) = open_with_services(
            &format!("app.tesseratiling.test.pointer.{style}"),
            look.as_ref(),
            &services,
        );
        let tray = find_named(window.upcast_ref(), ControlId::ShowTrayIcon.id()).unwrap();
        // The focus scrolls the switch into view.
        tray.grab_focus();
        assert!(
            wait_until(|| takes_the_pointer(&window, &tray)),
            "{style}: something lies over the switch"
        );
        // The outermost scrolled window holds the whole page, and the notices float over it.
        let page = std::iter::successors(tray.parent(), WidgetExt::parent)
            .filter(|widget| widget.is::<gtk4::ScrolledWindow>())
            .last()
            .expect("the page scrolls");
        let bare = covered(&window, &page);
        assert!(
            bare.is_empty(),
            "{style}: no notice, but covered at {bare:?}"
        );

        tray.set_property("active", false);
        let label = en("ui-toast-undo");
        let undo = || {
            find_widget(window.upcast_ref(), &|widget| {
                widget.is_mapped()
                    && widget
                        .downcast_ref::<gtk4::Button>()
                        .is_some_and(|button| button.label().as_deref() == Some(label.as_str()))
            })
        };
        assert!(
            wait_until(|| undo().is_some_and(|button| takes_the_pointer(&window, &button))),
            "{style}: the Undo button does not take the pointer"
        );
        let notice = std::iter::successors(undo(), WidgetExt::parent)
            .find(|widget| {
                widget.has_css_class(tessera_ui_tables::gtk::TOAST_CLASS)
                    || widget.css_name() == "toast"
            })
            .expect("the Undo button is in the notice")
            .compute_bounds(&window)
            .expect("the notice is laid out");
        let beside: Vec<_> = covered(&window, &page)
            .into_iter()
            .filter(|point| !notice.contains_point(point))
            .collect();
        assert!(
            beside.is_empty(),
            "{style}: the notice at {notice:?} also covers {beside:?}"
        );
        window.destroy();
    });
}
