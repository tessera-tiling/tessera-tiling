// SPDX-License-Identifier: GPL-3.0-or-later
//! The organization switch in the window header, once per compiled look: it
//! shows whether the session organizes windows, runs the `toggle-tiling`
//! command and is announced as text.
//!
//! It needs a display, never `:0`:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_header -- --test-threads=1`.

use crate::support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::support::{WriteLog, en_localizer, find_named, looks, open_with_services, settle};
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui::{PreferencesChange, PreferencesModel, SectionId};
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_tables::gtk::GnomeHig;

struct Open {
    _app: gtk4::Application,
    window: gtk4::ApplicationWindow,
    changes: Rc<RefCell<Vec<PreferencesChange>>>,
    toggles: Rc<Cell<usize>>,
}

impl Open {
    fn with_tiling(id: &str, look: &Rc<dyn GtkLook>, tiling_enabled: bool) -> Self {
        let toggles = Rc::new(Cell::new(0));
        // What the session reports: the command flips it, so the switch ends where it was put.
        let tiling = Rc::new(Cell::new(tiling_enabled));
        let model = PreferencesModel::from_config(Settings::default(), &en_localizer());
        let writes = WriteLog::default();
        let services = writes.services({
            let tiling = Rc::clone(&tiling);
            move || {
                let mut model = model.clone();
                model.tiling_enabled = tiling.get();
                model
            }
        });
        let (app, window) = open_with_services(
            &format!("app.tesseratiling.test.preferencesHeader.{id}"),
            &**look,
            &services,
        );
        let action = gtk4::gio::SimpleAction::new(tessera_core::actions::ids::TOGGLE_TILING, None);
        action.connect_activate({
            let toggles = Rc::clone(&toggles);
            move |_, _| {
                toggles.set(toggles.get() + 1);
                tiling.set(!tiling.get());
            }
        });
        app.add_action(&action);

        Self {
            _app: app,
            window,
            changes: writes.changes,
            toggles,
        }
    }

    fn switch(&self) -> gtk4::Switch {
        find_named(&self.window.clone().upcast(), ControlId::Tiling.id())
            .expect("the header has the organization switch")
            .downcast()
            .expect("the control is a switch")
    }

