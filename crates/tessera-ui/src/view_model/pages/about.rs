// SPDX-License-Identifier: GPL-3.0-or-later
//! The pure state of the About page: what Tessera is, the license, and the integration with the
//! desktop. The node-addressed handlers (`toggle_fold`, `on_event`) are in the About
//! page builder (`preferences/pages/about.rs`), which owns the ids of the page.

use crate::integration::{IntegrationAction, IntegrationJob, IntegrationResult, IntegrationState};
use crate::preferences::{
    HiddenControlRow, PreferencesModel, debug_summary, diagnostic_snapshot_state, hidden_controls,
};
use crate::toolkit::component::Tree;
use crate::toolkit::fold::FoldState;
use crate::view_model::{IntegrationStrip, SettingsRequest, integration_outcome};
use std::rc::Rc;
use tessera_i18n::Localizer;

/// The full text of the repository's `LICENSE`, read at compile time (the file sits at the
/// workspace root; the crate is not published).
const LICENSE_TEXT: &str = include_str!("../../../../../LICENSE");

/// The full license text, as every provider's About page shows it.
pub fn license_text() -> &'static str {
    LICENSE_TEXT.trim_end()
}

/// Where the project site publishes the full license text: the
/// installed app does not carry the `LICENSE` file, so the About page's button opens this.
pub const LICENSE_URL: &str = "https://tesseratiling.app/license/";

/// The notices of the third-party code, the file every package ships.
const THIRD_PARTY_LICENSES_FILE: &str = "THIRD_PARTY_LICENSES.txt";

/// The installed copy of the third-party notices of the executable in `exe_dir`: the first place
/// the package formats of `platform` use for it where `is_file` says a file exists. `None` for an
/// install that carries none, which the caller answers with the site page.
pub fn third_party_licenses_file(
    platform: crate::Platform,
    exe_dir: &std::path::Path,
    is_file: impl Fn(&std::path::Path) -> bool,
) -> Option<std::path::PathBuf> {
    // deb, rpm, AppImage, tarball and Flatpak; Arch (pkgname tessera-tiling).
    const LINUX: [&str; 2] = [
        "../share/licenses/tessera",
        "../share/licenses/tessera-tiling",
    ];
    let folders: &[&str] = match platform {
        crate::Platform::MacOs => &["../Resources"],
        crate::Platform::Windows => &[""],
        crate::Platform::Linux => &LINUX,
    };
    folders
        .iter()
        .map(|folder| exe_dir.join(folder).join(THIRD_PARTY_LICENSES_FILE))
        .find(|path| is_file(path))
}

/// The license by name (`Cargo.toml` of the workspace).
pub fn license_name() -> &'static str {
    env!("CARGO_PKG_LICENSE")
}

/// The copyright line of the license file as the About card shows it ("© 2026 Tessera
/// contributors"), or `None` when the file has none.
pub fn copyright_line() -> Option<String> {
    LICENSE_TEXT
        .lines()
        .find(|line| line.starts_with("Copyright"))
        .map(|line| line.replacen("Copyright (c)", "©", 1))
}

/// One fact of the environment the About page states. A closed set, so a fact the page does
/// not know cannot be asked for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AboutField {
    /// The interface the application draws with.
    Interface,
    /// The session the application runs in.
    Session,
    /// The window manager the backend reached.
    WindowManager,
    /// The language of the interface.
    Language,
}

impl AboutField {
    /// Every fact, in the order the page lists them.
    pub const ALL: [Self; 4] = [
        Self::Interface,
        Self::Session,
        Self::WindowManager,
        Self::Language,
    ];

    /// The key of the fact's node under the identity card.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Interface => "interface",
            Self::Session => "session",
            Self::WindowManager => "window-manager",
            Self::Language => "language",
        }
    }

    /// The anchor of the fact's node, the one the search reaches it by.
    #[must_use]
    pub const fn anchor(self) -> &'static str {
        match self {
            Self::Interface => "about.interface",
            Self::Session => "about.session",
            Self::WindowManager => "about.window-manager",
            Self::Language => "about.language",
        }
    }

    /// The catalog id of the fact's label.
    #[must_use]
    pub const fn label_id(self) -> tessera_i18n::Message {
        match self {
            Self::Interface => tessera_i18n::ids::UI_LABEL_ABOUT_INTERFACE,
            Self::Session => tessera_i18n::ids::UI_LABEL_ABOUT_SESSION,
            Self::WindowManager => tessera_i18n::ids::UI_LABEL_ABOUT_WINDOW_MANAGER,
            Self::Language => tessera_i18n::ids::UI_LABEL_ABOUT_LANGUAGE,
        }
    }
}

