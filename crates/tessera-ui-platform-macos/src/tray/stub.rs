// SPDX-License-Identifier: GPL-3.0-or-later
//! Off macOS there is no status bar: the backend reports itself unavailable.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{TrayActionCallback, TrayError, TrayIcon};

#[derive(Debug, Default)]
pub struct Owner;

pub fn available() -> bool {
    false
}

pub fn set_sink(_: &Owner, _: TrayActionCallback) {}

pub fn set(
    _: &Owner,
    _: TrayIcon,
    _: &Tree,
    _: &Localizer,
    _: &DrawnValues,
) -> Result<(), TrayError> {
    Err(TrayError::Unsupported(tessera_ui::Platform::MacOs.as_str()))
}

pub fn remove(_: &Owner) -> Result<(), TrayError> {
    Err(TrayError::Unsupported(tessera_ui::Platform::MacOs.as_str()))
}
