// SPDX-License-Identifier: GPL-3.0-or-later
//! The UI plugin ABI (`tessera_ui::plugin`): what a header must say for the binary to use
//! the factories behind it. No library is loaded here; the loader's own test does that.

use std::ffi::CString;
use std::sync::atomic::{AtomicPtr, Ordering};

use tessera_i18n::{
    UI_PLUGIN_ENTRY_INVALID_FACTORIES, UI_PLUGIN_ENTRY_NO_HEADER, UI_PLUGIN_ENTRY_UNALIGNED_HEADER,
};

use tessera_ui::extension::{IconBundle, IconRegistryError};
use tessera_ui::plugin::{
    ABI_VERSION, ENTRY_SYMBOL, EntryFn, PluginHeader, REPORT_LIMIT, RUSTC_VERSION,
    TESSERA_UI_VERSION, ValidatedPlugin, check_header, entry, header,
};
use tessera_ui::{Platform, UiProviderFactory, UiProviderId, UiUnavailableReason};

mod common;
use common::fake_provider::FakeProvider;

const FAKE: FakeProvider = FakeProvider {
    id: "gtk",
    priority: 1,
    platforms: &[Platform::Linux],
    probe: Ok(()),
    open: Err(|| UiUnavailableReason::NotCompiled),
};

fn fake_factories() -> &'static [&'static dyn UiProviderFactory] {
    &[&FAKE]
}

fn check(header: &PluginHeader) -> Result<(), UiUnavailableReason> {
    // SAFETY: the strings of a header built by `header()` point to this crate's statics.
    unsafe { check_header(header, "/plugins/libfake.so") }
}

fn mismatch(result: Result<(), UiUnavailableReason>) -> (String, String) {
    match result {
        Err(UiUnavailableReason::PluginMismatch {
            path,
            expected,
            found,
        }) => {
            assert_eq!(path, "/plugins/libfake.so");
            (expected, found)
        }
        other => panic!("expected a mismatch, got {other:?}"),
    }
}

#[test]
fn the_entry_symbol_is_the_unversioned_nul_terminated_name() {
    // ABI compatibility is checked from the header before the loader accepts the plugin.
    assert_eq!(ENTRY_SYMBOL, b"tessera_ui_plugin\0");
    assert_eq!(check(&header(fake_factories())), Ok(()));
}

#[test]
fn a_header_built_by_this_build_is_accepted() {
    let header = header(fake_factories());
    assert_eq!(header.abi_version, ABI_VERSION);
    assert_eq!(header.factories_len, 1);
    assert_eq!(check(&header), Ok(()));
    assert!(
        RUSTC_VERSION.contains(std::env::consts::ARCH),
        "the compiler string names the target: {RUSTC_VERSION}"
    );
}

/// Each way a header may be another build's, and the reason the refusal names: a mutation is
/// refused for what it broke, with both sides of the comparison in the message.
#[test]
fn a_mutated_header_is_refused_for_what_it_broke() {
    let (version, _) = TESSERA_UI_VERSION.split_once('+').expect("fingerprint");
    let other_compiler = CString::new("1.0.0 (deadbeef) x86_64-unknown-linux-gnu").unwrap();
    let other_ui = CString::new("9.9.9").unwrap();
    let other_sources = CString::new(format!("{version}+0000000000000000")).unwrap();
    let no_fingerprint = CString::new(version).unwrap();

    let mut abi = header(fake_factories());
    abi.abi_version = ABI_VERSION + 1;
    let mut compiler = header(fake_factories());
    compiler.rustc_version = other_compiler.as_ptr();
    let mut ui = header(fake_factories());
    ui.tessera_ui_version = other_ui.as_ptr();
    let mut sources = header(fake_factories());
    sources.tessera_ui_version = other_sources.as_ptr();
    let mut bare = header(fake_factories());
    bare.tessera_ui_version = no_fingerprint.as_ptr();
    let mut missing = header(fake_factories());
    missing.rustc_version = std::ptr::null();

    let tessera_ui = format!("tessera-ui {TESSERA_UI_VERSION}");
    let cases = [
        (
            "another abi",
            abi,
            format!("abi {ABI_VERSION}"),
            format!("abi {}", ABI_VERSION + 1),
        ),
        (
            "another compiler",
            compiler,
            format!("rustc {RUSTC_VERSION}"),
            "rustc 1.0.0 (deadbeef) x86_64-unknown-linux-gnu".to_owned(),
        ),
        (
            "another tessera-ui",
            ui,
            tessera_ui.clone(),
            "tessera-ui 9.9.9".to_owned(),
        ),
        (
            "the same version from other sources",
            sources,
            tessera_ui.clone(),
            format!("tessera-ui {version}+0000000000000000"),
        ),
        (
            "a version without a fingerprint",
            bare,
            tessera_ui,
            format!("tessera-ui {version}"),
        ),
        (
            "a missing compiler string",
            missing,
            format!("rustc {RUSTC_VERSION}"),
            "rustc (none)".to_owned(),
        ),
    ];
    for (what, forged, expected, found) in cases {
        assert_eq!(mismatch(check(&forged)), (expected, found), "{what}");
    }
}