/// State and helpers for the About page: what Tessera is, the environment it runs in, the
/// license, and the state of the diagnostic snapshot. Every value is a fact of the binary or of
/// the running session, so nothing here is a preference and nothing emits a change.
pub struct AboutState {
    model: PreferencesModel,
    localizer: Rc<Localizer>,
    pub(crate) change: IntegrationChange,
    /// The folds of the page: whether each shows its body. The value is the core's, and it
    /// survives the rebuild of the tree.
    pub(crate) folds: FoldState,
    pub(crate) license_failure: Option<crate::toolkit::component::TextRef>,
}

impl AboutState {
    pub fn new(model: PreferencesModel, localizer: Rc<Localizer>) -> Self {
        Self {
            model,
            localizer,
            change: Default::default(),
            folds: FoldState::default(),
            license_failure: None,
        }
    }

    /// The search result names `anchor`: every closed fold above it opens and `tree` is built
    /// again by `build`, which draws the page for the state as it is now (the caller wraps the
    /// page the way its window does). `false`, with `tree` as it was, when the answer lies in
    /// no closed fold. The caller then realizes `tree`, finds the peer of the anchor and
    /// focuses it.
    pub fn reveal(
        &mut self,
        tree: &mut Tree,
        anchor: &str,
        build: impl FnOnce(&Self) -> Option<Tree>,
    ) -> bool {
        let opened = self.folds.open_for_anchor(tree, anchor);
        if opened && let Some(rebuilt) = build(self) {
            *tree = rebuilt;
        }
        opened
    }

    /// The session reports again: the state follows it, and the change that runs keeps
    /// running.
    pub fn session_changed(&mut self, model: PreferencesModel) {
        self.model = model;
    }

