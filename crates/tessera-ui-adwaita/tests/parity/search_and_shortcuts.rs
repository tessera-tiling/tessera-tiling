// SPDX-License-Identifier: GPL-3.0-or-later
//! Search and shortcut parity of the libadwaita preferences chrome (`AdwLook`).
//!
//! The navigation search and the Shortcuts section
//! behave the same in `en` and `pt-BR`.
//!
//! - Filtering by a localized control term or section term lists the matching
//!   control, and choosing it jumps to its section.
//! - Clearing a non-empty query restores the normal section view and keeps the
//!   preferences window open.
//! - Editing a shortcut dispatches `SetShortcut`. An invalid accelerator is
//!   refused in the row (localized) without reaching the session; an
//!   accelerator the session refuses (a conflict) reveals the localized
//!   `AdwBanner`. Neither moves the section, and the row keeps the last
//!   confirmed accelerator.
//!
//! The widget tests need a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test search_and_shortcuts_parity -- --test-threads=1`.

use crate::support;

use crate::support::session::{application, banner, banner_text, has_label, open, search_entry};
use crate::support::{find_widget, named, section_stack, sidebar, sidebar_rows, wait_until};

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::{PreferencesChange, PreferencesModel, ShortcutAction, ShortcutActionExt};

const APP: &str = "AdwSearchShortcuts";

/// The accelerator the session accepts, and the one it refuses as a conflict.
const ACCEPTED: &str = "<Control><Alt>j";
const CONFLICTING: &str = "<Alt>k";

/// Whether `text` is drawn in `root`, not just present in a hidden widget.
fn shows(root: &gtk4::Widget, text: &str) -> bool {
    find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::Label>()
            .is_some_and(|label| label.text().as_str() == text && label.is_mapped())
    })
    .is_some()
}

/// Filters by the localized `query_id`, opens the result, then clears the
/// query. `expected` names the section the result must open; `None` takes the
/// best hit, wherever it is.
fn search_jumps_then_clear_restores(locale: &str, query_id: &str, expected: Option<&str>) {
    let localizer = Localizer::with_locale(locale);
    let query = localizer.text(query_id);
    assert_ne!(query, query_id, "{locale}: the catalog words {query_id}");

    // The window searches the index of the controls the model offers: a row the page does not
    // show is not in it, so a hit taken from the whole index may lead nowhere.
    let model = PreferencesModel::from_config(Settings::default(), &localizer);
    let hits = build_search_index(&localizer)
        .offered(&model)
        .search(&query);
    let hit = match expected {
        Some(slug) => hits.iter().find(|hit| hit.entry.section.id() == slug),
        None => hits.first(),
    }
    .unwrap_or_else(|| panic!("{locale}: '{query}' matches no control of {expected:?}"));
    let slug = hit.entry.section.id();

    let app = application(APP, &format!("search-{locale}-{query_id}"));
    let window = open(&app, locale, Rc::new(|_| Ok(())));
    let root = window.clone().upcast::<gtk4::Widget>();
    let list = sidebar(&root);
    let list_widget = list.clone().upcast::<gtk4::Widget>();
    let results_widget = support::search_results_list(&root)
        .expect("the window has its search results list")
        .upcast::<gtk4::Widget>();
    let entry = search_entry(&root, &localizer);
    let stack = section_stack(&root);
    assert!(wait_until(|| entry.is_mapped()));

    // Start on another section, so the jump is a real move.
    let away = SectionId::all()
        .iter()
        .map(|section| section.id())
        .find(|candidate| *candidate != slug)
        .unwrap();
    stack.set_visible_child_name(away);
    assert!(wait_until(
        || stack.visible_child_name().as_deref() == Some(away)
    ));

    let no_results = format!(
        "{} {}",
        localizer.text("ui-nav-search-no-results"),
        localizer.text("ui-nav-search-no-results-hint")
    );
    entry.set_text(&query);
    assert!(
        wait_until(|| has_label(&results_widget, &hit.entry.label)),
        "{locale}: the results do not list '{}' for '{query}'",
        hit.entry.label
    );
    assert!(
        !has_label(&results_widget, &no_results),
        "{locale}: a matching query also says there is no result"
    );
    for section in support::offered_sections() {
        assert!(
            has_label(&list_widget, &section.title(&localizer)),
            "{locale}: the sidebar lost {} while searching",
            section.id()
        );
    }

    // Choosing the result opens its section, where the control is anchored.
    let label = find_widget(&results_widget, &|w| {
        w.downcast_ref::<gtk4::Label>()
            .is_some_and(|l| l.text().as_str() == hit.entry.label)
    })
    .unwrap();
    let result = std::iter::successors(label.parent(), |w| w.parent())
        .find_map(|w| w.downcast::<gtk4::Button>().ok())
        .expect("the hit label belongs to a button");
    result.emit_clicked();
    assert!(
        wait_until(|| stack.visible_child_name().as_deref() == Some(slug)),
        "{locale}: the result did not open {slug}"
    );
    // One anchor stands for every command of the page and no control carries
    // it: the section opening is the jump.
    if hit.entry.anchor != "shortcuts.command" {
        named::<gtk4::Widget>(&root, &hit.entry.anchor);
    }

    // A query that matches nothing says so: one paragraph, the verdict and the way on.
    entry.set_text("zzqxjv");
    assert!(
        wait_until(|| has_label(&results_widget, &no_results)),
        "{locale}: no-results message missing"
    );

    // Clearing drops the results, keeps every section, and leaves the
    // window and the section the reader reached where they are.
    assert!(!entry.text().is_empty(), "{locale}: the query is set");
    entry.set_text("");
    for section in support::offered_sections() {
        assert!(
            wait_until(|| has_label(&list_widget, &section.title(&localizer))),
            "{locale}: clearing did not restore {}",
            section.id()
        );
    }
    assert!(
        wait_until(|| !has_label(&results_widget, &hit.entry.label)),
        "{locale}: the result outlived the query"
    );
    assert!(window.is_visible(), "{locale}: clearing closed the window");
    assert_eq!(app.windows().len(), 1, "{locale}: one preferences window");
    assert_eq!(
        stack.visible_child_name().as_deref(),
        Some(slug),
        "{locale}: clearing moved the section"
    );

    // The normal view navigates again.
    sidebar_rows(&list)[0].emit_activate();
    assert!(
        wait_until(
            || stack.visible_child_name().as_deref() == Some(support::offered_sections()[0].id())
        ),
        "{locale}: the sidebar is dead after clearing"
    );
    window.destroy();
}

