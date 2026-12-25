// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK shell of the lateral navigation: the section list, the search
//! field, and the results.
//!
//! The section table, the search index, and the matching rules it renders are
//! toolkit-neutral and live in `tessera_ui::preferences::navigation`.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use super::widgets::announce_on_window;
use super::widgets::common::set_description;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::Design;
use tessera_ui::preferences::navigation::{
    NavRow, NavigationSearch, SearchEntry, SearchIndex, SearchMatch, SectionId, navigation_rows,
    result_to_open,
};
use tessera_ui::preferences::pages::shell::NavBadge;
use tessera_ui::preferences::pages::state::Escape;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Measure, Spacing};

use crate::peers::px;
use tessera_ui_tables::gtk::GnomeHig;

mod search;
mod sections;
use search::*;
use sections::*;

/// A gap of the toolkit's spacing table, as GTK takes it.
fn gap(name: Spacing) -> i32 {
    px(GnomeHig.spacing(name))
}

/// The lateral navigation: the section list, the search field, and the results.
///
/// The list keeps every section visible, so the reader never loses their
/// place. The search field narrows the list down; picking a result opens the
/// section and moves the focus to the control it names.
pub struct NavigationShell {
    /// The widget holding the section list.
    pub root: gtk4::Box,
    /// The search bar the window places in the sidebar above the sections: the field
    /// with its shortcut hint inside, the hidden count of results, and the popover
    /// that floats the results over the page.
    pub search_bar: gtk4::Box,
    /// The search entry.
    pub search: gtk4::SearchEntry,
    /// The list of the sections, always visible.
    pub list: gtk4::ListBox,
    /// The list of the results of the search, in a popover under the field while a
    /// query is typed.
    pub results: gtk4::ListBox,
    /// The query the core holds: the typed text is sent to it as an edit, and the results and
    /// the hint follow from it.
    pub state: Rc<RefCell<NavigationSearch>>,
    /// The shortcut hint inside the field; shown from the core state.
    hint: gtk4::Label,
    /// The section the window shows: what the list highlights again when a search ends.
    active: Rc<Cell<SectionId>>,
    index: Rc<RefCell<SearchIndex>>,
    /// The design of the look the shell was built for.
    pub(super) design: Design,
}

impl NavigationShell {
    /// Builds the shell and reports the chosen section or result.
    ///
    /// `on_section` opens a section; `on_result` opens the section of a
    /// result and asks the window to move the focus to its control.
    pub fn build(
        localizer: Rc<Localizer>,
        index: SearchIndex,
        initial: SectionId,
        on_section: impl Fn(SectionId) + 'static,
        on_result: impl Fn(&SearchEntry) + 'static,
    ) -> Self {
        Self::build_for(
            localizer,
            index,
            initial,
            on_section,
            on_result,
            Design::Gnome,
        )
    }

