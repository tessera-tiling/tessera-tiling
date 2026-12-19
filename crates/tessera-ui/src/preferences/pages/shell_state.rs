// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the Preferences window the core owns: the page it shows, the sidebar
//! row that makes selected, whether the permissions page is listed and open, whether the window
//! is narrow, and what phase it is in ([`WindowPhase`]).
//!
//! A library reads it to draw the shell ([`shell`](super::shell::shell)) and tells it what the
//! reader did: a press on a nav row ([`ShellState::on_edit`]), the width of the window
//! ([`ShellState::set_width`]). It keeps no page, no selection and no form of its own, and it
//! picks no opening page: the window the reader closed opens on [`OPENING_PAGE`] again.

use std::cell::Cell;

use super::nav::permission_item_id;
use super::shell::nav_item_id;
use crate::preferences::edit::Edit;
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::WindowSpec;
use crate::{PERMISSIONS_PAGE, SectionId};

/// The page a new Preferences window opens on: Areas and windows, whatever row it is in the
/// sidebar.
pub const OPENING_PAGE: SectionId = SectionId::Session;

/// Which page the window shows and how wide it is. One value per window: its readers share it.
#[derive(Debug)]
pub struct ShellState {
    shown: Cell<SectionId>,
    width: Cell<u32>,
    permission_listed: Cell<bool>,
    permission_open: Cell<bool>,
}

impl Default for ShellState {
    /// A window that opens on [`OPENING_PAGE`] and has reported no width yet, so it is in the
    /// compact form, as [`WindowSession`](crate::preferences::WindowSession) starts.
    fn default() -> Self {
        Self {
            shown: Cell::new(OPENING_PAGE),
            width: Cell::new(0),
            permission_listed: Cell::new(false),
            permission_open: Cell::new(false),
        }
    }
}

impl ShellState {
    /// Prepares a new or rebuilt window, preferring an explicitly requested page.
    pub fn prepare_opening(&self, permission_listed: bool, page: Option<&str>, new_window: bool) {
        self.set_permission_listed(permission_listed);
        if let Some(slug) = page {
            self.open_page(slug);
        } else if new_window && permission_listed {
            self.open_page(PERMISSIONS_PAGE);
        }
    }

    /// The window the reader closed opens fresh: on [`OPENING_PAGE`], the permissions page
    /// closed. The width and whether the permissions page is listed are facts of the host and
    /// stay.
    pub fn reopen(&self) {
        self.shown.set(OPENING_PAGE);
        self.permission_open.set(false);
    }

    /// The page the window shows.
    pub fn shown(&self) -> SectionId {
        self.shown.get()
    }

    /// The sidebar row of the page shown: the selected one.
    pub fn selected_nav_row(&self) -> NodeId {
        if self.permission_open.get() {
            return self.permission_nav_row();
        }
        nav_item_id(self.shown.get())
    }

    /// Opens the page of `section`: the reader picked it in the compact selector, followed a
    /// link to it or chose a search hit inside it. It closes the permissions page.
    pub fn select(&self, section: SectionId) {
        self.shown.set(section);
        self.permission_open.set(false);
    }

    /// The sidebar row of the permissions page.
    pub fn permission_nav_row(&self) -> NodeId {
        permission_item_id()
    }

    /// Whether the permissions page is listed: the composition root says it, from the grant it
    /// reads. A page that stops being listed while it is open is dropped and the window starts
    /// over on [`OPENING_PAGE`]; any other page is kept.
    pub fn set_permission_listed(&self, listed: bool) {
        self.permission_listed.set(listed);
        if !listed && self.permission_open.replace(false) {
            self.shown.set(OPENING_PAGE);
        }
    }

    /// Whether the permissions page is open.
    pub fn permission_open(&self) -> bool {
        self.permission_open.get()
    }

    /// The permissions row for [`ShellOptions::permission`](super::shell::ShellOptions): `None`
    /// while the page is not listed, else whether it is open.
    pub fn permission_row(&self) -> Option<bool> {
        self.permission_listed
            .get()
            .then(|| self.permission_open.get())
    }

    /// Opens the page a caller asked for by its slug: a section, or the permissions page while
    /// it is listed. Any other slug leaves the state as it is.
    pub fn open_page(&self, slug: &str) {
        if slug == PERMISSIONS_PAGE {
            if self.permission_listed.get() {
                self.permission_open.set(true);
            }
        } else if let Some(section) = SectionId::from_id(slug) {
            self.select(section);
        }
    }

