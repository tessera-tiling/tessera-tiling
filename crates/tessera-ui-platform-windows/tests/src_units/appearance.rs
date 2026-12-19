// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::chord::ChordMods;
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui::{EnvironmentAppearance, SingleInstanceGuard};
use tessera_ui_platform_windows::appearance::*;

#[test]
fn windows_platform_contracts_work_headlessly() {
    assert!(WindowsSingleInstanceGuard::new(true).is_primary());

    let dark = WindowsEnvironmentAppearance::fixed(ColorScheme::Dark, true, true);
    assert_eq!(dark.color_scheme(), ColorScheme::Dark);
    assert!(dark.prefers_reduced_motion());
    assert!(dark.prefers_high_contrast());

    let default_appearance = WindowsEnvironmentAppearance::default();
    let _ = default_appearance.color_scheme();
}

#[test]
fn high_contrast_follows_the_live_system_setting_unless_pinned() {
    assert!(
        WindowsEnvironmentAppearance::fixed(ColorScheme::Light, false, true)
            .prefers_high_contrast()
    );
    assert!(
        !WindowsEnvironmentAppearance::fixed(ColorScheme::Dark, false, false)
            .prefers_high_contrast()
    );
    #[cfg(windows)]
    {
        use windows::UI::ViewManagement::AccessibilitySettings;
        let live = AccessibilitySettings::new()
            .expect("AccessibilitySettings exists on Windows")
            .HighContrast()
            .expect("the system publishes its high-contrast switch");
        assert_eq!(
            WindowsEnvironmentAppearance::default().prefers_high_contrast(),
            live,
            "an unpinned appearance reads the WinUI high-contrast setting"
        );
    }
    #[cfg(not(windows))]
    assert!(
        !WindowsEnvironmentAppearance::default().prefers_high_contrast(),
        "off Windows an unpinned appearance reports no high contrast"
    );
}

#[test]
fn no_combination_is_captured_outside_recording() {
    use tessera_ui::toolkit::recorder::{CaptureTransition, ShortcutCaptureMachine};

    let translator = Win32KeyCaptureTranslator;
    let mut machine = ShortcutCaptureMachine::new();
    assert!(!machine.is_active(), "capture starts idle");
    for pressed in [true, false] {
        let ctrl_j = Win32KeyEvent {
            virtual_key: b'J' as u32,
            mods: ChordMods {
                control: true,
                ..Default::default()
            },
            pressed,
        };
        assert_eq!(
            machine.handle_native(&translator, &ctrl_j),
            CaptureTransition::Ignored,
            "a key outside recording is no combination",
        );
    }
    assert!(!machine.is_active(), "nothing started the capture");
}

#[test]
fn win32_key_capture_translator_drives_shortcut_capture_machine() {
    use tessera_ui::toolkit::recorder::{CaptureTransition, ShortcutCaptureMachine};

    let translator = Win32KeyCaptureTranslator;
    let mut machine = ShortcutCaptureMachine::new();
    machine.begin();

    let mod_only = Win32KeyEvent {
        virtual_key: 0x11,
        mods: ChordMods {
            control: true,
            ..Default::default()
        },
        pressed: true,
    };
    assert_eq!(
        machine.handle_native(&translator, &mod_only),
        CaptureTransition::PreviewModifiers(ChordMods {
            control: true,
            ..Default::default()
        })
    );

    let ctrl_alt_j = Win32KeyEvent {
        virtual_key: b'J' as u32,
        mods: ChordMods {
            control: true,
            alt: true,
            ..Default::default()
        },
        pressed: true,
    };
    assert_eq!(
        machine.handle_native(&translator, &ctrl_alt_j),
        CaptureTransition::Committed("<Control><Alt>j".to_owned())
    );
    assert!(!machine.is_active());

    machine.begin();
    let plain_k = Win32KeyEvent {
        virtual_key: b'K' as u32,
        mods: ChordMods::default(),
        pressed: true,
    };
    assert_eq!(
        machine.handle_native(&translator, &plain_k),
        CaptureTransition::RejectedNeedsModifier
    );
    assert!(machine.is_active());

    let backspace = Win32KeyEvent {
        virtual_key: 0x08,
        mods: ChordMods::default(),
        pressed: true,
    };
    assert_eq!(
        machine.handle_native(&translator, &backspace),
        CaptureTransition::Cleared
    );

    machine.begin();
    let escape = Win32KeyEvent {
        virtual_key: 0x1B,
        mods: ChordMods::default(),
        pressed: true,
    };
    assert_eq!(
        machine.handle_native(&translator, &escape),
        CaptureTransition::Cancelled
    );

    machine.begin();
    let tab = Win32KeyEvent {
        virtual_key: 0x09,
        mods: ChordMods::default(),
        pressed: true,
    };
    assert_eq!(
        machine.handle_native(&translator, &tab),
        CaptureTransition::Left
    );

    machine.begin();
    let ctrl_f5 = Win32KeyEvent {
        virtual_key: 0x74,
        mods: ChordMods {
            control: true,
            ..Default::default()
        },
        pressed: true,
    };
    assert_eq!(
        machine.handle_native(&translator, &ctrl_f5),
        CaptureTransition::Committed("<Control>F5".to_owned())
    );
}
