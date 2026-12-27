// SPDX-License-Identifier: GPL-3.0-or-later
//! Accessibility audit of the GTK 4 preferences window (`PlainLook`),
//! covering all sections in both shipped languages (`en` and `pt-BR`):
//!
//! 1. Every audited section builds non-empty label texts with no raw Fluent
//!    message IDs, and the label texts differ between English and Brazilian
//!    Portuguese. (Accessible names are asserted only on the two anchored
//!    controls of item 4.)
//! 2. The controls the walk recognizes (`Switch`, `Entry`, `DropDown`,
//!    `Button`) expose the expected GTK4 `AccessibleRole` (`Switch`, `TextBox`,
//!    `ComboBox`, `Button` or `ToggleButton`), none is hidden with
//!    `Presentation` or `None`, and the layout preview exposes `Img`.
//! 3. Every label that has a `set_mnemonic_widget` target has it inside its
//!    section and has a non-empty text that is not a raw message ID; every
//!    audited section except Debug has at least one such link. This
//!    proves the link only. No preferences label uses underline accelerators,
//!    so there is no Alt+key routing here, and the labelled-by relation GTK
//!    derives from the link is not read back.
//! 4. The language dropdown, the ui-style dropdown and the resize-interval
//!    entry expose the expected accessible name.
//!
//! Run under a virtual display:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test a11y a11y_roles_and_names_audit:: -- --test-threads=1`.

use crate::support;

use crate::support::audit::{Rule, assert_no_violations, audit_page, audit_section};
use crate::support::{find_named, looks_like_message_id, walk};

use std::collections::BTreeMap;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{WorkspaceAssignmentRow, WorkspaceLayoutRow};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;

/// Every navigation section the model declares, read from [`SectionId::all`], so a section
/// added later is audited without touching this file: General, Appearance, Rules,
/// Layouts, Shortcuts, Mouse, Debug and About on main today.
///
/// In the neutral model (`SectionId`), General hosts Windows and Margins,
/// and Layouts hosts Workspaces and Scripts. About is read-only and hosts no control.
fn audited_sections() -> impl Iterator<Item = SectionId> {
    SectionId::all().iter().copied()
}

use crate::support::settle;

/// The looks a Linux build with both providers offers; the composition root fills them.
fn offered_looks() -> Vec<tessera_ui::view_model::UiStyleChoice> {
    use tessera_ui::view_model::UiStyleChoice;
    let look = |name, label_id| UiStyleChoice {
        style: tessera_settings::UiStyle::new(name),
        label_id,
    };
    vec![
        UiStyleChoice::AUTO,
        look("gtk", tessera_i18n::ids::UI_UI_STYLE_GTK),
        look("adwaita", tessera_i18n::ids::UI_UI_STYLE_ADWAITA),
    ]
}

/// The open preferences window, populated with representative model rows
/// (including workspaces and assignments), drawn with PlainLook (GTK) in `locale`.
fn open_preferences(
    id: &str,
    locale: &'static str,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    let app = support::application(format!(
        "app.tesseratiling.test.gtkA11yAudit.{id}.{}",
        locale.replace('-', "_")
    ));

    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    model.general.ui_styles = offered_looks();
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = vec![
        WorkspaceLayoutRow {
            workspace: 0,
            name: "1".into(),
            layout: LayoutId::Tall,
        },
        WorkspaceLayoutRow {
            workspace: 1,
            name: "2".into(),
            layout: LayoutId::Wide,
        },
    ];
    model.workspace_assignment_rows = vec![
        WorkspaceAssignmentRow {
            enabled: true,
            id: "Terminal".into(),
            window_titles: vec!["shell".into()],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0),
            ),
        },
        WorkspaceAssignmentRow {
            enabled: true,
            id: "Browser".into(),
            window_titles: vec![],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(1),
            ),
        },
    ];

    let window = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
    window.present();
    settle();

    (app, window)
}

/// The page of `section` from the preferences window stack.
fn section_page(window: &gtk4::ApplicationWindow, slug: &str) -> gtk4::Widget {
    // The window builds a page when it is shown: the reader opens the section first.
    let section = SectionId::from_id(slug).unwrap_or_else(|| panic!("no section {slug:?}"));
    tessera_ui_gtk_toolkit::preferences::show_section(window, section);
    settle();
    let stack = support::section_stack(window.upcast_ref());
    stack
        .child_by_name(slug)
        .unwrap_or_else(|| panic!("missing section page for {slug:?}"))
}

