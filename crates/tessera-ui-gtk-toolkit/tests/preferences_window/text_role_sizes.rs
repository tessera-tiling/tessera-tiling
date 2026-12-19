// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support::settle;

use gtk4::prelude::*;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Text;
use tessera_ui_tables::gtk::GnomeHig;

fn font_size(label: &gtk4::Label) -> f64 {
    let desc = label.pango_context().font_description().expect("font");
    f64::from(desc.size()) / f64::from(gtk4::pango::SCALE)
}

/// Each role's class sizes its text by the share of the body size the core token declares.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_text_role_renders_at_its_core_share_of_the_body_size() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(&GnomeHig.stylesheet(&DrawnValues::DEFAULT));
        gtk4::style_context_add_provider_for_display(
            &gtk4::gdk::Display::default().expect("a display"),
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let labels: Vec<(Text, gtk4::Label)> = Text::ALL
            .iter()
            .map(|&role| {
                let label = gtk4::Label::new(Some("Sample"));
                label.add_css_class(GnomeHig.text_class(role));
                label.add_css_class(GnomeHig.text_size_class(role));
                column.append(&label);
                (role, label)
            })
            .collect();
        let window = gtk4::Window::new();
        window.set_child(Some(&column));
        window.present();
        settle();
        let body = font_size(
            &labels
                .iter()
                .find(|(role, _)| *role == Text::Body)
                .expect("body")
                .1,
        );
        for (role, label) in &labels {
            let expected = body * f64::from(role.em_permille()) / 1000.0;
            let got = font_size(label);
            assert!(
                (got - expected).abs() <= expected * 0.02,
                "{role:?}: {got} pt, core token gives {expected} pt"
            );
        }
        window.destroy();
    });
}
