// SPDX-License-Identifier: GPL-3.0-or-later
//! A session kept running by a test: the one `Running` shape the language, reload
//! and notifier tests share.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use tessera_app::wiring::App;

use crate::harness::{Input, InterfaceLanguage, Shared, fixture};

/// A session over a configuration file the test may rewrite. `speaking` also
/// connects the controller's session language listener. The UI language
/// registry keeps listeners per thread. Parallel tests never hear each other.
pub struct Running {
    pub session: Rc<RefCell<App>>,
    pub shared: Arc<Shared>,
    pub heard: Rc<RefCell<Vec<&'static str>>>,
    pub config: std::path::PathBuf,
    interface: InterfaceLanguage,
    _fixture_dir: tempfile::TempDir,
}

impl Running {
    /// A session over `config_text`, with no `heard` listener.
    pub fn new(config_text: &str) -> Self {
        let interface = InterfaceLanguage::watched();
        let fx = fixture(config_text);
        Self {
            session: Rc::new(RefCell::new(fx.session)),
            shared: fx.shared,
            heard: Rc::new(RefCell::new(Vec::new())),
            config: fx.config,
            interface,
            _fixture_dir: fx._dir,
        }
    }

    /// A session over `config_text` whose session and interface speak `language`.
    /// Every language change is recorded in `heard`, then `on_heard` sees the session.
    pub fn speaking(
        config_text: &str,
        language: &'static str,
        on_heard: fn(&mut App, &'static str),
    ) -> Self {
        let running = Self::new(config_text);
        running
            .session
            .borrow_mut()
            .handle(Input::Language(language.into()))
            .result
            .unwrap();
        let _ = tessera_app::switch_language(language);

        let session = Rc::clone(&running.session);
        let heard = Rc::clone(&running.heard);
        tessera_app::connect_language_changed(move |localizer| {
            let locale = localizer.locale();
            heard.borrow_mut().push(locale);
            on_heard(&mut session.borrow_mut(), locale);
        });
        running
    }

    /// Replaces the configuration file, as an edit by the user does.
    pub fn write(&self, text: &str) {
        std::fs::write(&self.config, text).unwrap();
    }

    /// The language the session speaks.
    pub fn locale(&self) -> &'static str {
        self.session.borrow().localizer().locale()
    }

    /// The language the interface was switched to, as this thread saw it.
    pub fn interface_locale(&self) -> Option<&'static str> {
        self.interface.get()
    }
}
