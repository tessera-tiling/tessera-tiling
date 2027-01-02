// SPDX-License-Identifier: GPL-3.0-or-later
//! configuration and durable application state.
//!
//! The module decodes the YAML document into a typed
//! [`AppConfig`], reports everything it cannot honor as a [`ConfigDiagnostic`],
//! and keeps every unknown key alive so [`save_config`] never loses data.
//!
//! Three rules shape the design:
//!
//! 1. **Typed where it matters.** The layout order, margins, paddings, floating
//!    rules, and the numbers the tiling policy needs are decoded into
//!    [`tessera_core::layout::LayoutId`] and plain integers. Nothing here knows
//!    about GTK, X11, or the worker protocol.
//! 2. **Nothing is dropped.** Additional preferences and command bindings use
//!    typed `Preferences` and [`Bindings`] views over [`AppConfig::extra`].
//!    Unknown/macOS-only keys and layout keys Tessera does not ship are preserved
//!    in [`AppConfig::extra`] and
//!    [`AppConfig::unknown_layouts`], reported with the
//!    `error-config-unsupported-key` and `error-config-unknown-layout` ids, and
//!    written back on save.
//! 3. **Ids, not prose.** Diagnostics carry a Fluent message id from
//!    [`tessera_i18n`]; this crate never embeds user-facing English, so the
//!    presentation layer chooses the language.
//!
//! Precedence is built-in defaults ([`AppConfig::default`]) < user YAML
//! ([`load_config`]) < explicit caller overrides
//! ([`AppConfig::apply_overrides`]).

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![forbid(unsafe_code)]

/// The scalar settings, spelled once. Each consumer macro receives this table
/// and generates its own view of it (`AppConfig`, the wire struct, the saved
/// document, the decoder, the encoder, and the `Settings` conversion), so a new
/// scalar setting is one entry here.
///
/// Entry: docs, field, type, default, YAML key, and the extra `serde`
/// attributes the wire decoder needs.
macro_rules! scalar_settings {
    ($consumer:ident) => {
        $consumer! {
            /// Whether windows keep a gap between them.
            window_margins: bool = false, "window-margins", wire();
            /// Whether window margins only apply when more than one window is visible.
            smart_window_margins: bool = false, "smart-window-margins", wire();
            /// Gap between windows, in pixels, when `window_margins` is on.
            window_margin_size: u32 = 0, "window-margin-size",
                wire(default, deserialize_with = "crate::codec::opt_u32");
            /// Minimum tiled window width, in pixels; `0` disables the limit.
            window_minimum_width: u32 = 0, "window-minimum-width",
                wire(default, deserialize_with = "crate::codec::opt_u32");
            /// Minimum tiled window height, in pixels; `0` disables the limit.
            window_minimum_height: u32 = 0, "window-minimum-height",
                wire(default, deserialize_with = "crate::codec::opt_u32");
            /// Whether `floating` lists what floats (`true`) or what must stay tiled
            /// (`false`).
            floating_is_blacklist: bool = true, "floating-is-blacklist", wire();
            /// Whether windows smaller than `small_window_size` float.
            float_small_windows: bool = true, "float-small-windows", wire();
            /// Threshold, in pixels, used by `float_small_windows`.
            small_window_size: u32 = SMALL_WINDOW_SIZE_DEFAULT, "small-window-size",
                wire(default, deserialize_with = "crate::codec::opt_small_window_size");
            /// Padding between the screen edge and the tiling area, in pixels.
            screen_padding_top: u32 = 0, "screen-padding-top",
                wire(default, deserialize_with = "crate::codec::opt_u32");
            /// Right screen padding, in pixels.
            screen_padding_right: u32 = 0, "screen-padding-right",
                wire(default, deserialize_with = "crate::codec::opt_u32");
            /// Bottom screen padding, in pixels.
            screen_padding_bottom: u32 = 0, "screen-padding-bottom",
                wire(default, deserialize_with = "crate::codec::opt_u32");
            /// Left screen padding, in pixels.
            screen_padding_left: u32 = 0, "screen-padding-left",
                wire(default, deserialize_with = "crate::codec::opt_u32");
            /// Whether tiling is currently enabled.
            tiling_enabled: bool = true, "tiling-enabled", wire();
            /// Maximum number of windows to tile; `0` disables the limit (unlimited).
            window_max_count: u32 = WINDOW_MAX_COUNT_DEFAULT, "window-max-count",
                wire(default, deserialize_with = "crate::codec::opt_u32");
        }
    };
}

