// SPDX-License-Identifier: Elastic-2.0
//! Which Pro features the running session may use, as one value.
//!
//! No key, licence id or verifier lives here: the licence resolves a
//! [`FeatureAccess`] and every gate asks it about one [`ProFeature`]. The core
//! holds it as an opaque [`LicenseState`] and asks the licence port by [`Feature`].

use tessera_app::{Feature, LicenseState};
use tessera_ui::extension::FeatureGate;

/// The whole list of Pro features. Matched without wildcards, so moving a
/// feature between Free and Pro makes the compiler list every place to edit.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ProFeature {
    CustomLayouts,
    Mcp,
    LayoutPresets,
    ConfigSync,
    ContextProfiles,
    WindowSessions,
}

impl ProFeature {
    /// Every Pro feature.
    pub const ALL: [Self; 6] = [
        Self::CustomLayouts,
        Self::Mcp,
        Self::LayoutPresets,
        Self::ConfigSync,
        Self::ContextProfiles,
        Self::WindowSessions,
    ];

    /// The name the core asks the licence port about this feature under.
    pub const fn feature(self) -> Feature {
        match self {
            Self::CustomLayouts => Feature::CUSTOM_LAYOUTS,
            Self::Mcp => Feature("mcp"),
            Self::LayoutPresets => Feature("layout-presets"),
            Self::ConfigSync => Feature::CONFIG_SYNC,
            Self::ContextProfiles => Feature::CONTEXT_PROFILES,
            Self::WindowSessions => Feature::WINDOW_SESSIONS,
        }
    }

    /// The Pro feature the core names `feature`; `None` for a name Pro does not sell.
    pub fn of(feature: Feature) -> Option<Self> {
        Self::ALL.into_iter().find(|pro| pro.feature() == feature)
    }
}

/// What a gate does with a feature.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Access {
    Available,
    /// Sold here but not licensed: refused with `error-pro-required`.
    Locked,
    /// Not offered on this platform: refused as unsupported, never shown.
    Unsupported,
}

/// The licence state the session resolved.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ProStatus {
    Free(FreeReason),
    Licensed { holder: Option<String> },
}

/// Why the session runs Free.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FreeReason {
    /// No licence file.
    Absent,
    /// The licence file exists but cannot be read as text.
    Unreadable,
    /// The licence was refused; carries its `error-license-*` catalog id.
    Refused(String),
    /// The licence file is not read on an unknown platform.
    NotRead,
}

/// Whether Pro is sold on the running platform.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ProOffer {
    Offered,
    UnknownPlatform,
}

/// Where the last request of the user to the issuer stands: an activation or a release.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum SeatRequest {
    Waiting,
    /// Why it failed, in the language of the session.
    Refused(String),
}

/// The resolved access of a session. `Licensed` exists only with `Offered`.
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FeatureAccess {
    status: ProStatus,
    offer: ProOffer,
    /// The platform has no MCP listener, so `Mcp` is unsupported whatever the licence.
    #[serde(default)]
    no_mcp_listener: bool,
    /// The Unix second at which the signed lease behind `Licensed` expires.
    #[serde(default)]
    valid_until: Option<u64>,
    #[serde(default)]
    request: Option<SeatRequest>,
}

impl FeatureAccess {
    /// Pro is sold here; `status` is what the licence file gave.
    pub fn offered(status: ProStatus) -> Self {
        Self {
            status,
            offer: ProOffer::Offered,
            no_mcp_listener: false,
            valid_until: None,
            request: None,
        }
    }

    /// Pro is sold here, but the platform has no MCP listener (Windows).
    pub fn offered_without_mcp(status: ProStatus) -> Self {
        Self {
            no_mcp_listener: true,
            ..Self::offered(status)
        }
    }

    /// The platform is unknown: every Pro feature is unsupported.
    pub fn unknown_platform() -> Self {
        Self {
            status: ProStatus::Free(FreeReason::NotRead),
            offer: ProOffer::UnknownPlatform,
            no_mcp_listener: false,
            valid_until: None,
            request: None,
        }
    }

    /// The same access, ending at the Unix second `end` when the lease behind it expires.
    #[must_use]
    pub fn with_valid_until(self, end: u64) -> Self {
        Self {
            valid_until: Some(end),
            ..self
        }
    }

    /// The Unix second at which the lease behind `Licensed` expires, if one does.
    pub fn valid_until(&self) -> Option<u64> {
        self.valid_until
    }

    /// The same access, with where the last request to the issuer stands.
    #[must_use]
    pub fn with_request(self, request: Option<SeatRequest>) -> Self {
        Self { request, ..self }
    }
    /// Where the last request to the issuer stands; `None` when none waits or was just refused.
    pub fn request(&self) -> Option<&SeatRequest> {
        self.request.as_ref()
    }
    pub fn status(&self) -> &ProStatus {
        &self.status
    }

    pub fn offer(&self) -> ProOffer {
        self.offer
    }

    /// The opaque state the core holds for this access.
    pub fn state(&self) -> LicenseState {
        serde_json::to_value(self).unwrap_or_default()
    }

    /// The access `state` holds; an unknown platform when it holds none.
    pub fn read(state: &LicenseState) -> Self {
        serde::Deserialize::deserialize(state).unwrap_or_else(|_| Self::unknown_platform())
    }

    /// The access of `feature`.
    pub fn granted(&self) -> tessera_ui::extension::FeatureSet {
        ProFeature::ALL
            .into_iter()
            .filter(|feature| self.access(*feature) == Access::Available)
            .map(ProFeature::feature)
            .collect()
    }

    pub fn access(&self, feature: ProFeature) -> Access {
        match self.offer {
            ProOffer::UnknownPlatform => Access::Unsupported,
            ProOffer::Offered if self.no_mcp_listener && feature == ProFeature::Mcp => {
                Access::Unsupported
            }
            ProOffer::Offered => match self.status {
                ProStatus::Licensed { .. } => Access::Available,
                ProStatus::Free(_) => Access::Locked,
            },
        }
    }
}

impl From<Access> for FeatureGate {
    fn from(access: Access) -> Self {
        match access {
            Access::Available => Self::Available,
            Access::Locked => Self::Locked,
            Access::Unsupported => Self::Unsupported,
        }
    }
}

impl From<FeatureGate> for Access {
    fn from(gate: FeatureGate) -> Self {
        match gate {
            FeatureGate::Available => Self::Available,
            FeatureGate::Locked => Self::Locked,
            FeatureGate::Unsupported => Self::Unsupported,
        }
    }
}

/// `seconds` since the Unix epoch as `YYYY-MM-DD HH:MM UTC`, the instant a
/// lease ends or a seat frees up; past jiff's range it reads as its last instant.
///
/// shortcut: always UTC and ISO order, upgrade when the UI formats dates per locale.
pub fn utc_minute(seconds: u64) -> String {
    let instant = i64::try_from(seconds)
        .ok()
        .and_then(|seconds| jiff::Timestamp::from_second(seconds).ok())
        .unwrap_or(jiff::Timestamp::MAX);
    instant.strftime("%Y-%m-%d %H:%M UTC").to_string()
}

#[cfg(test)]
mod tests;
