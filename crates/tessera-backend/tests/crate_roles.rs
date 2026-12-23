// SPDX-License-Identifier: GPL-3.0-or-later
//! The role of every workspace crate, read from its name. Shared by the dependency rules and the
//! module-organization ratchet so both judge a crate by the same role.

/// What a crate is for. Each crate has exactly one role; a crate that matches none is refused.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Role {
    /// `tessera-backend` or `tessera-ui`: the port a family implements.
    Contract,
    /// `tessera-backend-<backend>`: one window-manager adapter.
    Adapter,
    /// `tessera-backend-bridge`: the driver the compositor-extension adapters share.
    SharedDriver,
    /// One UI provider of [`PROVIDERS`].
    Provider,
    /// `tessera-ui-<toolkit>-toolkit`: realization shared by providers of one toolkit.
    SharedToolkit,
    /// `tessera-ui-platform-<os>`: operating-system services shared by providers.
    PlatformServices,
    /// `tessera-ui-plugin-<family>`: the `cdylib` that exports providers over the plugin ABI.
    PluginLibrary,
    /// `tessera-ui-tables`: the per-system value tables.
    ValueTables,
    /// `tessera-<family>-test-support`: fakes and suites, a dev-dependency only.
    TestSupport,
    /// `tessera-<family>-build-support`: shared by a build script and tests, never linked.
    BuildSupport,
    /// `tessera-app`: the only crate that knows every family.
    CompositionRoot,
    /// A domain crate of [`BOUNDED`] that names neither family.
    Neutral,
}

/// The UI providers: each draws the Preferences window with one toolkit.
pub const PROVIDERS: [&str; 6] = [
    "tessera-ui-gtk",
    "tessera-ui-adwaita",
    "tessera-ui-qt",
    "tessera-ui-macos",
    "tessera-ui-windows",
    "tessera-ui-iced",
];

/// The contracts and the neutral crates, each with the only workspace crates it may depend on.
pub const BOUNDED: &[(&str, &[&str])] = &[
    ("tessera-backend", &["tessera-core"]),
    (
        "tessera-ui",
        &["tessera-core", "tessera-i18n", "tessera-settings"],
    ),
    ("tessera-core", &[]),
    ("tessera-control", &["tessera-core"]),
    ("tessera-frame", &[]),
    ("tessera-i18n", &["tessera-core"]),
    ("tessera-logfile", &[]),
    ("tessera-settings", &["tessera-core", "tessera-i18n"]),
    (
        "tessera-config",
        &["tessera-core", "tessera-i18n", "tessera-settings"],
    ),
    // Vendored binding of the Windows App SDK notifications, used by the Windows platform crate.
    ("winappsdk-notifications", &[]),
];

/// The role of `name`, or `None` when no role claims it.
pub fn role_of(name: &str) -> Option<Role> {
    let role = if name.starts_with("tessera-") && name.ends_with("-test-support") {
        Role::TestSupport
    } else if name.starts_with("tessera-") && name.ends_with("-build-support") {
        Role::BuildSupport
    } else if name == "tessera-app" {
        Role::CompositionRoot
    } else if name == "tessera-backend" || name == "tessera-ui" {
        Role::Contract
    } else if name == "tessera-backend-bridge" {
        Role::SharedDriver
    } else if name == "tessera-ui-tables" {
        Role::ValueTables
    } else if PROVIDERS.contains(&name) {
        Role::Provider
    } else if name.starts_with("tessera-ui-plugin-") {
        Role::PluginLibrary
    } else if name.starts_with("tessera-ui-platform-") {
        Role::PlatformServices
    } else if name.starts_with("tessera-ui-") && name.ends_with("-toolkit") {
        Role::SharedToolkit
    } else if name.starts_with("tessera-backend-") {
        Role::Adapter
    } else if BOUNDED.iter().any(|(bounded, _)| *bounded == name) {
        Role::Neutral
    } else {
        return None;
    };
    Some(role)
}

/// Classify by directory, including future nested packages.
pub(crate) fn in_pro(path: &std::path::Path, workspace: &std::path::Path) -> bool {
    path.starts_with(workspace.join("crates/tessera-pro"))
}