    fn state_text(&self) -> String {
        find_named(&self.window.clone().upcast(), "application.tiling-state")
            .expect("the header names the state in text")
            .downcast::<gtk4::Label>()
            .expect("the state is a label")
            .text()
            .to_string()
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_header_switch_shows_the_session_state() {
    crate::support::synced(|| {
        let english = en_localizer();
        for (style, look) in looks() {
            let off = Open::with_tiling(&format!("off.{style}"), &look, false);
            assert!(!off.switch().is_active(), "{style}: organization is off");
            assert_eq!(off.state_text(), english.text("ui-header-tiling-off"));

            let on = Open::with_tiling(&format!("on.{style}"), &look, true);
            assert!(on.switch().is_active(), "{style}: organization is on");
            assert_eq!(on.state_text(), english.text("ui-header-tiling-on"));
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_header_switch_toggles_organization() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::with_tiling(&format!("toggle.{style}"), &look, false);
            open.switch().set_active(true);
            settle();
            assert_eq!(open.toggles.get(), 1, "{style}: one toggle-tiling command");
            assert!(
                open.changes.borrow().is_empty(),
                "{style}: no preference was written: {:?}",
                open.changes.borrow()
            );
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_state_is_announced_as_text() {
    crate::support::synced(|| {
        let english = en_localizer();
        for (style, look) in looks() {
            let open = Open::with_tiling(&format!("text.{style}"), &look, false);
            assert_eq!(
                open.switch().tooltip_text().as_deref(),
                Some(english.text("ui-header-tiling-switch").as_str()),
                "{style}: the switch is named"
            );
            open.switch().set_active(true);
            settle();
            assert_eq!(
                open.state_text(),
                english.text("ui-header-tiling-on"),
                "{style}: the text follows the state, not a colour"
            );
        }
    })
}

/// No look draws a footer: the window closes from the title bar and with Escape, and a saved
/// edit says so through the toast, so no status bar holds the autosave notice.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_has_no_footer() {
    crate::support::synced(|| {
        let english = en_localizer();
        let notice = english.text("ui-footer-autosave-notice");
        for (style, look) in looks() {
            let open = Open::with_tiling(&format!("footer.{style}"), &look, true);
            let mut footers = 0;
            let mut notices = 0;
            support::walk(open.window.upcast_ref(), &mut |widget| {
                if widget.has_css_class("tessera-statusbar") {
                    footers += 1;
                }
                if widget
                    .downcast_ref::<gtk4::Label>()
                    .is_some_and(|label| label.text() == notice)
                {
                    notices += 1;
                }
            });
            assert_eq!(footers, 0, "{style}: no status bar");
            assert_eq!(notices, 0, "{style}: no autosave notice");
        }
    })
}

/// Holds `open` at the narrow width, the smallest, and waits for the narrow form.
fn go_narrow(style: &str, open: &Open) {
    assert!(
        support::wait_until(|| !WindowSpec::PREFERENCES.is_compact(open.window.width() as u32)),
        "{style}: the window opens wide ({} px)",
        open.window.width()
    );
    tessera_ui_gtk_toolkit::preferences::hold_width(
        &open.window,
        WindowSpec::PREFERENCES.narrow_width() as i32,
    );
    assert!(
        support::wait_until(|| WindowSpec::PREFERENCES.is_compact(open.window.width() as u32)),
        "{style}: the window is narrow ({} px)",
        open.window.width()
    );
    settle();
}

/// Narrow, the text beside the switch gives way to it; wide,
/// it shows.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_state_text_gives_way_to_the_switch_when_narrow() {
    if !crate::support::test_env::require_profile(
        "the_state_text_gives_way_to_the_switch_when_narrow",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = Open::with_tiling(&format!("narrow-text.{style}"), &look, true);
            let state = find_named(&open.window.clone().upcast(), "application.tiling-state")
                .expect("the header names the state in text");
            assert!(state.is_visible(), "{style}: the text shows when wide");

            if crate::wayland() {
                let narrow: Rc<dyn GtkLook> = Rc::new(crate::InitiallySizedLook {
                    inner: Rc::clone(&look),
                    size: (
                        WindowSpec::PREFERENCES.narrow_width() as i32,
                        WindowSpec::PREFERENCES.height() as i32,
                    ),
                });
                let narrow_open =
                    Open::with_tiling(&format!("narrow-text-initial.{style}"), &narrow, true);
                assert!(support::wait_until(
                    || narrow_open.window.width() == WindowSpec::PREFERENCES.narrow_width() as i32
                ));
                let narrow_state = find_named(
                    &narrow_open.window.clone().upcast(),
                    "application.tiling-state",
                )
                .expect("the header names the state in text");
                assert!(
                    support::wait_until(|| !narrow_state.is_visible()),
                    "{style}: the text is gone when narrow"
                );
                assert!(
                    narrow_open.switch().is_visible(),
                    "{style}: the switch stays"
                );
            } else {
                go_narrow(style, &open);
                assert!(!state.is_visible(), "{style}: the text is gone when narrow");
            }
            assert!(open.switch().is_visible(), "{style}: the switch stays");
        }
    })
}

/// The shell tree's page node is the only source of page padding: the content band that holds
/// the stack of pages takes the page space at the sides wide and the compact inset narrow, and the box of each page
/// adds none. A libadwaita page keeps its own clamp.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_narrow_page_takes_the_narrow_padding() {
    if !crate::support::test_env::require_profile(
        "a_narrow_page_takes_the_narrow_padding",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            if style == "adwaita" {
                continue;
            }
            let open = Open::with_tiling(&format!("narrow-padding.{style}"), &look, true);
            let stack = support::find_widget(open.window.upcast_ref(), &|widget| {
                widget
                    .downcast_ref::<gtk4::Stack>()
                    .is_some_and(|stack| stack.pages().n_items() as usize == SectionId::all().len())
            })
            .and_downcast::<gtk4::Stack>()
            .unwrap_or_else(|| panic!("{style}: the window holds the stack of its pages"));
            // The shell's page node realizes as a scrolled box (the content band); the box that
            // holds the stack of pages directly is the page's own, which carries no padding. A
            // page whose column the core caps holds the band in that column (a box laid out by
            // another manager than a box layout) inside the viewport.
            let in_viewport = |widget: &gtk4::Widget| widget.is::<gtk4::Viewport>();
            let band = std::iter::successors(stack.parent(), |widget| widget.parent())
                .find(|widget| {
                    widget.is::<gtk4::Box>()
                        && widget.parent().is_some_and(|parent| {
                            in_viewport(&parent)
                                || (parent.is::<gtk4::Box>()
                                    && parent
                                        .layout_manager()
                                        .is_some_and(|layout| !layout.is::<gtk4::BoxLayout>())
                                    && parent.parent().is_some_and(|up| in_viewport(&up)))
                        })
                })
                .and_downcast::<gtk4::Box>()
                .unwrap_or_else(|| panic!("{style}: the stack sits in the content band"));
            let pages = || -> Vec<(i32, i32)> {
                let mut sides = Vec::new();
                let mut child = stack.first_child();
                while let Some(page) = child {
                    // The look's page box holds the scrolled page the core's page node made; a
                    // box with none is the notice page, which has no padding to read.
                    let scrolled =
                        support::find_widget(&page, &|widget| widget.is::<gtk4::ScrolledWindow>())
                            .and_downcast::<gtk4::ScrolledWindow>();
                    child = page.next_sibling();
                    let Some(scrolled) = scrolled else { continue };
                    let content = scrolled
                        .child()
                        .map(|child| match child.downcast_ref::<gtk4::Viewport>() {
                            Some(viewport) => viewport.child().unwrap_or_else(|| child.clone()),
                            None => child.clone(),
                        })
                        .unwrap_or_else(|| panic!("{style}: a page is a scrolled box"));
                    sides.push((content.margin_start(), content.margin_end()));
                }
                sides
            };
            // The pages are built when first shown: the ones built add none.
            let none = || {
                let built = pages();
                !built.is_empty() && built.iter().all(|sides| *sides == (0, 0))
            };
            let sides = |band: &gtk4::Box| (band.margin_start(), band.margin_end());
            let wide = GnomeHig.spacing(Spacing::Page) as i32;
            assert_eq!(sides(&band), (wide, wide), "{style}: wide band");
            assert!(none(), "{style}: wide pages add none");

            go_narrow(style, &open);
            let narrow = GnomeHig.metric(Measure::CompactInset) as i32;
            assert_eq!(sides(&band), (narrow, narrow), "{style}: narrow band");
            assert!(none(), "{style}: narrow pages add none");
        }
    })
}
