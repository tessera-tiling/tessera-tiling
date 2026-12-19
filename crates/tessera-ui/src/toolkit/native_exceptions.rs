// SPDX-License-Identifier: GPL-3.0-or-later
//! The closed list of native values a provider library may keep (E1–E5), and where each
//! library keeps its name → native value table. Everything else a provider shows comes from
//! `tessera-ui`: no class exists for space, design size, brand colour or content.

/// Why a native value stays in the library.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ExceptionClass {
    /// A semantic colour the system owns (`NSColor.secondaryLabelColor`, `Kirigami.Theme.*`).
    E1,
    /// The system font family and the user's text scale.
    E2,
    /// An intrinsic size the toolkit measures.
    E3,
    /// A protocol or API constant (`SWP_NOSIZE`, `CF_UNICODETEXT`, StatusNotifierItem sizes).
    E4,
    /// A unit conversion of a design value `tessera-ui` already fixed.
    E5,
}

impl ExceptionClass {
    /// Every class, in order.
    pub const ALL: &'static [Self] = &[Self::E1, Self::E2, Self::E3, Self::E4, Self::E5];

    /// The short name used in the plan and in reports.
    pub const fn code(self) -> &'static str {
        match self {
            Self::E1 => "E1",
            Self::E2 => "E2",
            Self::E3 => "E3",
            Self::E4 => "E4",
            Self::E5 => "E5",
        }
    }
}

/// One native value a provider keeps.
#[derive(Clone, Copy, Debug)]
pub struct NativeException {
    /// The class that justifies it.
    pub class: ExceptionClass,
    /// The provider crate it belongs to.
    pub provider: &'static str,
    /// The repo-relative file that declares or uses it.
    pub file: &'static str,
    /// The symbol the file declares or calls.
    pub symbol: &'static str,
    /// Why it is not a design choice.
    pub reason: &'static str,
    /// Who defines the value.
    pub owner: &'static str,
}

/// The file that holds a provider's name → native value table: in its crate, or its module of `tessera-ui-tables`.
#[derive(Clone, Copy, Debug)]
pub struct TranslationTable {
    /// The provider crate.
    pub provider: &'static str,
    /// The repo-relative table file, the only place with a native design value.
    pub path: &'static str,
}

