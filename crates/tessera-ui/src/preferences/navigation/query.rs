// SPDX-License-Identifier: GPL-3.0-or-later
//! The query of the navigation search: state the core holds, so a library sends the typed text
//! as an edit and draws what this answers, never reads its field back.

use super::{SearchIndex, SearchMatch};
use crate::preferences::chord::accelerator_of;
use crate::provider::Design;
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::recorder::RawKeyStroke;
use crate::tray::TrayShortcut;
use crate::view_model::pages::Escape;

/// The node of the search field in the window's sidebar, the one `shell` declares.
pub fn search_node() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("sidebar")
        .child("search")
}

/// The clear mark of the search field: declared while a query is typed.
pub fn search_clear_node() -> NodeId {
    search_node().child("clear")
}

/// The keys that start the search in `design`, in accelerator syntax.
pub const fn search_accelerator(design: Design) -> &'static str {
    match design {
        Design::MacOs => "<Super>k",
        Design::Windows | Design::Gnome | Design::Kde | Design::Xfce => "<Control>k",
    }
}

/// The shortcut the search field shows as its hint; [`starts_search`] answers to the same keys.
pub fn search_shortcut(design: Design) -> Option<TrayShortcut> {
    TrayShortcut::parse(search_accelerator(design))
}

/// Whether the search key is live: not while a shortcut is `recorded` or a question `asks`.
/// A toolkit that matches the key by itself asks this; one that reports the press asks
/// [`starts_search`].
#[must_use]
pub const fn search_listens(recorded: bool, asks: bool) -> bool {
    !recorded && !asks
}

/// Whether the press `stroke` puts the focus into the search field: the keys of the hint and no
/// other modifier, while [`search_listens`].
pub fn starts_search(design: Design, stroke: &RawKeyStroke, recorded: bool, asks: bool) -> bool {
    stroke.pressed
        && search_listens(recorded, asks)
        && accelerator_of(stroke.mods, stroke.key).as_deref() == Some(search_accelerator(design))
}

/// What Return in the search field opens: the result the reader marked, else the first one.
/// Without a result it opens nothing, and the field keeps the focus.
pub fn result_to_open<T>(results: &[T], marked: Option<usize>) -> Option<&T> {
    result_index_to_open(results.len(), marked).map(|index| &results[index])
}

/// The index Return opens, when a native result model owns the rows.
pub fn result_index_to_open(len: usize, marked: Option<usize>) -> Option<usize> {
    let index = marked.unwrap_or(0);
    (index < len).then_some(index)
}

/// The navigation search query and what follows from it.
#[derive(Clone, Debug, Default)]
pub struct NavigationSearch {
    query: String,
}

impl NavigationSearch {
    /// The typed text arrives as an edit.
    pub fn set_query(&mut self, query: &str) {
        self.query = query.to_owned();
    }