/// The terms a search filters by, in two languages: a control term and a
/// section term, each with the section its hit belongs to.
const SEARCHES: [(&str, &str, Option<&str>); 4] = [
    ("en", "ui-search-entry-window-margins", None),
    ("pt-BR", "ui-search-entry-window-margins", None),
    ("en", "ui-tab-shortcuts", Some("shortcuts")),
    ("pt-BR", "ui-tab-shortcuts", Some("shortcuts")),
];

/// A localized term filters the results, the hit opens its section, and clearing the query
/// brings the section list back.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_localized_term_filters_jumps_and_clearing_restores_the_section_view() {
    if !support::require_adwaita_display(
        "a_localized_term_filters_jumps_and_clearing_restores_the_section_view",
    ) {
        return;
    }

    crate::support::synced(|| {
        for (locale, query_id, expected) in SEARCHES {
            search_jumps_then_clear_restores(locale, query_id, expected);
        }
    });
}

/// Records `key` with `state` on the shortcut row whose Change button is
/// `change`: "Change" starts the recording in the row, and the press goes to
/// the button's key controllers the way GTK delivers it; the combination is
/// confirmed at once.
fn record(change: &gtk4::Button, key: gtk4::gdk::Key, state: gtk4::gdk::ModifierType) {
    change.emit_clicked();
    press(change, key, state);
}

/// Delivers one key press to the key controllers of `change`.
fn press(change: &gtk4::Button, key: gtk4::gdk::Key, state: gtk4::gdk::ModifierType) {
    let controllers = change.observe_controllers();
    for index in 0..controllers.n_items() {
        if let Some(controller) = controllers
            .item(index)
            .and_then(|item| item.downcast::<gtk4::EventControllerKey>().ok())
            && controller.emit_by_name::<bool>("key-pressed", &[&key, &0_u32, &state])
        {
            break;
        }
    }
}

