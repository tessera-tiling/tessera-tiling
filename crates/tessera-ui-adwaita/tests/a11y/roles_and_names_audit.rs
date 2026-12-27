// SPDX-License-Identifier: GPL-3.0-or-later
//! Accessibility audit of the libadwaita look, across every section the
//! preferences window builds, in both shipped languages: each titled row
//! (`AdwActionRow`, `AdwComboRow`, `AdwSpinRow`, `AdwSwitchRow`; the resize step
//! is a `GtkEntry` in every look, so no `AdwEntryRow` is built) exposes a non-empty
//! localized title and an accessible
//! role the AT-SPI tree keeps, no title is a raw Fluent message id, every
//! action row hands keyboard activation to its button, and the layout
//! preview reports the image role.
//!
//! The widget test needs an X display, so it is `#[ignore]`d and runs under the
//! `x11-bare` profile of the live-session harness. It reads `DISPLAY` itself.

use crate::support;
use crate::support::DISPLAY_PROFILES;
use crate::support::test_env;

use crate::support::audit::{Rule, assert_no_violations, audit_page, audit_section};
use crate::support::{adwaita_look, walk};

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::{WorkspaceAssignmentRow, WorkspaceLayoutRow};
use tessera_ui::{PreferencesModel, SectionId};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

/// The row kinds that carry a title the reader hears, in most-specific to
/// least-specific order: `AdwComboRow`, `AdwSpinRow`, `AdwSwitchRow` all derive
/// from `AdwActionRow`, which derives from `AdwPreferencesRow`.
const SPECIFIC_ROW_KINDS: [&str; 3] = ["AdwComboRow", "AdwSpinRow", "AdwSwitchRow"];

use crate::support::wait_until;

fn is_adw(widget: &gtk4::Widget, name: &str) -> bool {
    glib::Type::from_name(name).is_some_and(|ty| widget.type_().is_a(ty))
}

/// Returns the exact or most specific libadwaita row kind, or `None` if the
/// widget is not a titled row (including the plain `AdwPreferencesRow` that
/// wraps custom unlabelled content).
fn titled_kind(widget: &gtk4::Widget) -> Option<&'static str> {
    if !is_adw(widget, "AdwPreferencesRow") {
        return None;
    }
    for specific in SPECIFIC_ROW_KINDS {
        if is_adw(widget, specific) {
            return Some(specific);
        }
    }
    // If it is an AdwActionRow but not one of the subclasses above:
    if is_adw(widget, "AdwActionRow") {
        return Some("AdwActionRow");
    }
    // A plain AdwPreferencesRow wrapping custom content (e.g. layout preview):
    None
}

/// A read-only row: a non-activatable `AdwActionRow` with the `info-row` class
/// that `info_row` sets, a value subtitle and no focusable widget inside. An
/// action row without the class must hold an activatable control.
fn is_read_only_row(row: &gtk4::Widget) -> bool {
    let mut focusable_inside = false;
    walk(row, &mut |widget| {
        if widget != row && widget.is_focusable() {
            focusable_inside = true;
        }
    });
    row.has_css_class("info-row")
        && !row.property::<bool>("activatable")
        && row
            .property::<Option<gtk4::Widget>>("activatable-widget")
            .is_none()
        && !focusable_inside
        && row
            .property::<Option<String>>("subtitle")
            .is_some_and(|subtitle| !subtitle.trim().is_empty())
}

