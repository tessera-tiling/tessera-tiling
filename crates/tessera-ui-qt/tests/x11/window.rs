// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window the X11 tests open: the state first, then the QML file, then
//! `present`, as the runtime does, in `locale`. The session accepts every change except what
//! `judge` refuses.

use std::rc::Rc;

use tessera_ui::{ChangeFailure, PreferencesChange};
use tessera_ui_qt::platform::shim::Root;
use tessera_ui_qt::runtime::{PREFERENCES_URL, load_preferences};

use crate::support::{self, fixtures};

pub fn open(
    locale: &'static str,
    judge: impl Fn(&PreferencesChange) -> Result<(), ChangeFailure> + 'static,
) -> (Rc<fixtures::State>, Root) {
    let session = fixtures::OpenWindow::builder()
        .locale(locale)
        .judge(move |change, _| judge(change))
        .session();
    let state = session.state();
    session.register(&state);
    let root = load_preferences()
        .unwrap_or_else(|error| panic!("{PREFERENCES_URL} does not load: {error}"));
    support::track(Some(root));
    assert!(root.invoke("present"));
    support::settle();
    (state, root)
}
