// SPDX-License-Identifier: GPL-3.0-or-later
//! Native Fluent argument interpolation, fallback, numeric formatting, and concurrency tests.

use std::sync::{Arc, Barrier};
use std::thread;

use fluent::FluentArgs;
use tessera_i18n::{Localizer, workspace_name};

const LOCALES: [&str; 2] = ["en", "pt-BR"];

/// Renders `id` with `count` and removes the count, leaving the noun form the plural category chose.
fn plural_form(localizer: &Localizer, id: &str, name: &str, count: u32) -> String {
    let mut args = FluentArgs::new();
    args.set(name, count);
    localizer
        .text_with(id, &args)
        .replace(&count.to_string(), "")
}

#[test]
fn dynamic_arguments_are_substituted_in_every_placeable() {
    for locale in LOCALES {
        let localizer = Localizer::with_locale(locale);

        let mut layout_args = FluentArgs::new();
        layout_args.set("layout", "Tall99");
        let layout = localizer.text_with("ui-tray-layout", &layout_args);
        assert!(layout.contains("Tall99"), "{locale}: {layout}");

        let mut overflow_args = FluentArgs::new();
        overflow_args.set("policy", "float");
        overflow_args.set("window", "ghostty");
        let overflow = localizer.text_with("hud-overflow-applied", &overflow_args);
        assert!(
            overflow.contains("float") && overflow.contains("ghostty"),
            "{locale}: {overflow}"
        );

        let mut collision_args = FluentArgs::new();
        collision_args.set("chord", "Super+Return");
        collision_args.set("command", "spawn-terminal");
        let collision =
            localizer.text_with("log-warning-shortcut-collision-occupied", &collision_args);
        assert!(
            collision.contains("Super+Return") && collision.contains("spawn-terminal"),
            "{locale}: {collision}"
        );
    }
}

#[test]
fn missing_arguments_fall_back_gracefully_without_panicking() {
    for locale in LOCALES {
        let localizer = Localizer::with_locale(locale);

        // No arguments for a message expecting placeables: no panic, still a sentence.
        let empty = localizer.text_with("hud-overflow-applied", &FluentArgs::new());
        assert!(!empty.trim().is_empty(), "{locale}");
        assert_ne!(empty, "hud-overflow-applied", "{locale}");

        // Partial arguments: the provided placeable survives.
        let mut partial = FluentArgs::new();
        partial.set("policy", "tile");
        let text = localizer.text_with("hud-overflow-applied", &partial);
        assert!(text.contains("tile"), "{locale}: {text}");

        // A missing key falls back to the key name.
        let nonexistent_key = "nonexistent-message-id-xyz";
        assert_eq!(
            localizer.text_with(nonexistent_key, &partial),
            nonexistent_key
        );

        // Extra unused arguments leave the output unchanged.
        let mut exact = FluentArgs::new();
        exact.set("layout", "Wide");
        let mut extra = FluentArgs::new();
        extra.set("layout", "Wide");
        extra.set("unexpected_var", "garbage");
        extra.set("extra_num", 999);
        let text = localizer.text_with("ui-tray-layout", &extra);
        assert_eq!(text, localizer.text_with("ui-tray-layout", &exact));
        assert!(!text.contains("garbage") && !text.contains("999"));
    }
}

#[test]
fn numeric_formatting_follows_locale_specific_standards() {
    for locale in LOCALES {
        let localizer = Localizer::with_locale(locale);

        assert!(
            workspace_name(&localizer, 4).contains('4'),
            "{locale}: the workspace number is lost"
        );

        // pt-BR CLDR files 0 under `one`, so the catalog needs an explicit [0]:
        // 0 reads as plural, like 5, and 1 as singular.
        let id = "cli-debug-info-config-loaded";
        let zero = plural_form(&localizer, id, "diagnostics", 0);
        let one = plural_form(&localizer, id, "diagnostics", 1);
        let five = plural_form(&localizer, id, "diagnostics", 5);
        assert_eq!(zero, five, "{locale}: 0 reads as plural");
        assert_ne!(one, five, "{locale}: 1 reads as singular");

        // Cardinal count selection with custom wording.
        let id = "ui-decorations-refused-client-side";
        let one = plural_form(&localizer, id, "count", 1);
        let two = plural_form(&localizer, id, "count", 2);
        assert_ne!(one, two, "{locale}: one window and two windows differ");

        let zero = plural_form(&localizer, "ui-tooltip-pick-by-click", "seconds", 0);
        let five = plural_form(&localizer, "ui-tooltip-pick-by-click", "seconds", 5);
        assert_eq!(zero, five, "{locale}: 0 seconds reads as plural");
    }
}

#[test]
fn localizer_caching_is_thread_safe_across_concurrent_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Localizer>();

    // 1. Shared Arc<Localizer> across multiple concurrent reader threads
    let shared_en = Arc::new(Localizer::with_locale("en"));
    let shared_pt = Arc::new(Localizer::with_locale("pt-BR"));
    let thread_count = 8;
    let iterations_per_thread = 50;

    let barrier = Arc::new(Barrier::new(thread_count));
    let mut handles = Vec::new();

    for thread_idx in 0..thread_count {
        let b = Arc::clone(&barrier);
        let en = Arc::clone(&shared_en);
        let pt = Arc::clone(&shared_pt);

        handles.push(thread::spawn(move || {
            b.wait();
            for i in 0..iterations_per_thread {
                let mut args = FluentArgs::new();
                let name = format!("{thread_idx}.{i}");
                args.set("layout", name.as_str());

                // Each thread sees the same text a lone reader sees.
                let en_text = en.text_with("ui-tray-layout", &args);
                let pt_text = pt.text_with("ui-tray-layout", &args);
                assert!(en_text.contains(&name));
                assert!(pt_text.contains(&name));
                assert_eq!(
                    en_text,
                    Localizer::with_locale("en").text_with("ui-tray-layout", &args)
                );
                assert_eq!(
                    pt_text,
                    Localizer::with_locale("pt-BR").text_with("ui-tray-layout", &args)
                );

                assert_eq!(
                    en.text("ui-tray-organize"),
                    Localizer::with_locale("en").text("ui-tray-organize")
                );
                assert_eq!(
                    pt.text("ui-tray-organize"),
                    Localizer::with_locale("pt-BR").text("ui-tray-organize")
                );
            }
        }));
    }

    for handle in handles {
        handle.join().expect("thread should not panic");
    }

    // 2. Concurrent instantiation and cache interning across threads
    let init_thread_count = 8;
    let init_barrier = Arc::new(Barrier::new(init_thread_count));
    let mut init_handles = Vec::new();

    for thread_idx in 0..init_thread_count {
        let b = Arc::clone(&init_barrier);
        init_handles.push(thread::spawn(move || {
            b.wait();
            let locale = if thread_idx % 2 == 0 { "en" } else { "pt-BR" };
            for _ in 0..25 {
                let localizer = Localizer::with_locale(locale);
                assert_eq!(localizer.locale(), locale);
                let mut args = FluentArgs::new();
                args.set("number", 7);
                let res = localizer.text_with("ui-workspace-name", &args);
                assert!(res.contains('7'), "{locale}: {res}");
            }
        }));
    }

    for handle in init_handles {
        handle
            .join()
            .expect("initialization thread should not panic");
    }
}
