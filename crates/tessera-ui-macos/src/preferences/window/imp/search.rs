// SPDX-License-Identifier: GPL-3.0-or-later
//! The search box of the window, the list of its hits and what opening a hit does.

use super::*;
use crate::peers::EscapeHook;
use tessera_ui::Design;
use tessera_ui::preferences::navigation::{
    NavigationSearch, SearchIndex, search_listens, search_node, search_shortcut,
};
use tessera_ui::preferences::pages::shell::ShellSearch;
use tessera_ui::preferences::pages::state::Escape;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::tray::TrayShortcut;

/// The shortcut and displayed hint both come from this core shortcut.
fn focus_shortcut() -> TrayShortcut {
    search_shortcut(Design::MacOs).expect("the search shortcut is valid")
}

/// The key combination the search field shows as a hint.
fn focus_hint() -> String {
    let shortcut = focus_shortcut();
    let mut hint = String::new();
    for (enabled, glyph) in [
        (shortcut.control, "⌃"),
        (shortcut.alt, "⌥"),
        (shortcut.shift, "⇧"),
        (shortcut.super_key, "⌘"),
    ] {
        if enabled {
            hint.push_str(glyph);
        }
    }
    hint.push_str(&shortcut.key.to_uppercase());
    hint
}

/// The keys the search box hands the list: Return opens the hit the core names, the down arrow
/// enters the list, and leaving the box takes the list away unless the list took the keys.
fn search_keys() -> SearchKeys {
    SearchKeys {
        submit: Box::new(|| {
            let first = PREFS.with_borrow(|prefs| prefs.as_ref()?.results.first_run());
            if let Some(run) = first {
                run();
            }
        }),
        down: Box::new(|| {
            PREFS.with_borrow(|prefs| {
                if let Some(prefs) = prefs {
                    // `false`: nothing to enter or the hit cannot take keys; the box keeps them.
                    let _ = prefs.results.focus_first();
                }
            });
        }),
        ended: Box::new(|| {
            PREFS.with_borrow(|prefs| {
                if let Some(prefs) = prefs
                    && !prefs.results.has_keys()
                {
                    prefs.results.hide();
                }
            });
        }),
    }
}

/// Escape goes to the core, which clears a typed query or lets the window close; the box and
/// the list then show the query the core holds (`WindowCommand::ClearSearch`).
fn escape_hook() -> EscapeHook {
    Rc::new(|| {
        super::post(WindowInput::Escape);
        // The window decides what Escape does: the box has nothing left to answer.
        Escape::Closed
    })
}

/// Shows the hits of the core's popup (or its message) under the box.
fn show_popup(prefs: &Prefs, mtm: MainThreadMarker, popup: &TreeNode, texts: &Localizer) {
    let say = |node: &TreeNode| node.text.as_ref().map(|text| text.resolve(texts));
    let items: Vec<Item> = popup
        .children
        .iter()
        .filter(|node| node.kind == NodeKind::ListRow)
        .filter_map(|hit| {
            let section = hit.opens?;
            let _ = hit.children.first()?.text.as_ref()?;
            let anchor = hit.anchor.clone()?;
            Some(Item {
                label: say(hit)?,
                page: hit.summary.as_ref()?.resolve(texts),
                run: Rc::new(move || open_hit(section, &anchor)),
            })
        })
        .collect();
    if items.is_empty() {
        let notes: Vec<String> = popup
            .children
            .iter()
            .filter(|node| node.kind == NodeKind::Note)
            .filter_map(say)
            .collect();
        prefs
            .results
            .show_message(mtm, prefs.search.view(), &notes.join(" "));
    } else {
        prefs.results.show_items(mtm, prefs.search.view(), &items);
    }
}

