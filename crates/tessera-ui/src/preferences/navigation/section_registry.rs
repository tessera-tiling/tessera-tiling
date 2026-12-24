// SPDX-License-Identifier: GPL-3.0-or-later
//! The core section order and the extension section registry.

use std::sync::OnceLock;

use super::{SECTIONS, SectionDescriptor, SectionId};

impl SectionId {
    /// Every section, in display order: the rows of [`SECTIONS`], then the registered
    /// sections after the last core section of their group, so each group stays contiguous.
    pub fn all() -> &'static [Self] {
        REGISTERED
            .get()
            .map_or(&CORE_SECTIONS, |registered| registered.all.as_slice())
    }

    /// The row that declares this section: its row of [`SECTIONS`], or the contributed one.
    pub const fn descriptor(self) -> &'static SectionDescriptor {
        match self {
            Self::Contributed(section) => section.0,
            core => &SECTIONS[core.core_index()],
        }
    }
}

/// The core sections, in display order, read from [`SECTIONS`].
static CORE_SECTIONS: [SectionId; SECTIONS.len()] = {
    let mut all = [SectionId::Session; SECTIONS.len()];
    let mut index = 0;

    while index < SECTIONS.len() {
        all[index] = SECTIONS[index].id;
        index += 1;
    }

    all
};

/// A section an extension declares: a handle on its [`SectionDescriptor`], which names it
/// by its slug. Its row is a `static` whose id points back at it:
///
/// ```
/// # use tessera_ui::preferences::navigation::*;
/// static EXTRA: SectionDescriptor = SectionDescriptor {
///     id: SectionId::Contributed(ContributedSection::of(&EXTRA)),
///     slug: "extra",
///     title_id: tessera_i18n::ids::UI_TAB_APPLICATION,
///     heading_id: None,
///     header_description_id: tessera_i18n::ids::UI_HEADER_DESC_APPLICATION,
///     icon_name: APPLICATION_ICON,
///     glyph: None,
///     group: NavGroup::Contributed(tessera_i18n::ids::UI_NAV_LABEL_GENERAL),
///     anchors: SectionAnchors::Controls(&[]),
///     requires: None,
///     offered: |_| true,
/// };
/// assert_eq!(EXTRA.id.id(), "extra");
/// ```
#[derive(Clone, Copy)]
pub struct ContributedSection(&'static SectionDescriptor);

impl ContributedSection {
    /// The section `descriptor` declares.
    pub const fn of(descriptor: &'static SectionDescriptor) -> Self {
        Self(descriptor)
    }

    const fn slug(self) -> &'static str {
        self.0.slug
    }
}

impl std::fmt::Debug for ContributedSection {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_tuple("ContributedSection")
            .field(&self.slug())
            .finish()
    }
}

impl PartialEq for ContributedSection {
    fn eq(&self, other: &Self) -> bool {
        self.slug() == other.slug()
    }
}

impl Eq for ContributedSection {}

impl PartialOrd for ContributedSection {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ContributedSection {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.slug().cmp(other.slug())
    }
}

impl std::hash::Hash for ContributedSection {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.slug().hash(state);
    }
}

/// On the wire a contributed section is its slug; reading it back finds the registered section.
impl serde::Serialize for ContributedSection {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.slug())
    }
}

impl<'de> serde::Deserialize<'de> for ContributedSection {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let slug = <std::borrow::Cow<'de, str>>::deserialize(deserializer)?;
        REGISTERED
            .get()
            .and_then(|registered| {
                registered
                    .descriptors
                    .iter()
                    .find(|descriptor| descriptor.slug == slug)
            })
            .map(|descriptor| Self(descriptor))
            .ok_or_else(|| serde::de::Error::custom(format!("unknown section `{slug}`")))
    }
}

/// Why [`register_sections`] refused the contributed sections.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SectionRegistryError {
    /// Two sections, core or contributed, share the slug `slug`.
    #[error("section slug collision: {slug}")]
    Collision { slug: &'static str },
    /// The sections were already registered for this process.
    #[error("sections already registered")]
    AlreadyRegistered,
}

struct Registered {
    descriptors: &'static [&'static SectionDescriptor],
    /// The core and contributed sections, in display order.
    all: Vec<SectionId>,
}

static REGISTERED: OnceLock<Registered> = OnceLock::new();

/// The contributed sections [`register_sections`] registered in this process; empty before.
pub fn registered_sections() -> &'static [&'static SectionDescriptor] {
    REGISTERED
        .get()
        .map_or(&[], |registered| registered.descriptors)
}

/// Registers the sections the extensions of this build contribute, once per process and before
/// the first window reads [`SectionId::all`].
///
/// # Errors
///
/// [`SectionRegistryError::Collision`] when a slug is a core slug or appears twice;
/// [`SectionRegistryError::AlreadyRegistered`] on a second call.
pub fn register_sections(
    descriptors: &'static [&'static SectionDescriptor],
) -> Result<(), SectionRegistryError> {
    let mut slugs: std::collections::BTreeSet<&'static str> =
        SECTIONS.iter().map(|section| section.slug).collect();
    if let Some(taken) = descriptors
        .iter()
        .find(|descriptor| !slugs.insert(descriptor.slug))
    {
        return Err(SectionRegistryError::Collision { slug: taken.slug });
    }
    let mut all: Vec<SectionId> = CORE_SECTIONS
        .iter()
        .copied()
        .chain(descriptors.iter().map(|descriptor| descriptor.id))
        .collect();
    // Stable: the core order holds and a contributed section joins the end of its group.
    all.sort_by_key(|section| section.group());
    REGISTERED
        .set(Registered { descriptors, all })
        .map_err(|_| SectionRegistryError::AlreadyRegistered)
}