    /// Speaks the new language: the page words its facts in `localizer` from now on.
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) {
        self.localizer = localizer;
    }

    /// The reader pressed the button of `action` in the integration group: the window opens the
    /// consent question ([`SettingsRequest::Consent`]). `None` while a change runs, when the
    /// session reports no integration, or when the flow refuses `action` in its state.
    pub(crate) fn ask_consent(&mut self, action: IntegrationAction) -> Option<SettingsRequest> {
        if self.change.running {
            return None;
        }
        let status = self.model.debug.integration.as_ref()?.status().clone();
        self.change.flow.request(action, &status.state).ok()?;
        Some(SettingsRequest::Consent { action, status })
    }

    /// The reader answered the consent question: yes runs the change, no changes nothing.
    /// The job runs the change off the thread; the page reads it until it ends.
    pub fn consent_answered(&mut self, yes: bool) -> Option<IntegrationJob> {
        if !yes {
            self.change.flow.cancel();
            return None;
        }
        let confirmed = self.change.flow.confirm()?;
        self.change.start();
        let handle = self.model.debug.integration.as_ref()?;
        Some(handle.spawn(confirmed))
    }

    /// What the integration group's strip reports: the state the session last reported, and
    /// whether a change runs.
    pub fn integration(&self) -> IntegrationStrip {
        IntegrationStrip {
            status: self
                .model
                .debug
                .integration
                .as_ref()
                .map(|handle| handle.status().clone()),
            running: self.change.running,
            outcome: self
                .change
                .result
                .as_ref()
                .zip(self.model.debug.integration.as_ref())
                .map(|(result, handle)| {
                    integration_outcome(handle.status().kind, result, &self.localizer)
                }),
        }
    }

    /// An integration change started: the group of the page stops offering its buttons.
    pub fn integration_started(&mut self) {
        self.change.start();
    }

    /// The running integration change ended with `result`: the group says how it ended and
    /// offers its buttons again.
    pub fn integration_finished(&mut self, result: &IntegrationResult) {
        self.change.finish(result);
    }

    /// Whether an integration change runs.
    pub const fn integration_running(&self) -> bool {
        self.change.running
    }

    /// The capabilities this system does not offer, one row each with the reason the
    /// session gave for it.
    pub fn hidden_control_rows(&self) -> Vec<HiddenControlRow> {
        hidden_controls(&self.model, &self.localizer)
    }

    /// The technical report of the session: the text the reader shares.
    pub fn report(&self) -> String {
        let facts = self
            .model
            .debug
            .runtime
            .clone()
            .with_ui_choice(self.model.debug.ui_provider.as_ref());
        debug_summary(&self.model, &self.localizer, &facts)
    }

    /// The version of the application.
    pub fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    /// The full license text.
    pub fn license_text(&self) -> &'static str {
        license_text()
    }

    /// The license by name.
    pub fn license(&self) -> &'static str {
        self.model.program_license.name
    }

    /// The catalog message for the license fold.
    pub(crate) fn license_summary(&self) -> tessera_i18n::Message {
        self.model.program_license.summary
    }

    /// The version and the license as one line ("Version 1.2 · License MIT"), from the words
    /// the catalog gives each, so the languages place the license name where they want it.
    pub fn version_line(&self) -> String {
        self.localizer.text_with_pairs(
            "ui-about-version-line",
            &[
                ("label", self.localizer.text("ui-label-about-version")),
                ("version", self.version().to_owned()),
                (
                    "license",
                    self.localizer.text_with_pairs(
                        "ui-label-about-license-named",
                        &[("license", self.license().to_owned())],
                    ),
                ),
            ],
        )
    }

    /// The license by name beside its copyright line ("MIT · © 2026 Tessera contributors"),
    /// or the name alone when the license file has no copyright line.
    pub fn license_note(&self) -> String {
        match copyright_line() {
            Some(copyright) => self.localizer.text_with_pairs(
                "ui-about-fold-license-note",
                &[
                    ("license", self.license().to_owned()),
                    ("copyright", copyright),
                ],
            ),
            None => self.license().to_owned(),
        }
    }

    /// The raw value of the session fact `field`; empty when the session did not report it.
    pub fn raw_fact(&self, field: AboutField) -> String {
        let about = &self.model.about;
        match field {
            AboutField::Interface => about.ui_provider.clone(),
            AboutField::Session => about.session.text(&self.localizer),
            AboutField::WindowManager => about.window_manager.text(&self.localizer),
            AboutField::Language => about.language.clone(),
        }
    }

    /// The session fact `field` as the page shows it: the value, or the catalog's words for a
    /// fact the session did not report (a blank would read as a bug).
    pub fn fact(&self, field: AboutField) -> String {
        match self.raw_fact(field) {
            value if value.is_empty() => self.localizer.text("ui-about-unknown"),
            value => value,
        }
    }

    /// What the session says of its diagnostic snapshot.
    pub fn diagnostics_state(&self) -> String {
        self.localizer.text(
            diagnostic_snapshot_state(self.model.debug.diagnostic_summary.as_ref())
                .message()
                .as_str(),
        )
    }

    /// The text the copy button puts on the clipboard: the version and the license, and one
    /// `label: value` line per fact the session reported (a fact it did not report is left out
    /// instead of being copied as a blank). The labels are the page's own, in its language.
    pub fn copy_text(&self) -> String {
        let label = |id| self.localizer.text(id);
        let mut lines = vec![
            format!("{} {}", crate::APP_NAME, self.version()),
            format!("{}: {}", label("ui-label-about-license"), self.license()),
        ];
        for field in AboutField::ALL {
            let value = match field {
                AboutField::Interface if !self.model.about.toolkit_version.is_empty() => {
                    self.model.about.toolkit_version.clone()
                }
                _ => self.raw_fact(field),
            };
            if !value.is_empty() {
                lines.push(format!("{}: {value}", label(field.label_id().as_str())));
            }
        }
        lines.join("\n")
    }
}

/// The same pending change and last result back both presentations.
#[derive(Default)]
pub(crate) struct IntegrationChange {
    pub(crate) running: bool,
    pub(crate) original: Option<IntegrationState>,
    pub(crate) result: Option<crate::IntegrationResult>,
    pub(crate) flow: crate::IntegrationFlow,
}

impl IntegrationChange {
    pub(crate) fn start(&mut self) {
        self.running = true;
        self.result = None;
    }
    pub(crate) fn finish(&mut self, result: &crate::IntegrationResult) {
        self.flow.finish();
        self.running = false;
        self.result = Some(result.clone());
    }
}
