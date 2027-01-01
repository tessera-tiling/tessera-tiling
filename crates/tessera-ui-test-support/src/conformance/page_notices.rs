// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared checks of page-notice identity, spoken text and core design values.

use crate::assert_eq;

/// Check the two page notice looks against the provider's expected design values.
/// Keep the same realization alive. The provider checks its icon and ink and returns
/// the identity of the single notice and the label exposed to a screen reader.
pub fn assert_page_notices<I: PartialEq>(
    drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    tint: u8,
    outline: u8,
    mut observe: impl FnMut(
        &tessera_ui::toolkit::component::Tree,
        tessera_ui::toolkit::component::Level,
    ) -> (I, String),
) {
    use tessera_ui::preferences::pages::notices::banner;
    use tessera_ui::toolkit::component::{Level, Look, TextRef};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    let root = NodeId::root(Surface::Preferences);
    for (level, look) in [
        (Level::Failure, Look::StatusBanner),
        (Level::Success, Look::StatusLine),
    ] {
        let band = banner(&root, "notice", level, [TextRef::verbatim("message")], None);
        assert_eq!(band.look, look);
        assert!(band.layout.bar.is_none());
        assert_eq!(drawn.look_box(look).is_some(), look == Look::StatusBanner);
    }
    let mut first = None;
    for (level, message) in [
        (Level::Info, "Checking permission"),
        (Level::Warning, "Permission needed"),
        (Level::Failure, "Permission denied"),
        (Level::Info, "Checking permission again"),
    ] {
        let band = banner(&root, "notice", level, [TextRef::verbatim(message)], None);
        let tree = tessera_ui::toolkit::component::Tree::new(band).expect("notice tree");
        let (identity, spoken) = observe(&tree, level);
        assert_eq!(spoken, message, "spoken notice at {level:?}");
        if let Some(original) = &first {
            assert!(original == &identity, "notice replaced at {level:?}");
        } else {
            first = Some(identity);
        }
    }
    assert_eq!(drawn.notice_fill_percent, tint);
    assert_eq!(drawn.notice_outline_percent, outline);
    assert_eq!(drawn.banner.radius, drawn.card.radius);
    assert_eq!(drawn.banner.border_width, 1);
}
