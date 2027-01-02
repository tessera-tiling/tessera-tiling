// SPDX-License-Identifier: GPL-3.0-or-later
//! The closed list of native values a provider may keep (E1–E5) and the translation tables:
//! every exception names its owner and reason, and no class exists for design values.

use std::collections::HashSet;
use tessera_ui::toolkit::native_exceptions::{EXCEPTIONS, ExceptionClass, TRANSLATION_TABLES};

const PROVIDERS: &[&str] = &[
    "tessera-ui-adwaita",
    "tessera-ui-platform-freedesktop",
    "tessera-ui-gtk",
    "tessera-ui-iced",
    "tessera-ui-macos",
    "tessera-ui-qt",
    "tessera-ui-windows",
];

fn crate_of(path: &str) -> &str {
    path.strip_prefix("crates/")
        .and_then(|rest| rest.split('/').next())
        .unwrap_or_default()
}

/// A provider's file lives in its own crate, in its non-provider service crate
/// (`tessera-ui-platform-<system>`), in the `tessera-ui-gtk-toolkit` the two GTK providers
/// share, or is its module of the neutral `tessera-ui-tables`.
fn belongs_to(path: &str, provider: &str) -> bool {
    crate_of(path) == provider
        || (crate_of(path) == "tessera-ui-gtk-toolkit"
            && matches!(provider, "tessera-ui-gtk" | "tessera-ui-adwaita"))
        || provider.strip_prefix("tessera-ui-").is_some_and(|system| {
            crate_of(path) == format!("tessera-ui-platform-{system}")
                || path == format!("crates/tessera-ui-tables/src/{system}.rs")
        })
}

#[test]
fn every_exception_has_a_reason_an_owner_and_a_provider_file() {
    assert!(!EXCEPTIONS.is_empty());
    for exception in EXCEPTIONS {
        assert!(
            !exception.reason.trim().is_empty(),
            "{}: no reason",
            exception.symbol
        );
        assert!(
            !exception.owner.trim().is_empty(),
            "{}: no owner",
            exception.symbol
        );
        assert!(
            !exception.symbol.trim().is_empty(),
            "{}: no symbol",
            exception.file
        );
        assert!(
            belongs_to(exception.file, exception.provider),
            "{}: file is outside its provider: {}",
            exception.symbol,
            exception.file
        );
        assert!(
            PROVIDERS.contains(&exception.provider),
            "{}",
            exception.provider
        );
    }
}

#[test]
fn the_classes_are_exactly_e1_to_e5_and_each_has_an_exception() {
    let classes: HashSet<_> = EXCEPTIONS.iter().map(|exception| exception.class).collect();
    assert_eq!(ExceptionClass::ALL.len(), 5);
    for class in ExceptionClass::ALL {
        assert!(classes.contains(class), "{class:?} has no exception");
    }
    let codes: Vec<_> = ExceptionClass::ALL
        .iter()
        .map(|class| class.code())
        .collect();
    assert_eq!(codes, ["E1", "E2", "E3", "E4", "E5"]);
}

#[test]
fn an_exception_is_declared_once_per_file_and_symbol() {
    let keys: HashSet<_> = EXCEPTIONS
        .iter()
        .map(|exception| (exception.file, exception.symbol))
        .collect();
    assert_eq!(keys.len(), EXCEPTIONS.len());
}

#[test]
fn no_exception_is_a_design_value() {
    let design = [
        "margin",
        "spacing",
        "radius",
        "padding",
        "brand",
        "accent",
        "gap",
        "width",
        "height",
        "font_size",
        "card",
        "thumb",
        "preview",
        "fill",
    ];
    for exception in EXCEPTIONS {
        let symbol = exception.symbol.to_lowercase();
        assert!(
            !design.iter().any(|word| symbol.contains(word)),
            "{} reads as a design value",
            exception.symbol
        );
    }
}

#[test]
fn translation_tables_are_unique_and_inside_their_provider_crate() {
    let paths: HashSet<_> = TRANSLATION_TABLES.iter().map(|table| table.path).collect();
    assert_eq!(paths.len(), TRANSLATION_TABLES.len());
    let providers: HashSet<_> = TRANSLATION_TABLES
        .iter()
        .map(|table| table.provider)
        .collect();
    assert_eq!(providers, PROVIDERS.iter().copied().collect::<HashSet<_>>());
    for table in TRANSLATION_TABLES {
        assert!(belongs_to(table.path, table.provider), "{}", table.path);
    }
}

#[test]
fn every_translation_table_file_exists() {
    // The runtime directory first: a test binary replayed from an archive on another
    // host must read the guest checkout, not the build host path.
    let manifest = std::env::var("CARGO_MANIFEST_DIR")
        .unwrap_or_else(|_| env!("CARGO_MANIFEST_DIR").to_string());
    let root = std::path::Path::new(&manifest).join("../..");
    for table in TRANSLATION_TABLES {
        assert!(
            root.join(table.path).is_file(),
            "{}: translation table file missing: {}",
            table.provider,
            table.path
        );
    }
}
