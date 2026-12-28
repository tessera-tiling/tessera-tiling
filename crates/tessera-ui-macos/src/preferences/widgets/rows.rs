// SPDX-License-Identifier: GPL-3.0-or-later
//! What the AppKit preferences window draws for each row of a page, and what a
//! native event tells the row. It holds no AppKit types, so the whole path from
//! a control to the [`PreferencesChange`] runs on any host; `prefs_native` only
//! reads and writes the native controls.
//!
//! The rows of a page are the tree `tessera-ui` declares for it
//! (`tessera_ui::preferences::pages::rows`); the window realizes them per
//! `AppKitProfile` and tells the state what the reader did. The window
//! reports through the [`Context`]: the words of the catalog, the model it
//! reads, the channel its edits go through and the notices it shows.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{Level, TextRef};
use tessera_ui::toolkit::id::{NodeId, Surface};

/// The context the rows of the window report through: the core's, so the edits, the notices
/// and the failure band follow one rule on every look.
pub type Context = WindowSession;

/// The node the toast of a window hangs from: the layer that holds it.
pub fn layer_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("notices")
}

/// The node the pages of a window hang from, which the failure band hangs under.
pub fn content_id() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

/// The context of a window whose edits go to `on_change` and read the model from `snapshot`.
/// The core keeps its notices: the toast of a saved edit, the band of a refused one.
pub fn context(
    localizer: Rc<Localizer>,
    on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
) -> Context {
    WindowSession::new(
        localizer,
        on_change,
        snapshot,
        NoticesState::for_window(
            layer_id(),
            content_id(),
            tessera_ui::toolkit::peers::NoticeWindow::APPKIT,
        ),
    )
}

/// Floats `text`, already worded, over the window through the core's notices: a failure when
/// `failure`, else plain.
pub fn say(ctx: &Context, text: &str, failure: bool) {
    let level = if failure { Level::Failure } else { Level::Info };
    ctx.say(level, TextRef::verbatim(text.to_owned()));
}

// The line under the window is the autosave notice (the GTK window has it in
// its status bar, `window.rs`), and the rejection of an edit stands under the
// row it belongs to. The window therefore never shows the same sentence twice.