pub mod bindings;
mod codec;
mod error;
pub mod first_frames;
mod layouts;
pub mod monitor_arrangements;
mod overrides;
pub mod preferences;
mod profiles;
pub use profiles::{ProfileEdit, ProfileError, UnknownField, profile_yaml, take_unknown};
mod projection;
mod raw;
mod replace;
pub mod schema;
mod session_files;
mod settings;
mod store;
pub mod sync;
pub mod sync_state;
mod windows_rules;

pub use store::paths::{ConfigSelection, load_native_config};
pub use store::persistence;

pub use bindings::{Bindings, ShortcutError, parse_chord};
pub use error::{ConfigDiagnostic, ConfigError, InvalidReason, RowProblem, ValueError};
pub use layouts::discover_custom_layouts;
pub use layouts::workspace_layouts::{
    LayoutProblem, LayoutReason, MAX_DESKTOPS, MalformedExtension, MonitorNames,
    WorkspaceLayoutEntry, overlay_for_monitors,
};
pub use overrides::ConfigOverrides;
pub use persistence::{RawValue, SaveRequest, load_config, merge_config, save_config, save_with};
pub use projection::CoreSettings;
pub use replace::{replace_checked, replace_file};
pub use schema::{
    CONFIG_KEYS, ConfigKey, KNOWN_KEYS, KeyKind, PREFERENCE_KEYS, RETIRED_KEYS, ValueType,
    config_key, is_known_key, is_preference_key, is_retired_key, json_schema, validate_raw_value,
};
pub use session_files::{
    ListedSession, SESSION_FILE_MAX_BYTES, SESSION_MAX_ENTRIES, SessionFileError,
    StagedSessionRename, check_session, copy_session, delete_session, list_sessions,
    misnamed_session_files, read_session, rename_session, session_path, stage_session_rename,
    write_session, write_session_with_replace,
};
pub use settings::StoredKey;
pub use tessera_settings::shortcuts::{CommandBinding, KeyBinding};

use std::collections::BTreeMap;
use tessera_core::layout::LayoutId;
use tessera_core::window_limit::{SMALL_WINDOW_SIZE_DEFAULT, WINDOW_MAX_COUNT_DEFAULT};
use tessera_settings::FloatingBundle;

/// Tessera-owned extension key holding the layout chosen per output
/// (`output name -> layout key`) for `IndependentPerOutput`.
///
/// The reference document has no equivalent, so it lives in [`AppConfig::extra`]
/// and round-trips like any other extension.
pub const OUTPUT_LAYOUTS_KEY: &str = "tessera-output-layouts";
/// Tessera-owned extension storing the selected layout by workspace index.
pub const WORKSPACE_LAYOUTS_KEY: &str = "tessera-workspace-layouts";
/// Tessera-owned extension holding the workspace number of each desktop of this computer, by the
/// identifier the system gives the desktop. It means nothing on another computer.
pub const DESKTOPS_KEY: &str = "tessera-desktops";
/// Tessera-owned extension listing the storage keys of the outputs of this computer that show the
/// same windows on every workspace, as each was last observed.
pub const SPANNING_OUTPUTS_KEY: &str = "tessera-outputs-on-every-workspace";
/// Extension holding the arrangement settings of each set of connected outputs, by their joined
/// storage keys. It means nothing on another computer.
pub const TOPOLOGY_PROFILES_KEY: &str = "topology-profiles";
/// Tessera-owned extension recording, per output storage key, the output
/// classes whose layout suggestion the user dismissed.
pub const LAYOUT_SUGGESTIONS_KEY: &str = "tessera-layout-suggestions";
/// The field naming the window titles a `floating` or `workspace-assignments`
/// row is narrowed to. The serde attribute of the typed wire view spells it
/// too, because an attribute cannot name a constant.
pub(crate) const WINDOW_TITLES_FIELD: &str = "window-titles";
/// Tessera-owned extension assigning matching windows to global workspaces.
pub const WINDOW_WORKSPACES_KEY: &str = "workspace-assignments";
/// Tessera-owned extension storing named workspace layout presets.
pub const PRESETS_KEY: &str = "presets";
/// Tessera-owned extension listing the context profiles.
pub const PROFILES_KEY: &str = "profiles";
/// The per-rule switch field of a `floating` or `workspace-assignments` row.
/// Absent means enabled; only a disabled rule writes it (`false`).
pub(crate) const ENABLED_FIELD: &str = "enabled";
/// The rule-id field of a `workspace-assignments` row.
pub(crate) const ID_FIELD: &str = "id";
/// The workspace-index field of a `workspace-assignments` row.
pub(crate) const WORKSPACE_FIELD: &str = "workspace";

