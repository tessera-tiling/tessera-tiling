// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI ports an extension fills: Preferences pages, tray entries and icons.
//!
//! The core build fills none of them. The composition root hands the contributions to
//! [`crate::preferences::pages::page_set::PageSet`] and [`crate::toolkit::tray::tray_menu_with`];
//! a provider realizes what they declare with its native widgets, as it does for core surfaces.

use std::rc::Rc;
use std::sync::OnceLock;

use crate::preferences::navigation::SectionId;
use crate::preferences::pages::driver::PreferencesPage;
use crate::preferences::pages::rows::RowsError;
use crate::preferences::{PreferencesChange, PreferencesModel};
use crate::toolkit::component::TreeNode;
use crate::toolkit::id::NodeId;
use crate::tray::TrayMenuModel;

/// A feature the core asks the licence port about, by the name the port knows it under.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Feature(pub &'static str);

impl Feature {
    pub const CUSTOM_LAYOUTS: Self = Self("custom-layouts");
    pub const WINDOW_SESSIONS: Self = Self("window-sessions");
    pub const CONTEXT_PROFILES: Self = Self("context-profiles");
    pub const CONFIG_SYNC: Self = Self("config-sync");
}

/// Features granted in one snapshot of the licence.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FeatureSet(std::collections::BTreeSet<String>);

impl FromIterator<Feature> for FeatureSet {
    fn from_iter<T: IntoIterator<Item = Feature>>(features: T) -> Self {
        Self(
            features
                .into_iter()
                .map(|feature| feature.0.to_owned())
                .collect(),
        )
    }
}

impl FeatureSet {
    /// Unconditional items and granted features are visible.
    #[must_use]
    pub fn shows(&self, requires: Option<Feature>) -> bool {
        requires.is_none_or(|feature| self.0.contains(feature.0))
    }
}

/// Whether a feature an extension grants can be used in this session.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FeatureGate {
    /// The feature can be used.
    Available,
    /// The feature is offered but not granted: it stays in sight, inert.
    Locked,
    /// The feature is not offered: it is not shown.
    #[default]
    Unsupported,
}

/// The state the page of `section` reads from `model`: what its extension wrote there, or the
/// default when it wrote nothing that reads as `T`.
#[must_use]
pub fn page_state<T: serde::de::DeserializeOwned + Default>(
    model: &PreferencesModel,
    section: SectionId,
) -> T {
    model
        .pages
        .get(section.id())
        .and_then(|state| T::deserialize(state).ok())
        .unwrap_or_default()
}

/// Writes `state` as the state the page of `section` reads.
pub fn set_page_state<T: serde::Serialize>(
    model: &mut PreferencesModel,
    section: SectionId,
    state: &T,
) {
    let state = serde_json::to_value(state).unwrap_or_default();
    model.pages.insert(section.id().to_owned(), state);
}

/// The change the page of `section` sends for its extension; see
/// [`PreferencesChange::Contributed`].
#[must_use]
pub fn contributed_change<T: serde::Serialize>(
    section: SectionId,
    change: &T,
    own_answer: bool,
) -> PreferencesChange {
    PreferencesChange::Contributed {
        section,
        change: serde_json::to_value(change).unwrap_or_default(),
        own_answer,
    }
}

/// The change of the page of `section` that `change` carries, when it carries one.
#[must_use]
pub fn contributed_of<T: serde::de::DeserializeOwned>(
    change: &PreferencesChange,
    section: SectionId,
) -> Option<T> {
    match change {
        PreferencesChange::Contributed {
            section: of,
            change,
            ..
        } if *of == section => T::deserialize(change).ok(),
        _ => None,
    }
}

/// A Preferences section whose page an extension builds.
pub trait SectionContribution: Send + Sync {
    /// The section this contribution opens. Its navigation row (group, label id, icon name,
    /// search anchors) is the section's descriptor.
    fn section(&self) -> SectionId;

    /// The page of the section, declared under `content` over the confirmed model `snapshot`.
    ///
    /// # Errors
    ///
    /// The rows of the page could not be declared.
    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError>;
}

/// Entries an extension adds to the tray menu, after the core entries that organize windows.
pub trait TrayContribution {
    /// The entries for the menu `menu`, built from `model`. Their ids sit under `menu`.
    fn entries(&self, menu: &NodeId, model: &TrayMenuModel) -> Vec<TreeNode>;
}

/// One icon an extension ships, in the form each provider family loads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ContributedIcon {
    /// The symbolic icon name sections and entries use.
    pub name: &'static str,
    /// The SVG the GTK and Qt providers register under `name`.
    pub svg: &'static [u8],
    /// The SF Symbol the macOS provider shows.
    pub sf_symbol: &'static str,
    /// The Segoe Fluent Icons glyph the Windows provider shows.
    pub glyph: &'static str,
}

/// The icons an extension ships.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct IconBundle {
    /// Every icon of the bundle, one row each.
    pub icons: &'static [ContributedIcon],
}

impl IconBundle {
    /// The icon named `name`, or `None` when the bundle ships none.
    #[must_use]
    pub fn icon(&self, name: &str) -> Option<&'static ContributedIcon> {
        self.icons.iter().find(|icon| icon.name == name)
    }
}

/// Why [`register_icons`] refused a bundle.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum IconRegistryError {
    /// The icons were already registered for this process.
    #[error("icons already registered")]
    AlreadyRegistered,
}

static REGISTERED_ICONS: OnceLock<IconBundle> = OnceLock::new();

/// The icons [`register_icons`] registered in this process; empty before.
#[must_use]
pub fn registered_icons() -> IconBundle {
    REGISTERED_ICONS.get().copied().unwrap_or_default()
}

/// Registers the icons the extensions of this build ship, once per process and before the
/// first window loads an icon.
///
/// # Errors
///
/// [`IconRegistryError::AlreadyRegistered`] on a second call.
pub fn register_icons(bundle: IconBundle) -> Result<(), IconRegistryError> {
    REGISTERED_ICONS
        .set(bundle)
        .map_err(|_| IconRegistryError::AlreadyRegistered)
}
