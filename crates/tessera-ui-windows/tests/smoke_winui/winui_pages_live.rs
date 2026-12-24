// SPDX-License-Identifier: GPL-3.0-or-later
//! Live WinUI preferences window page and control verification.

mod shortcuts_window {
    use crate::common;
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_windows::{Win32RuntimeAdapter, platform};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{
        IUIAutomationExpandCollapsePattern, IUIAutomationInvokePattern, TreeScope_Descendants,
        UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UIA_ExpandCollapsePatternId,
        UIA_InvokePatternId,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
        VK_CONTROL, VK_F9, VK_MENU, VK_SHIFT,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
    use windows::core::Interface;

    #[test]
    #[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
    fn compact_shortcuts_put_more_below_the_keys_and_open_its_actions() {
        let _live = crate::common::uia::live_window();
        let _restore = common::work_area::narrow_work_area();

        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        let snapshot = model.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
        let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
            .expect("shortcuts window appears");
        let more = common::uia::wait_until(Duration::from_secs(30), || {
            common::uia::with_uia(window, |automation, root| {
                // SAFETY: plain reads over the live UI Automation tree: `automation` and
                // `root` outlive the closure, `GetElement` indexes below the `Length` just
                // read from the same collection, and `with_uia` keeps COM initialized on
                // this thread until the closure returns.
                unsafe {
                    let all =
                        root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                    for i in 0..all.Length()? {
                        let element = all.GetElement(i)?;
                        let name = element.CurrentName()?.display().to_string();
                        if name.starts_with("More options for ") {
                            return Ok(name);
                        }
                    }
                }
                Err(windows::core::Error::empty())
            })
        })
        .expect("a shortcut exposes its More button");
        let recorder = more.replacen("More options for ", "Change the shortcut for ", 1);
        let (keys, button) =
            common::uia::scroll_until(window, Duration::from_secs(30), |automation, root| {
                // SAFETY: plain reads on elements just found under `root`; both are live and
                // COM is initialized on this thread for the duration of the closure.
                unsafe {
                    let keys = common::uia::named_element(automation, root, &recorder)?;
                    let button = common::uia::named_element(automation, root, &more)?;
                    let shown = !keys.CurrentIsOffscreen()?.as_bool()
                        && !button.CurrentIsOffscreen()?.as_bool();
                    let keys = keys.CurrentBoundingRectangle()?;
                    let button = button.CurrentBoundingRectangle()?;
                    if shown && keys.bottom <= button.top {
                        Ok((keys, button))
                    } else {
                        Err(windows::core::Error::empty())
                    }
                }
            })
            .expect("shortcut controls expose their geometry");
        assert!(
            keys.bottom <= button.top,
            "compact More button stands below its recorder: {keys:?}, {button:?}"
        );
        assert!(
            common::uia::with_uia(window, |automation, root| {
                // SAFETY: `Expand` is a COM call on the pattern queried from the live
                // `more` element; `automation` and `root` outlive it and `with_uia` keeps
                // COM initialized on this thread until the closure returns.
                unsafe {
                    common::uia::named_element(automation, root, &more)?
                        .GetCurrentPattern(UIA_ExpandCollapsePatternId)?
                        .cast::<IUIAutomationExpandCollapsePattern>()?
                        .Expand()?;
                }
                Ok(())
            })
            .is_some(),
            "More opens its menu"
        );
        for label in [
            localizer.text("ui-shortcut-dialog-restore"),
            localizer.text("ui-shortcut-disable"),
        ] {
            assert!(
                common::uia::wait_until(Duration::from_secs(10), || {
                    common::uia::has_named_element(window, &label).then_some(())
                })
                .is_some(),
                "menu exposes {label}"
            );
        }
    }

    /// Presses the button named `name`: the key caps of a recorder carry the same name, so
    /// only the element with the button control type counts. Focus goes to it first, as a
    /// reader tabbing to it would.
    fn press_button(window: windows::Win32::Foundation::HWND, name: &str) -> bool {
        let pressed = common::uia::with_uia(window, |automation, root| {
            // SAFETY: plain queries and one invoke over the live UI Automation tree.
            unsafe {
                let all = root.FindAll(
                    TreeScope_Descendants,
                    &automation.CreateAndCondition(
                        &common::uia::named_condition(automation, name)?,
                        &automation.CreatePropertyCondition(
                            UIA_ControlTypePropertyId,
                            &VARIANT::from(UIA_ButtonControlTypeId.0),
                        )?,
                    )?,
                )?;
                let button = all.GetElement(0)?;
                let _ = button.SetFocus();
                button
                    .GetCurrentPattern(UIA_InvokePatternId)?
                    .cast::<IUIAutomationInvokePattern>()?
                    .Invoke()?;
                Ok(true)
            }
        })
        .unwrap_or(false);
        std::thread::sleep(Duration::from_millis(500));
        pressed
    }

    /// The names the window exposes, for a failure to say what it showed.
    fn named_elements(window: windows::Win32::Foundation::HWND) -> Vec<String> {
        common::uia::with_uia(window, |automation, root| {
            // SAFETY: plain reads over the live UI Automation tree under `root`.
            unsafe {
                let all =
                    root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                let mut names = Vec::new();
                for i in 0..all.Length()? {
                    let name = all.GetElement(i)?.CurrentName()?.display().to_string();
                    if !name.is_empty() {
                        names.push(name);
                    }
                }
                Ok(names)
            }
        })
        .unwrap_or_default()
    }

    /// Sends `keys` to the foreground window: `(virtual key, pressed)` in order.
    fn send_keys(window: windows::Win32::Foundation::HWND, keys: &[(VIRTUAL_KEY, bool)]) {
        let inputs: Vec<INPUT> = keys
            .iter()
            .map(|(key, pressed)| INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: *key,
                        dwFlags: if *pressed {
                            Default::default()
                        } else {
                            KEYEVENTF_KEYUP
                        },
                        ..Default::default()
                    },
                },
            })
            .collect();
        // SAFETY: brings `window` to the foreground, then sends the key events to it. A bare
        // `SetForegroundWindow` from a background process is refused; an Alt tap first counts
        // as the user input that lets the call through, and the keys go out only once the
        // window really is in front.
        unsafe {
            let alt = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_MENU,
                            ..Default::default()
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_MENU,
                            dwFlags: KEYEVENTF_KEYUP,
                            ..Default::default()
                        },
                    },
                },
            ];
            // Only a window that is not already in front needs the tap: Alt moves XAML focus.
            if GetForegroundWindow() != window {
                SendInput(&alt, std::mem::size_of::<INPUT>() as i32);
            }
            let _ = SetForegroundWindow(window);
            assert!(
                common::uia::wait_until(Duration::from_secs(5), || {
                    (GetForegroundWindow() == window).then_some(())
                })
                .is_some(),
                "the window never came to the front for the key input"
            );
            SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
        }
    }

    /// The recorder reports no native control: a bare key says a modifier is needed and writes
    /// nothing; a valid chord becomes exactly one neutral edit.
    #[test]
    #[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
    fn shortcut_recorder_rejects_bare_key_and_commits_one_valid_chord() {
        let _live = crate::common::uia::live_window();
        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.general.terms.modifier_names = tessera_ui::preferences::ModifierNames::Win;
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        let snapshot = model.clone();
        let sent: Rc<RefCell<Vec<PreferencesChange>>> = Rc::default();
        let kept = Rc::clone(&sent);
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(move |change| {
                kept.borrow_mut().push(change);
                Ok(())
            }),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
        let timeout = Duration::from_secs(30);
        let window = common::uia::wait_until(timeout, common::uia::process_window)
            .expect("shortcuts window appears");
        let recorder = common::uia::wait_until(timeout, || {
            common::uia::with_uia(window, |automation, root| {
                // SAFETY: plain reads over the live UI Automation tree; `with_uia` keeps COM
                // initialized on this thread until the closure returns.
                unsafe {
                    let all =
                        root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                    for i in 0..all.Length()? {
                        let name = all.GetElement(i)?.CurrentName()?.display().to_string();
                        if name.starts_with("Change the shortcut for ") {
                            return Ok(name);
                        }
                    }
                }
                Err(windows::core::Error::empty())
            })
        })
        .expect("a shortcut exposes its recorder");
        let names = named_elements(window);
        assert!(
            names
                .iter()
                .any(|name| name == tessera_ui::preferences::KEY_JOIN),
            "a resting recorder joins its key caps with \"+\": {names:?}"
        );
        let needs_modifier = "Include Ctrl, Alt or Win in the combination.";

        assert!(press_button(window, &recorder), "start recording");
        // Hold the key until the window has drawn the recording prompt.
        let prompted = common::uia::wait_until(timeout, || {
            common::uia::has_named_element(window, &localizer.text("ui-shortcuts-recording-prompt"))
                .then_some(())
        });
        assert!(
            prompted.is_some(),
            "recording never showed its prompt; around the row: {:?}",
            named_elements(window)
                .into_iter()
                .skip_while(|name| name != "Cycle layout forward")
                .take(14)
                .collect::<Vec<_>>()
        );
        send_keys(
            window,
            &[
                (VIRTUAL_KEY(b'J' as u16), true),
                (VIRTUAL_KEY(b'J' as u16), false),
            ],
        );
        if common::uia::wait_until(timeout, || {
            common::uia::has_named_element(window, needs_modifier).then_some(())
        })
        .is_none()
        {
            panic!(
                "a bare key says a modifier is needed; the window shows {:?}",
                named_elements(window)
            );
        }
        assert!(
            sent.borrow().is_empty(),
            "a bare key writes nothing: {:?}",
            sent.borrow()
        );

        assert!(press_button(window, &recorder), "record again");
        let (ctrl, alt, shift, key) = (VK_CONTROL, VK_MENU, VK_SHIFT, VIRTUAL_KEY(VK_F9.0));
        send_keys(
            window,
            &[
                (ctrl, true),
                (alt, true),
                (shift, true),
                (key, true),
                (key, false),
                (shift, false),
                (alt, false),
                (ctrl, false),
            ],
        );
        common::uia::wait_until(timeout, || (!sent.borrow().is_empty()).then_some(()))
            .expect("a valid chord becomes an edit");
        // The chord is committed once: further pumping brings no second edit.
        let _ = common::uia::wait_until(Duration::from_secs(2), || None::<()>);
        let sent = sent.borrow();
        assert_eq!(sent.len(), 1, "one edit for one chord: {sent:?}");
        assert!(
            matches!(&sent[0], PreferencesChange::SetShortcut { accelerator, .. }
                if accelerator.contains("F9")),
            "{:?}",
            sent[0]
        );
    }
}

