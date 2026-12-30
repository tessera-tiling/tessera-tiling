// SPDX-License-Identifier: GPL-3.0-or-later
//! An open Preferences window takes the colours of a contrast theme that the person turns on, and
//! gives them back when it is turned off. The theme changes the whole desktop, so this needs a
//! Windows desktop session of its own; run with `--ignored` on `vm-win`.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use super::common::{
    self,
    uia::{bring_to_foreground, largest_live_named, process_window, wait_until, with_uia},
};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, HudSurface, spoken_text};
use tessera_ui::panel::Panel;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ActionBus, ColorScheme, EnvironmentAppearance as _, HudHost, PreferencesHost};
use tessera_ui_platform_windows::{
    ErrorLog, Win32HudSurface, WindowsEnvironmentAppearance, contrast_theme,
};
use tessera_ui_windows::{Win32RuntimeAdapter, WinUiRuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetPixel,
    ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW, HIGHCONTRASTW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowRect, SPI_GETHIGHCONTRAST, SPI_SETHIGHCONTRAST, SPIF_SENDCHANGE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::PCWSTR;

/// Windows draws the whole desktop again for a contrast theme.
const APPEAR: Duration = Duration::from_secs(60);

/// Turns the contrast theme on or off, as the shortcut of Windows does.
fn set_contrast(on: bool) {
    let mut setting = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: both calls get a live `HIGHCONTRASTW` with its size set; the name of the scheme that
    // the first one gives stays valid for the second.
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            setting.cbSize,
            Some((&raw mut setting).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .expect("the contrast setting can be read");
        let flags = setting.dwFlags.0 & !HCF_HIGHCONTRASTON.0;
        setting.dwFlags = HIGHCONTRASTW_FLAGS(flags | if on { HCF_HIGHCONTRASTON.0 } else { 0 });
        SystemParametersInfoW(
            SPI_SETHIGHCONTRAST,
            setting.cbSize,
            Some((&raw mut setting).cast()),
            SPIF_SENDCHANGE,
        )
        .expect("the contrast setting can be written");
    }
}

/// Turns the contrast theme off also when the test fails.
struct ContrastOff;

impl Drop for ContrastOff {
    fn drop(&mut self) {
        if contrast_theme().is_some() {
            set_contrast(false);
        }
    }
}

/// How often each colour stands in the title of the page, as the screen shows it.
fn title_colors(window: HWND, title: &str) -> Option<HashMap<u32, usize>> {
    with_uia(window, |automation, root| {
        // SAFETY: plain query over the live UI Automation tree.
        unsafe { largest_live_named(automation, root, title)?.CurrentBoundingRectangle() }
    })
    .map(colors_in)
}

/// The colours of the first 200 columns of a notice card, and those of the left end of its middle row, where only its
/// outline and its ground stand.
pub(super) fn card_colors(name: &str) -> Option<(HashMap<u32, usize>, HashMap<u32, usize>)> {
    let title: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let mut area = RECT::default();
    // SAFETY: the title is a live string that ends in zero and `area` a live out-pointer.
    unsafe {
        let window = FindWindowW(None, PCWSTR(title.as_ptr())).ok()?;
        GetWindowRect(window, &raw mut area).ok()?;
    }
    let middle = i32::midpoint(area.top, area.bottom);
    let edge = RECT {
        top: middle,
        bottom: middle + 1,
        right: area.left + 6,
        ..area
    };
    Some((colors_in(area), colors_in(edge)))
}

/// How often each colour stands in `area` of the screen, in its first 200 columns.
fn colors_in(area: RECT) -> HashMap<u32, usize> {
    let (width, height) = ((area.right - area.left).min(200), area.bottom - area.top);
    let mut colors = HashMap::new();
    // SAFETY: copies a part of the screen and reads the copy; everything made here is released below.
    unsafe {
        let screen = GetDC(None);
        // One copy of the area: each pixel read from the screen itself waits for a frame.
        let copy = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(copy, bitmap.into());
        let (left, top) = (area.left, area.top);
        BitBlt(copy, 0, 0, width, height, Some(screen), left, top, SRCCOPY)
            .expect("a copy of the screen");
        for y in 0..height {
            for x in 0..width {
                *colors.entry(GetPixel(copy, x, y).0).or_default() += 1;
            }
        }
        SelectObject(copy, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, screen);
    }
    colors
}

/// The mode that Windows asks of a program now.
fn scheme() -> ColorScheme {
    WindowsEnvironmentAppearance::default().color_scheme()
}

/// The grounds of a page are greys, so one channel tells a dark one.
fn is_dark(color: u32) -> bool {
    color & 0xff < 0x80
}

fn ground(colors: &HashMap<u32, usize>) -> Option<u32> {
    colors
        .iter()
        .max_by_key(|(_, count)| **count)
        .map(|(color, _)| *color)
}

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

#[test]
#[ignore = "live: changes the colours of the whole Windows desktop"]
fn an_open_window_follows_a_contrast_theme_on_and_off() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(std::io::stderr)
        .try_init();
    let _live = crate::common::uia::live_window();
    assert!(contrast_theme().is_none(), "the session starts without one");
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    let panel_model = model.clone();
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Application));
    let window = wait_until(APPEAR, process_window).expect("the preferences window appears");
    bring_to_foreground(window);
    let title = SectionId::Application.title(&localizer);
    let before = wait_until(APPEAR, || {
        title_colors(window, &title).filter(|colors| colors.len() > 2)
    })
    .expect("the page shows its title");

    let scheme_before = scheme();
    tracing::debug!(?scheme_before, ground = ?ground(&before), "before contrast");

    let _off = ContrastOff;
    set_contrast(true);
    let mut theme =
        wait_until(APPEAR, contrast_theme).expect("Windows turns the contrast theme on");
    let mut seen = None;
    let followed = wait_until(APPEAR, || {
        // Windows says that the theme is on before it has set the colours of the theme.
        theme = contrast_theme()?;
        let colors = title_colors(window, &title)?;
        let done = ground(&colors) == Some(theme.window) && colors.contains_key(&theme.window_text);
        seen = Some(colors);
        done.then_some(())
    });
    assert!(
        followed.is_some(),
        "the title has the text colour on the window colour of {theme:x?}: {seen:x?}"
    );

    tracing::debug!(?theme, ground = ?seen.as_ref().and_then(ground), "during contrast");

    // A notice that opens now has the colours of the theme, and an outline in its text colour.
    let backdrop = super::hud_see_through::ground(false);
    let hud = Win32HudSurface::with_errors(
        APPEAR * 2,
        ErrorLog::default(),
        Arc::new(Localizer::with_locale("en")),
        DrawnValues::DEFAULT,
    );
    hud.place_within(common::work_area::primary_work_area());
    let notice = Hud::tree(&HudNotice::layout_card(
        LayoutId::Tall,
        Some("Work"),
        None,
        &localizer,
    ));
    hud.show(&notice);
    let name = spoken_text(&notice, &localizer);
    let mut seen = None;
    let drawn = wait_until(APPEAR, || {
        let (card, edge) = card_colors(&name)?;
        let done = ground(&card) == Some(theme.window) && edge.contains_key(&theme.window_text);
        seen = Some((card, edge));
        done.then_some(())
    });
    if drawn.is_some() {
        super::hud_see_through::contrast_corners(&name, true, "contrast-notice-corners");
    }
    hud.destroy();
    assert!(
        drawn.is_some(),
        "the card has the window colour and a line in the text colour of {theme:x?}: {seen:x?}"
    );

    // So does the shortcuts panel.
    let panel = Panel::build(&panel_model, &localizer, 2, 3, "tall", [10, 132, 255]);
    let mut guide = WinUiRuntimeAdapter::new()
        .create_panel()
        .expect("Windows has the panel");
    guide.place_within(common::work_area::primary_work_area());
    guide.show(&panel);
    let mut seen = None;
    let drawn = wait_until(APPEAR, || {
        let (colors, _) = card_colors(&panel.title)?;
        let done = ground(&colors) == Some(theme.window)
            && colors.contains_key(&theme.window_text)
            && colors.contains_key(&theme.highlight);
        seen = Some(colors);
        done.then_some(())
    });
    if drawn.is_some() {
        super::hud_see_through::contrast_corners(&panel.title, false, "contrast-guide-corners");
    }
    guide.close();
    // SAFETY: the backdrop belongs to this test thread.
    let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::DestroyWindow(backdrop) };
    assert!(
        drawn.is_some(),
        "the panel has the colours of {theme:x?}: {seen:x?}"
    );

    tracing::debug!("turning contrast off");
    set_contrast(false);
    wait_until(APPEAR, || contrast_theme().is_none().then_some(())).expect("Windows turns it off");
    let mut seen = None;
    let back = wait_until(APPEAR, || {
        let colors = title_colors(window, &title)?;
        let ground_now = ground(&colors)?;
        // Windows loads its saved theme again, and that one can have the other mode than the start.
        let current = scheme();
        let done = if current == scheme_before {
            Some(ground_now) == ground(&before)
        } else {
            ground_now != theme.window && is_dark(ground_now) == current.is_dark()
        };
        seen = Some((current, colors));
        done.then_some(())
    });
    tracing::debug!(
        sample = ?seen.as_ref().map(|(mode, colors)| (mode, ground(colors))),
        "contrast return sample"
    );
    assert!(
        back.is_some(),
        "the title follows Windows, before {scheme_before:?} {before:x?}, now {seen:x?}"
    );
}
