// SPDX-License-Identifier: GPL-3.0-or-later
//! A provider's contract and its answer to "can you serve this session?".

use super::{Platform, UiProviderId, UiSessionFacts};
use crate::ApplicationHandle;
use tessera_i18n::Message;

/// A provider's answer to "can you serve this session?".
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UiProbe {
    /// The provider can open.
    Available,
    /// The provider cannot open; `reason` says why, typed for the caller to render.
    Unavailable { reason: UiUnavailableReason },
}

/// Why a UI provider cannot serve this session. Typed: the composition root renders it
/// in the caller's locale, so this neutral crate carries no message text; `Display` is
/// stable technical text for logs.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error, serde::Serialize, serde::Deserialize)]
pub enum UiUnavailableReason {
    /// This platform's provider is not compiled into the build.
    #[error("not compiled in")]
    NotCompiled,
    /// The session has no display to draw on.
    #[error("no display")]
    NoDisplay,
    /// A provider-specific cause the neutral contract does not enumerate: `reason_id` is
    /// the catalog message the composition root renders with `args`, so a provider adds
    /// its causes without touching this crate.
    #[error("{}{}", reason_id.as_str(), provider_args(args))]
    Provider {
        provider: UiProviderId,
        reason_id: Message,
        #[serde(deserialize_with = "crate::preferences::wire::interned::name_first")]
        args: Vec<(&'static str, String)>,
    },
    /// No plugin library exists at `path`: this build loads the provider at run time and
    /// the package that ships it is not installed.
    #[error("no UI plugin at {path}")]
    PluginMissing { path: String },
    /// The library at `path` exists but the dynamic loader or its entry point refused it;
    /// `error` is loader detail or a catalog id for a rejected entry point.
    #[error("cannot load UI plugin {path}: {error}")]
    PluginCannotLoad { path: String, error: String },
    /// The library at `path` was built for another ABI, compiler or `tessera-ui`:
    /// `expected` is what this binary needs, `found` what the library reports.
    #[error("UI plugin {path} is {found}, this build needs {expected}")]
    PluginMismatch {
        path: String,
        expected: String,
        found: String,
    },
    /// The plugin file at `path`, or the directory it is reached through, is not trusted
    /// (`fault`); it was not opened.
    #[error("UI plugin location {path} is not trusted: {fault}")]
    PluginUnsafeLocation { path: String, fault: LocationFault },
    /// The provider serves another desktop's toolkit than the session's (`desktop`).
    #[error("not the toolkit of {}", session_desktop(desktop))]
    NotTheDesktopToolkit { desktop: String },
}

/// ` (name=value, ...)` for the arguments of a provider cause, nothing when it has none.
fn provider_args(args: &[(&'static str, String)]) -> String {
    if args.is_empty() {
        return String::new();
    }
    let pairs: Vec<String> = args
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    format!(" ({})", pairs.join(", "))
}

/// How a log line names the desktop of the session; `desktop` is empty when none is named.
fn session_desktop(desktop: &str) -> String {
    if desktop.is_empty() {
        "the session desktop (none named)".to_owned()
    } else {
        format!("the {desktop} desktop")
    }
}

/// One compiled-in UI provider.
///
/// The provider builds the whole family of surfaces behind one
/// [`ApplicationHandle`]: window, HUD, timers. Each implementation is a strategy.
pub trait UiProviderFactory {
    fn id(&self) -> UiProviderId;

    /// The platforms the provider is built for; it is never probed elsewhere.
    fn platforms(&self) -> &'static [Platform];

    /// Higher wins; the values are the [`super::priority`] constants.
    fn priority(&self) -> u8;

    /// Provider family preferred by this session's desktop; the registry ranks other families
    /// after matching providers and opens one as last resort when needed.
    fn preferred_desktop_toolkit(&self) -> Option<super::DesktopToolkit> {
        None
    }

    /// Inspects the session without side effects: it initializes no toolkit
    /// and opens no window.
    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe;

    /// Creates the application the probe accepted; `Err` carries the reason
    /// it could not, and the selection moves on to the next provider.
    fn open(&self, facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason>;

    /// The toolkit this provider draws with and the version it runs against,
    /// worded for the About page (`GTK 4.24.1`, `Win32`). Toolkit names are
    /// proper nouns and are not translated. `None` for a provider that names
    /// no toolkit. Initializes nothing.
    fn toolkit(&self) -> Option<String> {
        None
    }

    /// Whether the provider's code is present. `false` only for the stand-in of a plugin
    /// that is not installed: a provider that refuses the desktop but is installed still
    /// serves when no provider that matches the session does (providers are independent
    /// packages, none is the default one).
    fn installed(&self) -> bool {
        true
    }
}

/// Why the loader will not open a plugin file: the file or a directory it is reached
/// through could be changed by someone other than its owner or root.
///
/// The typed detail of [`UiUnavailableReason::PluginUnsafeLocation`].
#[derive(
    Clone, Copy, Debug, Eq, PartialEq, thiserror::Error, serde::Serialize, serde::Deserialize,
)]
pub enum LocationFault {
    /// Writable by its group or by everyone.
    #[error("writable by its group or by everyone")]
    WritableByOthers,
    /// Owned by a user who is neither root nor the user running Tessera.
    #[error("owned by another user")]
    ForeignOwner,
    /// Not a regular file where the library belongs, or not a directory where one is
    /// expected.
    #[error("not the kind of file system object it must be")]
    WrongKind,
}

impl LocationFault {
    /// A stable lowercase word for message selectors and logs.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::WritableByOthers => "writable",
            Self::ForeignOwner => "owner",
            Self::WrongKind => "kind",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_the_desktop_toolkit_reads_cleanly_without_a_desktop() {
        let reason = UiUnavailableReason::NotTheDesktopToolkit {
            desktop: String::new(),
        };
        assert_eq!(
            reason.to_string(),
            "not the toolkit of the session desktop (none named)"
        );
    }
}