/// The crate version is the workspace's `0.1.0` on every commit, so it alone cannot tell two
/// builds apart: the version a header carries ends with a fingerprint of the sources.
#[test]
fn the_version_a_header_carries_names_the_sources_it_was_built_from() {
    let (version, fingerprint) = TESSERA_UI_VERSION
        .split_once('+')
        .expect("`<crate version>+<fingerprint>`");
    assert_eq!(version, env!("CARGO_PKG_VERSION"));
    assert_eq!(fingerprint.len(), 16, "{fingerprint}");
    assert!(
        fingerprint.bytes().all(|b| b.is_ascii_hexdigit()),
        "{fingerprint}"
    );
}

/// Each way a header may fail to be this build's own, and the reason the refusal names: a
/// mutation of the header is refused for what it broke, not just as "cannot load".
#[test]
fn a_header_that_does_not_match_this_build_is_refused() {
    const PATH: &str = "/plugins/libfake.so";
    // Every mutation below offsets a pointer by one byte, so each type must need more than one
    // byte of alignment for the offset to be misaligned at all.
    assert!(
        std::mem::align_of::<PluginHeader>() > 1,
        "a header is wider than a byte"
    );
    assert!(
        std::mem::align_of::<&'static dyn UiProviderFactory>() > 1,
        "a factory pointer is wider than a byte"
    );

    #[repr(C, align(16))]
    struct AlignedBuffer([u8; 256]);
    let buffer = AlignedBuffer([0; 256]);
    // SAFETY: the buffer is 256 bytes, so an offset of 1 is inside it.
    let one_byte_off = unsafe { buffer.0.as_ptr().add(1) };

    let mut null_factories = header(fake_factories());
    null_factories.factories = std::ptr::null();
    null_factories.factories_len = 1;
    let mut unaligned_factories = header(fake_factories());
    unaligned_factories.factories = one_byte_off.cast::<&'static dyn UiProviderFactory>();
    unaligned_factories.factories_len = 1;

    // SAFETY: the null pointer is allowed by the contract, and the other pointers are readable
    // inside `buffer` or name a stack header that stays valid for the duration of the call.
    let cases: [(&str, Result<(), UiUnavailableReason>, &str); 4] = [
        (
            "no header",
            unsafe { ValidatedPlugin::validate(std::ptr::null(), PATH) }.map(|_| ()),
            UI_PLUGIN_ENTRY_NO_HEADER,
        ),
        (
            "an unaligned header",
            unsafe { ValidatedPlugin::validate(one_byte_off.cast::<PluginHeader>(), PATH) }
                .map(|_| ()),
            UI_PLUGIN_ENTRY_UNALIGNED_HEADER,
        ),
        (
            "a null factories pointer",
            unsafe { ValidatedPlugin::validate(std::ptr::from_ref(&null_factories), PATH) }
                .map(|_| ()),
            UI_PLUGIN_ENTRY_INVALID_FACTORIES,
        ),
        (
            "an unaligned factories pointer",
            unsafe { ValidatedPlugin::validate(std::ptr::from_ref(&unaligned_factories), PATH) }
                .map(|_| ()),
            UI_PLUGIN_ENTRY_INVALID_FACTORIES,
        ),
    ];
    for (what, refused, reason) in cases {
        let error = match refused {
            Err(UiUnavailableReason::PluginCannotLoad { path, error }) => {
                assert_eq!(path, PATH, "{what}");
                error
            }
            Err(other) => panic!("{what} must be refused as a plugin that cannot load: {other:?}"),
            Ok(()) => panic!("{what} must be refused"),
        };
        assert_eq!(error, reason, "{what}");
    }
}

