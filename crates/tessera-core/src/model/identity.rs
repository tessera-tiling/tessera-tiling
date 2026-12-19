// SPDX-License-Identifier: GPL-3.0-or-later
use serde::{Deserialize, Serialize};

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    Serialize,
    Deserialize,
    strum::Display,
    strum::IntoStaticStr,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum WindowRole {
    #[default]
    Normal,
    Dialog,
    Modal,
    Desktop,
    Dock,
    Splash,
}

impl WindowRole {
    /// Every role, in declaration order.
    pub const ALL: [Self; 6] = [
        Self::Normal,
        Self::Dialog,
        Self::Modal,
        Self::Desktop,
        Self::Dock,
        Self::Splash,
    ];

    pub const fn is_tileable(self) -> bool {
        matches!(self, Self::Normal)
    }

    pub const fn is_floating(self) -> bool {
        matches!(self, Self::Dialog | Self::Modal)
    }

    pub const fn is_system_surface(self) -> bool {
        matches!(self, Self::Desktop | Self::Dock | Self::Splash)
    }

    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

#[derive(
    Clone,
    Copy,
    Debug,
    Eq,
    Hash,
    Ord,
    PartialEq,
    PartialOrd,
    Serialize,
    Deserialize,
    strum::Display,
    strum::IntoStaticStr,
    strum::VariantNames,
    strum::VariantArray,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum IdentityField {
    WmClass,
    BundleId,
    ProcessName,
    AppUserModelId,
    AppId,
    Any,
}

impl IdentityField {
    /// Every field in declaration order; consumers `match` each one exhaustively.
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;

    pub fn as_str(self) -> &'static str {
        self.into()
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct ApplicationIdentity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wm_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub process_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_user_model_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_class: Option<String>,
}

impl ApplicationIdentity {
    pub const fn new() -> Self {
        Self {
            wm_class: None,
            bundle_id: None,
            process_name: None,
            app_user_model_id: None,
            app_id: None,
            reported_class: None,
        }
    }

    pub fn with_wm_class(mut self, wm_class: impl Into<String>) -> Self {
        self.wm_class = Some(wm_class.into());
        self
    }

    pub fn with_bundle_id(mut self, bundle_id: impl Into<String>) -> Self {
        self.bundle_id = Some(bundle_id.into());
        self
    }

    pub fn with_process_name(mut self, process_name: impl Into<String>) -> Self {
        self.process_name = Some(process_name.into());
        self
    }

    pub fn with_app_user_model_id(mut self, app_user_model_id: impl Into<String>) -> Self {
        self.app_user_model_id = Some(app_user_model_id.into());
        self
    }

    pub fn with_app_id(mut self, app_id: impl Into<String>) -> Self {
        self.app_id = Some(app_id.into());
        self
    }

    pub fn from_wm_class(wm_class: impl Into<String>) -> Self {
        Self::new().with_wm_class(wm_class)
    }

    pub fn is_empty(&self) -> bool {
        let Self {
            wm_class,
            bundle_id,
            process_name,
            app_user_model_id,
            app_id,
            reported_class: _,
        } = self;
        wm_class.is_none()
            && bundle_id.is_none()
            && process_name.is_none()
            && app_user_model_id.is_none()
            && app_id.is_none()
    }

    pub fn get_field(&self, field: IdentityField) -> Option<&str> {
        match field {
            IdentityField::WmClass => self.wm_class.as_deref(),
            IdentityField::BundleId => self.bundle_id.as_deref(),
            IdentityField::ProcessName => self.process_name.as_deref(),
            IdentityField::AppUserModelId => self.app_user_model_id.as_deref(),
            IdentityField::AppId => self.app_id.as_deref(),
            IdentityField::Any => None,
        }
    }

    pub fn matches_any_field(&self, pattern: &str) -> bool {
        let Self {
            wm_class,
            bundle_id,
            process_name,
            app_user_model_id,
            app_id,
            reported_class: _,
        } = self;
        [
            wm_class.as_deref(),
            bundle_id.as_deref(),
            process_name.as_deref(),
            app_user_model_id.as_deref(),
            app_id.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(|value| glob_match::glob_match(pattern, value))
    }

    pub fn matches_identity(&self, selector: &ApplicationIdentity) -> bool {
        let field_matches = |pattern: &Option<String>, value: &Option<String>| -> bool {
            match (pattern, value) {
                (Some(pat), Some(val)) => glob_match::glob_match(pat, val),
                _ => false,
            }
        };
        let Self {
            wm_class,
            bundle_id,
            process_name,
            app_user_model_id,
            app_id,
            reported_class: _,
        } = self;
        let ApplicationIdentity {
            wm_class: selector_wm_class,
            bundle_id: selector_bundle_id,
            process_name: selector_process_name,
            app_user_model_id: selector_app_user_model_id,
            app_id: selector_app_id,
            reported_class: _,
        } = selector;

        field_matches(selector_wm_class, wm_class)
            || field_matches(selector_bundle_id, bundle_id)
            || field_matches(selector_process_name, process_name)
            || field_matches(selector_app_user_model_id, app_user_model_id)
            || field_matches(selector_app_id, app_id)
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct RuleSelector {
    pub field: IdentityField,
    pub pattern: String,
}

impl RuleSelector {
    pub fn new(field: IdentityField, pattern: impl Into<String>) -> Self {
        Self {
            field,
            pattern: pattern.into(),
        }
    }

    pub fn matches(&self, identity: &ApplicationIdentity) -> bool {
        if self.field == IdentityField::Any {
            return identity.matches_any_field(&self.pattern);
        }
        match identity.get_field(self.field) {
            Some(value) => glob_match::glob_match(&self.pattern, value),
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WindowRole;

    #[test]
    fn all_lists_every_role_once_in_declaration_order() {
        // The exhaustive match fails to compile when a variant is added,
        // forcing `ALL` to be updated with it.
        for role in WindowRole::ALL {
            match role {
                WindowRole::Normal
                | WindowRole::Dialog
                | WindowRole::Modal
                | WindowRole::Desktop
                | WindowRole::Dock
                | WindowRole::Splash => {}
            }
        }
        let names = WindowRole::ALL.map(WindowRole::as_str);
        assert_eq!(
            names,
            ["normal", "dialog", "modal", "desktop", "dock", "splash"]
        );
    }
}