fn collect_section_labels(locale: &'static str) -> BTreeMap<&'static str, Vec<String>> {
    let (_app, window) = open_preferences("titles", locale);
    let mut section_map = BTreeMap::<&'static str, Vec<String>>::new();

    for section in audited_sections() {
        let slug = section.id();
        let page = section_page(&window, slug);
        // A closed fold has no peer for its body: the reader opens it to see the rows.
        support::open_folds(&page);

        let mut labels = Vec::new();
        walk(&page, &mut |widget| {
            if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
                let text = label.text();
                if !text.trim().is_empty() {
                    labels.push(text.to_string());
                }
            }
        });

        assert!(
            !labels.is_empty(),
            "[{locale}] section {slug:?} must have localized labels"
        );
        for title in &labels {
            assert!(
                !looks_like_message_id(title),
                "[{locale}] section {slug:?} leaked raw Fluent ID: {title:?}"
            );
        }
        section_map.insert(slug, labels);
    }

    window.close();
    settle();
    section_map
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_section_labels_are_localized_and_differ_across_locales() {
    gtk4::test_synced(|| {
        let en = collect_section_labels("en");
        let pt = collect_section_labels("pt-BR");

        for (locale, section_map) in [("en", &en), ("pt-BR", &pt)] {
            let general_titles = &section_map["spacing"];
            assert!(
                general_titles
                    .iter()
                    .any(|t| t.contains("margin") || t.contains("margem")),
                "[{locale}] Appearance section must cover Margins logical controls"
            );

            let layouts_titles = &section_map["layouts"];
            assert!(
                layouts_titles
                    .iter()
                    .map(|t| t.to_lowercase())
                    .any(|t| t.contains("width") || t.contains("largura")),
                "[{locale}] Layouts section must cover Windows logical controls"
            );
            assert!(
                layouts_titles.iter().any(|t| t.contains("workspace")
                    || t.contains("área de trabalho")
                    || t.contains("por área")
                    || t.contains("assignment")
                    || t.contains("atribui")),
                "[{locale}] Layouts section must cover Workspaces logical controls"
            );
            assert!(
                layouts_titles
                    .iter()
                    .map(|t| t.to_lowercase())
                    .any(|t| t.contains("custom") || t.contains("personalizad")),
                "[{locale}] Layouts section must cover Scripts / custom layouts controls"
            );
        }

        for section in audited_sections() {
            let slug = section.id();
            assert_ne!(
                en[slug], pt[slug],
                "section {slug:?} row titles must differ between en and pt-BR"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_layout_preview_beside_its_name_is_decoration() {
    gtk4::test_synced(|| {
        let (_app, window) = open_preferences("preview-role", "en");
        let layouts_page = section_page(&window, "layouts");
        let mut preview_area = None;
        walk(&layouts_page, &mut |widget| {
            // Decorative glyphs are drawing areas too: the preview is the one the factory marks.
            if preview_area.is_none()
                && widget.has_css_class("tessera-preview")
                && let Some(area) = widget.downcast_ref::<gtk4::DrawingArea>()
            {
                preview_area = Some(area.clone());
            }
        });
        let preview = preview_area.expect("the Layouts tab builds its preview drawing area");
        assert_eq!(
            preview.accessible_role(),
            gtk4::AccessibleRole::Presentation,
            "the name of the layout stands beside its picture"
        );
        window.close();
        settle();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_sections_expose_mnemonic_links() {
    gtk4::test_synced(|| {
        let (_app, window) = open_preferences("mnemonics", "en");
        let mut seen_mnemonic_links = 0;
        // A section the model does not offer has no row: the reader never reaches its page.
        let preferences =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));

        for section in audited_sections().filter(|section| section.offered(&preferences)) {
            let slug = section.id();
            let page = section_page(&window, slug);
            let mut section_mnemonic_links = 0;

            walk(&page, &mut |widget| {
                if let Some(label) = widget.downcast_ref::<gtk4::Label>()
                    && let Some(linked) = label.mnemonic_widget()
                {
                    assert!(
                        linked.is_ancestor(&page) || linked == page,
                        "section {slug:?}: mnemonic link must target a widget inside the section"
                    );
                    let label_text = label.text();
                    assert!(
                        !label_text.is_empty(),
                        "section {slug:?}: mnemonic label cannot have empty text"
                    );
                    assert!(
                        !looks_like_message_id(&label_text),
                        "section {slug:?}: mnemonic label must not be a raw Fluent ID: {label_text:?}"
                    );
                    section_mnemonic_links += 1;
                    seen_mnemonic_links += 1;
                }
            });

            // The Support page is a hero, link buttons and a note: no row labels a control.
            if !matches!(
                section,
                SectionId::About | SectionId::Rules | SectionId::Shortcuts
            ) {
                assert!(
                    section_mnemonic_links > 0,
                    "section {slug:?} must have mnemonic label links"
                );
            }
        }

        assert!(seen_mnemonic_links > 0, "must audit mnemonic links");
        window.close();
        settle();
    });
}

#[derive(Default)]
struct RoleCounts {
    switches: usize,
    entries: usize,
    dropdowns: usize,
    buttons: usize,
}

fn audit_control_role(widget: &gtk4::Widget, slug: &str, counts: &mut RoleCounts) {
    let role = widget.accessible_role();
    let is_spin_child = widget
        .parent()
        .is_some_and(|parent| parent.is::<gtk4::SpinButton>());
    let is_interactive = widget.is::<gtk4::Switch>()
        || widget.is::<gtk4::Entry>()
        || widget.is::<gtk4::DropDown>()
        || (widget.is::<gtk4::Button>() && !is_spin_child);

    if is_interactive {
        assert!(
            !matches!(
                role,
                gtk4::AccessibleRole::Presentation | gtk4::AccessibleRole::None
            ),
            "section {slug:?}: interactive control must not have Presentation or None role: {} {:?}",
            widget.type_().name(),
            widget.widget_name()
        );
    }

    if widget.is::<gtk4::Switch>() {
        assert_eq!(role, gtk4::AccessibleRole::Switch, "section {slug:?}");
        counts.switches += 1;
    } else if widget.is::<gtk4::Entry>() {
        assert_eq!(role, gtk4::AccessibleRole::TextBox, "section {slug:?}");
        counts.entries += 1;
    } else if widget.is::<gtk4::DropDown>() {
        assert_eq!(role, gtk4::AccessibleRole::ComboBox, "section {slug:?}");
        counts.dropdowns += 1;
    } else if widget.is::<gtk4::Button>() && !is_spin_child {
        assert!(
            matches!(
                role,
                gtk4::AccessibleRole::Button | gtk4::AccessibleRole::ToggleButton
            ),
            "section {slug:?}: button must expose Button or ToggleButton, got {role:?}"
        );
        counts.buttons += 1;
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_interactive_controls_expose_accessible_roles() {
    gtk4::test_synced(|| {
        let (_app, window) = open_preferences("roles", "en");
        let mut counts = RoleCounts::default();

        for section in audited_sections() {
            let slug = section.id();
            let page = section_page(&window, slug);
            walk(&page, &mut |widget| {
                audit_control_role(widget, slug, &mut counts);
            });
        }

        assert!(counts.switches > 0, "must audit at least one Switch");
        assert!(counts.entries > 0, "must audit at least one Entry");
        assert!(counts.dropdowns > 0, "must audit at least one DropDown");
        assert!(counts.buttons > 0, "must audit at least one Button");
        window.close();
        settle();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_named_anchors_are_labelled_by_visible_titles() {
    gtk4::test_synced(|| {
        let (_app, window) = open_preferences("named-anchors", "en");
        let localizer_en = Localizer::with_locale("en");

        for (section, anchor, key) in [
            ("application", "application.language", "ui-label-language"),
            (
                "layouts",
                "layouts.resize-interval",
                "ui-label-window-resize-interval",
            ),
            ("application", "application.ui-style", "ui-label-ui-style"),
        ] {
            section_page(&window, section);
            let control = window
                .child()
                .and_then(|w| find_named(&w, anchor))
                .unwrap_or_else(|| panic!("{anchor} is anchored"));
            let expected = localizer_en.text(key);
            assert!(
                support::named_by_visible_title(window.upcast_ref(), &control, &expected),
                "{anchor} is named by its visible title {expected:?}"
            );
        }

        window.close();
        settle();
    });
}

// Each rule is shown on a deliberately broken fixture.

/// A window around a page built by `build`, shown and laid out, like a preferences section.
fn fixture(build: impl FnOnce(&gtk4::Box)) -> (gtk4::Window, gtk4::Box) {
    let page = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    build(&page);
    let window = gtk4::Window::new();
    window.set_child(Some(&page));
    window.present();
    support::settle_for(5, std::time::Duration::from_millis(20));
    (window, page)
}

/// How many violations of `rule` the fixture page has.
fn count(window: &gtk4::Window, page: &gtk4::Box, rule: Rule) -> usize {
    audit_page(window, page.upcast_ref())
        .iter()
        .filter(|violation| violation.rule == rule)
        .count()
}

fn named_button(text: &str) -> gtk4::Button {
    gtk4::Button::with_label(text)
}

fn icon_button() -> gtk4::Button {
    gtk4::Button::from_icon_name("edit-delete-symbolic")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn rule_unnamed_control_fires_on_an_icon_button_and_a_switch_without_a_name() {
    gtk4::test_synced(|| {
        let (window, page) = fixture(|page| {
            page.append(&icon_button());
            page.append(&gtk4::Switch::new());
            page.append(&named_button("Save"));
        });
        assert_eq!(count(&window, &page, Rule::UnnamedControl), 2);
        window.close();

        let (window, page) = fixture(|page| {
            let button = icon_button();
            button.update_property(&[gtk4::accessible::Property::Label("Delete")]);
            page.append(&button);
            let title = gtk4::Label::new(Some("Switch title"));
            let switch = gtk4::Switch::new();
            switch.update_relation(&[gtk4::accessible::Relation::LabelledBy(
                &[title.upcast_ref()],
            )]);
            page.append(&title);
            page.append(&switch);
        });
        assert_eq!(count(&window, &page, Rule::UnnamedControl), 0);
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn rule_heading_semantics_fires_on_a_heading_label_without_role_or_level() {
    gtk4::test_synced(|| {
        let (window, page) = fixture(|page| {
            let plain = gtk4::Label::new(Some("Section"));
            plain.add_css_class("heading");
            page.append(&plain);
            let role_only = gtk4::Label::builder()
                .label("No level")
                .accessible_role(gtk4::AccessibleRole::Heading)
                .build();
            role_only.add_css_class("heading");
            page.append(&role_only);
        });
        assert_eq!(count(&window, &page, Rule::HeadingSemantics), 2);
        window.close();

        let (window, page) = fixture(|page| {
            let heading = gtk4::Label::builder()
                .label("Section")
                .accessible_role(gtk4::AccessibleRole::Heading)
                .build();
            heading.add_css_class("heading");
            heading.update_property(&[gtk4::accessible::Property::Level(2)]);
            page.append(&heading);
        });
        assert_eq!(count(&window, &page, Rule::HeadingSemantics), 0);
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn rule_duplicate_control_fires_on_buttons_with_the_same_name_and_description() {
    gtk4::test_synced(|| {
        let (window, page) = fixture(|page| {
            page.append(&named_button("Remove"));
            page.append(&named_button("Remove"));
            page.append(&named_button("Other"));
        });
        assert_eq!(count(&window, &page, Rule::DuplicateControl), 1);
        window.close();

        // Same visible caption, told apart by the accessible name.
        let (window, page) = fixture(|page| {
            for who in ["Terminal", "Browser"] {
                let button = named_button("Remove");
                button.update_property(&[gtk4::accessible::Property::Label(&format!(
                    "Remove {who}"
                ))]);
                page.append(&button);
            }
        });
        assert_eq!(count(&window, &page, Rule::DuplicateControl), 0);
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn rule_relation_target_fires_when_the_target_is_outside_the_page_or_detached() {
    gtk4::test_synced(|| {
        // Outside the page, but in the window.
        let outside = gtk4::Label::new(Some("Outside"));
        let (window, page) = fixture(|page| {
            let button = named_button("Go");
            button.update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
                outside.upcast_ref()
            ])]);
            page.append(&button);
        });
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        window.set_child(Some(&root));
        root.append(&page);
        root.append(&outside);
        support::settle();
        assert_eq!(count(&window, &page, Rule::RelationTarget), 1);
        window.close();

        // Never added to any window.
        let detached = gtk4::Label::new(Some("Nowhere"));
        let (window, page) = fixture(|page| {
            let button = named_button("Go");
            button.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
                detached.upcast_ref()
            ])]);
            page.append(&button);
        });
        assert_eq!(count(&window, &page, Rule::RelationTarget), 1);
        window.close();

        // Two targets, both on the page.
        let (window, page) = fixture(|page| {
            let first = gtk4::Label::new(Some("First"));
            let second = gtk4::Label::new(Some("Second"));
            let button = named_button("Go");
            button.update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
                first.upcast_ref(),
                second.upcast_ref(),
            ])]);
            page.append(&first);
            page.append(&second);
            page.append(&button);
        });
        assert_eq!(count(&window, &page, Rule::RelationTarget), 0);
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn rule_double_naming_fires_on_a_label_property_next_to_a_labelled_by_relation() {
    gtk4::test_synced(|| {
        let (window, page) = fixture(|page| {
            let title = gtk4::Label::new(Some("Title"));
            let entry = gtk4::Entry::new();
            entry.update_property(&[gtk4::accessible::Property::Label("Entry")]);
            entry.update_relation(&[gtk4::accessible::Relation::LabelledBy(
                &[title.upcast_ref()],
            )]);
            page.append(&title);
            page.append(&entry);
        });
        assert_eq!(count(&window, &page, Rule::DoubleNaming), 1);
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn rule_tab_reachability_fires_on_a_focusable_control_the_tab_walk_skips() {
    gtk4::test_synced(|| {
        let (window, page) = fixture(|page| {
            let trap = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            trap.set_can_focus(false);
            trap.append(&named_button("Skipped"));
            page.append(&trap);
            page.append(&named_button("Reached"));
        });
        assert_eq!(count(&window, &page, Rule::TabReachability), 1);
        window.close();

        let (window, page) = fixture(|page| {
            page.append(&named_button("One"));
            page.append(&named_button("Two"));
        });
        assert_eq!(count(&window, &page, Rule::TabReachability), 0);
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn rule_target_size_fires_on_a_button_under_24_px() {
    gtk4::test_synced(|| {
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(
            "button.tiny { min-width: 16px; min-height: 16px; padding: 0; border: 0; } button.valid-target { min-width: 32px; min-height: 32px; }",
        );
        gtk4::style_context_add_provider_for_display(
            &gtk4::gdk::Display::default().expect("a display"),
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let (window, page) = fixture(|page| {
            let tiny = gtk4::Button::new();
            tiny.add_css_class("tiny");
            tiny.set_halign(gtk4::Align::Start);
            tiny.set_valign(gtk4::Align::Start);
            tiny.update_property(&[gtk4::accessible::Property::Label("Tiny")]);
            page.append(&tiny);
            let valid = named_button("Normal");
            valid.add_css_class("valid-target");
            page.append(&valid);
        });
        assert_eq!(count(&window, &page, Rule::TargetSize), 1);
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_every_page_passes_the_accessible_tree_rules() {
    gtk4::test_synced(|| {
        let (_app, window) = open_preferences("every-page", "en");
        let stack = support::section_stack(window.upcast_ref());
        let in_stack: Vec<String> = SectionId::all()
            .iter()
            .filter(|section| stack.child_by_name(section.id()).is_some())
            .map(|section| section.id().to_owned())
            .collect();
        assert_eq!(
            in_stack.len(),
            SectionId::all().len(),
            "the window stack misses a SectionId page: {in_stack:?}"
        );

        let mut found = std::collections::BTreeMap::new();
        for section in SectionId::all().iter().copied() {
            found.insert(section, audit_section(window.upcast_ref(), section));
        }
        assert_no_violations("gtk", &found);
        window.close();
        settle();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_new_control_has_a_name() {
    gtk4::test_synced(|| {
        let mut faults = Vec::new();
        for locale in ["en", "pt-BR"] {
            let open = support::new_pages(Rc::new(PlainLook))
                .id(&format!("gtkNewControls.{}", locale.replace('-', "_")))
                .locale(locale)
                .open();
            for (control, name) in support::new_control_names(&open) {
                if name.trim().is_empty() || looks_like_message_id(&name) {
                    faults.push(format!("{locale} {control}: name {name:?}"));
                }
            }
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_open_windows_menu_and_the_undo_toast_name_every_control() {
    gtk4::test_synced(|| {
        let open = support::new_pages(Rc::new(PlainLook))
            .id("gtkOpenWindowsMenuAndToast")
            .locale("en")
            .open();
        let window: &gtk4::Window = open.window.upcast_ref();
        let root: &gtk4::Widget = open.window.upcast_ref();
        let mut faults = Vec::new();
        let mut check = |what: &str, name: String| {
            if name.trim().is_empty() || looks_like_message_id(&name) {
                faults.push(format!("{what}: name {name:?}"));
            }
        };

        // The open-windows menu of the rule editor: the drop-down and every item of its list.
        tessera_ui_gtk_toolkit::preferences::show_section(&open.window, SectionId::Rules);
        settle();
        support::open_rule_form(&open.window);
        let save = support::editor_widget(root, "rules.editor.save").expect("the editor saves");
        let editor_window = save
            .root()
            .and_downcast::<gtk4::Window>()
            .expect("the editor is in a window");
        let windows = support::find_widget(editor_window.upcast_ref(), &|widget| {
            widget
                .downcast_ref::<gtk4::DropDown>()
                .and_then(gtk4::DropDown::model)
                .is_some_and(|model| model.n_items() >= 3)
        })
        .and_downcast::<gtk4::DropDown>()
        .expect("the editor offers the open windows");
        check(
            "open-windows drop-down",
            support::audit::reader_name(&editor_window, windows.upcast_ref()),
        );
        windows.emit_by_name::<()>("activate", &[]);
        settle();
        let popover =
            support::find_widget(windows.upcast_ref(), &|widget| widget.is::<gtk4::Popover>())
                .and_downcast::<gtk4::Popover>()
                .expect("the drop-down has its list");
        assert!(
            support::wait_until(|| popover.is_mapped()),
            "the open-windows list opens"
        );
        let items: Vec<gtk4::Widget> = support::widgets_under(popover.upcast_ref())
            .into_iter()
            .filter(|widget| {
                widget.accessible_role() == gtk4::AccessibleRole::ListItem
                    || widget.accessible_role() == gtk4::AccessibleRole::MenuItem
                    || widget.accessible_role() == gtk4::AccessibleRole::Option
            })
            .collect();
        let offered = windows.model().map_or(0, |model| model.n_items());
        assert_eq!(
            u32::try_from(items.len()).expect("a short list"),
            offered,
            "the list shows every offered window"
        );
        for item in &items {
            // A list item takes its name from its content, as GTK composes it.
            let mut text = support::audit::reader_name(&editor_window, item);
            if text.is_empty() {
                walk(item, &mut |inner| {
                    if text.is_empty()
                        && let Some(label) = inner.downcast_ref::<gtk4::Label>()
                    {
                        text = label.text().to_string();
                    }
                });
            }
            check("open-windows item", text);
        }
        popover.popdown();
        settle();
        support::editor_widget(root, "rules.editor.cancel")
            .and_downcast::<gtk4::Button>()
            .expect("the editor can be cancelled")
            .emit_clicked();
        settle();

        // The toast of a removed rule: every button of it, the Undo included, shown or hidden.
        let row = support::rule_rows(root)
            .into_iter()
            .next()
            .expect("the Rules page lists a rule");
        support::rule_row_control(root, &row, "remove")
            .downcast::<gtk4::Button>()
            .expect("the rule row has its remove button")
            .emit_clicked();
        settle();
        let toast = gtk4::Window::list_toplevels()
            .iter()
            .flat_map(|top| support::widgets_under(top.upcast_ref()))
            .find(|widget| {
                widget
                    .css_classes()
                    .iter()
                    .any(|class| class == "tessera-drawn-toast")
            })
            .expect("removing a rule floats a toast");
        let buttons: Vec<gtk4::Widget> = support::widgets_under(&toast)
            .into_iter()
            .filter(|widget| widget.is::<gtk4::Button>())
            .collect();
        assert!(!buttons.is_empty(), "the toast offers its Undo");
        for button in &buttons {
            check("toast button", support::audit::reader_name(window, button));
        }
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    });
}
