// SPDX-License-Identifier: GPL-3.0-or-later
//! The platform appearance as Qt publishes it: the accent of the platform palette and the palette
//! or theme change that replaces it. The mechanism behind the core's system appearance port
//! ([`tessera_ui::system_appearance`]); the core decides what a change repaints.

use std::rc::Rc;

use tessera_ui::system_appearance::{AppearanceWatch, SystemAppearanceSource};

use super::shim;

/// The Qt platform palette as the platform appearance: its highlight, announced again when the
/// platform publishes another palette or theme.
///
/// Pattern: Adapter (the Qt application palette to [`SystemAppearanceSource`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct QtSystemAppearance;

impl SystemAppearanceSource for QtSystemAppearance {
    fn accent(&self) -> Option<[u8; 3]> {
        let (red, green, blue) = shim::native_highlight();
        Some([red, green, blue])
    }

    fn watch(&self, changed: Rc<dyn Fn()>) -> AppearanceWatch {
        // One watch serves the process: following again replaces it, and the core stops hearing
        // a source it no longer follows.
        if shim::watch_palette(Box::new(move || changed())) {
            AppearanceWatch::Watching
        } else {
            AppearanceWatch::Unsupported
        }
    }
}