/// Edits a shortcut two ways: accepted, refused as a conflict. (A recorded
/// combination is always a valid accelerator, so there is no invalid text.)
fn shortcut_edits_dispatch_and_conflicts_show_the_banner(locale: &str) {
    use gtk4::gdk::{Key, ModifierType};

    let localizer = Localizer::with_locale(locale);
    let action = ShortcutAction::ALL[0];
    let anchor = format!("shortcuts.{}", action.action_id());
    let control = localizer.text(action.message_id());
    let unsaved = localizer.text("ui-preference-draft-not-saved");
    let conflict = localizer.text("error-config-shortcut-no-free-modifier-group");
    for (id, text) in [
        ("ui-preference-draft-not-saved", &unsaved),
        ("error-config-shortcut-no-free-modifier-group", &conflict),
    ] {
        assert_ne!(text, id, "{locale}: the catalog words {id}");
    }

    let app = application(APP, &format!("shortcuts-{locale}"));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let refusing = Rc::new(Cell::new(false));
    let window = open(&app, locale, {
        let reported = Rc::clone(&reported);
        let refusing = Rc::clone(&refusing);
        let conflict = conflict.clone();
        Rc::new(move |change| {
            reported.borrow_mut().push(change);
            if refusing.get() {
                Err(tessera_ui::ChangeFailure::Rejected(conflict.clone()))
            } else {
                Ok(())
            }
        })
    });
    let root = window.clone().upcast::<gtk4::Widget>();
    let stack = section_stack(&root);
    stack.set_visible_child_name("shortcuts");
    let change_button: gtk4::Button = named(&root, &anchor);
    assert!(
        wait_until(|| change_button.is_mapped()),
        "{locale}: row is drawn"
    );
    let button = &change_button;
    let row = button
        .ancestor(gtk4::ListBoxRow::static_type())
        .expect("the recorder sits in the row of its command");
    // Idle, the recorder spells the combination as keycap pills under the button, not as its label.
    let shown = || {
        button.label().map(String::from).unwrap_or_else(|| {
            let mut texts = Vec::new();
            support::texts_under(button.upcast_ref(), &mut texts);
            texts.concat()
        })
    };
    let change_name = {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("action", control.as_str());
        localizer.text_with("ui-shortcut-change-for", &args)
    };
    assert!(
        !gtk4::test_accessible_has_relation(button, gtk4::AccessibleRelation::LabelledBy),
        "{locale}: the Change button is not overridden by row LabelledBy"
    );
    assert!(
        support::accessible_label_is(button, &change_name),
        "{locale}: the Change button carries the imperative verb 'Change'"
    );
    let section = || stack.visible_child_name().map(|name| name.to_string());
    let change = |accelerator: &str| PreferencesChange::SetShortcut {
        shortcut: action,
        accelerator: accelerator.to_owned(),
    };

    // An accepted edit dispatches the change and stays quiet.
    record(
        button,
        Key::j,
        ModifierType::CONTROL_MASK | ModifierType::ALT_MASK,
    );
    assert_eq!(
        *reported.borrow(),
        [change(ACCEPTED)],
        "{locale}: the accepted edit dispatches exactly SetShortcut"
    );
    let confirmed = shown();
    // The recorder shows the combination the session holds, in the desktop language's key names.
    assert!(
        !confirmed.is_empty(),
        "{locale}: the recorder shows no combination"
    );
    assert!(
        // The band may say what the session cannot do (no portal); it says nothing of the edit.
        banner_text(&root).is_none_or(|said| !said.contains(&control) && !said.contains(&conflict)),
        "{locale}: an accepted edit reveals no banner: {:?}",
        banner_text(&root)
    );

    // A conflict the session refuses reveals the localized banner.
    refusing.set(true);
    record(button, Key::k, ModifierType::ALT_MASK);
    assert_eq!(
        reported.borrow().last(),
        Some(&change(CONFLICTING)),
        "{locale}: the conflicting edit was not dispatched"
    );
    assert!(
        wait_until(|| banner_text(&root).is_some()),
        "{locale}: a refused shortcut left no banner"
    );
    // The banner sits inside the section above its controls, beside the sidebar:
    // it covers neither the shortcut row nor the sidebar, whatever the length of what it says.
    support::settle_for(30, std::time::Duration::from_millis(10));
    let banner_rect = banner(&root)
        .expect("the banner shows")
        .compute_bounds(&root)
        .expect("the banner is laid out");
    for (name, covered) in [
        ("row", row.clone()),
        (
            "sidebar",
            sidebar(&root)
                .ancestor(gtk4::ScrolledWindow::static_type())
                .expect("the sidebar list scrolls"),
        ),
    ] {
        let rect = covered.compute_bounds(&root).expect("the part is laid out");
        let overlap = banner_rect
            .intersection(&rect)
            .map_or(0.0, |overlap| overlap.height());
        assert!(
            overlap < 1.0,
            "{locale}: the banner {banner_rect:?} covers the {name} {rect:?} by {overlap} px"
        );
    }
    let title = banner_text(&root).expect("the banner says why");
    for part in [&control, &unsaved, &conflict] {
        assert!(
            title.contains(part.as_str()),
            "{locale}: the banner '{title}' lacks '{part}'"
        );
    }
    // A refusal of the session is the banner's to say, not a line under the row.
    assert!(
        !shows(&row, &conflict),
        "{locale}: the row repeats the refusal of the session"
    );
    assert_eq!(
        shown(),
        confirmed,
        "{locale}: the refused accelerator replaced the confirmed one"
    );
    assert_eq!(
        section().as_deref(),
        Some("shortcuts"),
        "{locale}: the refusal moved the section"
    );
    window.destroy();
}

/// A shortcut edit dispatches, and a refused one shows the banner, in every language tested.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn shortcut_edits_and_conflicts_in_every_language() {
    if !support::require_adwaita_display("shortcut_edits_and_conflicts_in_every_language") {
        return;
    }

    crate::support::synced(|| {
        for locale in ["en", "pt-BR"] {
            shortcut_edits_dispatch_and_conflicts_show_the_banner(locale);
        }
    });
}