macro_rules! app_config {
    ($($(#[$doc:meta])* $field:ident: $ty:ty = $default:expr, $key:literal, wire($($wire:tt)*);)*) => {
        /// The decoded configuration.
        ///
        /// Every field has a default matching the shipped reference for the keys
        /// Tessera decodes, so a partial document only changes what it names.
        #[derive(Clone, Debug, PartialEq)]
        pub struct AppConfig {
            /// Layouts the user cycles through, in user order.
            pub layouts: Vec<LayoutId>,
            /// Layout key strings Tessera does not implement, in the order they were
            /// read. They are inert for tiling and are written back on save.
            pub unknown_layouts: Vec<String>,
            /// Applications or window titles that float instead of tiling.
            pub floating: Vec<FloatingBundle>,
            $($(#[$doc])* pub $field: $ty,)*
            /// Additional typed preferences/bindings and unknown keys.
            /// Use `preferences`/`bindings` and their setters for validated typed edits.
            /// Retaining this storage keeps existing struct literals source-compatible.
            ///
            /// Every `PREFERENCE_KEYS` entry lives here under its YAML spelling and is
            /// decoded by `Preferences`; the [`AppConfig::preferences`] and scalar
            /// accessors such as [`AppConfig::mouse_swaps_windows`] are the read paths.
            /// See the [`preferences`] module documentation for the
            /// contract and the reason the keys are not direct fields.
            pub extra: BTreeMap<String, RawValue>,
        }

        impl Default for AppConfig {
            fn default() -> Self {
                Self {
                    layouts: LayoutId::DEFAULT_CYCLE.to_vec(),
                    unknown_layouts: Vec::new(),
                    floating: Vec::new(),
                    $($field: $default,)*
                    extra: BTreeMap::new(),
                }
            }
        }
    };
}
scalar_settings!(app_config);

impl AppConfig {
    /// Every layout key to write back, decoded layouts first and unknown keys
    /// after.
    pub fn layout_keys(&self) -> Vec<String> {
        let mut keys: Vec<String> = self
            .layouts
            .iter()
            .map(|layout| layout.key().to_owned())
            .collect();
        keys.extend(self.unknown_layouts.iter().cloned());

        keys
    }

    /// These settings with the layout cycle, the active layout and the remembered layouts of `file`,
    /// and with what Tessera itself noted there about the monitors and the desktops.
    #[must_use]
    pub fn with_layouts_of(mut self, file: &Self) -> Self {
        self.layouts.clone_from(&file.layouts);
        self.unknown_layouts.clone_from(&file.unknown_layouts);
        for key in [
            preferences::ACTIVE_LAYOUT_KEY,
            OUTPUT_LAYOUTS_KEY,
            WORKSPACE_LAYOUTS_KEY,
            TOPOLOGY_PROFILES_KEY,
            SPANNING_OUTPUTS_KEY,
            DESKTOPS_KEY,
        ] {
            match file.extra.get(key) {
                Some(value) => self.extra.insert(key.to_owned(), value.clone()),
                None => self.extra.remove(key),
            };
        }
        self
    }
}
