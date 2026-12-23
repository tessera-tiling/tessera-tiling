// SPDX-License-Identifier: GPL-3.0-or-later
//! What the libadwaita provider needs from the library, checked before
//! `adw_init`.
//!
//! The provider builds libadwaita objects by type name and reaches their
//! properties and signals by name, so a library that lacks one would fail in
//! the middle of a window. The probe checks the whole contract first and
//! refuses such a library with the name it lacks. Checking registers the
//! types but leaves the display alone: `gtk-theme-name` only changes at
//! `adw_init`.

use gtk4::glib;
use gtk4::glib::prelude::*;
use gtk4::glib::subclass::signal::SignalId;

use crate::platform::loader::AdwLibrary;

/// One libadwaita type, by the function that registers it, with the
/// properties and signals the provider uses.
#[derive(Clone, Copy, Debug)]
pub struct TypeContract {
    /// The `adw_*_get_type` function.
    pub getter: &'static str,
    /// Property names, as `g_object_class_find_property` takes them.
    pub properties: &'static [&'static str],
    /// Signal names, as `g_signal_lookup` takes them (interfaces included).
    pub signals: &'static [&'static str],
}

/// Everything a library must name for the provider to use it.
#[derive(Clone, Copy, Debug)]
pub struct Contract {
    /// The types, each with its properties and signals.
    pub types: &'static [TypeContract],
    /// Functions called by name (`dlsym`).
    pub symbols: &'static [&'static str],
}

const fn adw(
    getter: &'static str,
    properties: &'static [&'static str],
    signals: &'static [&'static str],
) -> TypeContract {
    TypeContract {
        getter,
        properties,
        signals,
    }
}

/// The oldest libadwaita the provider accepts.
pub const MINIMUM_VERSION: (u32, u32) = (1, 5);

/// The contract of the libadwaita provider: the rows of the look and
/// the frame of design §6. Its minimum supported runtime is [`MINIMUM_VERSION`].
pub const ADW_CONTRACT: Contract = Contract {
    types: &[
        adw("adw_application_window_get_type", &["content"], &[]),
        adw("adw_toolbar_view_get_type", &["content"], &[]),
        adw("adw_header_bar_get_type", &["title-widget"], &[]),
        adw("adw_window_title_get_type", &["title", "subtitle"], &[]),
        adw(
            "adw_overlay_split_view_get_type",
            &["sidebar", "content", "show-sidebar", "collapsed"],
            &[],
        ),
        adw(
            "adw_breakpoint_get_type",
            &["condition"],
            &["apply", "unapply"],
        ),
        adw("adw_preferences_page_get_type", &["title"], &[]),
        adw(
            "adw_clamp_get_type",
            &["maximum-size", "tightening-threshold"],
            &[],
        ),
        adw(
            "adw_preferences_group_get_type",
            &["title", "description", "header-suffix"],
            &[],
        ),
        adw(
            "adw_preferences_row_get_type",
            &["title", "use-markup"],
            &[],
        ),
        adw(
            "adw_action_row_get_type",
            &["subtitle", "title-lines", "activatable-widget"],
            &["activated"],
        ),
        adw("adw_switch_row_get_type", &["active"], &[]),
        adw(
            "adw_combo_row_get_type",
            &["model", "selected", "selected-item"],
            &[],
        ),
        adw(
            "adw_entry_row_get_type",
            &["text", "input-purpose"],
            &["entry-activated", "changed"],
        ),
        adw(
            "adw_spin_row_get_type",
            &["adjustment", "value", "digits", "numeric"],
            &[],
        ),
        adw(
            "adw_banner_get_type",
            &["title", "revealed", "button-label", "use-markup"],
            &["button-clicked"],
        ),
        adw("adw_toast_overlay_get_type", &["child"], &[]),
        adw(
            "adw_toast_get_type",
            &["title", "button-label", "use-markup", "timeout"],
            &["button-clicked"],
        ),
        adw(
            "adw_dialog_get_type",
            &[
                "child",
                "title",
                "content-width",
                "content-height",
                "follows-content-size",
                "default-widget",
                "can-close",
            ],
            &["closed"],
        ),
        adw(
            "adw_alert_dialog_get_type",
            &["heading", "body", "default-response", "close-response"],
            &["response"],
        ),
        adw(
            "adw_style_manager_get_type",
            &["color-scheme", "dark", "high-contrast"],
            &[],
        ),
    ],
    symbols: &[
        "adw_init",
        "adw_preferences_page_add",
        "adw_preferences_group_add",
        "adw_action_row_add_suffix",
        "adw_action_row_add_prefix",
        "adw_entry_row_add_suffix",
        "adw_breakpoint_condition_parse",
        "adw_breakpoint_add_setter",
        "adw_style_manager_get_default",
        "adw_toast_overlay_add_toast",
        "adw_toast_dismiss",
        "adw_dialog_present",
        "adw_dialog_force_close",
        "adw_alert_dialog_add_response",
        "adw_alert_dialog_set_response_appearance",
    ],
};

/// The first name of the contract a library lacks, as the technical identifier the probe's
/// reason shows.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct MissingName(String);

impl From<String> for MissingName {
    fn from(name: String) -> Self {
        Self(name)
    }
}

impl Contract {
    /// Checks every name of the contract in `library`, in table order.
    ///
    /// # Errors
    ///
    /// The first missing name, as the technical identifier the probe's reason
    /// shows: a getter, `Type` for a type, `Type:property`, `Type::signal` or a
    /// symbol. The wording around it is the catalog's.
    pub fn check(&self, library: &dyn AdwLibrary) -> Result<(), MissingName> {
        for item in self.types {
            let type_ = library
                .type_from_getter(item.getter)
                .ok_or_else(|| item.getter.to_owned())?;
            let class = glib::Class::<glib::Object>::from_type(type_)
                .ok_or_else(|| type_.name().to_owned())?;
            for property_name in item.properties {
                let property = class
                    .find_property(property_name)
                    .ok_or_else(|| format!("{}:{property_name}", type_.name()))?;
                if !type_.is_a(property.owner_type()) {
                    return Err(format!("{}:{property_name}", type_.name()).into());
                }
            }
            if let Some(signal) = item
                .signals
                .iter()
                .find(|signal| SignalId::lookup(signal, type_).is_none())
            {
                return Err(format!("{}::{signal}", type_.name()).into());
            }
        }
        match self.symbols.iter().find(|name| !library.has_symbol(name)) {
            Some(name) => Err(MissingName::from(name.to_string())),
            None => Ok(()),
        }
    }
}