#[test]
fn the_entry_builds_one_header_and_keeps_it() {
    static SLOT: AtomicPtr<PluginHeader> = AtomicPtr::new(std::ptr::null_mut());
    assert!(SLOT.load(Ordering::Acquire).is_null());
    let first = entry(&SLOT, fake_factories);
    let second = entry(&SLOT, || panic!("the header is built once"));
    assert!(!first.is_null());
    assert_eq!(first, second);

    // SAFETY: `entry` returned a header it leaked, built by this crate.
    let plugin = unsafe { ValidatedPlugin::validate(first, "/plugins/libfake.so") }
        .expect("a header from `entry` validates");
    let ids: Vec<_> = plugin.factories().iter().map(|f| f.id()).collect();
    assert_eq!(ids, [UiProviderId::GTK]);
}

#[test]
fn a_plugin_registers_the_sections_the_binary_hands_it() {
    use tessera_ui_test_support::test_support::extension::FAKE_SECTIONS;

    static SLOT: AtomicPtr<PluginHeader> = AtomicPtr::new(std::ptr::null_mut());
    // SAFETY: `entry` returned a header it leaked, built by this crate.
    let plugin =
        unsafe { ValidatedPlugin::validate(entry(&SLOT, fake_factories), "/plugins/libfake.so") }
            .expect("a header from `entry` validates");
    assert!(tessera_ui::registered_sections().is_empty());

    plugin
        .register_sections(&FAKE_SECTIONS)
        .expect("the plugin registers the sections");

    let ids: Vec<_> = tessera_ui::registered_sections()
        .iter()
        .map(|descriptor| descriptor.id)
        .collect();
    assert_eq!(ids, [FAKE_SECTIONS[0].id]);
}

#[test]
fn a_plugin_registers_the_icons_the_binary_hands_it() {
    use tessera_ui_test_support::test_support::extension::FAKE_ICONS;

    static SLOT: AtomicPtr<PluginHeader> = AtomicPtr::new(std::ptr::null_mut());
    // SAFETY: `entry` returned a header it leaked, built by this crate.
    let plugin =
        unsafe { ValidatedPlugin::validate(entry(&SLOT, fake_factories), "/plugins/libfake.so") }
            .expect("a header from `entry` validates");
    assert_eq!(
        tessera_ui::extension::registered_icons(),
        IconBundle::default()
    );

    plugin
        .register_icons(FAKE_ICONS)
        .expect("the plugin registers the icons");

    assert_eq!(tessera_ui::extension::registered_icons(), FAKE_ICONS);
    assert_eq!(
        plugin.register_icons(FAKE_ICONS),
        Err(IconRegistryError::AlreadyRegistered)
    );
}

fn fake_catalog(locale: &str) -> Option<&'static str> {
    (locale == "en").then_some("ui-fake-plugin-extension-title = Fake extension\n")
}

#[test]
fn a_plugin_registers_the_catalogs_the_binary_hands_it() {
    use tessera_i18n::{CatalogBundle, CatalogError, Localizer};

    const FAKE_CATALOG: CatalogBundle = CatalogBundle {
        name: "fake",
        source: fake_catalog,
    };
    static SLOT: AtomicPtr<PluginHeader> = AtomicPtr::new(std::ptr::null_mut());
    // SAFETY: `entry` returned a header it leaked, built by this crate.
    let plugin =
        unsafe { ValidatedPlugin::validate(entry(&SLOT, fake_factories), "/plugins/libfake.so") }
            .expect("a header from `entry` validates");
    assert!(tessera_i18n::registered_bundles().is_empty());

    plugin
        .register_bundles(vec![FAKE_CATALOG])
        .expect("the plugin registers the catalogs");

    assert_eq!(
        Localizer::with_locale("en").text("ui-fake-plugin-extension-title"),
        "Fake extension"
    );
    assert_eq!(
        plugin.register_bundles(vec![FAKE_CATALOG]),
        Err(CatalogError::AlreadyRegistered)
    );
}

