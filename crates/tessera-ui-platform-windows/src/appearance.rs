// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows desktop appearance, system accent, fatal alert, application catalog, and Win32 key-capture translator.

use tessera_ui::application::catalog::{ApplicationCatalog, RgbaIcon};
use tessera_ui::preferences::chord::{ChordKey, ChordMods, NamedKey};
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui::toolkit::recorder::{KeyCaptureTranslator, RawKeyStroke};
use tessera_ui::{EnvironmentAppearance, FatalAlert, FatalAlertError, classify_color_scheme};

/// Windows application catalog implementing [`ApplicationCatalog`].
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsApplicationCatalog;

impl ApplicationCatalog for WindowsApplicationCatalog {
    fn load_icon(&self, _app_id: &str, _size: u32) -> Option<RgbaIcon> {
        None
    }
}

/// Windows fatal alert surface implementing [`FatalAlert`].
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsFatalAlert;

impl FatalAlert for WindowsFatalAlert {
    fn show_fatal_alert(&self, title: &str, message: &str) -> Result<(), FatalAlertError> {
        #[cfg(windows)]
        {
            crate::process::show_fatal(title, message)
        }
        #[cfg(not(windows))]
        {
            let _ = (title, message);
            Err(FatalAlertError::Failed)
        }
    }
}

/// Native Win32 key event payload for [`Win32KeyCaptureTranslator`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Win32KeyEvent {
    /// Win32 virtual-key code (`VK_*`).
    pub virtual_key: u32,
    /// Modifier state held at the time of the key event.
    pub mods: ChordMods,
    /// `true` on key-down (`WM_KEYDOWN` / `WM_SYSKEYDOWN`), `false` on key-up.
    pub pressed: bool,
}

/// Translates Win32 virtual-key events into neutral [`RawKeyStroke`] values for
/// [`ShortcutCaptureMachine`](tessera_ui::toolkit::recorder::ShortcutCaptureMachine).
#[derive(Clone, Copy, Debug, Default)]
pub struct Win32KeyCaptureTranslator;

impl KeyCaptureTranslator<Win32KeyEvent> for Win32KeyCaptureTranslator {
    fn translate(&self, event: &Win32KeyEvent) -> Option<RawKeyStroke> {
        let key = vk_to_chord_key(event.virtual_key)?;
        Some(RawKeyStroke {
            key,
            mods: event.mods,
            pressed: event.pressed,
        })
    }
}

fn vk_to_chord_key(vk: u32) -> Option<ChordKey> {
    match vk {
        0x08 => Some(ChordKey::Named(NamedKey::BackSpace)),
        0x09 => Some(ChordKey::Named(NamedKey::Tab)),
        0x0D => Some(ChordKey::Named(NamedKey::Return)),
        0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 => Some(ChordKey::Other),
        0x1B => Some(ChordKey::Named(NamedKey::Escape)),
        0x20 => Some(ChordKey::Named(NamedKey::Space)),
        0x21 => Some(ChordKey::Named(NamedKey::PageUp)),
        0x22 => Some(ChordKey::Named(NamedKey::PageDown)),
        0x23 => Some(ChordKey::Named(NamedKey::End)),
        0x24 => Some(ChordKey::Named(NamedKey::Home)),
        0x25 => Some(ChordKey::Named(NamedKey::Left)),
        0x26 => Some(ChordKey::Named(NamedKey::Up)),
        0x27 => Some(ChordKey::Named(NamedKey::Right)),
        0x28 => Some(ChordKey::Named(NamedKey::Down)),
        0x2D => Some(ChordKey::Named(NamedKey::Insert)),
        0x2E => Some(ChordKey::Named(NamedKey::Delete)),
        0x30..=0x39 => Some(ChordKey::Char(vk as u8 as char)),
        0x41..=0x5A => Some(ChordKey::Char((vk as u8).to_ascii_lowercase() as char)),
        0x70..=0x87 => Some(ChordKey::Function((vk - 0x6F) as u8)),
        0xBA => Some(ChordKey::Char(';')),
        0xBB => Some(ChordKey::Char('=')),
        0xBC => Some(ChordKey::Char(',')),
        0xBD => Some(ChordKey::Char('-')),
        0xBE => Some(ChordKey::Char('.')),
        0xBF => Some(ChordKey::Char('/')),
        0xC0 => Some(ChordKey::Char('`')),
        0xDB => Some(ChordKey::Char('[')),
        0xDC => Some(ChordKey::Char('\\')),
        0xDD => Some(ChordKey::Char(']')),
        0xDE => Some(ChordKey::Char('\'')),
        _ => None,
    }
}

