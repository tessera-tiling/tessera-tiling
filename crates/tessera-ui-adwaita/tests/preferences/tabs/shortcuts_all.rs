// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shortcuts_tab_shows_every_command() {
    use gtk4::prelude::*;
    use std::rc::Rc;
    use tessera_ui::preferences::sections::describe_command_shortcuts;

    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = crate::support::application("app.tesseratiling.test.command_reference");

        for locale in shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
            model.active_tab = SectionId::Shortcuts;

            let window = tessera_ui_gtk_toolkit::present_preferences(
                &app,
                &tessera_ui_gtk_toolkit::preferences::PlainLook,
                &model,
                Rc::new(|_| {}),
            );
            // Let GTK map the visible page.
            support::settle();

            let root = window.clone().upcast::<gtk4::Widget>();
            let page = support::find_stack_with(&root, "shortcuts")
                .and_then(|stack| stack.child_by_name("shortcuts"))
                .expect("the window has a shortcuts page");
            // The page opens on the main actions: "All" is what shows the rest.
            let all = localizer.text("ui-shortcuts-filter-all");
            support::find_widget(&page, &|widget| {
                widget
                    .downcast_ref::<gtk4::ToggleButton>()
                    .is_some_and(|chip| chip.label().as_deref() == Some(all.as_str()))
            })
            .and_then(|widget| widget.downcast::<gtk4::ToggleButton>().ok())
            .expect("the shortcuts page has its All chip")
            .emit_clicked();
            support::settle();
            let mut found = Vec::new();
            found.extend(support::widgets_under(&page).iter().filter_map(|widget| {
                let label = widget.downcast_ref::<gtk4::Label>()?;
                Some((label.text().to_string(), label.is_mapped()))
            }));

            for row in describe_command_shortcuts(&localizer, &model) {
                let text = row.label;
                assert!(
                    !text.trim().is_empty(),
                    "{locale}: an expected text is empty"
                );
                let on_screen = found
                    .iter()
                    .any(|(shown, mapped)| *shown == text && *mapped);
                assert!(
                    on_screen,
                    "{locale}: the shortcuts tab does not show {text:?}; it shows {:?}",
                    found.iter().map(|(shown, _)| shown).collect::<Vec<_>>()
                );
            }
            window.destroy();
        }
    })
}