    /// [`build`] for a look. XFCE draws the narrower rule (8 above, 2 below); every other look
    /// draws the GNOME rule (10 above, 4 below).
    pub fn build_for(
        localizer: Rc<Localizer>,
        index: SearchIndex,
        initial: SectionId,
        on_section: impl Fn(SectionId) + 'static,
        on_result: impl Fn(&SearchEntry) + 'static,
        design: Design,
    ) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, gap(Spacing::Related));
        // The window names the product in its own header, so the list starts at the first
        // section: the sidebar has no title row of its own. The sidebar column of the shell
        // tree pads and sizes it.

        let search = gtk4::SearchEntry::new();
        crate::preferences::widgets::common::hold_input_method_while_realized(&search);
        // The choice popovers carry search entries of their own, with GTK's own "Search"
        // placeholder: the name tells this field from them.
        search.set_widget_name("navigation-search");
        // The field keeps no width of its own: the sidebar column follows the width the
        // table gives it and its section names, not the 20 characters the text would ask.
        search.set_property("width-chars", 0i32);
        search.set_property(
            "max-width-chars",
            px(GnomeHig.metric(Measure::SearchEntryChars)),
        );
        search.set_placeholder_text(Some(&localizer.text("ui-nav-search-placeholder")));
        search.set_tooltip_text(Some(&localizer.text("ui-nav-search-label")));
        search.update_property(&[gtk4::accessible::Property::Label(
            &localizer.text("ui-nav-search-label"),
        )]);
        let status = gtk4::Label::new(Some(""));
        status.set_accessible_role(gtk4::AccessibleRole::Status);
        status.set_xalign(0.0);
        status.add_css_class("caption");
        // The results list sits in a popover under the field, over the page, and the
        // sections stay visible while the reader searches.
        let results = gtk4::ListBox::builder()
            .name("search-results")
            .selection_mode(gtk4::SelectionMode::None)
            .show_separators(false)
            .visible(false)
            .build();
        results.add_css_class("navigation-results");
        let list = gtk4::ListBox::builder()
            .selection_mode(gtk4::SelectionMode::Single)
            .show_separators(false)
            .build();
        list.add_css_class("navigation-sidebar");
        install_group_headers(&list, &localizer, design);
        // The entry controls the results it fills and leaves the sections alone
        // (WCAG 1.3.1).
        search.update_relation(&[gtk4::accessible::Relation::Controls(
            &[results.upcast_ref()],
        )]);

        root.append(&list);
        let state = Rc::new(RefCell::new(NavigationSearch::default()));
        // GtkSearchEntry binds Escape to `stop-search` and nothing else, so the key never
        // reaches the window's Escape controller: the core answers it. A query it clears is
        // shown again from the core, and with nothing typed the Escape goes on and the window
        // closes. The field never reads its own text for it.
        search.connect_stop_search({
            let state = Rc::clone(&state);
            move |entry| {
                let answer = state.borrow_mut().on_escape();
                if answer == Escape::Pass {
                    if let Some(window) = entry
                        .root()
                        .and_then(|root| root.downcast::<gtk4::Window>().ok())
                    {
                        window.close();
                    }
                } else {
                    // Copied out: setting the text sends the edit back to the core.
                    let query = state.borrow().query().to_owned();
                    entry.set_text(&query);
                }
            }
        });
        let (search_bar, hint) = build_search_bar(&localizer, &search, &status, &results, &state);

        let keys = vertical_arrows(&[list.clone(), results.clone()]);
        root.add_controller(keys);
        // The results float in a popover, outside the sidebar's tree: their rows get the keys here.
        results.add_controller(vertical_arrows(&[list.clone(), results.clone()]));

        let shell = Self {
            root,
            search_bar,
            search: search.clone(),
            list,
            results,
            state,
            hint,
            active: Rc::new(Cell::new(initial)),
            index: Rc::new(RefCell::new(index)),
            design,
        };

        // The handlers live in shared cells, so the redraws triggered by the
        // search can reach them without borrowing the builder arguments.
        let on_section: Rc<dyn Fn(SectionId)> = Rc::new({
            let active = Rc::clone(&shell.active);
            move |section| {
                active.set(section);
                on_section(section);
            }
        });
        // Opening a result opens its section, so the section list highlights it too.
        let on_result: Rc<dyn Fn(&SearchEntry)> = Rc::new({
            let active = Rc::clone(&shell.active);
            let list = shell.list.downgrade();
            let search = search.downgrade();
            move |entry| {
                active.set(entry.section);
                if let Some(list) = list.upgrade() {
                    select_section(&list, entry.section);
                }
                on_result(entry);
                // The popover does not hide by itself, so it would stay over the opened page.
                if let Some(search) = search.upgrade() {
                    search.set_text("");
                }
            }
        });

        render_sections(&shell.list, &localizer, shell.active.get());
        // Enter, Space and a click all reach the row through `row-activated`.
        // Result rows are not activatable: their button opens them.
        shell.list.connect_row_activated({
            let on_section = Rc::clone(&on_section);
            move |list, row| {
                let name = row.widget_name();
                if let Some(section) = SectionId::all().iter().find(|s| s.id() == name) {
                    select_section(list, *section);
                    on_section(*section);
                }
            }
        });

        // Return opens the first result. The query is already the typed text, also when the list
        // still waits for `search-changed`.
        search.connect_activate({
            let index = Rc::clone(&shell.index);
            let state = Rc::clone(&shell.state);
            let on_result = Rc::clone(&on_result);
            move |_| {
                let hits = state.borrow().results(&index.borrow());
                if let Some(hit) = result_to_open(&hits, None) {
                    on_result(&hit.entry);
                }
            }
        });

        // The results appear in the popover under the field as the reader types, without
        // waiting for a confirmation key, and the sections stay where they are.
        // Updated on debounced search-changed.
        search.connect_search_changed({
            let localizer = Rc::clone(&localizer);
            let index = Rc::clone(&shell.index);
            let results = shell.results.clone();
            let state = Rc::clone(&shell.state);
            let status = status.clone();
            let on_result = Rc::clone(&on_result);

            move |entry| {
                let state = state.borrow();

                if state.is_blank() {
                    results.remove_all();
                    results.set_visible(false);
                    status.set_label("");

                    return;
                }

                let hits = state.results(&index.borrow());
                let count = tessera_ui::preferences::navigation::navigation_result_count(
                    &localizer,
                    hits.len(),
                );
                status.set_label(&count);
                // A Status label changed in place is not spoken by GTK, and an unrealized
                // context drops announcements, so speak politely from the window while
                // the focus stays in the entry (WCAG 4.1.3).
                announce_on_window(entry.upcast_ref(), &count);
                render_results(&results, &localizer, &hits, &on_result);
            }
        });
        shell
    }

    /// Sets the query in the core and redraws the hint from it.
    pub fn set_query(&self, query: &str) {
        update_query(&self.state, &self.hint, query);
    }

    /// Marks `section` as the current one in the section list.
    ///
    /// The selected row carries the explicit colors of the preferences style
    /// (`style.rs`), so its contrast does not depend on the theme or on the
    /// container the theme gives the sidebar.
    pub fn mark_active(&self, section: SectionId) {
        self.active.set(section);
        select_section(&self.list, section);
    }

    /// Refresh both selectors and the current query when the offered entries change.
    pub(super) fn follow_model(&self, words: &Localizer, model: &tessera_ui::PreferencesModel) {
        let next = tessera_ui::preferences::navigation::build_search_index(words).offered(model);
        if *self.index.borrow() == next {
            return;
        }
        self.index.replace(next);
        render_sections(&self.list, words, self.active.get());
        self.offer_only(|section| section.offered(model));
        if !self.state.borrow().is_blank() {
            self.search.emit_by_name::<()>("search-changed", &[]);
        }
    }

    /// Removes the row of each section `offered` refuses: the window lists only the sections its
    /// model offers.
    pub fn offer_only(&self, offered: impl Fn(SectionId) -> bool) {
        let mut child = self.list.first_child();
        while let Some(widget) = child {
            child = widget.next_sibling();
            if let Some(row) = widget.downcast_ref::<gtk4::ListBoxRow>()
                && SectionId::from_id(&row.widget_name()).is_some_and(|section| !offered(section))
            {
                self.list.remove(row);
            }
        }
    }

    /// Shows on each section row the badge `badges` holds for it, and hides the pill of the rest.
    pub fn set_badges(&self, localizer: &Localizer, badges: &BTreeMap<SectionId, NavBadge>) {
        let mut child = self.list.first_child();
        while let Some(row) = child {
            child = row.next_sibling();
            let Some(section) = SectionId::from_id(&row.widget_name()) else {
                continue;
            };
            let Some(pill) = row
                .downcast_ref::<gtk4::ListBoxRow>()
                .and_then(|row| row.child())
                .and_then(|content| content.last_child())
                .and_downcast::<gtk4::Label>()
            else {
                continue;
            };
            match badges.get(&section) {
                Some(badge) => {
                    let text = badge.text.resolve(localizer);
                    pill.set_label(&text);
                    for class in crate::peers::factory::nav_badge_classes() {
                        pill.remove_css_class(class);
                    }
                    pill.add_css_class(crate::peers::factory::nav_badge_class(badge.level));
                    // The core's words are read with the name of the row, not the pill.
                    pill.update_state(&[gtk4::accessible::State::Hidden(true)]);
                    let spoken = badge.spoken.resolve(localizer);
                    row.update_property(&[gtk4::accessible::Property::Description(&spoken)]);
                    pill.set_visible(true);
                }
                None => {
                    pill.set_visible(false);
                    row.reset_property(gtk4::AccessibleProperty::Description);
                }
            }
            row.update_property(&[gtk4::accessible::Property::Label(&section.title(localizer))]);
        }
    }

    /// Moves the keyboard focus to the selected row of the list, or to the
    /// first row when none is selected.
    pub fn focus_active(&self) {
        let first = self.list.first_child().and_downcast::<gtk4::ListBoxRow>();
        if let Some(target) = self
            .list
            .selected_row()
            .or(first)
            .as_ref()
            .and_then(focus_target)
        {
            // The ring stays off until a key is used: a window opened by a click or a launcher
            // draws no ring, as the prototype does; the focus is there for the keyboard.
            target.grab_focus();
        }
    }
}

#[cfg(test)]
mod tests;
