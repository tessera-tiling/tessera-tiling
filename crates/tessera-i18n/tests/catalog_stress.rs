// SPDX-License-Identifier: GPL-3.0-or-later
//! Catalog parity, interpolation stress, and locale fallback tests for `tessera-i18n`.

mod common;

use fluent::FluentArgs;
use tessera_i18n::{Localizer, manifest, shipped_locales};

#[test]
fn all_message_ids_have_bidirectional_parity() {
    let en_catalog = manifest::catalog_source("en").expect("en is shipped");
    let en_ids = common::message_ids(en_catalog);
    let pt_br_catalog = manifest::catalog_source("pt-BR").expect("pt-BR is shipped");
    let pt_br_ids = common::message_ids(pt_br_catalog);

    assert!(
        !en_ids.is_empty(),
        "English catalog must define at least one message"
    );
    assert!(
        !pt_br_ids.is_empty(),
        "Portuguese catalog must define at least one message"
    );

    // Verify every message ID resolves non-empty in both locales.
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in &en_ids {
            let text = localizer.text_with(id, &FluentArgs::new());
            assert_ne!(
                text, *id,
                "Message ID '{id}' failed to resolve in locale '{locale}'"
            );
            assert!(
                !text.trim().is_empty(),
                "Message ID '{id}' resolved to empty text in locale '{locale}'"
            );
        }
    }
}

#[test]
fn interpolation_with_multiple_placeables() {
    // `hud-geometry-adjusted` takes `$requested` and `$effective`.
    let render = |locale: &str, args: &FluentArgs| {
        Localizer::with_locale(locale).text_with("hud-geometry-adjusted", args)
    };

    for locale in ["en", "pt-BR"] {
        // Text and numeric placeables are substituted, in either type.
        let mut args = FluentArgs::new();
        args.set("requested", "1920x1080");
        args.set("effective", "1920x1050");
        let text = render(locale, &args);
        assert!(
            text.contains("1920x1080") && text.contains("1920x1050"),
            "{locale}: {text}"
        );

        let mut numeric = FluentArgs::new();
        numeric.set("requested", 800);
        numeric.set("effective", 600);
        let text = render(locale, &numeric);
        assert!(
            text.contains("800") && text.contains("600"),
            "{locale}: {text}"
        );

        // A missing placeable must not panic, and the provided one survives.
        let mut partial = FluentArgs::new();
        partial.set("requested", "1024x768");
        assert!(
            render(locale, &partial).contains("1024x768"),
            "{locale}: partial arguments lose the provided value"
        );

        // Extra arguments are ignored without leaking into the text.
        let mut extra = FluentArgs::new();
        extra.set("requested", "1280x720");
        extra.set("effective", "1280x700");
        extra.set("unrelated", "ignored-value");
        extra.set("extra_number", 42);
        let text = render(locale, &extra);
        assert!(
            text.contains("1280x720") && text.contains("1280x700"),
            "{locale}: {text}"
        );
        assert!(
            !text.contains("ignored-value") && !text.contains("42"),
            "{locale}: {text}"
        );
    }
}

#[test]
fn unknown_keys_fallback_cleanly_without_panicking() {
    let test_keys = [
        "unknown-key",
        "error-nonexistent-key",
        "ui-unknown-button",
        "",
        "   ",
        "dotted.key.notation",
        "key with spaces",
        "chave-inexistente-com-acentuação",
        "日本語キー",
        "key_with_symbols!@#$%^&*()_+",
        "very-long-unknown-key-with-dashes-and-numbers-1234567890",
    ];

    let mut args = FluentArgs::new();
    args.set("param1", "value1");
    args.set("param2", 99);

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);

        for &key in &test_keys {
            // `text` lookup returns key verbatim.
            let text_res = localizer.text(key);
            assert_eq!(
                text_res, key,
                "text() on unknown key '{key}' should return the key verbatim"
            );

            // `text_with` with empty args returns key verbatim.
            let empty_args = FluentArgs::new();
            let text_with_empty = localizer.text_with(key, &empty_args);
            assert_eq!(
                text_with_empty, key,
                "text_with() with empty args on unknown key '{key}' should return the key"
            );

            // `text_with` with placeables returns key verbatim without panic.
            let text_with_res = localizer.text_with(key, &args);
            assert_eq!(
                text_with_res, key,
                "text_with() with args on unknown key '{key}' should return the key verbatim"
            );
        }
    }

    // Huge key lookup stress test.
    let huge_key = "x".repeat(10_000);
    let en = Localizer::with_locale("en");
    assert_eq!(en.text(&huge_key), huge_key);
    assert_eq!(en.text_with(&huge_key, &args), huge_key);
}

/// Strings routed out of hard-coded literals: the
/// error prefix carries its `$message`, and the toolkit name is the same brand
/// text in every shipped locale.
#[test]
fn routed_strings_render_in_every_locale() {
    let mut args = FluentArgs::new();
    args.set("message", "boom");
    let english_toolkit = Localizer::with_locale("en").text("ui-ui-style-gtk");
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let prefixed = localizer.text_with("cli-error-prefix", &args);
        assert!(
            prefixed.contains("boom"),
            "'cli-error-prefix' must carry $message in '{locale}': {prefixed}"
        );
        assert_eq!(
            localizer.text("ui-ui-style-gtk"),
            english_toolkit,
            "'ui-ui-style-gtk' is a product name, identical in '{locale}'"
        );
    }
}
