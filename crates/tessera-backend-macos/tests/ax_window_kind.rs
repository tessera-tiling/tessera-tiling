// SPDX-License-Identifier: GPL-3.0-or-later
//! `AxWindowKind::from_ax` against the attribute trees read live on macOS 27 (arm64) from
//! TextEdit.
//! Panels, sheets, and drawers are translated from their raw AX facts to a core kind.
use tessera_backend_macos::client::AxWindowKind;
/// The attributes `from_ax` may read, as `AXUIElementCopyAttributeValue` returned them.
struct Tree {
    role: Option<&'static str>,
    subrole: Option<&'static str>,
    identifier: Option<&'static str>,
}

/// TextEdit Open panel: `AXRole AXWindow`, `AXSubrole AXStandardWindow`, `AXModal false`,
/// `AXIdentifier open-panel`, `AXDocument/AXCloseButton/AXMinimizeButton/AXZoomButton` no value.
const OPEN_PANEL: Tree = Tree {
    role: Some("AXWindow"),
    subrole: Some("AXStandardWindow"),
    identifier: Some("open-panel"),
};
/// TextEdit "Untitled 2": `AXSubrole AXStandardWindow`, `AXModal false`, `AXIdentifier _NS:31`,
/// close/minimize/zoom/full-screen buttons present.
const DOCUMENT: Tree = Tree {
    role: Some("AXWindow"),
    subrole: Some("AXStandardWindow"),
    identifier: Some("_NS:31"),
};
/// An ordinary window of an app that sets no identifier.
const NO_IDENTIFIER: Tree = Tree {
    role: Some("AXWindow"),
    subrole: Some("AXStandardWindow"),
    identifier: None,
};
/// TextEdit Save sheet: `AXRole AXSheet`, `AXIdentifier save-panel`, no subrole, parent
/// "Untitled 2".
const SAVE_SHEET: Tree = Tree {
    role: Some("AXSheet"),
    subrole: None,
    identifier: Some("save-panel"),
};

fn kind(tree: &Tree) -> Option<AxWindowKind> {
    AxWindowKind::from_ax(tree.role, tree.subrole, tree.identifier)
}

#[test]
fn the_open_panel_floats_as_a_dialog_although_it_reports_a_standard_window() {
    assert_eq!(kind(&OPEN_PANEL), Some(AxWindowKind::Dialog));
}

#[test]
fn a_document_window_stays_tiled() {
    assert_eq!(kind(&DOCUMENT), Some(AxWindowKind::Standard));
    assert_eq!(kind(&NO_IDENTIFIER), Some(AxWindowKind::Standard));
}

#[test]
fn a_save_panel_and_sheet_use_the_core_transient_dialog_kind() {
    let save_panel = Tree {
        role: Some("AXWindow"),
        subrole: Some("AXStandardWindow"),
        identifier: Some("save-panel"),
    };
    let core_kind = tessera_core::rules::WindowKind::Dialog;
    assert_eq!(kind(&save_panel), Some(AxWindowKind::Dialog));
    assert_eq!(kind(&SAVE_SHEET), Some(AxWindowKind::Dialog));
    for ax_kind in [kind(&save_panel), kind(&SAVE_SHEET)].into_iter().flatten() {
        assert_eq!(ax_kind.window_kind(), core_kind);
        let verdict = ax_kind.verdict(tessera_core::rules::WindowTraits::default());
        assert_eq!(
            verdict.unmanaged_reason(),
            Some(tessera_core::rules::UnmanagedReason::Transient)
        );
        assert!(verdict.floating);
    }
}

#[test]
fn the_subrole_kinds_are_unchanged() {
    for (subrole, expected) in [
        ("AXDialog", AxWindowKind::Dialog),
        ("AXFloatingWindow", AxWindowKind::Floating),
        ("AXSheet", AxWindowKind::Dialog),
        ("AXDrawer", AxWindowKind::Dialog),
        ("AXAttached", AxWindowKind::Dialog),
    ] {
        assert_eq!(
            AxWindowKind::from_ax(Some("AXWindow"), Some(subrole), Some("open-panel")),
            Some(expected)
        );
    }
}

#[test]
fn attached_roles_use_the_core_dialog_kind() {
    for role in ["AXDrawer", "AXAttached"] {
        let window = Tree {
            role: Some(role),
            subrole: None,
            identifier: None,
        };
        let kind = kind(&window).unwrap();
        assert_eq!(kind.window_kind(), tessera_core::rules::WindowKind::Dialog);
        let verdict = kind.verdict(tessera_core::rules::WindowTraits::default());
        assert_eq!(
            verdict.unmanaged_reason(),
            Some(tessera_core::rules::UnmanagedReason::Transient)
        );
        assert!(verdict.floating);
    }
}

#[test]
fn a_subrole_outside_the_table_is_no_window_kind() {
    for subrole in ["AXSystemDialog", "AXUnknown"] {
        let tree = Tree {
            role: Some("AXWindow"),
            subrole: Some(subrole),
            identifier: None,
        };
        assert_eq!(kind(&tree), None, "{subrole}");
    }
}