/// Windows desktop appearance and accessibility preferences implementing [`EnvironmentAppearance`].
/// A `None` high-contrast override reads the live system setting on Windows (fixed `false`
/// off Windows); [`Self::fixed`] pins explicit values for headless tests.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WindowsEnvironmentAppearance {
    override_scheme: Option<ColorScheme>,
    reduced_motion: Option<bool>,
    high_contrast: Option<bool>,
}

impl WindowsEnvironmentAppearance {
    /// Creates an appearance adapter with explicit fixed values (useful for headless testing).
    #[must_use]
    pub const fn fixed(scheme: ColorScheme, reduced_motion: bool, high_contrast: bool) -> Self {
        Self {
            override_scheme: Some(scheme),
            reduced_motion: Some(reduced_motion),
            high_contrast: Some(high_contrast),
        }
    }

    /// Classifies the colour scheme from an injected `AppsUseLightTheme` registry
    /// reader. Tests supply a fake key so the read never touches the real
    /// `HKCU\...\Themes\Personalize`; the Windows path threads the live key through.
    fn scheme_from_key(get: impl Fn(&str) -> Option<u32>) -> ColorScheme {
        let dark = get("AppsUseLightTheme").is_some_and(|v| v == 0);
        classify_color_scheme(Some(if dark { "dark" } else { "light" }), None)
    }

    #[cfg(windows)]
    fn query_system_scheme() -> ColorScheme {
        let key = windows_registry::CURRENT_USER
            .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
            .ok();
        Self::scheme_from_key(|name| key.as_ref().and_then(|k| k.get_u32(name).ok()))
    }

    #[cfg(not(windows))]
    fn query_system_scheme() -> ColorScheme {
        Self::scheme_from_key(|_| None)
    }
}

/// The raw accent used by Windows previews. The neutral picture palette resolves
/// the fill and outline separately. On the shell thread this uses the published accent.
#[must_use]
pub fn preview_accent() -> tessera_ui::preview::PreviewColor {
    let dark = WindowsEnvironmentAppearance::default().color_scheme()
        == tessera_ui::toolkit::names::ColorScheme::Dark;
    let [red, green, blue] = system_raw_accent(dark);
    tessera_ui::preview::PreviewColor(red, green, blue)
}

/// The accent resolved for unlabelled marks in the system scheme.
#[must_use]
pub fn system_accent() -> tessera_ui::preview::PreviewColor {
    let dark = WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark;
    let [r, g, b] = tessera_ui::accent::painted_accent(system_raw_accent(dark), dark);
    tessera_ui::preview::PreviewColor(r, g, b)
}

/// The reported Fluent shade, before Tessera adjusts it for marks.
#[must_use]
pub fn system_raw_accent(dark: bool) -> [u8; 3] {
    tessera_ui::toolkit::drawn::DrawnValues::fluent_control_accent(
        dark,
        tessera_ui::accent::raw_accent_in_force(dark),
        || published_accent(dark),
        live_shades,
        || {
            let os = os_accent();
            [os.0, os.1, os.2]
        },
    )
}

/// The accent in force the following thread published, light then dark.
static PUBLISHED: std::sync::Mutex<Option<[[u8; 3]; 2]>> = std::sync::Mutex::new(None);

/// Publishes the accent in force on this thread, in both schemes, to the threads that paint
/// without following the system appearance themselves. Nothing is published before the core
/// knows an accent.
pub fn publish_accent_in_force() {
    let raw = tessera_ui::accent::raw_accent_in_force(false)
        .zip(tessera_ui::accent::raw_accent_in_force(true))
        .map(|(light, dark)| [light, dark]);
    if raw.is_some() {
        *PUBLISHED
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = raw;
    }
}

