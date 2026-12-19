// SPDX-License-Identifier: GPL-3.0-or-later
//! Which rows a provider must describe: the page conditions, the exemptions, and the
//! violations of a built page against them.

use super::super::*;

/// Whether some row draws the control the anchor names: the row with that anchor, the row
/// whose anchor names a control with that id, or — the mirror of the latter — the row whose
/// anchor names the control the anchor is the id of (`rows.rs` attaches `control.id()` to
/// every row editor).
pub(super) fn names_row(anchor: &str, rows: &BTreeSet<String>) -> bool {
    rows.contains(anchor)
        || crate::preferences::navigation::control_of_key(anchor)
            .is_some_and(|control| rows.contains(control.id()))
        || rows.iter().any(|row| {
            crate::preferences::navigation::control_of_key(row)
                .is_some_and(|control| control.id() == anchor)
        })
}

/// The rows the pages draw only under a condition the model the tests drive leaves off, each
/// with the code that drops it. Every provider inherits them; a provider that draws one of
/// them anyway trips the stale check, which is how a wrong entry here is found.
#[must_use]
pub fn page_conditions() -> &'static [(&'static str, &'static str)] {
    &[
        (
            "application.ui-style",
            "a host with one look has no row to choose it with \
             (`pane_general.ui_style_offered`; `navigation::search`)",
        ),
        (
            "session.arrangement",
            "the row exists only where the model offers the per-monitor switch \
             (`navigation::search`), which the model the tests drive does not",
        ),
        (
            "session.output",
            "no page draws it: the matrix of \"Where to use\" lists every monitor instead \
             (`navigation::search::NOT_ON_THE_PAGE`)",
        ),
        (
            "session.scope",
            "no page draws it: the matrix of \"Where to use\" lists every monitor instead \
             (`navigation::search::NOT_ON_THE_PAGE`)",
        ),
        (
            "session.workspace-auto-back-and-forth",
            "`areas::on_move` draws it only inside the \"When moving\" group, which is omitted \
             when FollowThrown is not offered (`navigation::search`)",
        ),
    ]
}

/// Whether the provider built the control of `row`: its anchor, the id of the control the row's
/// anchor names, or — for the `shortcuts.command` row — any per-command shortcut anchor, which
/// that row stands in for.
pub(super) fn built_row(row: &str, built: &BTreeSet<&str>) -> bool {
    if built.contains(row) {
        return true;
    }
    if let Some(control) = crate::preferences::navigation::control_of_key(row) {
        return built.contains(control.id());
    }
    row == "shortcuts.command"
        && built
            .iter()
            .any(|anchor| crate::preferences::pages::shortcuts::is_shortcut_anchor(anchor))
}

/// Descriptor check (design D1): every control a provider built must be a table row, and every
/// row must be built or exempted; an exemption needs a reason and must name a row the provider
/// does not build. One message per violation; empty when the provider conforms.
///
/// A built anchor matches the table in three ways: it is the anchor of the row whose editor it
/// is (`rows.rs` attaches `control.id()` to every row editor), it is the id of the control a
/// row's own anchor names (`rules.rs` draws `ControlId` controls directly), or it is a
/// per-command shortcut anchor, which the `shortcuts.command` row stands in for. Rows whose
/// anchor names no control are structural — the page draws them as its own parts (the shortcut
/// search field stands in for `shortcuts.command`, the rules page draws `rules.area-order`, the
/// shortcuts page draws `shortcuts.modifier-group` as a section heading) — so they are exempt by
/// declaration here and never go stale: no shared control ever carries their anchor.
pub fn descriptor_violations(built: &[&str], exemptions: &[(&str, &str)]) -> Vec<String> {
    let rows: BTreeSet<String> = preference_rows()
        .into_iter()
        .map(|row| row.anchor)
        .collect();
    let built: BTreeSet<&str> = built.iter().copied().collect();
    let exempt: BTreeSet<&str> = exemptions.iter().map(|&(anchor, _)| anchor).collect();
    let mut violations = Vec::new();
    for anchor in &built {
        if !names_row(anchor, &rows)
            && !crate::preferences::pages::shortcuts::is_shortcut_anchor(anchor)
        {
            violations.push(format!("{anchor}: built control has no row descriptor"));
        }
    }
    for &(anchor, reason) in exemptions {
        if reason.trim().is_empty() {
            violations.push(format!("{anchor}: exemption has no reason"));
        }
        if !names_row(anchor, &rows) {
            violations.push(format!("{anchor}: exemption names no row"));
        } else {
            let stale = rows.iter().any(|row| {
                (row.as_str() == anchor
                    || crate::preferences::navigation::control_of_key(row)
                        .is_some_and(|control| control.id() == anchor))
                    && built_row(row, &built)
            });
            if stale {
                violations.push(format!("{anchor}: stale exemption, the control is built"));
            }
        }
    }
    for row in &rows {
        let structural = crate::preferences::navigation::control_of_key(row).is_none()
            && row.as_str() != "shortcuts.command";
        if !built_row(row, &built) && !exempt.contains(row.as_str()) && !structural {
            violations.push(format!("{row}: neither built nor exempted"));
        }
    }
    violations
}

#[cfg(test)]
mod descriptor_tests {
    use super::*;

    fn all_rows() -> Vec<String> {
        preference_rows()
            .into_iter()
            .map(|row| row.anchor)
            .collect()
    }

    #[test]
    fn a_provider_only_control_fails_the_descriptor_check() {
        let rows = all_rows();
        let mut built: Vec<&str> = rows.iter().map(String::as_str).collect();
        built.push("provider.only-control");
        let violations = descriptor_violations(&built, &[]);
        assert!(
            violations
                .iter()
                .any(|v| v.starts_with("provider.only-control:")),
            "{violations:?}"
        );
    }

    #[test]
    fn a_stale_exemption_fails_once_its_control_is_built() {
        let rows = all_rows();
        let built: Vec<&str> = rows.iter().map(String::as_str).collect();
        let violations = descriptor_violations(&built, &[(rows[0].as_str(), "not built here")]);
        assert!(
            violations.iter().any(|v| v.contains("stale exemption")),
            "{violations:?}"
        );
    }

    #[test]
    fn an_exemption_without_a_reason_fails() {
        let rows = all_rows();
        let built: Vec<&str> = rows.iter().skip(1).map(String::as_str).collect();
        let violations = descriptor_violations(&built, &[(rows[0].as_str(), "  ")]);
        assert!(
            violations
                .iter()
                .any(|v| v.contains("exemption has no reason")),
            "{violations:?}"
        );
    }

    #[test]
    fn a_row_neither_built_nor_exempted_fails() {
        let rows = all_rows();
        let built: Vec<&str> = rows.iter().skip(1).map(String::as_str).collect();
        let violations = descriptor_violations(&built, &[]);
        assert!(
            violations
                .iter()
                .any(|v| v.contains("neither built nor exempted")),
            "{violations:?}"
        );
    }

    #[test]
    fn a_provider_matching_the_table_with_reasoned_exemptions_conforms() {
        let rows = all_rows();
        let built: Vec<&str> = rows.iter().skip(1).map(String::as_str).collect();
        let violations = descriptor_violations(&built, &[(rows[0].as_str(), "not built here")]);
        assert!(violations.is_empty(), "{violations:?}");
    }
}