/// The search box with its ⌘K shortcut and the results list it shows. Returns the box, the
/// list, and the shortcut button the window keeps.
pub(super) fn search_bar(
    ctx: &controls::Context,
    localizer: &Localizer,
    model: &PreferencesModel,
    mtm: MainThreadMarker,
    root: &Retained<NSView>,
) -> (
    SearchBox,
    Results,
    Button,
    Rc<std::cell::RefCell<SearchIndex>>,
    Rc<std::cell::RefCell<NavigationSearch>>,
) {
    // The language chosen under the window words the index again, in place.
    let searched = Rc::new(std::cell::RefCell::new(
        crate::preferences::pages::search_index(localizer, model),
    ));
    let index = Rc::clone(&searched);
    let state = Rc::new(std::cell::RefCell::new(NavigationSearch::default()));
    let typed = Rc::clone(&state);
    let hit_ctx = ctx.clone();
    let keys = search_keys();
    let escape = escape_hook();
    let hint = focus_hint();
    let search = search_box_hinted(
        mtm,
        &localizer.text("ui-nav-search-placeholder"),
        Some(&hint),
        Some(keys),
        Some(escape),
        move |query| {
            // The core holds the query and declares the popup (hits, count, message) and the
            // hint; the field only sends the text and the list shows the nodes.
            typed.borrow_mut().set_query(query);
            super::post(WindowInput::Search(query.to_owned()));
            PREFS.with_borrow(|prefs| {
                let Some(prefs) = prefs else { return };
                refresh_results(prefs, mtm, &hit_ctx);
            });
        },
        model.drawn,
    );
    // The box starts blank: the core says whether the hint shows then.
    search.set_hint_visible(state.borrow().hint_visible());
    let focus_search = shortcut_button(mtm, &focus_shortcut().key, || {
        let listens = APP.with_borrow(|app| {
            app.as_ref().is_some_and(|app| {
                let window = app.controller.borrow();
                search_listens(window.recording(), window.asks())
            })
        });
        if !listens {
            return;
        }
        PREFS.with_borrow(|prefs| {
            if let Some(prefs) = prefs.as_ref().filter(|prefs| !prefs.compact) {
                focus_view(prefs.search.field());
            }
        });
    });
    root.addSubview(focus_search.view());
    // Escape in the list takes it away and gives the keys back to the box.
    let results = Results::new(
        mtm,
        search_node().child("popup"),
        || {
            PREFS.with_borrow(|prefs| {
                if let Some(prefs) = prefs {
                    prefs.results.hide();
                    focus_view(prefs.search.field());
                }
            });
        },
        model.drawn,
        localizer,
    );
    (search, results, focus_search, index, state)
}

/// Opens the page of a search hit and focuses its control.
fn open_hit(section: SectionId, anchor: &str) {
    PREFS.with_borrow(|prefs| {
        if let Some(prefs) = prefs {
            prefs.results.hide();
        }
    });
    super::search_hit(section, anchor);
}

pub(super) fn refresh_results(prefs: &Prefs, mtm: MainThreadMarker, hit_ctx: &controls::Context) {
    let (hint, popup) = {
        let query = prefs.search_state.borrow();
        let tree = super::with_shell(|shell| {
            // Only the hint and the popup of this tree are read, not the sidebar.
            shell_tree(
                shell,
                |_| true,
                None,
                Some(ShellSearch {
                    query: &query,
                    index: &prefs.search_index.borrow(),
                    shortcut: focus_shortcut(),
                }),
            )
        });
        let Some(tree) = tree else { return };
        let search = search_node();
        (
            tree.get(&search.child("hint")).is_some(),
            tree.get(&search.child("popup")).cloned(),
        )
    };
    prefs.search.set_hint_visible(hint);
    let Some(popup) = popup.filter(|popup| !popup.children.is_empty()) else {
        prefs.results.hide();
        return;
    };
    show_popup(prefs, mtm, &popup, &hit_ctx.spoken());
    // What the core declares live in the popup (the count, the message) is told by
    // the realizer, once for each change.
    prefs.results.tell(
        popup
            .children
            .iter()
            .filter(|node| node.live.is_some())
            .cloned()
            .collect(),
        &hit_ctx.spoken(),
    );
}