fn published_accent(dark: bool) -> Option<[u8; 3]> {
    PUBLISHED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .map(|[light, dark_accent]| if dark { dark_accent } else { light })
}

/// Reads the active Windows system accent colour (never the prototype teal).
/// On non-Windows hosts or when `UISettings` cannot be queried, falls back to the Fluent
/// accent colour in [`tessera_ui_tables::windows::Win32Translation`].
fn os_accent() -> tessera_ui::preview::PreviewColor {
    if let Some([red, green, blue]) = live_accent() {
        return tessera_ui::preview::PreviewColor(red, green, blue);
    }
    let dark = WindowsEnvironmentAppearance::default().color_scheme()
        == tessera_ui::toolkit::names::ColorScheme::Dark;
    let bgr = tessera_ui_tables::windows::Win32Translation::role(
        tessera_ui::toolkit::names::Color::Accent,
        dark,
    );
    tessera_ui::preview::PreviewColor(bgr as u8, (bgr >> 8) as u8, (bgr >> 16) as u8)
}

/// The accent `UISettings` names now; `None` off Windows or when it cannot be read.
fn live_accent() -> Option<[u8; 3]> {
    #[cfg(windows)]
    return ui_color(windows::UI::ViewManagement::UIColorType::Accent);
    #[cfg(not(windows))]
    None
}

/// The shades of the system accent Fluent fills a control with (`AccentFillColorDefaultBrush`):
/// one step darker in light, two steps lighter in dark. `None` off Windows or when they cannot be
/// read.
fn live_shades() -> Option<[[u8; 3]; 2]> {
    #[cfg(windows)]
    return ui_color(windows::UI::ViewManagement::UIColorType::AccentDark1)
        .zip(ui_color(
            windows::UI::ViewManagement::UIColorType::AccentLight2,
        ))
        .map(|(light, dark)| [light, dark]);
    #[cfg(not(windows))]
    None
}

