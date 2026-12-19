// SPDX-License-Identifier: GPL-3.0-or-later
//! The causes this provider refuses a session with: libadwaita's own catalog ids,
//! carried by the neutral [`UiUnavailableReason::Provider`] so `tessera-ui` names no
//! toolkit-specific cause. Every id is a message in the localization catalog.

use tessera_i18n::Message;
use tessera_ui::provider::{LocationFault, UiProviderId, UiUnavailableReason};

/// The library could not be loaded from `path`. Arguments: `path`, `error`.
pub const CANNOT_LOAD: Message = tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_CANNOT_LOAD;
/// The library at `path` reports no version. Arguments: `path`, `error`.
pub const NO_VERSION: Message = tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_NO_VERSION;
/// The library is older than the contract's minimum. Arguments: `found`, `minimum`.
pub const TOO_OLD: Message = tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_TOO_OLD;
/// The library lacks a symbol the contract requires. Arguments: `version`, `name`.
pub const LACKS: Message = tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_LACKS;
/// The default soname is in no fixed system library directory. Arguments: `soname`.
pub const NOT_IN_SYSTEM_DIRS: Message =
    tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_NOT_IN_SYSTEM_DIRS;
/// The file, or a directory it is reached through, is not trusted. Arguments: `path`, `fault`.
pub const UNSAFE_LOCATION: Message = tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_UNSAFE;

/// Every id this provider produces, for the catalog check.
pub const IDS: [Message; 6] = [
    CANNOT_LOAD,
    NO_VERSION,
    TOO_OLD,
    LACKS,
    NOT_IN_SYSTEM_DIRS,
    UNSAFE_LOCATION,
];

fn reason(reason_id: Message, args: Vec<(&'static str, String)>) -> UiUnavailableReason {
    UiUnavailableReason::Provider {
        provider: UiProviderId::ADWAITA,
        reason_id,
        args,
    }
}

#[must_use]
pub fn cannot_load(path: String, error: String) -> UiUnavailableReason {
    reason(CANNOT_LOAD, vec![("path", path), ("error", error)])
}

#[must_use]
pub fn no_version(path: String, error: String) -> UiUnavailableReason {
    reason(NO_VERSION, vec![("path", path), ("error", error)])
}

#[must_use]
pub fn too_old(found: String, minimum: String) -> UiUnavailableReason {
    reason(TOO_OLD, vec![("found", found), ("minimum", minimum)])
}

#[must_use]
pub fn lacks(version: String, name: String) -> UiUnavailableReason {
    reason(LACKS, vec![("version", version), ("name", name)])
}

#[must_use]
pub fn not_in_system_dirs(soname: String) -> UiUnavailableReason {
    reason(NOT_IN_SYSTEM_DIRS, vec![("soname", soname)])
}

#[must_use]
pub fn unsafe_location(path: String, fault: LocationFault) -> UiUnavailableReason {
    reason(
        UNSAFE_LOCATION,
        vec![("path", path), ("fault", fault.token().to_owned())],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_i18n::Localizer;

    #[test]
    fn every_id_is_a_message_in_the_english_catalog() {
        let localizer = Localizer::with_locale("en");
        for id in IDS {
            let args = [
                "path", "error", "found", "minimum", "version", "name", "soname", "fault",
            ]
            .map(|name| (name, "x".to_owned()));
            assert_ne!(
                localizer.text_with_pairs(id, &args),
                id.as_str(),
                "{id} missing"
            );
        }
    }
}