/// Every exception, closed: a new one is added here with its reason and owner.
pub const EXCEPTIONS: &[NativeException] = &[
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-macos/src/preferences/widgets/controls.rs",
        symbol: "secondaryLabelColor",
        reason: "the system picks this colour for light, dark and contrast settings",
        owner: "AppKit NSColor",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-qt",
        file: "crates/tessera-ui-qt/qml/FieldRow.qml",
        symbol: "disabledTextColor",
        reason: "the style picks this colour for the active colour scheme",
        owner: "Kirigami.Theme",
    },
    NativeException {
        class: ExceptionClass::E2,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-macos/src/preferences/widgets/controls.rs",
        symbol: "systemFontOfSize",
        reason: "the system font family follows the user's system setting",
        owner: "AppKit NSFont",
    },
    NativeException {
        class: ExceptionClass::E3,
        provider: "tessera-ui-windows",
        file: "crates/tessera-ui-windows/src/platform/hud.rs",
        symbol: "measure",
        reason: "text size comes from measuring the text with the system font",
        owner: "Win32 GDI",
    },
    NativeException {
        class: ExceptionClass::E4,
        provider: "tessera-ui-windows",
        file: "crates/tessera-ui-platform-windows/src/clipboard.rs",
        symbol: "CF_UNICODETEXT",
        reason: "the clipboard format id of UTF-16 text",
        owner: "Win32 winuser.h",
    },
    NativeException {
        class: ExceptionClass::E4,
        provider: "tessera-ui-qt",
        file: "crates/tessera-ui-qt/src/platform/bridge.rs",
        symbol: "RowRole",
        reason: "model role ids are the contract between the Qt model and QML",
        owner: "Qt item model API",
    },
    NativeException {
        class: ExceptionClass::E4,
        provider: "tessera-ui-windows",
        file: "crates/tessera-ui-platform-windows/src/util.rs",
        symbol: "BASE_DPI",
        reason: "the 96-dpi base that converts a logical length to device pixels",
        owner: "Win32 DPI model",
    },
    NativeException {
        class: ExceptionClass::E5,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-gtk-toolkit/src/hud.rs",
        symbol: "device_px",
        reason: "converts a logical length to device pixels by the surface scale",
        owner: "GDK surface scale",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-tables/src/gtk.rs",
        symbol: "theme_selected_bg_color",
        reason: "the GTK theme named color @theme_selected_bg_color, resolved by the toolkit",
        owner: "GTK theme",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-tables/src/gtk.rs",
        symbol: "theme_base_color",
        reason: "the GTK theme named color @theme_base_color, resolved by the toolkit",
        owner: "GTK theme",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-gtk-toolkit/src/preferences/style/palette.rs",
        symbol: "theme_bg_color",
        reason: "the GTK theme named color @theme_bg_color, resolved by the toolkit",
        owner: "GTK theme",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-gtk-toolkit/src/preferences/style/segmented_search.rs",
        symbol: "theme_bg_color",
        reason: "the GTK theme named color @theme_bg_color, resolved by the toolkit",
        owner: "GTK theme",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-gtk-toolkit/src/preferences/style/segmented_search.rs",
        symbol: "theme_base_color",
        reason: "the GTK theme named color @theme_base_color, resolved by the toolkit",
        owner: "GTK theme",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-gtk-toolkit/src/preferences/style/segmented_search.rs",
        symbol: "theme_fg_color",
        reason: "the GTK theme named color @theme_fg_color, resolved by the toolkit",
        owner: "GTK theme",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-gtk-toolkit/src/preferences/style/segmented_search.rs",
        symbol: "theme_selected_fg_color",
        reason: "the GTK theme named color @theme_selected_fg_color, resolved by the toolkit",
        owner: "GTK theme",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-gtk-toolkit/src/preferences/style/segmented_search.rs",
        symbol: "theme_selected_bg_color",
        reason: "the GTK theme named color @theme_selected_bg_color, resolved by the toolkit",
        owner: "GTK theme",
    },
    NativeException {
        class: ExceptionClass::E1,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-gtk-toolkit/src/preferences/style/segmented_search.rs",
        symbol: "borders",
        reason: "the GTK theme named color @borders, resolved by the toolkit",
        owner: "GTK theme",
    },
    NativeException {
        class: ExceptionClass::E2,
        provider: "tessera-ui-gtk",
        file: "crates/tessera-ui-gtk-toolkit/src/hud.rs",
        symbol: "points",
        reason: "converts logical pixels to points so the HUD follows the user text scale",
        owner: "GTK text scaling",
    },
    NativeException {
        class: ExceptionClass::E4,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-platform-macos/src/notification.rs",
        symbol: "UNUserNotificationCenter",
        reason: "the system draws the notification banner: the library has no view to read back",
        owner: "UserNotifications framework",
    },
    NativeException {
        class: ExceptionClass::E3,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-macos/src/hud/imp.rs",
        symbol: "fittingSize",
        reason: "the panel is sized to what AppKit measures for the laid-out text, never chosen",
        owner: "AppKit NSView",
    },
    NativeException {
        class: ExceptionClass::E4,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-macos/src/profile.rs",
        symbol: "NSWindow",
        reason: "a secondary surface is the system's own window: the realizer builds it, and no drawn value is read back from it",
        owner: "AppKit NSWindow",
    },
    NativeException {
        class: ExceptionClass::E4,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-macos/src/peers/text.rs",
        symbol: "intrinsicContentSize",
        reason: "-1.0 is NSViewNoIntrinsicMetric: the API's value for no intrinsic width",
        owner: "AppKit NSView",
    },
    NativeException {
        class: ExceptionClass::E5,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-macos/src/hud/imp.rs",
        symbol: "setContentSize",
        reason: "converts the bounds the core placed to the f64 size AppKit takes",
        owner: "AppKit NSWindow",
    },
    NativeException {
        class: ExceptionClass::E5,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-macos/src/peers/card.rs",
        symbol: "srgb",
        reason: "converts the shadow colour bytes the core fixed to an NSColor",
        owner: "AppKit NSColor",
    },
    NativeException {
        class: ExceptionClass::E5,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-platform-macos/src/thumbnail.rs",
        symbol: "ns_rect",
        reason: "converts a plan rectangle the core fixed to NSRect",
        owner: "AppKit NSRect",
    },
    NativeException {
        class: ExceptionClass::E5,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-platform-macos/src/thumbnail.rs",
        symbol: "imageWithSize_flipped_drawingHandler",
        reason: "converts the plan size the core fixed to the NSSize of the drawn image",
        owner: "AppKit NSImage",
    },
    NativeException {
        class: ExceptionClass::E5,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-platform-macos/src/thumbnail.rs",
        symbol: "srgb",
        reason: "converts the plan backdrop colour the core fixed to an NSColor",
        owner: "AppKit NSColor",
    },
    NativeException {
        class: ExceptionClass::E5,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-platform-macos/src/thumbnail.rs",
        symbol: "drawInRect",
        reason: "draws the image at origin zero in an NSRect of its own size: no placement choice",
        owner: "AppKit NSImage",
    },
    NativeException {
        class: ExceptionClass::E5,
        provider: "tessera-ui-macos",
        file: "crates/tessera-ui-platform-macos/src/thumbnail.rs",
        symbol: "initWithSize",
        reason: "converts the icon pixel count to the NSSize of its image",
        owner: "AppKit NSImage",
    },
    NativeException {
        class: ExceptionClass::E4,
        provider: "tessera-ui-windows",
        file: "crates/tessera-ui-windows/src/platform/hud.rs",
        symbol: "SWP_NOSIZE",
        reason: "SWP_NOMOVE | SWP_NOSIZE make SetWindowPos change the z-order only, no geometry",
        owner: "Win32 winuser.h",
    },
    NativeException {
        class: ExceptionClass::E4,
        provider: "tessera-ui-windows",
        file: "crates/tessera-ui-windows/src/platform/window.rs",
        symbol: "SWP_FRAMECHANGED",
        reason: "the flag that redraws the frame after a style change; the zeros and SWP_NOSIZE keep the geometry",
        owner: "Win32 winuser.h",
    },
    NativeException {
        class: ExceptionClass::E3,
        provider: "tessera-ui-adwaita",
        file: "crates/tessera-ui-adwaita/src/preferences/chrome.rs",
        symbol: "split",
        reason: "AdwNavigationSplitView keeps the sidebar in its own pane at the width its bounds give (the core's sidebar_width): the probe's region flip cannot move it",
        owner: "libadwaita AdwNavigationSplitView",
    },
    NativeException {
        class: ExceptionClass::E3,
        provider: "tessera-ui-adwaita",
        file: "crates/tessera-ui-adwaita/src/peers.rs",
        symbol: "sheet",
        reason: "the close button of a sheet sits in the header of the AdwDialog the library presents; its place and padding are the dialog's, not the probe's layout",
        owner: "libadwaita AdwDialog",
    },
    NativeException {
        class: ExceptionClass::E5,
        provider: "tessera-ui-windows",
        file: "crates/tessera-ui-windows/src/platform/window.rs",
        symbol: "SetWindowPos",
        reason: "converts the logical size the core policy fixed to device pixels plus the DWM shadow margins",
        owner: "Win32 DPI model",
    },
];