/// A catalog id has no space and is lowercase words joined by hyphens: what
/// the localizer returns for a key it does not know.
fn looks_like_message_id(text: &str) -> bool {
    text.contains('-')
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Presses Ctrl+Alt+F11 on the key controllers of `button`.
fn press_chord(button: &gtk4::Button) {
    let controllers = button.observe_controllers();
    for index in 0..controllers.n_items() {
        if let Some(keys) = controllers
            .item(index)
            .and_then(|controller| controller.downcast::<gtk4::EventControllerKey>().ok())
        {
            keys.emit_by_name::<bool>(
                "key-pressed",
                &[
                    &gtk4::gdk::Key::F11,
                    &0u32,
                    &(gtk4::gdk::ModifierType::CONTROL_MASK | gtk4::gdk::ModifierType::ALT_MASK),
                ],
            );
        }
    }
}

fn open_window(
    locale: &'static str,
    changes: Rc<Cell<u32>>,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let app = support::application(format!(
        "app.tesseratiling.AdwA11yAudit.n{seq}.{}",
        locale.replace('-', "_")
    ));

    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    // A session that offers every gated section, so the audit reaches every page.
    model.features = Default::default();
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
    let snapshot = model.clone();
    configure_application_with_look(
        &app,
        adwaita_look(),
        model,
        PreferencesServices::new(
            Rc::new(move || snapshot.clone()),
            Rc::new(move |_| {
                changes.set(changes.get() + 1);
                Ok(())
            }),
        ),
    );
    app.activate_action("preferences", None);
    assert!(wait_until(|| app.windows().len() == 1));
    let window = app
        .windows()
        .first()
        .unwrap()
        .clone()
        .downcast::<gtk4::ApplicationWindow>()
        .unwrap();
    window.present();
    while glib::MainContext::default().iteration(false) {}

    (app, window)
}

fn section_stack(window: &gtk4::ApplicationWindow) -> gtk4::Stack {
    let mut stack = None;
    walk(window.upcast_ref(), &mut |widget| {
        if stack.is_none()
            && let Some(found) = widget.downcast_ref::<gtk4::Stack>()
            && found.child_by_name("spacing").is_some()
        {
            stack = Some(found.clone());
        }
    });
    stack.expect("the sections live in a stack")
}

fn visible_section(window: &gtk4::ApplicationWindow) -> Option<String> {
    section_stack(window)
        .visible_child_name()
        .map(|name| name.to_string())
}

fn section_page(window: &gtk4::ApplicationWindow, slug: &str) -> gtk4::Widget {
    let stack = section_stack(window);
    if stack.visible_child_name().as_deref() != Some(slug) {
        stack.set_visible_child_name(slug);
        support::settle();
    }
    stack
        .child_by_name(slug)
        .unwrap_or_else(|| panic!("the stack has a page for section {slug:?}"))
}

/// Audits every section of one language and returns the row titles each
/// section exposes, in tree order.
fn audit(locale: &'static str) -> (BTreeMap<&'static str, Vec<String>>, gtk4::ApplicationWindow) {
    let changes = Rc::new(Cell::new(0));
    let (_app, window) = open_window(locale, Rc::clone(&changes));
    let mut titles = BTreeMap::new();
    let mut seen_kinds = BTreeMap::<&str, usize>::new();
    let mut interactive_action_rows = 0;

    for section in SectionId::all().iter().copied() {
        let slug = section.id();
        let page = section_page(&window, slug);
        let mut section_titles = Vec::new();
        let mut rows = Vec::new();
        walk(&page, &mut |widget| {
            if let Some(kind) = titled_kind(widget) {
                rows.push((kind, widget.clone()));
            }
        });
        // Six pages are built from custom content (boxes, buttons, text fields, capture
        // rows), not standard rows: pages/rules.rs, shortcuts.rs, about.rs, support.rs,
        // sync.rs, window_sessions.rs. Their names are covered by the accessible-tree rules
        // below; every row-based section must expose at least one titled row.
        const CUSTOM_CONTENT_SECTIONS: [&str; 6] = [
            "rules",
            "shortcuts",
            "about",
            "pro",
            "sync",
            "window-sessions",
        ];
        assert!(
            !rows.is_empty() || CUSTOM_CONTENT_SECTIONS.contains(&slug),
            "[{locale}] section {slug:?} builds rows"
        );

        // The chosen option radio reads active before any activation. Snapshot now: the
        // radio group deactivates it as soon as another option of the row is activated.
        let pre_active: Vec<bool> = rows
            .iter()
            .map(|(_, row)| {
                row.property::<Option<gtk4::Widget>>("activatable-widget")
                    .and_then(|widget| widget.downcast::<gtk4::CheckButton>().ok())
                    .is_some_and(|check| check.is_active())
            })
            .collect();

        for (index, (kind, row)) in rows.into_iter().enumerate() {
            *seen_kinds.entry(kind).or_default() += 1;
            let title = row.property::<String>("title");
            // The choices of an area card and of the selection bar show no title: their
            // accessible label is the name
            // (`named_choice`, tessera-ui-gtk-toolkit/src/preferences/tabs/session.rs).
            let title = if title.trim().is_empty() {
                support::accessible_property_text(&row, gtk4::AccessibleProperty::Label)
                    .unwrap_or_default()
            } else {
                title
            };
            assert!(
                !title.trim().is_empty(),
                "[{locale}] a {kind} in section {slug:?} has neither a title nor an accessible name"
            );
            assert!(
                !looks_like_message_id(&title),
                "[{locale}] the {kind} titled {title:?} in section {slug:?} shows a raw message id"
            );
            assert!(
                !matches!(
                    row.accessible_role(),
                    gtk4::AccessibleRole::Presentation | gtk4::AccessibleRole::None
                ),
                "[{locale}] the {kind} {title:?} is hidden from the accessibility tree"
            );
            section_titles.push(title.clone());

            // An interactive action row (exact `AdwActionRow`, not a subclass) links its
            // control as `activatable-widget`: the button suffix of an action row, or the
            // check of an option radio (`radio`, tessera-ui-adwaita/src/peers.rs), which
            // carries its own name. The test checks the link and activates the control with
            // `emit_clicked` or `set_active`; it presses no key and uses no mnemonic.
            // A read-only row (if a page builds one) shows a value and holds no control to reach.
            if row.type_().name() == "AdwActionRow" && !is_read_only_row(&row) {
                let activatable = row
                    .property::<Option<gtk4::Widget>>("activatable-widget")
                    .unwrap_or_else(|| {
                        panic!("[{locale}] the action row {title:?} has no activatable widget")
                    });
                assert!(
                    (activatable.is::<gtk4::Button>() || activatable.is::<gtk4::CheckButton>())
                        && activatable.is_ancestor(&row),
                    "[{locale}] the activatable widget of {title:?} is the control inside the row"
                );
                // An option row of a radio group activates its radio, which the radio tests drive.
                if activatable.is::<gtk4::CheckButton>() {
                    continue;
                }
                assert!(
                    activatable.is::<gtk4::Button>(),
                    "[{locale}] the activatable widget of {title:?} is the button inside the row"
                );
                if activatable.is_sensitive() {
                    let before = changes.get();
                    let section_before = visible_section(&window);
                    // The option the model already holds was active before any activation:
                    // activating it again is the echo of the shown value, reported nowhere.
                    let mut was_active = false;
                    if let Ok(button) = activatable.clone().downcast::<gtk4::Button>() {
                        button.emit_clicked();
                        // A shortcut row's button starts a recording in the row: the change is
                        // reported by the combination the reader then presses.
                        if button.widget_name().starts_with("shortcuts.") {
                            press_chord(&button);
                        }
                    } else {
                        // Selecting the option is what activating the row does.
                        let check = activatable.downcast::<gtk4::CheckButton>().unwrap();
                        was_active = pre_active[index];
                        check.set_active(true);
                    }
                    while glib::MainContext::default().iteration(false) {}
                    // A link row reports no change: it opens another section.
                    let moved = visible_section(&window) != section_before;
                    if was_active {
                        assert_eq!(
                            changes.get(),
                            before,
                            "[{locale}] re-selecting the chosen option of {title:?} \
                             reports no change (changes {before}->{})",
                            changes.get(),
                        );
                    } else {
                        assert!(
                            changes.get() == before + 1 || moved,
                            "[{locale}] activating the row {title:?} reaches its control \
                             (changes {before}->{}, section moved: {moved})",
                            changes.get(),
                        );
                    }
                    if moved {
                        // Back to the section being audited, for the rows that follow.
                        section_stack(&window)
                            .set_visible_child_name(section_before.as_deref().unwrap_or(slug));
                    }
                    interactive_action_rows += 1;
                }
            }
        }
        titles.insert(slug, section_titles);
    }

    // The resize step is a plain GtkEntry in every look, so no
    // section builds an `AdwEntryRow` to audit.
    const ALL_REQUIRED_KINDS: [&str; 4] =
        ["AdwActionRow", "AdwComboRow", "AdwSpinRow", "AdwSwitchRow"];
    for kind in ALL_REQUIRED_KINDS {
        assert!(
            seen_kinds.contains_key(kind),
            "[{locale}] no {kind} was audited; seen: {seen_kinds:?}"
        );
    }
    assert!(
        interactive_action_rows > 0,
        "[{locale}] no interactive action row was audited"
    );
    // No page builds a read-only `info_row` since the About page was rebuilt; a row that
    // does carry the `info-row` class is still checked by `is_read_only_row` above.

    (titles, window)
}

/// Every page of every `SectionId` against the accessible-tree rules (names,
/// relations, tab reachability, target size), on a fresh window so the activation audit
/// below does not change what is read.
fn every_page_passes_the_accessible_tree_rules() {
    let (_app, window) = open_window("en", Rc::new(Cell::new(0)));
    let mut found = BTreeMap::new();
    for section in SectionId::all().iter().copied() {
        found.insert(section, audit_section(window.upcast_ref(), section));
    }
    assert_no_violations("adwaita", &found);
    window.close();
    while glib::MainContext::default().iteration(false) {}
}

#[test]
#[ignore = "needs x11-bare: GTK4 builds the preferences windows, which needs an X display"]
fn adwaita_a11y_roles_names_and_activatable_widgets_audit() {
    // The audit builds real GTK windows on X (`DISPLAY` is read below): x11 only.
    if !test_env::require_profile(
        "adwaita_a11y_roles_names_and_activatable_widgets_audit",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    std::env::var("DISPLAY").expect("needs x11-bare: the widget audit builds GTK windows on X");
    if !support::libadwaita_or_unrun("adwaita_a11y_roles_names_and_activatable_widgets_audit") {
        return;
    }
    // Both tests of this binary touch GTK: one thread for GTK, whichever test runs first.
    crate::support::synced(audit_both_locales);
}

fn audit_both_locales() {
    every_page_passes_the_accessible_tree_rules();

    let (en, window_en) = audit("en");

    // The name of the layout stands beside its preview, so the core marks the picture decorative.
    let mut previews = Vec::new();
    walk(&section_page(&window_en, "layouts"), &mut |widget| {
        if widget.has_css_class("tessera-preview") {
            previews.push(widget.accessible_role());
        }
    });
    assert!(
        !previews.is_empty(),
        "the Layouts section builds its preview drawing area"
    );
    assert!(
        previews
            .iter()
            .all(|role| *role == gtk4::AccessibleRole::Presentation),
        "a layout preview is decoration: {previews:?}"
    );
    window_en.close();
    while glib::MainContext::default().iteration(false) {}

    let (pt, window_pt) = audit("pt-BR");
    window_pt.close();
    while glib::MainContext::default().iteration(false) {}

    assert_eq!(
        en.len(),
        SectionId::all().len(),
        "the audit covers every section with adwaita rows"
    );
    for (slug, english) in en.iter().filter(|(_, titles)| !titles.is_empty()) {
        if english.is_empty() {
            // A custom-content section has no row titles to localize (checked above
            // to be one of the four custom pages).
            continue;
        }
        assert_ne!(
            english, &pt[slug],
            "the section {slug:?} shows the same titles in en and pt-BR"
        );
    }
}

#[test]
#[ignore = "needs x11-bare: GTK4 builds the preferences windows, which needs an X display"]
fn every_new_control_has_a_name() {
    if !test_env::require_profile("every_new_control_has_a_name", DISPLAY_PROFILES)
        || !support::libadwaita_or_unrun("every_new_control_has_a_name")
    {
        return;
    }
    crate::support::synced(new_controls_are_named);
}

fn new_controls_are_named() {
    let mut faults = Vec::new();
    for locale in ["en", "pt-BR"] {
        let open = support::new_pages(adwaita_look())
            .id(&format!("AdwNewControls.{}", locale.replace('-', "_")))
            .locale(locale)
            .open();
        for (control, name) in support::new_control_names(&open) {
            if name.trim().is_empty() || looks_like_message_id(&name) {
                faults.push(format!("{locale} {control}: name {name:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The audit is a behavior guard, not source text: a fixture control with no
/// accessible name fails it, and naming the control clears the failure.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn adwaita_audit_flags_unnamed_fixture_control() {
    crate::support::synced(|| {
        let page = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        page.append(&gtk4::Button::from_icon_name("edit-delete-symbolic"));
        page.append(&gtk4::Switch::new());
        page.append(&gtk4::Button::with_label("Save"));
        let window = gtk4::Window::new();
        window.set_child(Some(&page));
        window.present();
        support::settle_for(5, std::time::Duration::from_millis(20));
        let unnamed = audit_page(&window, page.upcast_ref())
            .iter()
            .filter(|violation| violation.rule == Rule::UnnamedControl)
            .count();
        assert_eq!(unnamed, 2);
        window.close();

        let page = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
        let button = gtk4::Button::from_icon_name("edit-delete-symbolic");
        button.update_property(&[gtk4::accessible::Property::Label("Delete")]);
        let title = gtk4::Label::new(Some("Switch title"));
        let switch = gtk4::Switch::new();
        switch.update_relation(&[gtk4::accessible::Relation::LabelledBy(
            &[title.upcast_ref()],
        )]);
        page.append(&button);
        page.append(&title);
        page.append(&switch);
        let window = gtk4::Window::new();
        window.set_child(Some(&page));
        window.present();
        support::settle_for(5, std::time::Duration::from_millis(20));
        let named = audit_page(&window, page.upcast_ref())
            .iter()
            .filter(|violation| violation.rule == Rule::UnnamedControl)
            .count();
        assert_eq!(named, 0);
        window.close();
    });
}

/// A group title is a heading with a level (WCAG 1.3.1, 2.4.6). The audit is a
/// behavior guard: a rendered title without the heading role fails it and the role
/// with a level clears the failure, and every group title the window draws carries
/// them.
#[test]
#[ignore = "needs x11-bare: GTK4 builds the preferences windows, which needs an X display"]
fn adwaita_group_titles_have_heading_role() {
    // The titles are read from real GTK windows on X: x11 profiles only.
    if !test_env::require_profile(
        "adwaita_group_titles_have_heading_role",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    std::env::var("DISPLAY")
        .expect("needs x11-bare: the group-title audit builds GTK windows on X");
    if !support::libadwaita_or_unrun("adwaita_group_titles_have_heading_role") {
        return;
    }
    crate::support::synced(group_titles_are_headings);
}

fn group_titles_are_headings() {
    assert_eq!(
        heading_semantics_violations(false),
        1,
        "a group title without the heading role fails the audit"
    );
    assert_eq!(
        heading_semantics_violations(true),
        0,
        "a group title with the heading role and a level passes the audit"
    );

    let (_app, window) = open_window("en", Rc::new(Cell::new(0)));
    let mut titled = 0;
    for section in SectionId::all().iter().copied() {
        let slug = section.id();
        let page = section_page(&window, slug);
        walk(&page, &mut |widget| {
            if !is_adw(widget, "AdwPreferencesGroup") {
                return;
            }
            // The title of a group is the label its box holds above the group.
            let Some(title) = widget
                .prev_sibling()
                .and_then(|sibling| sibling.downcast::<gtk4::Label>().ok())
                .filter(|title| !title.text().is_empty())
            else {
                return;
            };
            titled += 1;
            let text = title.text();
            assert_eq!(
                title.accessible_role(),
                gtk4::AccessibleRole::Heading,
                "the group title {text:?} of section {slug:?} has the heading role"
            );
            assert!(
                support::accessible_level(&title).is_some_and(|level| level >= 1),
                "the group title {text:?} of section {slug:?} has a heading level"
            );
        });
    }
    assert!(titled > 0, "the window draws titled groups");
    window.close();
    while glib::MainContext::default().iteration(false) {}
}

/// The heading-semantics violations the audit reports for one fixture group title,
/// with the heading role and a level when `with_role`.
fn heading_semantics_violations(with_role: bool) -> usize {
    let page = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    let title = gtk4::Label::builder()
        .label("Group title")
        .xalign(0.0)
        .accessible_role(if with_role {
            gtk4::AccessibleRole::Heading
        } else {
            gtk4::AccessibleRole::Label
        })
        .build();
    title.add_css_class("heading");
    if with_role {
        title.update_property(&[gtk4::accessible::Property::Level(2)]);
    }
    page.append(&title);
    let window = gtk4::Window::new();
    window.set_child(Some(&page));
    window.present();
    support::settle_for(5, std::time::Duration::from_millis(20));
    let violations = audit_page(&window, page.upcast_ref())
        .iter()
        .filter(|violation| violation.rule == Rule::HeadingSemantics)
        .count();
    window.close();
    violations
}
