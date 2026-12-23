// SPDX-License-Identifier: Elastic-2.0
//! The Pro Fluent catalogs, registered beside the core catalogs.

use std::sync::Once;

use tessera_i18n::{CatalogBundle, register_bundles};

/// The message ids of the Pro catalogs.
pub mod ids {
    include!(concat!(env!("OUT_DIR"), "/ids.rs"));
}

/// The Pro catalogs: one Fluent source for each locale they ship.
pub const BUNDLE: CatalogBundle = CatalogBundle {
    name: "tessera-pro",
    source,
};

fn source(locale: &str) -> Option<&'static str> {
    include!(concat!(env!("OUT_DIR"), "/sources.rs"))
}

/// Registers the Pro catalogs for this process; later calls do nothing.
///
/// # Panics
///
/// A Pro id collides with a core id, or another catalog was registered first.
pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| register_bundles(vec![BUNDLE]).expect("register the Pro catalogs"));
}
