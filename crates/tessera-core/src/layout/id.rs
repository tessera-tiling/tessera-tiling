// SPDX-License-Identifier: GPL-3.0-or-later
/// The supported layout keys.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub enum LayoutId {
    Tall,
    TallRight,
    Wide,
    TwoPane,
    TwoPaneRight,
    ThreeColumnLeft,
    MiddleWide,
    ThreeColumnRight,
    FourColumnLeft,
    FourColumnRight,
    Maximized,
    Column,
    Row,
    Floating,
    WidescreenTall,
    WidescreenTallRight,
    Bsp,
    /// Tessera's own layout, not a reference key: an even grid with no main
    /// pane.
    Grid,
    /// A lone window centered within a share of the width; two or more
    /// windows as `middle-wide`.
    Centered,
    /// Columns counted from the output width in millimetres.
    AdaptiveColumns,
}

impl LayoutId {
    /// Layout used when nothing is configured.
    pub const DEFAULT: Self = Self::Tall;

    /// Layout cycle used when nothing is configured.
    pub const DEFAULT_CYCLE: [Self; 4] = [Self::Tall, Self::Wide, Self::Maximized, Self::Column];

    /// All supported layout identifiers, including the floating layout.
    pub const ALL: [Self; 20] = [
        Self::Tall,
        Self::TallRight,
        Self::Wide,
        Self::TwoPane,
        Self::TwoPaneRight,
        Self::ThreeColumnLeft,
        Self::MiddleWide,
        Self::ThreeColumnRight,
        Self::FourColumnLeft,
        Self::FourColumnRight,
        Self::Maximized,
        Self::Column,
        Self::Row,
        Self::Floating,
        Self::WidescreenTall,
        Self::WidescreenTallRight,
        Self::Bsp,
        Self::Grid,
        Self::Centered,
        Self::AdaptiveColumns,
    ];

    /// Metadata row for this layout.
    pub const fn meta(self) -> &'static LayoutMeta {
        &LAYOUT_META[self as usize]
    }

    /// `LayoutType.key` for this layout, as spelled in `layouts`.
    pub const fn key(self) -> &'static str {
        self.meta().key
    }

    /// Whether the layout splits the area into a main and a secondary pane,
    /// which pins the main pane under `window-max-count`.
    pub const fn is_paned(self) -> bool {
        self.meta().paned
    }

    /// Whether the main-pane ratio sizes the main pane. The four-column layouts have main panes
    /// and give every column its own weight, so the ratio moves nothing there.
    pub const fn uses_main_pane_ratio(self) -> bool {
        self.is_paned() && !matches!(self, Self::FourColumnLeft | Self::FourColumnRight)
    }

    /// Decodes a layout key, returning `None` for unknown keys.
    pub fn from_key(key: &str) -> Option<Self> {
        LAYOUT_META
            .iter()
            .find(|row| row.key == key)
            .map(|row| row.id)
    }
}

/// Protocol-neutral metadata for one layout.
///
/// This is the single source of truth for layout spellings. Localized display
/// names and preview slugs deliberately live in the presentation crates because
/// the core must not depend on presentation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LayoutMeta {
    /// The layout this row describes.
    pub id: LayoutId,
    /// `LayoutType.key`, for example `3column-left`.
    pub key: &'static str,
    /// Upstream `PanedLayout`: the layout has main panes, which the window
    /// limit never minimizes. Maximized, floating, BSP, grid and adaptive
    /// columns have none.
    pub paned: bool,
}

const fn meta_row(id: LayoutId, key: &'static str, paned: bool) -> LayoutMeta {
    LayoutMeta { id, key, paned }
}

/// Metadata of `id`; the exhaustive `match` makes a new variant a compile error.
const fn meta_of(id: LayoutId) -> LayoutMeta {
    match id {
        LayoutId::Tall => meta_row(id, "tall", true),
        LayoutId::TallRight => meta_row(id, "tall-right", true),
        LayoutId::Wide => meta_row(id, "wide", true),
        LayoutId::TwoPane => meta_row(id, "two-pane", true),
        LayoutId::TwoPaneRight => meta_row(id, "two-pane-right", true),
        LayoutId::ThreeColumnLeft => meta_row(id, "3column-left", true),
        LayoutId::MiddleWide => meta_row(id, "middle-wide", true),
        LayoutId::ThreeColumnRight => meta_row(id, "3column-right", true),
        LayoutId::FourColumnLeft => meta_row(id, "4column-left", true),
        LayoutId::FourColumnRight => meta_row(id, "4column-right", true),
        LayoutId::Maximized => meta_row(id, "maximized", false),
        LayoutId::Column => meta_row(id, "column", true),
        LayoutId::Row => meta_row(id, "row", true),
        LayoutId::Floating => meta_row(id, "floating", false),
        LayoutId::WidescreenTall => meta_row(id, "widescreen-tall", true),
        LayoutId::WidescreenTallRight => meta_row(id, "widescreen-tall-right", true),
        LayoutId::Bsp => meta_row(id, "bsp", false),
        LayoutId::Grid => meta_row(id, "grid", false),
        LayoutId::Centered => meta_row(id, "centered", true),
        LayoutId::AdaptiveColumns => meta_row(id, "adaptive-columns", false),
    }
}

/// Metadata for every layout, in [`LayoutId::ALL`] (declaration) order.
///
/// Every row comes from `meta_of`; [`LayoutId::meta`] indexes the table by
/// discriminant, and the build fails if `ALL` ever departs from that order.
pub const LAYOUT_META: [LayoutMeta; 20] = {
    let mut table = [meta_of(LayoutId::Tall); 20];
    let mut i = 0;
    while i < table.len() {
        let id = LayoutId::ALL[i];
        assert!(
            id as usize == i,
            "LayoutId::ALL must follow declaration order"
        );
        table[i] = meta_of(id);
        i += 1;
    }
    table
};
