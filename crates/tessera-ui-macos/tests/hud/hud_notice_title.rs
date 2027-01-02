// SPDX-License-Identifier: GPL-3.0-or-later
//! The whole title of every warning and failure notice fits the label that shows it beside the
//! sign of its level, in every language. The panel is laid out and never shown.
//! `cargo test -p tessera-ui-macos --test native_views -- hud_notice_title --exact`.

pub fn run() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tessera_i18n::Localizer;
    use tessera_ui::hud::{Hud, HudMessage, HudNotice};
    use tessera_ui::toolkit::component::Level;
    use tessera_ui::toolkit::drawn::DrawnValues;

    let mtm = MainThreadMarker::new().expect("the test owns the main thread");
    NSApplication::sharedApplication(mtm);
    let long = "Visual Studio Code, Google Chrome";
    let layout = tessera_core::layout::LayoutId::Tall;
    let messages = [
        HudMessage::SizesUnsaved,
        HudMessage::WriteRefused,
        HudMessage::ShortcutKeysHeld,
        HudMessage::FirstArrangementFailed,
        HudMessage::RefusedShortcuts(22),
        HudMessage::IgnoredSettings(1),
        HudMessage::IgnoredSettings(2),
        HudMessage::StartupProblems(22),
        HudMessage::PresentationProblems(22),
        HudMessage::Problems(22),
        HudMessage::GeometryRejected { layout },
        HudMessage::WindowsUnavailable,
        HudMessage::PermissionRevoked,
        HudMessage::WindowNotPlaced { app: long },
        HudMessage::SizeLimitFloated { window: long },
        HudMessage::WindowsDoNotFit { output: long },
        HudMessage::MinimumSizeDoesNotFit { output: long },
        HudMessage::ReorganizedWaiting { windows: long },
        HudMessage::RuleNotSaved,
    ];
    let drawn = DrawnValues::DEFAULT;
    let mut cut = Vec::new();
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        // A wide screen keeps the title on one line; a narrow one wraps it.
        for (message, screen) in messages.into_iter().flat_map(|m| [(m, 1440), (m, 360)]) {
            assert_ne!(message.level(), Level::Info, "{message:?}");
            let tree = Hud::tree(&HudNotice::new(message, &localizer));
            let title = tessera_ui_macos::notice_title_for_test(&tree, &localizer, drawn, screen)
                .expect("the card has a title with its sign");
            let shown = title.frame().size;
            // What AppKit needs to draw the words at this width, their indent included.
            let room = NSRect::new(NSPoint::ZERO, NSSize::new(shown.width, f64::MAX));
            let needed = title
                .cell()
                .expect("a label has a cell")
                .cellSizeForBounds(room)
                .height;
            if needed > shown.height + 0.5 {
                cut.push(format!(
                    "{locale}: {:?} needs {needed} of {} pt at {} pt wide",
                    title.stringValue().to_string(),
                    shown.height,
                    shown.width
                ));
            }
        }
    }
    assert!(cut.is_empty(), "cut titles:\n{}", cut.join("\n"));
}
