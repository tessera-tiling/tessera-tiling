// SPDX-License-Identifier: GPL-3.0-or-later
//! Win32 preferences preview for capture evidence: opens the real Preferences window on one
//! page with sample data (the windows, the rules, the margins), as the GTK and
//! AppKit previews do. The maintainers' Windows capture harness (`windows.ps1 -Preview`) drives it.
//!
//! The page is the first argument, or:
//! Env:
//!   TESSERA_PREVIEW_PAGE=areas|layouts|rules|appearance|shortcuts|mouse|application|about|pro
//!   TESSERA_PREVIEW_PRO_STATE=offer|licensed|invalid  licensed shows holder
//!     "Alex Exemplo"; invalid is the refused-key error state for the synthetic key
//!     TESSERA-INVALID-KEY on the pro page (default offer; no backend involved)
//!   TESSERA_PREVIEW_STATE=<name>      a state of the shared capture table; the regras-editor
//!     states press the Rules page's own controls to reach the rule editor, as the Qt preview
//!     does
//!   TESSERA_PREVIEW_SWITCH_TO=<page>,<page>  opens each page five seconds after the one before
//!   TESSERA_PREVIEW_TEXTS=<file>      writes once a second whether each text on screen is cut
//!   TESSERA_PREVIEW_CUT=<text>        gives that text half its width, for a check that needs a cut one
//!
//! The preview accepts every edit and keeps the window up until the process is stopped.

#[cfg(windows)]
pub(crate) mod imp {
    use std::rc::Rc;
    use std::time::Duration;

    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_settings::Settings;
    use tessera_ui::Platform;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{
        AboutPaneModel, ClickPickOutcome, DiagnosticSummary, Margins, OpenWindowRow, OpenWindows,
        PickStartError, SessionKind, WindowManagerId, WindowPicker, WindowPlacement,
        WorkspaceLayoutRow,
    };
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::{ActionBus, AppLifecycle, Design, PreferencesHost, PreferencesModel, Timers};
    use tessera_ui_windows::Win32RuntimeAdapter;

    fn page(name: &str) -> SectionId {
        match name {
            "application" | "aplicativo" => SectionId::Application,
            "areas" | "session" => SectionId::Session,
            "layouts" => SectionId::Layouts,
            "rules" | "regras" => SectionId::Rules,
            "spacing" | "aparencia" => SectionId::Spacing,
            "shortcuts" | "atalhos" => SectionId::Shortcuts,
            "mouse" => SectionId::Mouse,
            other => SectionId::from_id(other).unwrap_or_else(|| panic!("unknown page {other}")),
        }
    }

    /// The reference captures are English: the fixture's own names follow `TESSERA_LANG`.
    fn tr(lang: &str, pt: &str) -> String {
        let en = lang.starts_with("en");
        match (en, pt) {
            (true, "Documentação do projeto") => "Project documentation",
            (true, "tessera — desenvolvimento") => "tessera — development",
            (true, "Preferências — desenho") => "Preferences — design",
            (true, "Calculadora") => "Calculator",
            (true, "Arquivos") => "Files",
            (true, "Caixa de entrada") => "Inbox",
            _ => pt,
        }
        .to_owned()
    }

