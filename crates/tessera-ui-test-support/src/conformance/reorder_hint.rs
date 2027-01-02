// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the reorder hint's key caps from a provider's realized tree.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Look, Tree, TreeNode};

/// Checks the Layouts reorder hint has three core-declared caps and reads each
/// native cap back. The probe returns its displayed label only when it is a cap.
pub fn assert_reorder_hint_keycaps(
    tree: &Tree,
    localizer: &Localizer,
    mut read_cap: impl FnMut(&TreeNode) -> Option<String>,
) {
    let hint = tree
        .nodes()
        .find(|node| node.id.to_string().ends_with("/split/shown/reorder-hint"))
        .expect("the Layouts cycle heading contains the reorder hint");
    let caps: Vec<_> = hint
        .children
        .iter()
        .filter(|node| node.look == Look::Keycap)
        .collect();
    crate::assert_eq!(caps.len(), 3, "the reorder hint supplies three caps");
    for node in caps {
        let expected = node
            .text
            .as_ref()
            .expect("the core supplies a key name")
            .resolve(localizer);
        crate::assert_eq!(
            read_cap(node).as_deref(),
            Some(expected.as_str()),
            "{} draws the core's key cap",
            node.id
        );
    }
}