    /// Escape in the search field: a typed query is cleared and the answer is the field, which
    /// the library refreshes to show it empty; with nothing typed the Escape goes on
    /// ([`Escape::Pass`]) and the window closes.
    pub fn on_escape(&mut self) -> Escape {
        if self.query.is_empty() {
            return Escape::Pass;
        }
        self.query.clear();
        Escape::Refresh(search_node())
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    /// A shortcut with its own slot stays beside the clear action.
    pub fn hint_visible(&self) -> bool {
        true
    }

    /// Visibility when the shortcut overlays the native clear action.
    pub fn overlay_hint_visible(&self) -> bool {
        super::SearchPresentation::overlay_hint(self.query())
    }

    /// A blank query shows no results and no count.
    pub fn is_blank(&self) -> bool {
        self.query.trim().is_empty()
    }

    /// The results of the query; none while it is blank.
    pub fn results(&self, index: &SearchIndex) -> Vec<SearchMatch> {
        index.search(&self.query)
    }

    /// The results of the query together with the total match count before truncation.
    pub fn results_with_total(&self, index: &SearchIndex) -> (Vec<SearchMatch>, usize) {
        index.search_with_total(&self.query)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{SearchPopupUpdate, SearchPresentation};
    use super::{result_to_open, search_shortcut, starts_search};
    use crate::preferences::chord::{ChordKey, ChordMods};
    use crate::provider::Design;
    use crate::toolkit::recorder::RawKeyStroke;

    fn press(key: char, mods: ChordMods) -> RawKeyStroke {
        RawKeyStroke {
            key: ChordKey::Char(key),
            mods,
            pressed: true,
        }
    }

    #[test]
    fn the_keys_of_the_hint_and_no_others_start_the_search() {
        for design in [
            Design::MacOs,
            Design::Windows,
            Design::Gnome,
            Design::Kde,
            Design::Xfce,
        ] {
            let hint = search_shortcut(design).expect("the shortcut parses");
            assert_eq!(hint.super_key, design == Design::MacOs);
            let keys = ChordMods {
                control: hint.control,
                alt: hint.alt,
                shift: hint.shift,
                super_key: hint.super_key,
            };
            let starts = |stroke| starts_search(design, &stroke, false, false);
            assert!(starts(press('k', keys)), "{design:?}");
            assert!(!starts(press('j', keys)));
            assert!(!starts(press('k', ChordMods::default())));
            assert!(!starts(press(
                'k',
                ChordMods {
                    shift: true,
                    ..keys
                }
            )));
            assert!(!starts(press('k', ChordMods { alt: true, ..keys })));
            let released = RawKeyStroke {
                pressed: false,
                ..press('k', keys)
            };
            assert!(!starts(released));
            assert!(!starts_search(design, &press('k', keys), true, false));
            assert!(!starts_search(design, &press('k', keys), false, true));
        }
    }

    #[test]
    fn return_opens_the_marked_result_or_the_first() {
        assert_eq!(result_to_open::<char>(&[], None), None);
        assert_eq!(result_to_open(&['a', 'b'], None), Some(&'a'));
        assert_eq!(result_to_open(&['a', 'b'], Some(1)), Some(&'b'));
    }
    #[test]
    fn navigation_search_stops_at_the_ends_and_marks_first_from_the_field() {
        assert_eq!(SearchPresentation::step(-1, 3, true), 0);
        assert_eq!(SearchPresentation::step(-1, 3, false), 0);
        assert_eq!(SearchPresentation::step(0, 3, false), 0);
        assert_eq!(SearchPresentation::step(1, 3, true), 2);
        assert_eq!(SearchPresentation::step(2, 3, true), 2);
        assert_eq!(SearchPresentation::step(2, 3, false), 1);
    }

    #[test]
    fn search_rebuild_does_not_steal_the_keyboard_or_open_in_a_compact_window() {
        use SearchPopupUpdate::{Hide, Keep, Refresh};
        assert_eq!(SearchPresentation::update_popup(false, false, false), Keep);
        assert_eq!(
            SearchPresentation::update_popup(true, false, false),
            Refresh
        );
        assert_eq!(SearchPresentation::update_popup(true, true, false), Hide);
        assert_eq!(SearchPresentation::update_popup(true, false, true), Hide);
    }

    #[test]
    fn search_keeps_marked_results_and_updates_queries_before_activation() {
        let hits = ["Window gaps · Spacing", "Window padding · Spacing"];
        assert_eq!(
            SearchPresentation::marked(&hits, hits[1], |hit| hit),
            Some(1)
        );
        assert_eq!(SearchPresentation::marked(&hits, "window", |hit| hit), None);
        assert!(!SearchPresentation::edits_query("window", hits[1], Some(1)));
        assert!(!SearchPresentation::edits_query("window", "window", None));
        assert!(SearchPresentation::edits_query("window", "window p", None));
        assert_eq!(
            SearchPresentation::suggestion("Window gaps", "Spacing"),
            hits[0]
        );
    }

    #[test]
    fn search_popup_stays_inside_the_available_room() {
        assert_eq!(SearchPresentation::popup_width(360, 700, 24), 360);
        assert_eq!(SearchPresentation::popup_width(360, 350, 24), 302);
        assert_eq!(SearchPresentation::popup_height(8, 24), 192);
    }
}