    /// What the reader did to a node of the shell: a press on a nav row opens its page.
    /// Answers whether the state took it; anything else is not the shell's to decide.
    pub fn on_edit(&self, node: &NodeId, input: Edit) -> bool {
        let slug = match input {
            Edit::Press => node.key("nav-item"),
            _ => None,
        };
        let taken = slug.is_some_and(|slug| {
            slug == PERMISSIONS_PAGE && self.permission_listed.get()
                || SectionId::from_id(slug).is_some()
        });
        if taken && let Some(slug) = slug {
            self.open_page(slug);
        }
        taken
    }

    /// Records the width of the window in logical pixels; the core derives the form from it.
    pub fn set_width(&self, width: u32) {
        self.width.set(width);
    }

    /// Whether the window is narrow: its width is at or under the compact width.
    pub fn narrow(&self) -> bool {
        WindowSpec::PREFERENCES.is_compact(self.width.get())
    }
}

/// The phase of the window: what it shows and what waits for it. `R` is the rebuild a library
/// asks for (how to present the new window); the core only holds the rule.
///
/// A window that was closed, or whose language changed under it, is stale: the next open
/// replaces it. A sheet of the window (the rule editor, a confirmation) holds a rebuild back
/// until it closes, since the rebuild would drop what the sheet edits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowPhase<R> {
    /// The window shows the model it was built with.
    Idle,
    /// The window shows an older model: the next open replaces it.
    Stale,
    /// A sheet is open: `open` counts them, `stale` says the window is out of date and
    /// `rebuild` is the rebuild that waits for the last sheet to close.
    Sheet {
        open: u32,
        stale: bool,
        rebuild: Option<R>,
    },
}

// A derive would ask `R: Default`; the phase of a new window needs no rebuild value.
#[allow(clippy::derivable_impls)]
impl<R> Default for WindowPhase<R> {
    fn default() -> Self {
        Self::Idle
    }
}

impl<R> WindowPhase<R> {
    /// A sheet of the window opened: rebuilds wait until every sheet closed.
    pub fn sheet_opened(&mut self) {
        match self {
            Self::Sheet { open, .. } => *open += 1,
            Self::Idle | Self::Stale => {
                *self = Self::Sheet {
                    open: 1,
                    stale: matches!(self, Self::Stale),
                    rebuild: None,
                };
            }
        }
    }

    /// A sheet closed: the rebuild that waited is the answer when it was the last one.
    pub fn sheet_closed(&mut self) -> Option<R> {
        let Self::Sheet {
            open,
            stale,
            rebuild,
        } = self
        else {
            return None;
        };
        *open = open.saturating_sub(1);
        if *open > 0 {
            return None;
        }
        let rebuild = rebuild.take();
        *self = if *stale { Self::Stale } else { Self::Idle };
        rebuild
    }

    /// Marks the window stale, as a reload or a language switch does. While a sheet is open the
    /// rebuild waits for it (the last one wins) and the answer is `false`; otherwise the caller
    /// opens the window now.
    pub fn mark_stale(&mut self, rebuild: R) -> bool {
        match self {
            Self::Sheet {
                stale,
                rebuild: held,
                ..
            } => {
                *stale = true;
                *held = Some(rebuild);
                false
            }
            Self::Stale => true,
            Self::Idle => {
                *self = Self::Stale;
                true
            }
        }
    }

    /// A rebuild asked for while a sheet is open: it waits for the sheet to close.
    pub fn defer(&mut self, rebuild: R) {
        if let Self::Sheet { rebuild: held, .. } = self {
            *held = Some(rebuild);
        }
    }

    /// Whether a sheet is open.
    pub fn sheet_open(&self) -> bool {
        matches!(self, Self::Sheet { .. })
    }

    /// Whether the window shows an older model.
    pub fn is_stale(&self) -> bool {
        match self {
            Self::Stale => true,
            Self::Sheet { stale, .. } => *stale,
            Self::Idle => false,
        }
    }

    /// Takes the staleness of the window: the next open replaces it. Only a window without a
    /// sheet is asked.
    pub fn take_stale(&mut self) -> bool {
        if matches!(self, Self::Stale) {
            *self = Self::Idle;
            return true;
        }
        false
    }
}
#[cfg(test)]
mod tests {
    use super::WindowPhase;

    #[test]
    fn marking_a_sheet_stale_defers_its_rebuild_and_keeps_it_stale() {
        let mut phase = WindowPhase::Idle;
        phase.sheet_opened();

        assert!(!phase.mark_stale("rebuild"));
        assert!(phase.is_stale());
        assert_eq!(phase.sheet_closed(), Some("rebuild"));
        assert!(phase.is_stale());
    }
}
