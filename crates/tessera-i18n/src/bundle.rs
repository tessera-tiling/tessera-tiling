// SPDX-License-Identifier: GPL-3.0-or-later
//! Extra Fluent catalogs an extension embeds beside the core catalogs.
//!
//! The composition root registers them once, before the first [`crate::Localizer`] looks a
//! message up. Registration refuses a bundle that defines an id the core catalogs or another
//! bundle already define, so an extension can never reword a core message.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use crate::manifest::{catalog_ids, message_ids};

/// One extension's catalogs: its Fluent source for each locale it ships.
#[derive(Clone, Copy, Debug)]
pub struct CatalogBundle {
    /// The bundle's name, used only to report a collision.
    pub name: &'static str,
    /// The Fluent source of `locale`, or `None` when the bundle ships no catalog for it.
    pub source: fn(locale: &str) -> Option<&'static str>,
}

/// Two catalogs define the same message id.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CatalogError {
    /// `bundle` defines `id`, which `owner` (`tessera` for the core catalogs) already defines.
    Collision {
        bundle: &'static str,
        owner: &'static str,
        id: String,
    },
    /// The bundles were already registered for this process.
    AlreadyRegistered,
}

static REGISTERED: OnceLock<Vec<CatalogBundle>> = OnceLock::new();

/// Checks that no two of the core catalogs and `bundles` define the same id, in any shipped locale.
///
/// # Errors
///
/// [`CatalogError::Collision`] names the first id defined twice.
pub fn check_bundles(bundles: &[CatalogBundle]) -> Result<(), CatalogError> {
    let mut owners: BTreeMap<String, &'static str> = catalog_ids()
        .iter()
        .map(|id| (id.clone(), "tessera"))
        .collect();
    for bundle in bundles {
        let ids: BTreeSet<String> = crate::shipped_locales()
            .into_iter()
            .filter_map(bundle.source)
            .flat_map(message_ids)
            .collect();
        for id in ids {
            if let Some(owner) = owners.insert(id.clone(), bundle.name) {
                return Err(CatalogError::Collision {
                    bundle: bundle.name,
                    owner,
                    id,
                });
            }
        }
    }
    Ok(())
}

/// Registers the extension catalogs every [`crate::Localizer`] of this process loads.
///
/// # Errors
///
/// A bundle collides with the core catalogs or another bundle, or bundles were already registered.
pub fn register_bundles(bundles: Vec<CatalogBundle>) -> Result<(), CatalogError> {
    check_bundles(&bundles)?;
    REGISTERED
        .set(bundles)
        .map_err(|_| CatalogError::AlreadyRegistered)
}

/// The registered bundles; none until [`register_bundles`] ran.
#[must_use]
pub fn registered_bundles() -> &'static [CatalogBundle] {
    REGISTERED.get().map_or(&[], Vec::as_slice)
}

/// The id `id` as the English catalog of a registered bundle defines it.
pub(crate) fn registered_id(id: &str) -> Option<&'static str> {
    static IDS: OnceLock<BTreeSet<&'static str>> = OnceLock::new();
    let bundles = REGISTERED.get()?;
    IDS.get_or_init(|| {
        bundles
            .iter()
            .filter_map(|bundle| (bundle.source)(crate::FALLBACK_LOCALE))
            .flat_map(message_ids)
            .map(|id| &*Box::leak(id.into_boxed_str()))
            .collect()
    })
    .get(id)
    .copied()
}
