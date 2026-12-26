// SPDX-License-Identifier: GPL-3.0-or-later
//! The sentences the app words for typed refusals (an unsupported operation, a UI provider that
//! was passed over, a degradation) read in the reader's language: the technical values are
//! arguments, and no English fragment or message id reaches a pt-BR reader.
//!
//! The ids are spelled out here because `tessera-i18n` cannot depend on `tessera-app`.

use tessera_i18n::{FluentArgs, Localizer};

/// `(id, arguments, English fragment, values the sentence must carry)`.
type Case = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static str,
    &'static [&'static str],
);

const UNSUPPORTED: &[Case] = &[
    (
        "error-app-unsupported-not-implemented",
        &[("operation", "window_move")],
        "is not implemented",
        &["window_move"],
    ),
    (
        "error-app-unsupported-inspection-read-only",
        &[],
        "read-only inspection",
        &[],
    ),
    (
        "error-app-unsupported-output-not-connected",
        &[("output", "7")],
        "is not connected",
        &["7"],
    ),
    (
        "error-app-unsupported-undocumented-com",
        &[],
        "undocumented COM",
        &[],
    ),
    (
        "error-app-unsupported-permission-required",
        &[],
        "needs a permission",
        &[],
    ),
    (
        "error-app-unsupported-no-public-maximize-api",
        &[],
        "window-maximize API",
        &[],
    ),
    (
        "error-app-unsupported-no-public-workspace-api",
        &[],
        "no public workspace API",
        &[],
    ),
    (
        "error-app-unsupported-attribute-not-settable",
        &[("attribute", "AXSize")],
        "is not settable",
        &["AXSize"],
    ),
    (
        "error-app-unsupported-attribute-unsupported",
        &[("attribute", "AXFocused")],
        "is unsupported",
        &["AXFocused"],
    ),
    (
        "error-app-unsupported-platform-call",
        &[("call", "set_size"), ("code", "-25205")],
        "is unsupported",
        &["set_size", "-25205"],
    ),
    (
        "error-app-unsupported-not-applied",
        &[("reason", "reason-value")],
        "was not applied",
        &["reason-value"],
    ),
];

const UI_REFUSALS: &[Case] = &[
    (
        "error-ui-provider-winui-runtime-files-missing",
        &[],
        "runtime files",
        &[],
    ),
    (
        "error-ui-provider-winui-framework-not-installed",
        &[],
        "not installed",
        &[],
    ),
    ("error-ui-provider-not-compiled", &[], "not compiled", &[]),
    ("error-ui-provider-no-display", &[], "no display", &[]),
    (
        "error-ui-provider-adwaita-cannot-load",
        &[("path", "libadw.so"), ("error", "gone")],
        "cannot load",
        &["libadw.so", "gone"],
    ),
    (
        "error-ui-provider-adwaita-no-version",
        &[("path", "libadw.so"), ("error", "no symbol")],
        "has no version",
        &["libadw.so", "no symbol"],
    ),
    (
        "error-ui-provider-adwaita-too-old",
        &[("found", "1.4.2"), ("minimum", "1.5")],
        "is older than the minimum",
        &["1.4.2", "1.5"],
    ),
    (
        "error-ui-provider-adwaita-lacks",
        &[("version", "1.5.0"), ("name", "adw_missing")],
        "lacks",
        &["1.5.0", "adw_missing"],
    ),
    (
        "error-ui-provider-adwaita-not-in-system-dirs",
        &[("soname", "libadwaita.so.1")],
        "not in the system library directories",
        &["libadwaita.so.1"],
    ),
    (
        "error-ui-provider-adwaita-unsafe",
        &[("path", "/home/u/libadwaita.so.1"), ("fault", "owner")],
        "not opened because",
        &["/home/u/libadwaita.so.1"],
    ),
    (
        "error-ui-provider-plugin-missing",
        &[("path", "/usr/lib/tessera/libx.so")],
        "not installed",
        &["/usr/lib/tessera/libx.so"],
    ),
    (
        "error-ui-provider-plugin-cannot-load",
        &[("path", "/usr/lib/tessera/libx.so"), ("error", "denied")],
        "cannot load",
        &["/usr/lib/tessera/libx.so", "denied"],
    ),
    (
        "error-ui-provider-plugin-mismatch",
        &[
            ("path", "/usr/lib/tessera/libx.so"),
            ("expected", "abi 1"),
            ("found", "abi 2"),
        ],
        "but this build needs",
        &["/usr/lib/tessera/libx.so", "abi 1", "abi 2"],
    ),
    (
        "error-ui-provider-plugin-unsafe",
        &[("path", "/usr/lib/tessera"), ("fault", "writable")],
        "not opened because",
        &["/usr/lib/tessera"],
    ),
    (
        "error-ui-provider-not-desktop-toolkit",
        &[("desktop", "GNOME")],
        "not the toolkit",
        &["GNOME"],
    ),
    (
        "error-ui-provider-not-desktop-toolkit-unnamed",
        &[],
        "names no desktop",
        &[],
    ),
];

const DEGRADED: &[Case] = &[
    (
        "error-app-degraded-physical-outputs",
        &[],
        "physical display outputs",
        &[],
    ),
    (
        "error-app-degraded-shortcut-inventory",
        &[],
        "cannot be read",
        &[],
    ),
    (
        "error-app-degraded-accessibility-permission",
        &[],
        "permission not granted",
        &[],
    ),
    (
        "error-app-degraded-kwin-script-drifted",
        &[],
        "from another version",
        &["Tessera"],
    ),
    (
        "error-app-degraded-gnome-extension-drifted",
        &[],
        "from another version",
        &["Tessera"],
    ),
];

fn render(localizer: &Localizer, id: &str, pairs: &[(&str, &str)]) -> String {
    let mut args = FluentArgs::new();
    for (name, value) in pairs {
        args.set(*name, *value);
    }
    localizer.text_with(id, &args)
}

fn assert_reads_in_both_locales(cases: &[Case]) {
    let (en, pt) = (
        Localizer::with_locale("en"),
        Localizer::with_locale("pt-BR"),
    );
    for (id, pairs, english, values) in cases {
        let (en, pt) = (render(&en, id, pairs), render(&pt, id, pairs));
        assert!(en.contains(english), "{id}: {en}");
        assert!(!pt.contains(english), "{id}: {pt}");
        for text in [&en, &pt] {
            assert!(!text.contains(id), "{id}: {text}");
            for value in *values {
                assert!(text.contains(value), "{id} lost {value}: {text}");
            }
        }
    }
}

#[test]
fn every_unsupported_reason_reads_in_both_locales_without_english_in_pt_br() {
    assert_reads_in_both_locales(UNSUPPORTED);
}

#[test]
fn every_ui_refusal_reads_in_both_locales_without_english_in_pt_br() {
    assert_reads_in_both_locales(UI_REFUSALS);
}

#[test]
fn every_degradation_reads_in_both_locales_without_english_in_pt_br() {
    assert_reads_in_both_locales(DEGRADED);
}
