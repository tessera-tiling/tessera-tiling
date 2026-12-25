// SPDX-License-Identifier: GPL-3.0-or-later
//! Release facts shared with a detached Preferences window.
use super::edit::ControlId;
use crate::provider::Platform;
use crate::toolkit::component::{TextArg, TextRef};
use crate::view_model::{ControlKind, SectionControlDescriptor};
use serde::{Deserialize, Serialize};
use tessera_i18n::{Localizer, ids};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum VersionAnswer {
    #[default]
    None,
    Reading,
    Newest,
    Failed,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Updates {
    pub enabled: bool,
    pub checked: bool,
    pub available: Option<String>,
    pub answer: VersionAnswer,
}

pub(crate) fn version_text(id: tessera_i18n::Message, version: &str) -> TextRef {
    TextRef::new(id).arg("version", TextArg::Data(version.into()))
}

impl Updates {
    pub fn url(&self) -> Option<String> {
        Self::release_url(self.available.as_deref()?)
    }

    /// The fixed release destination shared by the card and the notice.
    pub fn release_url(version: &str) -> Option<String> {
        if !version.starts_with(|c: char| c.is_ascii_digit())
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b))
        {
            return None;
        }
        Some(format!(
            "https://github.com/tessera-tiling/tessera-tiling/releases/tag/{version}"
        ))
    }

    /// Whether a release has a package for this system. The files of a system can join a release
    /// after the others, and a version that nobody can install yet is no news.
    pub fn serves(platform: Platform, version: &str, files: &[String]) -> bool {
        let (system, kind) = match platform {
            Platform::Linux => ("linux-", ""),
            Platform::MacOs => ("macos-", ".dmg"),
            Platform::Windows => ("windows-", ".msi"),
        };
        let start = format!("tessera-{version}-{system}");
        files
            .iter()
            .any(|name| name.starts_with(&start) && name.ends_with(kind))
    }

    pub(crate) fn rows(&self, l: &Localizer) -> Vec<SectionControlDescriptor> {
        let toggle = SectionControlDescriptor::catalog(
            l,
            ControlId::NotifyNewVersion.id(),
            ControlKind::Toggle,
            true,
            (
                ids::UI_LABEL_NOTIFY_NEW_VERSION,
                ids::UI_HELP_NOTIFY_NEW_VERSION,
            ),
            self.enabled.to_string(),
        );
        let mut check = SectionControlDescriptor::plain(
            l,
            ControlId::CheckNewVersion.id(),
            ControlKind::Action,
            self.answer != VersionAnswer::Reading,
            ids::UI_BUTTON_CHECK_NEW_VERSION,
            String::new(),
        );
        check.label_id = Some(ids::UI_LABEL_RUNNING_VERSION);
        check.label =
            version_text(ids::UI_LABEL_RUNNING_VERSION, env!("CARGO_PKG_VERSION")).resolve(l);
        if !check.enabled {
            check.disabled_reason = Some(TextRef::new(ids::UI_NEW_VERSION_READING));
        }
        check.description_id = if let Some(version) = &self.available {
            check
                .description_args
                .push(("version", TextArg::Data(version.clone())));
            Some(ids::UI_NEW_VERSION_AVAILABLE)
        } else {
            match self.answer {
                VersionAnswer::Reading => Some(ids::UI_NEW_VERSION_READING),
                VersionAnswer::Newest => Some(ids::UI_NEW_VERSION_NONE),
                VersionAnswer::Failed => Some(ids::UI_NEW_VERSION_FAILED),
                VersionAnswer::None if !self.checked => Some(ids::UI_NEW_VERSION_NEVER),
                VersionAnswer::None => None,
            }
        };
        if let Some(line) = check.description_text() {
            check.description = line.resolve(l);
        }
        vec![toggle, check]
    }
}
