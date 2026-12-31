// SPDX-License-Identifier: GPL-3.0-or-later
//! What a screen reader is given of each control of every page.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::Platform;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_gtk_toolkit::profile::GtkProfile;
use tessera_ui_linux_test_support::gtk::application;
use tessera_ui_linux_test_support::gtk::behavior::{live, read_controls};
use tessera_ui_tables::gtk::GnomeHig;
use tessera_ui_test_support::conformance::assert_reader_conforms;

/// Red when a control gives a reader another name, description or state than the core, or no role.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_reader_is_given_what_the_core_says_of_each_control() {
    const TEST: &str = "a_reader_is_given_what_the_core_says_of_each_control";
    live(TEST, || {
        let app = application("app.tesseratiling.test.gtk_reader");
        let localizer = Localizer::with_locale("en");
        let factory = GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {}))
            .with_table(GnomeHig);
        let mut realizer = Realizer::new(factory);
        assert_reader_conforms::<GtkProfile, _, _>(
            Platform::Linux,
            |_| true,
            |tree| {
                realizer
                    .realize(
                        tree,
                        &DrawnValues::DEFAULT,
                        &localizer,
                        Placement::Containers,
                    )
                    .expect("the page realizes");
                let factory = realizer.factory();
                let read = RefCell::new(read_controls(tree, |id| factory.control_of(id)));
                move |id: &NodeId| read.borrow_mut().remove(id)
            },
        );
    });
}
