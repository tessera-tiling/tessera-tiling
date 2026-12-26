// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use support::{find_stack, sidebar, sidebar_rows, wait_until};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;

/// A page switch shows the new page from its top, and the content is as tall as that page alone:
/// the offset of a long page scrolled to its end does not carry over, and a short page is not
/// padded to the height of the tallest one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_page_switch_starts_at_the_top_and_takes_the_height_of_the_shown_page() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.page_switch_scroll");
        let mut model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        let window = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
        window.present();
        assert!(wait_until(|| window.is_visible()));
        // Shorter than the Shortcuts page on any screen, so that page scrolls.
        window.set_default_size(window.default_width(), 420);
        support::settle_layout();

        let root = window.clone().upcast::<gtk4::Widget>();
        let stack = find_stack(&root).expect("the preferences window holds a stack");
        let scroller = stack
            .ancestor(gtk4::ScrolledWindow::static_type())
            .and_downcast::<gtk4::ScrolledWindow>()
            .expect("the page stack scrolls inside a scrolled window");
        let offered: Vec<SectionId> = SectionId::all()
            .iter()
            .copied()
            .filter(|section| section.offered(&model))
            .collect();
        let rows = sidebar_rows(&sidebar(&root));
        let row = |section: SectionId| {
            let index = offered
                .iter()
                .position(|offered| *offered == section)
                .expect("the section is offered");
            rows[index].clone()
        };
        let open = |section: SectionId| {
            row(section).emit_activate();
            assert!(wait_until(|| stack.visible_child_name().as_deref()
                == Some(section.id())
                && !stack.is_transition_running()));
            support::settle_layout();
        };

        open(SectionId::Shortcuts);
        let adjustment = scroller.vadjustment();
        adjustment.set_value(adjustment.upper() - adjustment.page_size());
        support::settle_layout();
        assert!(
            adjustment.value() > adjustment.lower(),
            "the Shortcuts page is taller than the window and scrolls down"
        );

        open(SectionId::Rules);
        assert_eq!(
            adjustment.value(),
            adjustment.lower(),
            "the Rules page opens at its top"
        );
        let shown = stack.visible_child().expect("the stack shows a page");
        let width = stack.width();
        let (_, page_height, _, _) = shown.measure(gtk4::Orientation::Vertical, width);
        let (_, stack_height, _, _) = stack.measure(gtk4::Orientation::Vertical, width);
        assert_eq!(
            stack_height, page_height,
            "the page stack asks for the height of the Rules page, not of the tallest page"
        );

        window.destroy();
        for window in app.windows() {
            window.destroy();
        }
        support::settle_layout();
    });
}
