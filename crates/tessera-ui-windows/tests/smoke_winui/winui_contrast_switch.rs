// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows stay alive and usable while the contrast theme changes under them. Each test changes the
//! whole desktop: run through `scripts/contrast-supervisor.ps1`, which puts the setting back also
//! after a crash.

use std::rc::Rc;
use std::time::Duration;

use super::common::{
    self,
    uia::{bring_to_foreground, process_window, wait_until, with_uia},
};
use super::winui_contrast_theme::{
    APPEAR, colors_in, ground, is_dark, scheme, set_contrast, title_colors,
};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::{ActionBus as _, ColorScheme, PreferencesHost as _};
use tessera_ui_platform_windows::contrast_theme;
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::HWND;

/// The App SDK crashed at transition 3, 4 or 7 of the runs that crashed, and passed ten once.
const TRANSITIONS: usize = 40;

/// The caption buttons the App SDK draws over the title bar of the window.
const CAPTION_BUTTONS: &str = "AppWindow Custom Title Bar";

/// Only the supervisor puts the contrast setting back when the process of the test crashes.
fn supervised() {
    assert_eq!(
        std::env::var("TESSERA_CONTRAST_SUPERVISED").as_deref(),
        Ok("1"),
        "run through scripts/contrast-supervisor.ps1"
    );
    assert!(
        contrast_theme().is_none(),
        "the session starts without contrast"
    );
}

/// Turns contrast on and off, and asks `usable` after each change.
fn switch_contrast(mut usable: impl FnMut(bool)) {
    for transition in 0..TRANSITIONS {
        let on = transition % 2 == 0;
        eprintln!("contrast transition {} on={on}", transition + 1);
        set_contrast(on);
        if on && std::env::var_os("TESSERA_CONTRAST_CRASH_PROBE").is_some() {
            std::process::abort();
        }
        wait_until(APPEAR, || (contrast_theme().is_some() == on).then_some(()))
            .expect("Windows applies the contrast setting");
        usable(on);
    }
}

fn post_close(window: HWND) {
    // SAFETY: posts one message to a window of this process.
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(window),
            windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
            Default::default(),
            Default::default(),
        )
    }
    .expect("the window receives close");
}

/// The caption buttons can be read, on a ground that is dark when the window is.
fn caption_buttons_read(window: HWND, dark: Option<bool>) {
    let rgb = |color: u32| [color & 255, color >> 8 & 255, color >> 16 & 255].map(f64::from);
    let mut seen = None;
    let read = wait_until(APPEAR, || {
        let area = with_uia(window, |automation, root| {
            // SAFETY: plain query over the live UI Automation tree.
            unsafe {
                common::uia::named_element(automation, root, CAPTION_BUTTONS)?
                    .CurrentBoundingRectangle()
            }
        })?;
        let colors = colors_in(area);
        let under = ground(&colors)?;
        let ratio = colors
            .keys()
            .map(|ink| tessera_ui::wcag::contrast_ratio(rgb(*ink), rgb(under)))
            .fold(0.0_f64, f64::max);
        seen = Some((under, ratio));
        (ratio >= 4.5 && dark.is_none_or(|dark| is_dark(under) == dark)).then_some(())
    });
    assert!(
        read.is_some(),
        "caption buttons: dark={dark:?}, (ground, ratio)={seen:?}"
    );
}

fn preferences_survives(choice: tessera_ui::color_scheme::SchemeChoice) {
    use tessera_ui::color_scheme::SchemeChoice;
    use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
    supervised();
    let _live = common::uia::live_window();
    let _provider = tessera_ui_windows::WinUiProviderFactory::SYSTEM
        .open(&UiSessionFacts::new(Platform::Windows).with_scheme(choice))
        .expect("the WinUI provider starts");
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| {
            Err(tessera_ui::ChangeFailure::NotSaved {
                message: "The disk is full.".to_owned(),
                detail: String::new(),
            })
        }),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Application));
    let window = wait_until(APPEAR, process_window).expect("Preferences appears");
    bring_to_foreground(window);
    let switch = localizer.text("ui-header-tiling-switch");
    wait_until(APPEAR, || {
        common::uia::toggle_named_switch(window, &switch).then_some(())
    })
    .expect("the switch displays the save failure");
    wait_until(APPEAR, || title_colors(window, "The disk is full."))
        .expect("the save failure caption is visible");
    let dark = match choice {
        SchemeChoice::System => scheme() == ColorScheme::Dark,
        SchemeChoice::Light => false,
        SchemeChoice::Dark => true,
    };
    caption_buttons_read(window, Some(dark));
    switch_contrast(|on| {
        wait_until(APPEAR, || title_colors(window, "The disk is full."))
            .expect("Preferences remains usable");
        caption_buttons_read(window, (!on).then_some(dark));
    });
    post_close(window);
    wait_until(APPEAR, || process_window().is_none().then_some(())).expect("Preferences closes");
    adapter.activate_action(&preferences_page_action(SectionId::Application));
    let reopened = wait_until(APPEAR, process_window).expect("Preferences reopens");
    let title = SectionId::Application.title(&localizer);
    wait_until(APPEAR, || title_colors(reopened, &title)).expect("the reopened page is usable");
}