    fn sample_windows(lang: &str) -> Vec<OpenWindowRow> {
        let row = |app: &str, name: &str, title: &str, window: u64, area: u32, floating: bool| {
            OpenWindowRow {
                identity: tessera_core::model::ApplicationIdentity::from_wm_class(app),
                app_name: Some(tr(lang, name).to_owned()),
                size: None,
                app: app.to_owned(),
                instance: app.to_lowercase(),
                title: Some(tr(lang, title).to_owned()),
                placement: Some(WindowPlacement {
                    output: Some(1),
                    state: if floating {
                        tessera_ui::preferences::PlacementState::Floating
                    } else {
                        tessera_ui::preferences::PlacementState::Tiled
                    },
                    scratchpad: title == "Calculadora",
                    sticky: title == "Downloads",
                    zoomed: title == "Caixa de entrada",
                    ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
                }),
                workspace: Some(area),
            }
        };
        vec![
            // The window the tester opens on (the first): it matches an exception,
            // so the verdict shows the winning rule and its Edit button.
            row(
                "CalculatorApp.exe",
                "Calculadora",
                "Calculadora",
                4,
                0,
                true,
            ),
            row("firefox.exe", "Firefox", "Caixa de entrada", 7, 2, false),
            row(
                "firefox.exe",
                "Firefox",
                "Documentação do projeto",
                1,
                0,
                false,
            ),
            row(
                "WindowsTerminal.exe",
                "Terminal",
                "tessera — desenvolvimento",
                2,
                0,
                false,
            ),
            row(
                "notepad.exe",
                "Editor",
                "Preferências — desenho",
                3,
                0,
                false,
            ),
            row(
                "notepad.exe",
                "Editor",
                "tessera-ui — navigation.rs",
                5,
                1,
                false,
            ),
            // Named by the system, placed by no one: the rule of the tester that names it by title.
            OpenWindowRow {
                identity: tessera_core::model::ApplicationIdentity::from_wm_class("gimp.exe"),
                app_name: Some("Gimp".to_owned()),
                size: None,
                app: "gimp.exe".to_owned(),
                instance: "gimp".to_owned(),
                title: Some(
                    if lang.starts_with("en") {
                        "Toolbox"
                    } else {
                        "Caixa de ferramentas"
                    }
                    .to_owned(),
                ),
                placement: None,
                workspace: None,
            },
            row("explorer.exe", "Arquivos", "Downloads", 6, 1, false),
            // The vertical monitor holds two arranged windows.
            on_output(
                row("WindowsTerminal.exe", "Terminal", "logs", 8, 0, false),
                2,
            ),
            on_output(row("notepad.exe", "Editor", "notas.txt", 9, 0, false), 2),
        ]
    }

    fn on_output(mut row: OpenWindowRow, output: u32) -> OpenWindowRow {
        if let Some(placement) = row.placement.as_mut() {
            placement.output = Some(output);
        }
        row
    }

    /// The pick by click of the preview: the first open window answers at once, as the Qt
    /// preview's picker does.
    struct PreviewPicker(OpenWindowRow);

    impl WindowPicker for PreviewPicker {
        fn begin(&self, done: Box<dyn FnOnce(ClickPickOutcome)>) -> Result<(), PickStartError> {
            done(ClickPickOutcome::Picked(Box::new(self.0.clone())));
            Ok(())
        }

        fn cancel(&self) {}
    }

    /// Presses the open page to the state `which` through UI Automation, as the
    /// `winui_rule_dialog_focus` test presses the same buttons: a worker thread finds this
    /// process's window, invokes its named controls and waits for the sheet of the state. A step
    /// that finds no control ends the process, so the gate never dumps a state it did not
    /// reach. The driver builds its localizer from `lang` on its own thread.
    fn drive_to(which: &'static str, lang: String) {
        std::thread::spawn(move || {
            if let Err(error) = reach(which, &lang) {
                eprintln!("TESSERA_PREVIEW_STATE {which} was not reached: {error}");
                std::process::exit(1);
            }
        });
    }

    /// The open window of this process, the preview's own page: the shell's own windows (the
    /// tray icon host, the menu host, the message window) never hold it. The live-window
    /// tests find it the same way, without their work-area healing, which the parity gate
    /// owns while a capture runs.
    fn preview_window() -> Option<windows::Win32::Foundation::HWND> {
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::System::Threading::GetCurrentProcessId;
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GW_OWNER, GetClassNameW, GetWindow, GetWindowThreadProcessId,
            InternalGetWindowText, IsWindowVisible,
        };
        use windows::core::BOOL;

