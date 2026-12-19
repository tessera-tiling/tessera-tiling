// SPDX-License-Identifier: GPL-3.0-or-later
//! When a rebuild of the open Preferences window may run.
//!
//! A reload from outside (a command, a monitor plugged in or out) or a change of language
//! rebuilds the window. A dialog of the window (the rule editor) may hold a draft the reader
//! has not saved and goes with the window, so while one is open the rebuild waits and runs once,
//! from a fresh snapshot, when the dialog closes. The rule is the same in every library; a
//! library only reports that a dialog is open or closed and rebuilds when the gate says so.

/// What asks for a rebuild of the window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refresh {
    /// The configuration was applied from outside the window.
    Reload,
    /// The language changed: the new window is built in it.
    Language,
}

/// The rebuilds that wait, or that run now: one rebuild answers every cause listed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Held {
    pub reload: bool,
    pub language: bool,
}

impl Held {
    fn add(&mut self, cause: Refresh) {
        match cause {
            Refresh::Reload => self.reload = true,
            Refresh::Language => self.language = true,
        }
    }
}

/// Holds the rebuilds of one window while a dialog of it is open.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RefreshGate {
    waiting: Option<Held>,
}

impl RefreshGate {
    /// `cause` asks for a rebuild. With no dialog open the answer is what to rebuild for now,
    /// the causes held earlier included; with one open the cause waits and the answer is
    /// `None`.
    pub fn ask(&mut self, cause: Refresh, dialog_open: bool) -> Option<Held> {
        let mut held = self.waiting.take().unwrap_or_default();
        held.add(cause);
        if dialog_open {
            self.waiting = Some(held);
            None
        } else {
            Some(held)
        }
    }

    /// The dialog closed: the rebuild that waited, if any, runs once.
    pub fn dialog_closed(&mut self) -> Option<Held> {
        self.waiting.take()
    }

    /// The window is gone and its dialog with it: nothing is left to rebuild.
    pub fn window_closed(&mut self) {
        self.waiting = None;
    }

    /// Whether a rebuild waits for a dialog to close.
    pub fn is_waiting(&self) -> bool {
        self.waiting.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_no_dialog_a_request_runs_at_once() {
        let mut gate = RefreshGate::default();
        let now = gate.ask(Refresh::Reload, false).expect("runs now");
        assert_eq!(
            now,
            Held {
                reload: true,
                language: false
            }
        );
        assert!(!gate.is_waiting());
    }

    #[test]
    fn a_reload_and_a_language_switch_under_an_open_dialog_rebuild_once_when_it_closes() {
        let mut gate = RefreshGate::default();
        assert_eq!(gate.ask(Refresh::Reload, true), None);
        assert_eq!(gate.ask(Refresh::Language, true), None);
        assert_eq!(gate.ask(Refresh::Reload, true), None);
        assert!(gate.is_waiting());
        assert_eq!(
            gate.dialog_closed(),
            Some(Held {
                reload: true,
                language: true
            })
        );
        assert_eq!(gate.dialog_closed(), None, "the rebuild runs once");
        assert!(!gate.is_waiting());
    }

    #[test]
    fn a_request_after_the_dialog_closed_carries_what_waited() {
        let mut gate = RefreshGate::default();
        assert_eq!(gate.ask(Refresh::Language, true), None);
        let now = gate.ask(Refresh::Reload, false).expect("runs now");
        assert!(now.reload && now.language);
        assert_eq!(gate.dialog_closed(), None);
    }

    #[test]
    fn closing_the_window_drops_what_waited() {
        let mut gate = RefreshGate::default();
        assert_eq!(gate.ask(Refresh::Reload, true), None);
        gate.window_closed();
        assert_eq!(gate.dialog_closed(), None);
    }
}
