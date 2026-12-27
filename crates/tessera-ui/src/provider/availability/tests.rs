// SPDX-License-Identifier: GPL-3.0-or-later
use super::{WinUiUnavailable as Unavailable, winui_runtime as decide};

#[test]
fn an_installed_framework_is_enough_without_the_marker() {
    assert_eq!(decide(false, false, || true), Ok(()));
}

#[test]
fn no_framework_and_no_marker_is_unavailable() {
    assert_eq!(
        decide(false, false, || false),
        Err(Unavailable::FrameworkNotInstalled)
    );
}

#[test]
fn the_marker_needs_the_files_beside_the_executable() {
    assert_eq!(
        decide(true, false, || true),
        Err(Unavailable::RuntimeFilesMissing)
    );
    assert_eq!(decide(true, true, || true), Ok(()));
    assert_eq!(
        decide(true, true, || panic!(
            "do not query packages for local runtime"
        )),
        Ok(())
    );
}

#[test]
fn native_runtime_refusals_keep_the_english_diagnostic_bytes() {
    assert_eq!(
        Unavailable::RuntimeFilesMissing.to_string(),
        "self-contained runtime files are missing"
    );
    assert_eq!(
        Unavailable::FrameworkNotInstalled.to_string(),
        "the Windows App Runtime framework package is not installed"
    );
}

#[test]
fn framework_match_requires_supported_version_and_publisher() {
    for (family, major, expected) in [
        ("Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe", 2, true),
        ("Microsoft.WindowsAppRuntime.3_8wekyb3d8bbwe", 3, true),
        ("Microsoft.WindowsAppRuntime.1_8wekyb3d8bbwe", 1, false),
        ("Microsoft.WindowsAppRuntime.1_8wekyb3d8bbwe", 2, false),
        ("Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe", 1, false),
        ("Microsoft.WindowsAppRuntime.2_otherpublisher", 2, false),
        (
            "Microsoft.WindowsAppRuntime.2.invalid_8wekyb3d8bbwe",
            2,
            false,
        ),
    ] {
        let units = family.encode_utf16().collect::<Vec<_>>();
        assert_eq!(
            super::winui_framework_supported(&units, major),
            expected,
            "{family}, {major}"
        );
    }
}

#[test]
fn iced_selection_keeps_the_desktop_and_renderer_refusal_matrix() {
    use super::{
        Platform, UiProbe, UiProviderId, UiSessionFacts, UiUnavailableReason, iced_probe,
        iced_renderer, iced_requires_display,
    };
    for (desktop, forced, available) in [
        (None, None, false),
        (Some("GNOME"), None, false),
        (Some("KDE"), None, false),
        (Some("GNOME"), Some("gtk"), false),
        (Some("GNOME"), Some("iced"), true),
        (Some("KDE"), Some("ICED"), true),
    ] {
        let facts = UiSessionFacts::new(Platform::Linux)
            .with_desktop(desktop)
            .with_display(Some(":0"))
            .with_forced(forced);
        let expected = if available {
            UiProbe::Available
        } else {
            UiProbe::Unavailable {
                reason: UiUnavailableReason::NotTheDesktopToolkit {
                    desktop: desktop.unwrap_or_default().to_owned(),
                },
            }
        };
        assert_eq!(iced_probe(&facts), expected);
    }
    for (platform, display, refused) in [
        (Platform::Linux, None, true),
        (Platform::Linux, Some(""), true),
        (Platform::Linux, Some(":0"), false),
        (Platform::MacOs, None, false),
        (Platform::Windows, None, false),
    ] {
        assert_eq!(
            iced_requires_display(&UiSessionFacts::new(platform).with_display(display)),
            refused
        );
    }
    let unavailable = UiUnavailableReason::Provider {
        provider: UiProviderId::ICED,
        reason_id: tessera_i18n::ids::ERROR_UI_PROVIDER_ICED_RENDERERS_FAILED,
        args: Vec::new(),
    };
    for (gpu, software, result, expected_log) in [
        (Ok("wgpu"), Ok("tiny-skia"), Ok("wgpu"), vec![]),
        (
            Err("no GPU"),
            Ok("tiny-skia"),
            Ok("tiny-skia"),
            vec![(true, "no GPU")],
        ),
        (
            Err("no GPU"),
            Err("init failed"),
            Err(unavailable),
            vec![(true, "no GPU"), (false, "init failed")],
        ),
    ] {
        let mut log = Vec::new();
        assert_eq!(
            iced_renderer(gpu, software, |gpu, error| log.push((gpu, error))),
            result
        );
        assert_eq!(log, expected_log);
    }
}