mod application_page {
    use crate::common;
    use std::rc::Rc;
    use std::time::Duration;

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesModel};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_windows::{Win32RuntimeAdapter, platform};
    use windows::Win32::UI::Accessibility::{
        TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_TextControlTypeId,
    };

    #[test]
    #[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
    fn compact_test_notice_stacks_button_above_description() {
        let _live = crate::common::uia::live_window();
        let _restore = common::work_area::narrow_work_area();

        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        let snapshot = model.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Application));
        let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
            .expect("application window appears");
        let button_name = localizer.text("ui-label-test-notification");
        let (button, note, window_bounds) =
            common::uia::wait_until(Duration::from_secs(30), || {
                common::uia::with_uia(window, |automation, root| {
                    // SAFETY: all elements come from the live UIA tree under `root`, and
                    // `with_uia` keeps COM initialized until these reads return.
                    unsafe {
                        // The page is taller than the window: the note below the fold has
                        // no geometry until the reader scrolls to it.
                        common::uia::scroll_to_end(automation, root)?;
                        let all = root
                            .FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                        let mut button = None;
                        for index in 0..all.Length()? {
                            let element = all.GetElement(index)?;
                            if button.is_none()
                                && element.CurrentControlType()? == UIA_ButtonControlTypeId
                                && element.CurrentName()? == button_name
                            {
                                button = Some(element.CurrentBoundingRectangle()?);
                                continue;
                            }
                            if let Some(button) = button
                                && element.CurrentControlType()? == UIA_TextControlTypeId
                                && !element.CurrentIsOffscreen()?.as_bool()
                            {
                                let name = element.CurrentName()?.display().to_string();
                                if !name.is_empty() && name != button_name {
                                    let note = element.CurrentBoundingRectangle()?;
                                    let bounds = root.CurrentBoundingRectangle()?;
                                    if button.bottom <= note.top && note.right <= bounds.right {
                                        return Ok((button, note, bounds));
                                    }
                                }
                            }
                        }
                    }
                    Err(windows::core::Error::empty())
                })
            })
            .expect("test notification button and note expose geometry");
        assert!(
            button.bottom <= note.top,
            "compact test notification note follows button: {button:?}, {note:?}"
        );
        assert!(
            note.right <= window_bounds.right,
            "compact test notification note fits window width: {note:?}, {window_bounds:?}"
        );
    }

    #[test]
    #[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
    fn theme_selector_and_live_scheme_switch_work_on_application_page() {
        let _live = crate::common::uia::live_window();
        use tessera_ui::color_scheme::SchemeChoice;
        use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
        use tessera_ui_windows::WinUiProviderFactory;

        let facts = UiSessionFacts::new(Platform::Windows).with_scheme(SchemeChoice::Dark);
        let _handle = WinUiProviderFactory::SYSTEM
            .open(&facts)
            .expect("winui provider opens");

        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        let snapshot = model.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Application));
        let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
            .expect("application window appears");
        let theme_label = localizer.text("ui-label-theme");
        common::uia::wait_until(Duration::from_secs(30), || {
            common::uia::has_named_element(window, &theme_label).then_some(())
        })
        .expect("theme selector appears on Application page");

        tessera_ui::plugin::notify_scheme(SchemeChoice::Light);
        common::uia::wait_until(Duration::from_secs(10), || {
            common::uia::has_named_element(window, &theme_label).then_some(())
        })
        .expect("theme selector stays responsive after Light switch");

        tessera_ui::plugin::notify_scheme(SchemeChoice::System);
        common::uia::wait_until(Duration::from_secs(10), || {
            common::uia::has_named_element(window, &theme_label).then_some(())
        })
        .expect("theme selector stays responsive after System switch");
    }

    /// A real mouse click on the accent colour swatch, with the follow switch off, opens the
    /// `ColorPicker` in its flyout, and a real edit there reaches the settings as
    /// `SetAccentColor(#rrggbb)`.
    #[test]
    #[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
    fn a_real_click_on_the_accent_picker_sets_the_user_accent() {
        use std::cell::RefCell;
        use tessera_ui::preferences::PreferencesChange;
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
            KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
            MOUSEINPUT, SendInput, VIRTUAL_KEY,
        };
        use windows::Win32::UI::WindowsAndMessaging::{SetCursorPos, SetForegroundWindow};

        let _live = crate::common::uia::live_window();
        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        model.general.accent_follow = false;
        model.general.accent_color = "#336699".into();
        let snapshot = model.clone();
        let changes = Rc::new(RefCell::new(Vec::<PreferencesChange>::new()));
        let sink = changes.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(move |change| {
                sink.borrow_mut().push(change);
                Ok(())
            }),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Application));
        let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
            .expect("application window appears");
        let label = localizer.text("ui-label-accent-color");
        let bounds =
            common::uia::scroll_until(window, Duration::from_secs(30), |automation, root| {
                // SAFETY: the element comes from the live UIA tree under `root`, read while
                // `scroll_until` keeps COM initialized.
                unsafe {
                    common::uia::largest_live_button(automation, root, &label)?
                        .CurrentBoundingRectangle()
                }
            })
            .expect("the accent swatch is on screen and enabled");
        let mouse = |flags: MOUSE_EVENT_FLAGS| INPUT {
            r#type: INPUT_MOUSE,
            Anonymous: INPUT_0 {
                mi: MOUSEINPUT {
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let key = |vk: u16, flags: KEYBD_EVENT_FLAGS| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VIRTUAL_KEY(vk),
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let pause = || std::thread::sleep(Duration::from_millis(100));
        // A real click on the swatch opens the picker's flyout below it.
        // SAFETY: plain cursor move and fully initialized mouse events.
        unsafe {
            let _ = SetForegroundWindow(window);
            std::thread::sleep(Duration::from_millis(300));
            SetCursorPos(
                (bounds.left + bounds.right) / 2,
                (bounds.top + bounds.bottom) / 2,
            )
            .expect("cursor moves onto the swatch");
            std::thread::sleep(Duration::from_millis(300));
            for flags in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] {
                SendInput(&[mouse(flags)], std::mem::size_of::<INPUT>() as i32);
                pause();
            }
        }
        // The picker is laid out compactly here (no spectrum): a real click focuses the Red
        // field, a real key sequence replaces its value, and Return commits it. The flyout may
        // be its own popup window, so the field is looked up from the desktop root.
        let red = common::uia::wait_until(Duration::from_secs(10), || {
            common::uia::with_uia(window, |automation, _| {
                // SAFETY: plain queries over the live UIA tree.
                unsafe {
                    let root = automation.GetRootElement()?;
                    let name = common::uia::named_condition(automation, "Red")?;
                    let found = root.FindAll(
                        windows::Win32::UI::Accessibility::TreeScope_Descendants,
                        &name,
                    )?;
                    for index in 0..found.Length()? {
                        let element = found.GetElement(index)?;
                        // UIA_EditControlTypeId
                        if element.CurrentControlType()?.0 == 50004 {
                            return element.CurrentBoundingRectangle();
                        }
                    }
                    Err(windows::core::Error::empty())
                }
            })
        })
        .expect("the picker has its Red field");
        let x = (red.left + red.right) / 2;
        let y = (red.top + red.bottom) / 2;
        // SAFETY: plain cursor move and fully initialized mouse and key events.
        unsafe {
            let _ = SetForegroundWindow(window);
            std::thread::sleep(Duration::from_millis(300));
            SetCursorPos(x, y).expect("cursor moves onto the Red field");
            std::thread::sleep(Duration::from_millis(300));
            for flags in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP] {
                SendInput(&[mouse(flags)], std::mem::size_of::<INPUT>() as i32);
                pause();
            }
            let size = std::mem::size_of::<INPUT>() as i32;
            // Ctrl+A, then "200", then Return.
            SendInput(
                &[
                    key(0x11, KEYBD_EVENT_FLAGS(0)),
                    key(0x41, KEYBD_EVENT_FLAGS(0)),
                ],
                size,
            );
            SendInput(
                &[key(0x41, KEYEVENTF_KEYUP), key(0x11, KEYEVENTF_KEYUP)],
                size,
            );
            pause();
            for vk in [0x32u16, 0x30, 0x30, 0x0D] {
                SendInput(
                    &[key(vk, KEYBD_EVENT_FLAGS(0)), key(vk, KEYEVENTF_KEYUP)],
                    size,
                );
                pause();
            }
        }
        let picked = common::uia::wait_until(Duration::from_secs(10), || {
            common::uia::pump_messages();
            changes.borrow().iter().find_map(|change| match change {
                PreferencesChange::SetAccentColor(hex) => Some(hex.clone()),
                _ => None,
            })
        })
        .unwrap_or_else(|| {
            panic!(
                "the click at ({x},{y}) in {:?} reaches the settings as SetAccentColor; inside:\n{}",
                (bounds.left, bounds.top, bounds.right, bounds.bottom),
                common::uia::describe_within(window, bounds)
            )
        });
        assert!(
            tessera_ui::accent::parse_hex_rgb(&picked).is_some() && picked != "#336699",
            "the click picked a new colour, got {picked}"
        );
    }
}
mod generic_rows {
    use crate::common;
    use std::rc::Rc;
    use std::time::Duration;

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesModel};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_windows::{Win32RuntimeAdapter, platform};

    #[test]
    #[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
    fn generic_layout_rows_expose_native_toggle_and_text_values() {
        let _live = crate::common::uia::live_window();
        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        model.general.new_windows_to_main = false;
        model.layouts.window_resize_step = 17.0;
        let snapshot = model.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Layouts));
        let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
            .expect("the Layouts preferences window appears");

        let observed = common::uia::wait_until(Duration::from_secs(30), || {
            let toggle = common::uia::with_uia(window, |automation, root| {
                // SAFETY: the toggle pattern belongs to a live element under the window root.
                unsafe {
                    common::uia::named_toggle(
                        automation,
                        root,
                        &localizer.text("ui-label-new-windows-to-main"),
                    )?
                    .CurrentToggleState()
                }
            })?;
            let value = common::uia::named_number(
                window,
                &localizer.text("ui-label-window-resize-interval"),
                false,
            )?;
            if toggle == windows::Win32::UI::Accessibility::ToggleState_Off && value == 17.0 {
                Some((toggle, value))
            } else {
                None
            }
        })
        .expect("generic toggle and text-entry rows expose their native values");
        assert_eq!(
            observed.0,
            windows::Win32::UI::Accessibility::ToggleState_Off
        );
        assert_eq!(observed.1, 17.0);
    }

    /// A number drawn as a box alone keeps the unit drawn beside it for a reader: an element
    /// named by the row's title carries a UIA help text that starts with the unit.
    #[test]
    #[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
    fn a_box_only_number_keeps_its_unit_in_its_help_text() {
        let _live = crate::common::uia::live_window();
        let adapter = Win32RuntimeAdapter::new();
        let localizer = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&localizer);
        model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
        let snapshot = model.clone();
        adapter.configure_preferences(
            model,
            Rc::new(move || snapshot.clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_| Ok(())),
        );
        adapter.activate_action(&preferences_page_action(SectionId::Layouts));
        let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
            .expect("the Layouts preferences window appears");
        let title = localizer.text("ui-label-window-resize-interval");

        let help = common::uia::wait_until(Duration::from_secs(30), || {
            common::uia::with_uia(window, |automation, root| {
                // SAFETY: plain queries over the live UI Automation tree.
                unsafe {
                    let named = root.FindAll(
                        windows::Win32::UI::Accessibility::TreeScope_Descendants,
                        &common::uia::named_condition(automation, &title)?,
                    )?;
                    for index in 0..named.Length()? {
                        let help = named.GetElement(index)?.CurrentHelpText()?;
                        let help = String::from_utf16_lossy(&help);
                        if !help.is_empty() {
                            return Ok(help);
                        }
                    }
                    Err(windows::core::Error::empty())
                }
            })
        })
        .unwrap_or_default();
        assert!(
            help.starts_with('%'),
            "the resize step box is described by its unit: {help:?}"
        );
    }
}