/// The name → native value table of each provider library.
pub const TRANSLATION_TABLES: &[TranslationTable] = &[
    TranslationTable {
        provider: "tessera-ui-gtk",
        path: "crates/tessera-ui-tables/src/gtk.rs",
    },
    TranslationTable {
        provider: "tessera-ui-adwaita",
        path: "crates/tessera-ui-tables/src/adwaita.rs",
    },
    TranslationTable {
        provider: "tessera-ui-qt",
        path: "crates/tessera-ui-qt/qml/Translation.qml",
    },
    TranslationTable {
        provider: "tessera-ui-macos",
        path: "crates/tessera-ui-tables/src/macos.rs",
    },
    TranslationTable {
        provider: "tessera-ui-windows",
        path: "crates/tessera-ui-tables/src/windows.rs",
    },
    TranslationTable {
        provider: "tessera-ui-platform-freedesktop",
        path: "crates/tessera-ui-platform-freedesktop/src/translation.rs",
    },
    TranslationTable {
        provider: "tessera-ui-iced",
        path: "crates/tessera-ui-tables/src/iced.rs",
    },
];

/// The most a library's native position may drift from the resolver's, in logical pixels: the
/// rounding of its E3 measures. The value only falls; a library that needs more has a native
/// position of its own and is fixed, not given room here.
pub const PEER_TOLERANCE_CEILING: &[(&str, u32)] = &[
    ("tessera-ui-gtk", 2),
    ("tessera-ui-adwaita", 2),
    ("tessera-ui-qt", 0),
    ("tessera-ui-macos", 1),
    ("tessera-ui-windows", 2),
    ("tessera-ui-platform-freedesktop", 0),
    // The mirror keeps the resolver's frames exactly.
    ("tessera-ui-iced", 0),
];

/// The most accent-bearing parts a library may leave to the system accent
/// ([`crate::accent::system_accent_answers`]). The value only falls; a part the library can tint
/// is tinted, not counted here.
pub const ACCENT_SYSTEM_CEILING: &[(&str, u32)] = &[
    ("tessera-ui-gtk", 8),
    ("tessera-ui-adwaita", 8),
    ("tessera-ui-qt", 9),
    ("tessera-ui-macos", 8),
    ("tessera-ui-windows", 9),
    ("tessera-ui-iced", 9),
];