/// The shade of the system accent `steps` lighter than it, or darker when negative. `None` off
/// Windows, when it cannot be read and past the three steps Windows has.
#[must_use]
pub fn accent_shade(steps: i8) -> Option<[u8; 3]> {
    #[cfg(windows)]
    {
        use windows::UI::ViewManagement::UIColorType;
        ui_color(match steps {
            -3 => UIColorType::AccentDark3,
            -2 => UIColorType::AccentDark2,
            -1 => UIColorType::AccentDark1,
            0 => UIColorType::Accent,
            1 => UIColorType::AccentLight1,
            2 => UIColorType::AccentLight2,
            3 => UIColorType::AccentLight3,
            _ => return None,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = steps;
        None
    }
}

#[cfg(windows)]
fn ui_color(kind: windows::UI::ViewManagement::UIColorType) -> Option<[u8; 3]> {
    let color = windows::UI::ViewManagement::UISettings::new()
        .and_then(|settings| settings.GetColorValue(kind))
        .ok()?;
    Some([color.R, color.G, color.B])
}

/// The colours of the contrast theme that is on; `None` while none is, and off Windows.
#[must_use]
pub fn contrast_theme() -> Option<tessera_ui_tables::windows::ContrastTheme> {
    #[cfg(windows)]
    if query_system_high_contrast() {
        use windows::Win32::Graphics::Gdi::{
            COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW, COLOR_WINDOWTEXT,
            GetSysColor,
        };
        // SAFETY: `GetSysColor` takes an index and gives a value; it touches no memory of ours.
        let color = |index| unsafe { GetSysColor(index) };
        return Some(tessera_ui_tables::windows::ContrastTheme {
            window: color(COLOR_WINDOW),
            window_text: color(COLOR_WINDOWTEXT),
            highlight: color(COLOR_HIGHLIGHT),
            highlight_text: color(COLOR_HIGHLIGHTTEXT),
            gray_text: color(COLOR_GRAYTEXT),
        });
    }
    None
}

thread_local! {
    /// The wake of the source this thread follows, for the window procedure of its runtime.
    static FOLLOWER: std::cell::RefCell<Option<tessera_ui::WakeTrigger>> =
        const { std::cell::RefCell::new(None) };
}

/// Windows told the runtime window that the system colours changed: who follows the appearance
/// reads them again, after the message.
pub(crate) fn system_colors_changed() {
    FOLLOWER.with_borrow(|follower| {
        if let Some(trigger) = follower {
            trigger.trigger();
        }
    });
}

/// Where the UI-thread wake finds the core's change callback.
type ChangedSlot = std::rc::Rc<std::cell::RefCell<Option<std::rc::Rc<dyn Fn()>>>>;

/// The runtime's wake registration (`Timers::register_wake`).
type WakeRegistered =
    Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>;

/// The Windows system appearance behind the core port: the accent `UISettings` names, and its
/// `ColorValuesChanged` notification (raised on a worker thread) carried to the UI thread by a
/// wake of the runtime loop. The core decides what a change means
/// ([`tessera_ui::system_appearance::follow_system_appearance`]).
pub struct WindowsSystemAppearance {
    trigger: tessera_ui::WakeTrigger,
    changed: ChangedSlot,
    #[cfg(windows)]
    subscription: std::cell::RefCell<Option<(windows::UI::ViewManagement::UISettings, i64)>>,
}

impl WindowsSystemAppearance {
    /// Registers the UI-thread wake through `register_wake` (the runtime's
    /// [`tessera_ui::Timers::register_wake`]) and returns the source with the registration that
    /// keeps the wake alive.
    pub fn new(
        register_wake: impl FnOnce(Box<dyn FnMut() -> bool>) -> WakeRegistered,
    ) -> Result<(Self, tessera_ui::WakeRegistration), tessera_ui::UiRuntimeError> {
        let changed: ChangedSlot = std::rc::Rc::default();
        let heard = std::rc::Rc::clone(&changed);
        let (registration, trigger) = register_wake(Box::new(move || {
            let changed = heard.borrow().clone();
            if let Some(changed) = changed {
                changed();
            }
            true
        }))?;
        Ok((
            Self {
                trigger,
                changed,
                #[cfg(windows)]
                subscription: std::cell::RefCell::new(None),
            },
            registration,
        ))
    }
}

impl tessera_ui::system_appearance::SystemAppearanceSource for WindowsSystemAppearance {
    fn accent(&self) -> Option<[u8; 3]> {
        live_accent()
    }

    fn accent_shades(&self) -> Option<[[u8; 3]; 2]> {
        live_shades()
    }

    fn watch(
        &self,
        changed: std::rc::Rc<dyn Fn()>,
    ) -> tessera_ui::system_appearance::AppearanceWatch {
        *self.changed.borrow_mut() = Some(changed);
        FOLLOWER.set(Some(self.trigger.clone()));
        #[cfg(windows)]
        {
            let trigger = self.trigger.clone();
            let handler = windows::Foundation::TypedEventHandler::new(move |_, _| {
                trigger.trigger();
                Ok(())
            });
            if let Ok(settings) = windows::UI::ViewManagement::UISettings::new()
                && let Ok(token) = settings.ColorValuesChanged(&handler)
            {
                if let Some((old, token)) = self.subscription.replace(Some((settings, token))) {
                    let _ = old.RemoveColorValuesChanged(token);
                }
                return tessera_ui::system_appearance::AppearanceWatch::Watching;
            }
        }
        let _ = &self.trigger;
        tessera_ui::system_appearance::AppearanceWatch::Unsupported
    }
}

#[cfg(windows)]
impl Drop for WindowsSystemAppearance {
    fn drop(&mut self) {
        if let Some((settings, token)) = self.subscription.take() {
            let _ = settings.RemoveColorValuesChanged(token);
        }
    }
}

fn query_reduced_motion() -> bool {
    #[cfg(windows)]
    {
        windows::UI::ViewManagement::UISettings::new()
            .and_then(|settings| settings.AnimationsEnabled())
            .map(|enabled| !enabled)
            .unwrap_or(false)
    }
    #[cfg(not(windows))]
    false
}

impl EnvironmentAppearance for WindowsEnvironmentAppearance {
    fn color_scheme(&self) -> ColorScheme {
        self.override_scheme
            .unwrap_or_else(Self::query_system_scheme)
    }

    fn prefers_reduced_motion(&self) -> bool {
        self.reduced_motion.unwrap_or_else(query_reduced_motion)
    }

    fn prefers_high_contrast(&self) -> bool {
        self.high_contrast
            .unwrap_or_else(query_system_high_contrast)
    }
}

/// The live high-contrast switch: the WinUI accessibility setting on Windows, fixed `false`
/// where no system setting exists (headless runs, non-Windows hosts).
fn query_system_high_contrast() -> bool {
    #[cfg(windows)]
    if let Ok(settings) = windows::UI::ViewManagement::AccessibilitySettings::new()
        && let Ok(high) = settings.HighContrast()
    {
        return high;
    }
    false
}

#[cfg(test)]
mod platform_contract_tests {
    use super::*;

    #[test]
    fn scheme_from_key_reads_an_injected_apps_use_light_theme_key() {
        let dark = WindowsEnvironmentAppearance::scheme_from_key(|name| {
            (name == "AppsUseLightTheme").then_some(0)
        });
        assert_eq!(dark, ColorScheme::Dark);

        let light = WindowsEnvironmentAppearance::scheme_from_key(|name| {
            (name == "AppsUseLightTheme").then_some(1)
        });
        assert_eq!(light, ColorScheme::Light);

        // A missing or unreadable `AppsUseLightTheme` value falls back to Light.
        let missing = WindowsEnvironmentAppearance::scheme_from_key(|_| None);
        assert_eq!(missing, ColorScheme::Light);
    }

    /// The shades of `AccentFillColorDefaultBrush`, not the base accent the user picked.
    #[cfg(windows)]
    #[test]
    fn the_reported_shades_are_the_fluent_fill_of_each_scheme() {
        use windows::UI::ViewManagement::{UIColorType, UISettings};
        let settings = UISettings::new().expect("UISettings exists on Windows");
        let shade = |kind| {
            let color = settings
                .GetColorValue(kind)
                .expect("the system publishes its accent shades");
            [color.R, color.G, color.B]
        };
        assert_eq!(
            live_shades(),
            Some([
                shade(UIColorType::AccentDark1),
                shade(UIColorType::AccentLight2)
            ])
        );
    }

    /// The paint paths and the core read one accent: the one the followed source reported.
    #[test]
    fn the_preview_accent_is_raw_in_the_current_scheme() {
        tessera_ui::accent::report_system_accent([0xc4, 0x2b, 0x1c]);
        let dark = WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark;
        let accent = preview_accent();
        assert_eq!(
            Some([accent.0, accent.1, accent.2]),
            tessera_ui::accent::raw_accent_in_force(dark)
        );
    }

    /// The prototype teal illustration, never a system accent the tests accept.
    const TEALS: [(u8, u8, u8); 5] = [
        (0x0f, 0x76, 0x6e),
        (0x5f, 0xd6, 0xc8),
        (0xd5, 0xf0, 0xec),
        (0x16, 0x40, 0x3c),
        (0x06, 0x30, 0x2c),
    ];

    #[test]
    fn system_accent_matches_uisettings_and_is_not_the_prototype_teal() {
        let accent = os_accent();
        #[cfg(windows)]
        {
            use windows::UI::ViewManagement::{UIColorType, UISettings};
            let live = UISettings::new()
                .expect("UISettings exists on Windows")
                .GetColorValue(UIColorType::Accent)
                .expect("the system publishes its accent");
            assert_eq!(
                (accent.0, accent.1, accent.2),
                (live.R, live.G, live.B),
                "the tray, tiles and marks read the live system accent"
            );
        }
        #[cfg(not(windows))]
        {
            let dark = WindowsEnvironmentAppearance::default().color_scheme()
                == tessera_ui::toolkit::names::ColorScheme::Dark;
            let bgr = tessera_ui_tables::windows::Win32Translation::role(
                tessera_ui::toolkit::names::Color::Accent,
                dark,
            );
            assert_eq!(
                (accent.0, accent.1, accent.2),
                (bgr as u8, (bgr >> 8) as u8, (bgr >> 16) as u8),
                "off Windows the accent falls back to the Fluent table"
            );
        }
        assert!(
            !TEALS.contains(&(accent.0, accent.1, accent.2)),
            "the system accent is never the prototype teal illustration"
        );
    }
}