#[test]
fn a_panic_while_building_the_header_does_not_cross_the_boundary() {
    static SLOT: AtomicPtr<PluginHeader> = AtomicPtr::new(std::ptr::null_mut());
    assert!(entry(&SLOT, || panic!("a plugin bug")).is_null());
}

/// What a plugin reports about itself ends up in refusals and in `--debug-info` reports that
/// users paste: it is capped and stripped of control characters.
#[test]
fn what_a_plugin_reports_is_bounded_and_printable_in_a_refusal() {
    let hostile = CString::new(format!("rustc {}\n\u{1b}[31m", "x".repeat(4096))).expect("no NUL");
    let mut forged = header(fake_factories());
    forged.rustc_version = hostile.as_ptr();
    let (_, found) = mismatch(check(&forged));
    // "rustc " the header adds, then the capped text and its ellipsis.
    assert_eq!(
        found.chars().count(),
        "rustc ".len() + REPORT_LIMIT + "…".chars().count(),
        "{} chars",
        found.chars().count()
    );
    assert!(found.chars().all(|c| !c.is_control()), "{found:?}");
    assert!(found.starts_with("rustc rustc xxx"), "{found}");
}

/// A header of another ABI may be shorter than this build's: only the leading `u32` is read
/// before it is refused, never a `&PluginHeader` over the whole struct.
#[test]
fn a_header_of_another_abi_is_refused_from_its_first_field_alone() {
    // Aligned like a real header: `validate` refuses a misaligned pointer before it reads
    // the version, and a bare `u32` static is only 4-aligned on Windows.
    #[repr(C, align(16))]
    struct OnlyTheVersion {
        abi_version: u32,
    }
    static FORGED: OnlyTheVersion = OnlyTheVersion {
        abi_version: ABI_VERSION + 1,
    };
    let forged = &FORGED;
    // SAFETY: the pointer is immortal and its first field is the `u32` every ABI starts with.
    let refused = unsafe {
        ValidatedPlugin::validate(
            std::ptr::from_ref(forged).cast::<PluginHeader>(),
            "/plugins/libfake.so",
        )
    };
    let (expected, found) = mismatch(refused.map(|_| ()));
    assert_eq!(expected, format!("abi {ABI_VERSION}"));
    assert_eq!(found, format!("abi {}", ABI_VERSION + 1));
}

#[test]
fn sanitize_report_replaces_bidi_overrides_and_line_separators() {
    use tessera_ui::plugin::sanitize_report;
    // Trojan Source Bidi overrides/isolates and Unicode line/paragraph separators
    let input =
        "hello\u{202A}world\u{202E}test\u{2066}bidi\u{2069}sep\u{2028}line\u{2029}end\x00ctrl";
    let clean = sanitize_report(input);
    assert_eq!(clean, "hello?world?test?bidi?sep?line?end?ctrl");
}

#[test]
fn factories_with_zero_len_returns_empty_slice_even_if_pointer_is_null() {
    let mut forged = header(fake_factories());
    forged.factories = std::ptr::null();
    forged.factories_len = 0;
    let ptr = &forged as *const PluginHeader;
    // SAFETY: `ptr` points to a stack-allocated `PluginHeader` with valid ABI version.
    let plugin = unsafe { ValidatedPlugin::validate(ptr, "/plugins/libfake.so") }
        .expect("empty factories with valid header validates");
    assert!(plugin.factories().is_empty());
}

#[test]
fn redact_home_collapses_the_home_directory() {
    use std::path::{MAIN_SEPARATOR_STR, Path, PathBuf};
    use tessera_ui::plugin::redact_home;

    // Absolute on every host (`/home` gains a drive letter on Windows).
    let abs = |path: &str| -> PathBuf { std::path::absolute(path).expect("absolute path") };
    let native = |text: &str| text.replace('/', MAIN_SEPARATOR_STR);
    let home = abs("/home/ana");
    let home = Some(home.as_path());
    assert_eq!(
        redact_home(&abs("/home/ana/.local/lib/libx.so"), home),
        format!("~{MAIN_SEPARATOR_STR}{}", native(".local/lib/libx.so"))
    );
    assert_eq!(redact_home(&abs("/home/ana"), home), "~");
    let other = abs("/home/anabel/libx.so");
    assert_eq!(redact_home(&other, home), other.display().to_string());
    let outside = abs("/usr/lib/tessera/libx.so");
    assert_eq!(redact_home(&outside, home), outside.display().to_string());
    let root = abs("/");
    let file = abs("/usr/lib/libx.so");
    for unusable in [None, Some(root.as_path()), Some(Path::new("rel"))] {
        assert_eq!(redact_home(&file, unusable), file.display().to_string());
    }
}