#[test]
#[ignore = "live desktop: run through scripts/contrast-supervisor.ps1"]
fn preferences_survives_contrast_switches_system() {
    preferences_survives(tessera_ui::color_scheme::SchemeChoice::System);
}

#[test]
#[ignore = "live desktop: run through scripts/contrast-supervisor.ps1"]
fn preferences_survives_contrast_switches_light() {
    preferences_survives(tessera_ui::color_scheme::SchemeChoice::Light);
}

#[test]
#[ignore = "live desktop: run through scripts/contrast-supervisor.ps1"]
fn preferences_survives_contrast_switches_dark() {
    preferences_survives(tessera_ui::color_scheme::SchemeChoice::Dark);
}

/// Each round closes the window a little later in the change, so the closes fall before, during
/// and after the notification of the new colours.
#[test]
#[ignore = "live desktop: run through scripts/contrast-supervisor.ps1"]
fn preferences_survives_a_contrast_switch_while_it_closes() {
    const STEP: Duration = Duration::from_millis(20);
    supervised();
    let _live = common::uia::live_window();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    let title = SectionId::Application.title(&localizer);
    let open = || {
        adapter.activate_action(&preferences_page_action(SectionId::Application));
        let window = wait_until(APPEAR, process_window).expect("Preferences opens");
        wait_until(APPEAR, || title_colors(window, &title)).expect("the page is usable");
        window
    };
    for round in 0..20_u32 {
        let on = round % 2 == 0;
        eprintln!("close round {} on={on}", round + 1);
        let window = open();
        let change = std::thread::spawn(move || set_contrast(on));
        std::thread::sleep(STEP * round);
        post_close(window);
        change.join().expect("the contrast setting changes");
        wait_until(APPEAR, || process_window().is_none().then_some(()))
            .expect("Preferences closes");
        wait_until(APPEAR, || (contrast_theme().is_some() == on).then_some(()))
            .expect("Windows applies the contrast setting");
    }
    open();
}

/// A window with nothing of Preferences in it.
struct Bare;

impl windows_reactor::Component for Bare {
    /// Whether the content extends into the title bar.
    type Input = bool;
    type Message = ();

    fn create(_: &bool, _: &windows_reactor::ComponentContext<Self>) -> Self {
        Self
    }

    fn view(
        &self,
        extended: &bool,
        context: &mut windows_reactor::ViewContext<Self>,
    ) -> windows_reactor::View {
        context.window_title("Contrast comparison");
        context.window_visuals(
            windows_reactor::WindowVisuals::new().theme(windows_reactor::WindowTheme::Light),
        );
        let text = windows_reactor::TextBlock::new().text("Contrast comparison text");
        if *extended {
            windows_reactor::StackPanel::new()
                .children((windows_reactor::TitleBar::new(), text))
                .into()
        } else {
            text.into()
        }
    }
}

fn bare_window_survives(key: &'static str, extended: bool) {
    supervised();
    let _live = common::uia::live_window();
    tessera_ui_platform_windows::shell::open_window(
        key,
        Box::new(move || Box::new(move |view| view.window::<Bare>(key, extended))),
    )
    .expect("the shell opens the window");
    let window = wait_until(APPEAR, process_window).expect("the window appears");
    switch_contrast(|_| {
        wait_until(APPEAR, || title_colors(window, "Contrast comparison text"))
            .expect("the window remains usable");
    });
}

#[test]
#[ignore = "live desktop: run through scripts/contrast-supervisor.ps1"]
fn a_plain_window_survives_contrast_switches() {
    bare_window_survives("contrast-plain", false);
}

#[test]
#[ignore = "live desktop: run through scripts/contrast-supervisor.ps1"]
fn an_extended_window_survives_contrast_switches() {
    bare_window_survives("contrast-extended", true);
}
