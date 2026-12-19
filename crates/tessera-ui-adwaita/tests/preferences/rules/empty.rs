// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A list of the Rules page with no rule says so in the `.empty` block, in each look at the
/// widths of the two forms and in both schemes: the block keeps the core's look-box padding
/// around its lines, in a card drawn as the one of a list with rows.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_empty_list_is_a_padded_block_in_a_list_card() {
    crate::support::synced(|| {
        for dark in [false, true] {
            force_scheme(dark);
            for (style, look) in looks() {
                for width in [1120, 430] {
                    // Each list empty in turn, the other one keeping a rule.
                    for (empty, full, floating, areas) in [
                        (
                            "rules.list",
                            "rules.area-order",
                            vec![],
                            vec![assignment("slack", &[], 1)],
                        ),
                        (
                            "rules.area-order",
                            "rules.list",
                            vec![bundle("firefox", &[])],
                            vec![],
                        ),
                    ] {
                        let open = OpenPreferences::builder(Rc::clone(&look))
                            .id(&format!("rules.empty.{style}.w{width}.dark{dark}.{empty}"))
                            .model(move |model| {
                                model.floating.applications = floating.clone();
                                model.workspace_assignment_rows = areas.clone();
                            })
                            .size(width, 900)
                            .open();
                        support::show_section(&open.window, SectionId::Rules, style);
                        settle();
                        tessera_ui_linux_test_support::gtk::assert_empty_list_card(
                            open.window.upcast_ref(),
                            empty,
                            Some(full),
                            &format!("{style} {width} px dark={dark}"),
                        );
                        open.window.close();
                    }
                }
            }
        }
    });
}

/// Forces the libadwaita style manager to the light or the dark scheme and waits until it
/// applies, so one run captures the empty block in both appearances.
fn force_scheme(dark: bool) {
    let look = tessera_ui_linux_test_support::adwaita::widget_suite_look()
        .expect("libadwaita look is available");
    let manager = look.adw().style_manager().expect("a style manager");
    let value = manager.property_value("color-scheme");
    let class = gtk4::glib::EnumClass::with_type(value.type_()).expect("an enum");
    let nick = if dark { "force-dark" } else { "force-light" };
    manager.set_property_from_value(
        "color-scheme",
        &class
            .value_by_nick(nick)
            .expect("a scheme nick")
            .to_value(&class),
    );
    assert!(
        crate::support::wait_until(|| manager.property::<bool>("dark") == dark),
        "the style manager turns {}",
        if dark { "dark" } else { "light" }
    );
}