        unsafe extern "system" fn collect(hwnd: HWND, param: LPARAM) -> BOOL {
            // SAFETY: `param` is the `Option<HWND>` below, alive for the synchronous call.
            let found = unsafe { &mut *(param.0 as *mut Option<HWND>) };
            // SAFETY: plain queries about `hwnd`, the window being enumerated.
            let ours = unsafe {
                let mut process = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&raw mut process));
                let (mut class, mut title) = ([0u16; 64], [0u16; 32]);
                let class_len = GetClassNameW(hwnd, &mut class).max(0) as usize;
                // Read without a message: another thread of this process may not be pumping.
                let title_len = InternalGetWindowText(hwnd, &mut title).max(0) as usize;
                let internal = ["windows-notifyicon", "TransientMenuHost"]
                    .contains(&String::from_utf16_lossy(&title[..title_len]).as_str())
                    || String::from_utf16_lossy(&class[..class_len]) == "TesseraRuntime";
                process == GetCurrentProcessId()
                    && !internal
                    && GetWindow(hwnd, GW_OWNER).is_err()
                    && IsWindowVisible(hwnd).as_bool()
            };
            if ours {
                *found = Some(hwnd);
                BOOL(0)
            } else {
                BOOL(1)
            }
        }

        let mut found = None;
        // SAFETY: `collect` only touches the `Option` behind the parameter.
        let _ = unsafe { EnumWindows(Some(collect), LPARAM((&raw mut found) as isize)) };
        found
    }

    /// The UI Automation root of the preview's window, read from an apartment this thread
    /// initializes: the window lives on the runtime's thread, as for every out-of-process
    /// reader.
    fn uia_root(
        window: windows::Win32::Foundation::HWND,
    ) -> windows::core::Result<(
        windows::Win32::UI::Accessibility::IUIAutomation,
        windows::Win32::UI::Accessibility::IUIAutomationElement,
    )> {
        use windows::Win32::System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        };
        use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
        // SAFETY: plain apartment initialization of this fresh thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let root = automation.ElementFromHandle(window)?;
            Ok((automation, root))
        }
    }

    /// The condition that matches an element by its exact accessible name, as the shared
    /// test helper builds it.
    fn named_condition(
        automation: &windows::Win32::UI::Accessibility::IUIAutomation,
        name: &str,
    ) -> windows::core::Result<windows::Win32::UI::Accessibility::IUIAutomationCondition> {
        use windows::Win32::System::Variant::{VARIANT, VT_BSTR};
        use windows::Win32::UI::Accessibility::{PropertyConditionFlags_None, UIA_NamePropertyId};
        let mut value = VARIANT::default();
        // SAFETY: the zeroed variant is empty; its union is set to the BSTR it owns, as
        // VT_BSTR, and the condition is built over a live automation object.
        unsafe {
            let fields = &mut *value.Anonymous.Anonymous;
            fields.vt = VT_BSTR;
            fields.Anonymous.bstrVal = std::mem::ManuallyDrop::new(windows::core::BSTR::from(name));
            automation.CreatePropertyConditionEx(
                UIA_NamePropertyId,
                &value,
                PropertyConditionFlags_None,
            )
        }
    }

    /// Presses the button exactly named `name` through its invoke pattern, as the shared
    /// test helper does.
    fn invoke_named(
        automation: &windows::Win32::UI::Accessibility::IUIAutomation,
        root: &windows::Win32::UI::Accessibility::IUIAutomationElement,
        name: &str,
    ) -> windows::core::Result<()> {
        use windows::Win32::UI::Accessibility::{
            IUIAutomationInvokePattern, TreeScope_Descendants, UIA_InvokePatternId,
        };
        use windows::core::Interface;
        // SAFETY: the pattern acts on the live button of the preview's window.
        unsafe {
            let condition = named_condition(automation, name)?;
            root.FindFirst(TreeScope_Descendants, &condition)?
                .GetCurrentPattern(UIA_InvokePatternId)?
                .cast::<IUIAutomationInvokePattern>()?
                .Invoke()?;
        }
        Ok(())
    }

    /// The failure code of a UI Automation call, for timeout diagnostics: a bare "no control"
    /// never says whether the tree was unreachable or the name just absent.
    fn hresult(error: &windows::core::Error) -> String {
        format!("HRESULT 0x{:08X}", error.code().0 as u32)
    }

    /// The text the edit field exactly named `name` currently exposes, if it exposes one.
    /// The name alone never identifies the field: the sidebar row and the group title
    /// share it, so every same-named element is walked and only the edit one is read,
    /// as the `winui_rule_dialog_focus` test reads it.
    fn field_value(
        automation: &windows::Win32::UI::Accessibility::IUIAutomation,
        root: &windows::Win32::UI::Accessibility::IUIAutomationElement,
        name: &str,
    ) -> Option<String> {
        use windows::Win32::UI::Accessibility::{
            IUIAutomationValuePattern, TreeScope_Descendants, UIA_EditControlTypeId,
            UIA_ValuePatternId,
        };
        use windows::core::Interface;
        // SAFETY: plain reads over the live tree of the preview's window.
        unsafe {
            let all = root
                .FindAll(
                    TreeScope_Descendants,
                    &automation.CreateTrueCondition().ok()?,
                )
                .ok()?;
            for index in 0..all.Length().ok()? {
                let element = all.GetElement(index).ok()?;
                if element.CurrentName().ok()? != name
                    || element.CurrentControlType().ok()? != UIA_EditControlTypeId
                {
                    continue;
                }
                let value = element
                    .GetCurrentPattern(UIA_ValuePatternId)
                    .ok()?
                    .cast::<IUIAutomationValuePattern>()
                    .ok()?
                    .CurrentValue()
                    .ok()?;
                return Some(String::from_utf16_lossy(&value));
            }
            None
        }
    }

    /// Polls `probe` until it answers or `timeout` passes, one UI Automation round trip at a
    /// time: the window opens and settles on the runtime's thread, not on this one.
    fn wait_until<T>(timeout: Duration, mut probe: impl FnMut() -> Option<T>) -> Option<T> {
        let end = std::time::Instant::now() + timeout;
        loop {
            if let found @ Some(_) = probe() {
                return found;
            }
            if std::time::Instant::now() >= end {
                return None;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    /// Presses the open page to `which` and waits for the sheet it shows: `lang` is the
    /// preview's locale, so the driver presses the same labels the reader hears.
    fn reach(which: &'static str, lang: &str) -> Result<(), String> {
        use tessera_ui::preferences::capture::{Needle, Shot, Step, Text};

        let localizer = Localizer::with_locale(lang);
        let window = wait_until(Duration::from_secs(15), preview_window)
            .ok_or_else(|| "no window of this process".to_owned())?;
        let (automation, root) =
            uia_root(window).map_err(|error| format!("UI Automation failed: {error:?}"))?;
        let press = |name: &str| -> Result<(), String> {
            if wait_until(Duration::from_secs(10), || {
                invoke_named(&automation, &root, name).ok()
            })
            .is_some()
            {
                return Ok(());
            }
            let detail = invoke_named(&automation, &root, name).unwrap_err();
            Err(format!(
                "no control named {name} on window {window:?}: {}",
                hresult(&detail)
            ))
        };
        let press_nth = |needle: &Needle, nth: usize| -> Result<(), String> {
            use windows::Win32::UI::Accessibility::{
                IUIAutomationInvokePattern, TreeScope_Descendants, UIA_InvokePatternId,
            };
            use windows::core::Interface;
            let attempt = || -> windows::core::Result<()> {
                // SAFETY: plain reads and one invoke over the live tree of the preview's window.
                unsafe {
                    let all =
                        root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
                    let mut seen = 0;
                    for index in 0..all.Length()? {
                        let element = all.GetElement(index)?;
                        let name = String::from_utf16_lossy(&element.CurrentName()?);
                        if !needle.matches(&name, false) || element.CurrentIsOffscreen()?.as_bool()
                        {
                            continue;
                        }
                        if seen == nth {
                            element
                                .GetCurrentPattern(UIA_InvokePatternId)?
                                .cast::<IUIAutomationInvokePattern>()?
                                .Invoke()?;
                            return Ok(());
                        }
                        seen += 1;
                    }
                    Err(windows::core::Error::from(
                        windows::Win32::Foundation::E_FAIL,
                    ))
                }
            };
            if wait_until(Duration::from_secs(10), || attempt().ok()).is_some() {
                return Ok(());
            }
            let detail = attempt().unwrap_err();
            Err(format!(
                "no matching rule control (#{nth}) on window {window:?}: {}",
                hresult(&detail)
            ))
        };
        let dialog = |title: &str| -> Result<(), String> {
            let attempt = || {
                // SAFETY: a plain read over the live tree of the preview's window.
                unsafe {
                    named_condition(&automation, title).and_then(|condition| {
                        root.FindFirst(
                            windows::Win32::UI::Accessibility::TreeScope_Descendants,
                            &condition,
                        )
                        .map(|_| ())
                    })
                }
            };
            if wait_until(Duration::from_secs(10), || attempt().ok()).is_some() {
                return Ok(());
            }
            let detail = attempt().unwrap_err();
            Err(format!(
                "no dialog titled {title} on window {window:?}: {}",
                hresult(&detail)
            ))
        };
        match which {
            "regras-editor-regra-nova" => {
                press(&localizer.text("ui-rules-new"))?;
                dialog(&localizer.text("ui-rules-dialog-new"))?;
            }
            "regras-editor-editar-regra" => {
                press_nth(
                    &Text::Named("ui-rules-edit-for", &["app"]).needle(&localizer),
                    0,
                )?;
                dialog(&localizer.text("ui-rules-edit"))?;
            }
            "regras-editor-escolher-janela-com-clique" => {
                press(&localizer.text("ui-rules-new"))?;
                dialog(&localizer.text("ui-rules-dialog-new"))?;
                press(&localizer.text("ui-button-pick-by-click"))?;
                // The preview's picker answers at once; the filled application field proves
                // the pick landed, without a fixed sleep.
                let field = localizer.text("ui-label-assignment-id");
                wait_until(Duration::from_secs(10), || {
                    field_value(&automation, &root, &field).filter(|value| !value.is_empty())
                })
                .ok_or_else(|| {
                    format!("the pick by click left {field} of window {window:?} empty")
                })?;
            }
            "regras-editor-regra-escrita-a-mao" => {
                press_nth(
                    &Text::Named("ui-rules-edit-for", &["app"]).needle(&localizer),
                    1,
                )?;
                dialog(&localizer.text("ui-rules-edit"))?;
            }
            _ => {
                use windows::Win32::UI::Accessibility::{
                    IUIAutomationExpandCollapsePattern, IUIAutomationSelectionItemPattern,
                    IUIAutomationTogglePattern, IUIAutomationValuePattern, TreeScope_Descendants,
                    UIA_ComboBoxControlTypeId, UIA_ExpandCollapsePatternId,
                    UIA_ListItemControlTypeId, UIA_SelectionItemPatternId, UIA_TogglePatternId,
                    UIA_ValuePatternId,
                };
                use windows::core::Interface;
                let state = tessera_ui::preferences::capture::find(which)
                    .ok_or_else(|| format!("unknown TESSERA_PREVIEW_STATE {which}"))?;
                let find_uia = |needle: &Needle,
                                nth: usize,
                                loose: bool,
                                filter: &dyn Fn(
                    windows::Win32::UI::Accessibility::UIA_CONTROLTYPE_ID,
                ) -> bool|
                 -> Option<
                    windows::Win32::UI::Accessibility::IUIAutomationElement,
                > {
                    // SAFETY: plain read over the live tree of the preview's window.
                    unsafe {
                        let all = root
                            .FindAll(
                                TreeScope_Descendants,
                                &automation.CreateTrueCondition().ok()?,
                            )
                            .ok()?;
                        let mut seen = 0;
                        for index in 0..all.Length().ok()? {
                            let element = all.GetElement(index).ok()?;
                            let kind = element.CurrentControlType().ok()?;
                            if !filter(kind) || element.CurrentIsOffscreen().ok()?.as_bool() {
                                continue;
                            }
                            let name = String::from_utf16_lossy(&element.CurrentName().ok()?);
                            if !needle.matches(&name, loose) {
                                continue;
                            }
                            if seen == nth {
                                return Some(element);
                            }
                            seen += 1;
                        }
                        None
                    }
                };
                for step in state.steps {
                    match step {
                        Step::Press(text, nth) | Step::Keyboard(text, nth) => {
                            press_nth(&text.needle(&localizer), *nth)?;
                        }
                        Step::Flip(text, nth) => {
                            let needle = text.needle(&localizer);
                            let element = wait_until(Duration::from_secs(10), || {
                                find_uia(&needle, *nth, false, &|_| true)
                                    .or_else(|| find_uia(&needle, *nth, true, &|_| true))
                            })
                            .ok_or_else(|| format!("no switch {needle:?} (#{nth})"))?;
                            // SAFETY: live UIA toggle action on the matched switch.
                            unsafe {
                                element
                                    .GetCurrentPattern(UIA_TogglePatternId)
                                    .map_err(|e| hresult(&e))?
                                    .cast::<IUIAutomationTogglePattern>()
                                    .map_err(|e| hresult(&e))?
                                    .Toggle()
                                    .map_err(|e| hresult(&e))?;
                            }
                        }
                        Step::Choose(text, index) => {
                            let needle = text.needle(&localizer);
                            let combo = wait_until(Duration::from_secs(10), || {
                                find_uia(&needle, 0, false, &|t| t == UIA_ComboBoxControlTypeId)
                                    .or_else(|| {
                                        find_uia(&needle, 0, true, &|t| {
                                            t == UIA_ComboBoxControlTypeId
                                        })
                                    })
                            })
                            .ok_or_else(|| format!("no choice {needle:?}"))?;
                            let target_index =
                                usize::try_from(*index).map_err(|e| e.to_string())?;
                            // SAFETY: live UIA expand and selection action on the combo box.
                            unsafe {
                                let expand = combo
                                    .GetCurrentPattern(UIA_ExpandCollapsePatternId)
                                    .map_err(|e| hresult(&e))?
                                    .cast::<IUIAutomationExpandCollapsePattern>()
                                    .map_err(|e| hresult(&e))?;
                                expand.Expand().map_err(|e| hresult(&e))?;
                                let item = wait_until(Duration::from_secs(5), || {
                                    let items = root
                                        .FindAll(
                                            TreeScope_Descendants,
                                            &automation.CreateTrueCondition().ok()?,
                                        )
                                        .ok()?;
                                    let mut seen = 0;
                                    for i in 0..items.Length().ok()? {
                                        let el = items.GetElement(i).ok()?;
                                        if el.CurrentControlType().ok()?
                                            == UIA_ListItemControlTypeId
                                            && !el.CurrentIsOffscreen().ok()?.as_bool()
                                        {
                                            if seen == target_index {
                                                return Some(el);
                                            }
                                            seen += 1;
                                        }
                                    }
                                    None
                                })
                                .ok_or_else(|| {
                                    format!("no option #{target_index} in {needle:?}")
                                })?;
                                item.GetCurrentPattern(UIA_SelectionItemPatternId)
                                    .map_err(|e| hresult(&e))?
                                    .cast::<IUIAutomationSelectionItemPattern>()
                                    .map_err(|e| hresult(&e))?
                                    .Select()
                                    .map_err(|e| hresult(&e))?;
                            }
                        }
                        Step::Segment(text) => {
                            let needle = text.needle(&localizer);
                            let element = wait_until(Duration::from_secs(10), || {
                                find_uia(&needle, 0, true, &|_| true)
                            })
                            .ok_or_else(|| format!("no segment {needle:?}"))?;
                            // SAFETY: live UIA selection or invoke on the matched segment control.
                            unsafe {
                                if let Ok(pattern) =
                                    element.GetCurrentPattern(UIA_SelectionItemPatternId)
                                {
                                    pattern
                                        .cast::<IUIAutomationSelectionItemPattern>()
                                        .map_err(|e| hresult(&e))?
                                        .Select()
                                        .map_err(|e| hresult(&e))?;
                                } else {
                                    press_nth(&needle, 0)?;
                                }
                            }
                        }
                        Step::Type(text, typed) => {
                            let needle = text.needle(&localizer);
                            let field = wait_until(Duration::from_secs(10), || {
                                find_uia(&needle, 0, false, &|t| t == windows::Win32::UI::Accessibility::UIA_EditControlTypeId)
                                    .or_else(|| find_uia(&needle, 0, true, &|t| t == windows::Win32::UI::Accessibility::UIA_EditControlTypeId))
                            })
                            .ok_or_else(|| format!("no field {needle:?}"))?;
                            let value = windows::core::BSTR::from(*typed);
                            // SAFETY: live UIA value assignment on the matched edit field.
                            unsafe {
                                field
                                    .GetCurrentPattern(UIA_ValuePatternId)
                                    .map_err(|e| hresult(&e))?
                                    .cast::<IUIAutomationValuePattern>()
                                    .map_err(|e| hresult(&e))?
                                    .SetValue(&value)
                                    .map_err(|e| hresult(&e))?;
                            }
                        }
                        Step::Wait(ms) => std::thread::sleep(Duration::from_millis(*ms)),
                    }
                }
                if let Shot::Sheet(title) = state.shot {
                    dialog(&localizer.text(title))?;
                }
            }
        }
        Ok(())
    }

    /// Writes a line for each text on screen, once a second: 1 when it is cut and 0 when it is not, its
    /// width, the width that its words need, and the text. UI Automation can call a text whole that
    /// ends in an ellipsis.
    fn keep_texts(
        adapter: &Rc<Win32RuntimeAdapter>,
        path: std::path::PathBuf,
        mut cut: Option<String>,
    ) {
        use windows_reactor::test::inspection;
        if cut.as_deref().is_some_and(inspection::halve) {
            cut = None;
        } else {
            let mut lines = String::new();
            for shown in inspection::texts() {
                let text = shown.text.replace(['|', '\r', '\n'], " ");
                let cut = u8::from(shown.cut);
                lines += &format!("{cut}|{:.1}|{:.1}|{text}\n", shown.width, shown.need);
            }
            // The reader can hold the file open: the next second writes it again.
            let fresh = path.with_extension("new");
            let _ = std::fs::write(&fresh, lines).and_then(|()| std::fs::rename(&fresh, &path));
        }
        let later = Rc::clone(adapter);
        adapter.once_after(
            Duration::from_secs(1),
            Box::new(move || keep_texts(&later, path, cut)),
        );
    }

    /// Opens the window with the sections of `extension`, in the state it leaves.
    pub fn main(
        tessera_ui_test_support::test_support::extension::PreviewExtension {
            sections,
            reference,
        }: tessera_ui_test_support::test_support::extension::PreviewExtension,
    ) {
        let requested = std::env::args()
            .nth(1)
            .or_else(|| std::env::var("TESSERA_PREVIEW_PAGE").ok())
            .unwrap_or_else(|| "areas".into());
        let page = page(&requested);
        let lang = std::env::var("TESSERA_LANG").unwrap_or_else(|_| "pt-BR".to_owned());

        let localizer = Localizer::with_locale(&lang);
        let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
        tessera_ui::preferences::preview_monitors(&mut model);
        model.about = AboutPaneModel {
            ui_provider: "Win32".to_owned(),
            toolkit_version: String::new(),
            session: SessionKind::Windows { major: 11 },
            window_manager: WindowManagerId::Named("DWM".to_owned()),
            language: tessera_i18n::language_name(&lang),
        };
        tessera_ui::preferences::capture::reference(&mut model);

        // A state of the shared capture table that drives no control: its facts and its page,
        // as the Qt preview applies them before the window opens.
        let state = match std::env::var("TESSERA_PREVIEW_STATE") {
            Err(_) => None,
            // The capture clears the variable for resting runs; an empty value left by
            // other means is the resting look, not an unknown state.
            Ok(name) if name.is_empty() => None,
            Ok(name) => Some(
                tessera_ui::preferences::capture::find(&name)
                    .unwrap_or_else(|| panic!("unknown TESSERA_PREVIEW_STATE {name}")),
            ),
        };
        if let Some(state) = state {
            (state.prepare)(&mut model);
        }
        let page = state.map_or(page, |state| state.page);

        if std::env::var("TESSERA_PREVIEW_PRO_STATE").as_deref() == Ok("licensed") {
            model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
                .into_iter()
                .collect();
        }
        reference(&mut model);
        model.drawn = DrawnValues::for_design(Design::Windows);
        model.layouts.active_cycle = vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Column,
            LayoutId::Maximized,
        ];
        model.mouse.mouse_swaps_windows = true;
        model.mouse.mouse_resizes_windows = true;
        model.floating.add_application("CalculatorApp.exe");
        model.floating.add_application("gimp.exe");
        let toolbox = if lang.starts_with("en") {
            "^Toolbox"
        } else {
            "^Caixa de ferramentas"
        };
        let _ = model.floating.set_rule_titles(1, vec![toolbox.to_owned()]);
        model.workspace_layout_rows = vec![
            WorkspaceLayoutRow {
                workspace: 0,
                name: "Work".to_owned(),
                layout: LayoutId::Tall,
            },
            WorkspaceLayoutRow {
                workspace: 1,
                name: "Development".to_owned(),
                layout: LayoutId::Wide,
            },
            WorkspaceLayoutRow {
                workspace: 2,
                name: "Personal".to_owned(),
                layout: LayoutId::Column,
            },
        ];
        // State: the margins on, the autostart on, the HUD notices and the
        // environment the About page names.
        model.general.window_margins = true;
        model.general.window_margin_size = 10;
        model.general.screen_padding = Margins {
            top: 12,
            right: 12,
            bottom: 12,
            left: 12,
        };
        model.general.notification_style = tessera_settings::NotificationStyle::Hud;
        model.general.language = None;
        // The rows the Windows session cannot back, with the reasons the application gives.
        tessera_ui_test_support::test_support::platform_session::apply_platform_session(
            &mut model,
            &localizer,
            Platform::Windows,
        );
        model.application.autostart = tessera_ui::autostart::AutostartState::Enabled;
        model.shortcuts.registration = tessera_ui::ShortcutRegistration::Registered;
        model.debug.diagnostic_summary = Some(DiagnosticSummary {
            outputs: model.outputs.clone(),
            window_count: 9,
            managed_window_count: 9,
            ..tessera_ui_test_support::adapters::quiet_summary()
        });

        let adapter = Rc::new(Win32RuntimeAdapter::new());
        adapter.set_sections(sections);
        let taken = model.clone();
        let preview_lang = lang.clone();
        // Every state offers the click picker, as the GTK and AppKit previews do: the
        // new-rule dialog shows its "Click a window" button only then, which the gate
        // requires for the regras-editor-regra-nova cell.
        let mut seeded = sample_windows(&preview_lang);
        if !taken.debug.window_manager_reachable() {
            for row in &mut seeded {
                row.placement = None;
            }
        }
        let windows = Rc::new(std::cell::RefCell::new(seeded));
        let moved = Rc::clone(&windows);
        let click_picker = Some(Rc::new(PreviewPicker(
            windows
                .borrow()
                .iter()
                .next()
                .cloned()
                .expect("a sample window"),
        )) as Rc<dyn WindowPicker>);
        adapter.configure_preferences(
            model,
            Rc::new(move || taken.clone()),
            Rc::new(move || OpenWindows::Listed(windows.borrow().clone())),
            click_picker,
            Rc::new(move |change| {
                match &change {
                    tessera_ui::PreferencesChange::MoveWindowToArea { window, area } => {
                        for row in moved.borrow_mut().iter_mut() {
                            if let Some(placement) = row.placement.as_mut()
                                && placement.window == *window
                            {
                                placement.workspace = *area;
                                row.workspace = Some(*area);
                            }
                        }
                    }
                    tessera_ui::PreferencesChange::MoveWindowToMonitor { window, output } => {
                        for row in moved.borrow_mut().iter_mut() {
                            if let Some(placement) = row.placement.as_mut()
                                && placement.window == *window
                            {
                                placement.output = Some(*output);
                            }
                        }
                    }
                    _ => {}
                }
                Ok(())
            }),
        );
        adapter.activate_action(
            &state.map_or_else(|| preferences_page_action(page), |state| state.action()),
        );
        if let Some(state) = state.filter(|state| !state.steps.is_empty()) {
            drive_to(state.name, lang);
        }
        for (at, target) in std::env::var("TESSERA_PREVIEW_SWITCH_TO")
            .iter()
            .flat_map(|pages| pages.split(','))
            .enumerate()
        {
            let action = preferences_page_action(self::page(target));
            let later = Rc::clone(&adapter);
            adapter.once_after(
                Duration::from_secs(5 * (at as u64 + 1)),
                Box::new(move || later.activate_action(&action)),
            );
        }
        if let Some(path) = std::env::var_os("TESSERA_PREVIEW_TEXTS") {
            let cut = std::env::var("TESSERA_PREVIEW_CUT").ok();
            keep_texts(&adapter, path.into(), cut.filter(|text| !text.is_empty()));
        }
        adapter.run(&[]);
    }
}

#[cfg(windows)]
fn main() {
    tessera_ui_test_support::first_frame::print();
    // The fake extension stands in for any extension: its section joins the core ones.
    imp::main(tessera_ui_test_support::test_support::extension::PreviewExtension::fake());
}

#[cfg(not(windows))]
fn main() {}