#[test]
fn redact_home_in_text_collapses_home_occurrences() {
    use std::path::{MAIN_SEPARATOR as SEP, Path};
    use tessera_ui::plugin::redact_home_in_text;

    // Absolute on every host (`/home` gains a drive letter on Windows).
    let parent = std::path::absolute("/home").expect("absolute path");
    let parent = parent.display().to_string();
    let parent = parent.trim_end_matches(std::path::is_separator);
    let home = format!("{parent}{SEP}testuser");
    let tail = format!("{SEP}.config{SEP}tessera{SEP}tessera.yml: bad");

    let msg = format!("cannot open {home}/lib/libx.so: dependency {home}_other/bar not found");
    assert_eq!(
        redact_home_in_text(&msg, Some(Path::new(&home))),
        format!("cannot open ~/lib/libx.so: dependency {home}_other/bar not found")
    );
    // A trailing separator, a doubled one or a `.` component in HOME must not defeat the
    // redaction, whether the text carries the raw spelling or the normalized one.
    for spelled in [
        format!("{home}{SEP}"),
        format!("{parent}{SEP}{SEP}testuser"),
        format!("{parent}{SEP}.{SEP}testuser{SEP}"),
    ] {
        for text_home in [spelled.trim_end_matches(std::path::is_separator), &home] {
            let redacted =
                redact_home_in_text(&format!("{text_home}{tail}"), Some(Path::new(&spelled)));
            assert_eq!(redacted, format!("~{tail}"), "{spelled} / {text_home}");
        }
    }
}

#[test]
fn sanitize_chars_does_not_truncate() {
    use tessera_ui::redact::sanitize_chars;
    let long = format!("{}\u{202E}\u{2028}\u{2066}tail", "a".repeat(300));
    let clean = sanitize_chars(&long);
    assert_eq!(clean, format!("{}???tail", "a".repeat(300)));
}

/// What a plugin puts in its header goes into the pasted refusal, so the path rules of the
/// debug report apply to it: Windows and `file:` paths go, a device name is no path.
#[test]
fn plugin_sanitizer_redacts_windows_paths_like_the_debug_report() {
    for (reported, shown) in [
        ("C:\\Users\\x\\a.dll", "<redacted>"),
        ("file:///home/x/a", "<redacted>"),
        ("\\\\.\\DISPLAY1", "\\\\.\\DISPLAY1"),
        ("1.0.0 (deadbeef)", "1.0.0 (deadbeef)"),
    ] {
        let other = CString::new(reported).unwrap();
        let mut forged = header(fake_factories());
        forged.rustc_version = other.as_ptr();
        let (_, found) = mismatch(check(&forged));
        assert_eq!(found, format!("rustc {shown}"), "{reported}");
    }
}

tessera_ui::export_ui_plugin!(FAKE);

#[test]
fn the_entry_symbol_names_the_function_the_macro_exports() {
    // The exported function, as the macro generates it, answers to the symbol the loader looks up.
    let name = std::any::type_name_of_val(&tessera_ui_plugin);
    let symbol = std::str::from_utf8(ENTRY_SYMBOL)
        .unwrap()
        .trim_end_matches('\0');
    assert_eq!(name.rsplit("::").next(), Some(symbol));

    let exported: EntryFn = tessera_ui_plugin;
    // SAFETY: the header of the macro's static lives for the process and is built by this crate.
    let validated = unsafe { ValidatedPlugin::validate(exported(), "/plugins/libfake.so") }
        .expect("the exported entry returns a header this build accepts");
    assert_eq!(validated.factories().len(), 1);
}
