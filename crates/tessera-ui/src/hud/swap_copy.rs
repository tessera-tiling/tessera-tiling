// SPDX-License-Identifier: GPL-3.0-or-later
//! Localized, title-free descriptions of a refused swap.

use tessera_core::error::ExchangeRefusal;
use tessera_core::layout::{SizeAxis, WindowId};
use tessera_core::text::{WINDOW_LABEL_MAX_CHARS, sanitize_text};
use tessera_i18n::Localizer;

/// Describes only the windows whose established bounds caused a simple strip refusal.
pub fn swap_conflict_text(
    refusal: &ExchangeRefusal,
    localizer: &Localizer,
    mut application: impl FnMut(WindowId) -> Option<String>,
) -> String {
    let Some((axis, members)) = refusal.conflicting_members() else {
        return localizer.text("swap-conflict-unknown");
    };
    let mut names = Vec::new();
    for &member in &members {
        let name = application(member)
            .map(|name| sanitize_text(&name, WINDOW_LABEL_MAX_CHARS))
            .filter(|name| !name.is_empty());
        let name = match name {
            Some(name) => name,
            None if members.len() == 1 => localizer.text("swap-conflict-anonymous"),
            None => return localizer.text("swap-conflict-unknown"),
        };
        if !names.contains(&name) {
            names.push(name);
        }
    }
    if members.len() == 1 {
        return localizer.text_with_pairs("swap-conflict-single", &[("app", names.remove(0))]);
    }
    let suffix = match axis {
        SizeAxis::Width => "row",
        SizeAxis::Height => "column",
    };
    if names.len() == 1 {
        return localizer.text_with_pairs(
            format!("swap-conflict-one-{suffix}"),
            &[("app", names.remove(0))],
        );
    }
    let last = names.pop().expect("more than one application");
    localizer.text_with_pairs(
        format!("swap-conflict-{suffix}"),
        &[("first", names.join(", ")), ("second", last)],
    )
}
