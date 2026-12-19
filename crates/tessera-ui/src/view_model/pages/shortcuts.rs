// SPDX-License-Identifier: GPL-3.0-or-later
//! The pure state of the Shortcuts page: what the reader chose (group, search, folds), what was
//! refused last and which recorder listens, plus the seams the page reads the session through.

use crate::preferences::PreferencesModel;
use crate::preferences::sections::ShortcutFilter;
use crate::toolkit::component::TextRef;
use crate::toolkit::fold::FoldState;

/// What the user chose on the page: the group of commands shown, the search text, the folds
/// the reader opened or closed, and what was refused last. A search ignores the group
/// ([`filter_command_shortcuts`](crate::preferences::sections::filter_command_shortcuts)). A library keeps none of it; it sends the choice back and
/// receives the next tree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShortcutsState {
    pub filter: ShortcutFilter,
    pub query: String,
    /// The folds of the page: whether each shows its body. The base combinations start closed.
    pub folds: FoldState,
    /// The command whose last combination was refused, and why, until it is set again.
    pub refused: Option<(String, TextRef)>,
    /// The base combination (1 to 4) whose last edit was refused, and why.
    pub base_refused: Option<(u8, TextRef)>,
    /// The command whose recorder listens for a combination now: the recorder node of that
    /// row says it ([`TreeNode::recording`](crate::toolkit::component::TreeNode::recording)), and no library keeps a copy.
    pub recording: Option<String>,
}

impl Default for ShortcutsState {
    fn default() -> Self {
        Self {
            filter: ShortcutFilter::Primary,
            query: String::new(),
            folds: FoldState::default(),
            refused: None,
            base_refused: None,
            recording: None,
        }
    }
}

/// Reads the session's confirmed model.
pub type ShortcutsSnapshot = Box<dyn Fn() -> PreferencesModel>;

/// Whether the normalized combination (`<Control>q`) belongs to the platform and no shortcut
/// of the page may take it. The composition root of the platform knows which; the page asks.
pub type ReservedChord = Box<dyn Fn(&str) -> bool>;
