// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window accepts the smallest width, 400 px, in every shipped
//! locale and both looks: at that width a compact "Sections" drop-down takes the
//! place of the sidebar, and nothing of the chrome asks for more room than the window manager's
//! shadow leaves.
//!
//! Run under the virtual display: the `x11` live session runs `cargo test -p tessera-ui-adwaita
//! --test preferences_narrow_minimum`.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::SectionId;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui_gtk_toolkit::preferences::hold_width;
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support::{accessible_label_is, en, en_localizer, find_widget, looks, settle_until};

/// The narrowest width the window must fit in every locale.
const NARROW_MINIMUM: i32 = WindowSpec::PREFERENCES.narrow_width() as i32;
// `GtkWindow::measure` of a client-decorated window already holds its shadow (2 x 5 px here:
// the page asks 386, the window 396), so the minimum measured is compared as it is.

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_window_is_no_wider_than_the_narrow_minimum_in_every_locale_and_look() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.preferences_narrow_minimum");
        let mut failures = Vec::new();
        for (style, look) in looks() {
            for locale in tessera_i18n::shipped_locales() {
                let mut model = PreferencesModel::from_config(
                    Settings::default(),
                    &Localizer::with_locale(locale),
                );
                model.active_tab = tessera_ui::SectionId::Application;
                let window = present_preferences(&app, look.as_ref(), &model, Rc::new(|_| {}));
                window.set_default_size(NARROW_MINIMUM, 900);
                hold_width(&window, NARROW_MINIMUM);
                window.present();
                settle_until("the window to be mapped", || {
                    window.is_mapped() && window.width() > 0
                });
                // The wide form's minimum must not size the window before the compact form applies.
                support::settle_for(60, std::time::Duration::from_millis(10));
                let opened = window.width();
                if opened > NARROW_MINIMUM {
                    failures.push(format!(
                        "{style} {locale}: opened {opened} px wide, above {NARROW_MINIMUM} px"
                    ));
                }
                // The chrome's own floor is lifted, so the minimum measured is what the
                // header, the search bar, the page and the footer ask for.
                window.set_size_request(-1, -1);
                let (minimum, _, _, _) = window.measure(gtk4::Orientation::Horizontal, -1);
                if minimum > NARROW_MINIMUM {
                    failures.push(format!(
                        "{style} {locale}: needs {minimum} px (shadow included), above {NARROW_MINIMUM} px"
                    ));
                }
                window.destroy();
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_400_px_window_swaps_the_sidebar_for_a_section_drop_down_that_opens_sections() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.preferences_narrow_selector");
        for (style, look) in looks() {
            let mut model = PreferencesModel::from_config(Settings::default(), &en_localizer());
            model.active_tab = tessera_ui::SectionId::Application;
            let window = present_preferences(&app, look.as_ref(), &model, Rc::new(|_| {}));
            window.set_default_size(NARROW_MINIMUM, 900);
            hold_width(&window, NARROW_MINIMUM);
            window.present();
            settle_until("the window to be mapped", || {
                window.is_mapped() && window.width() > 0
            });
            let root: gtk4::Widget = window.clone().upcast();
            // The drop-down holds a stack of its own: the sections' is the one with their pages.
            let stack = find_widget(&root, &|widget| {
                widget
                    .downcast_ref::<gtk4::Stack>()
                    .is_some_and(|stack| stack.pages().n_items() == SectionId::all().len() as u32)
            })
            .and_downcast::<gtk4::Stack>()
            .expect("the sections stack");
            // Both looks name their drop-down after the sections list; the plain chrome puts it
            // in the tree once the window is narrow, the libadwaita one reveals its own.
            let label = en("ui-nav-sections-label");
            let find_selector = || {
                find_widget(&root, &|widget| {
                    widget.is::<gtk4::DropDown>()
                        && widget.is_mapped()
                        && accessible_label_is(widget, &label)
                })
                .and_downcast::<gtk4::DropDown>()
            };
            settle_until("the compact selector to show", || find_selector().is_some());
            let selector = find_selector().expect("the compact selector");
            let sections = selector.model().expect("the selector lists sections");
            let offered = SectionId::all()
                .iter()
                .copied()
                .filter(|section| section.offered(&model))
                .count();
            assert_eq!(
                sections.n_items(),
                offered as u32,
                "{style}: one choice per offered section"
            );
            let before = stack.visible_child_name();
            let other = (selector.selected() + 1) % sections.n_items();
            selector.set_selected(other);
            settle_until("the chosen section to open", || {
                stack.visible_child_name() != before
            });
            window.destroy();
        }
    });
}
