// SPDX-License-Identifier: GPL-3.0-or-later
//! Buttons, links and text entries.

pub(super) use crate::preferences::widgets::system_symbol;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSButton, NSCellImagePosition, NSColor, NSColorSpace, NSColorWell,
    NSLayoutConstraintOrientation, NSLayoutPriorityDefaultHigh, NSLineBreakMode, NSTextField,
};
use objc2_foundation::NSString;
use tessera_ui::toolkit::app_glyph::AppGlyph;
use tessera_ui::toolkit::component::{Level, Look, NodeKind, Symbol};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{SizeRule, TranslationTable};
use tessera_ui::toolkit::names::Measure;

use super::add_row::AddRowButton;
use super::face::FaceButton;
use super::factory::AppKitFactory;
use super::helpers::priority;
use super::native::Built;
use super::peer::AppKitPeer;
use super::window::DialogButton;
use crate::peers::helpers::child;
use crate::preferences::widgets::{self};
use crate::preferences::window::nav_symbol;
use tessera_ui_tables::macos::AppKitTable;

/// A button whose title is longer than the room it has shows the head of the title and an
/// ellipsis, so a row of buttons never makes its page wider than the window.
fn cut_at_tail(button: &NSButton, table: &AppKitTable) {
    if let Some(cell) = button.cell() {
        cell.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    }
    // The short label of a button stays whole beside a long text.
    button.setContentCompressionResistancePriority_forOrientation(
        priority(table, Measure::ButtonCompressionResistance),
        NSLayoutConstraintOrientation::Horizontal,
    );
}

/// The system accent: the glyph and the title of a banner that only informs.
///
/// The user accent replaces it while one is in force ([`tessera_ui::accent`]), kept legible in the
/// scheme the application shows.
pub fn accent_color() -> Retained<objc2_app_kit::NSColor> {
    let dark = objc2::MainThreadMarker::new().is_some_and(|mtm| {
        crate::thumbnail::is_dark(
            &objc2_app_kit::NSApplication::sharedApplication(mtm).effectiveAppearance(),
        )
    });
    accent_for(dark)
}

/// [`accent_color`] while a user accent is in force, for the controls whose fill AppKit lets a
/// caller set; `None` leaves them in the system accent they draw by themselves.
pub(crate) fn user_accent_color() -> Option<Retained<NSColor>> {
    tessera_ui::accent::user_accent().map(|_| accent_color())
}

/// The platform accent, `NSColor.controlAccentColor`, as sRGB bytes.
pub fn system_accent_rgb() -> Option<[u8; 3]> {
    let system = NSColor::controlAccentColor();
    let byte = |c: f64| (c * 255.0).round().clamp(0.0, 255.0) as u8;
    system
        .colorUsingColorSpace(&objc2_app_kit::NSColorSpace::sRGBColorSpace())
        .map(|srgb| {
            [
                byte(srgb.redComponent()),
                byte(srgb.greenComponent()),
                byte(srgb.blueComponent()),
            ]
        })
}

/// [`accent_color`] for a named scheme, as sRGB bytes: the accent the core holds in force, else the
/// platform accent painted as the core paints one.
pub(crate) fn accent_rgb(dark: bool) -> [u8; 3] {
    tessera_ui::accent::accent_in_force(dark)
        .or_else(|| system_accent_rgb().map(|rgb| tessera_ui::accent::painted_accent(rgb, dark)))
        .unwrap_or_else(|| tessera_ui::toolkit::names::Color::Accent.srgb(dark))
}

pub(super) fn raw_accent_rgb(dark: bool) -> [u8; 3] {
    tessera_ui::accent::raw_accent_in_force(dark)
        .or_else(system_accent_rgb)
        .unwrap_or_else(|| tessera_ui::toolkit::names::Color::Accent.srgb(dark))
}

pub(super) fn card_rgb(dark: bool) -> [u8; 3] {
    hex_of_color(&NSColor::controlBackgroundColor())
        .and_then(|hex| tessera_ui::accent::parse_hex_rgb(&hex))
        .unwrap_or_else(|| tessera_ui::toolkit::names::Color::Card.srgb(dark))
}

pub(super) fn accent_paint(dark: bool, ground: [u8; 3]) -> tessera_ui::accent::AccentPaint {
    tessera_ui::accent::AccentPaint::new(raw_accent_rgb(dark), dark, ground)
}

fn accent_for(dark: bool) -> Retained<objc2_app_kit::NSColor> {
    color_of_hex(&tessera_ui::accent::to_hex(accent_rgb(dark)))
        .unwrap_or_else(NSColor::controlAccentColor)
}

/// The colour of `hex` (`#rrggbb`) in sRGB; `None` for anything else.
pub(super) fn color_of_hex(hex: &str) -> Option<Retained<NSColor>> {
    let [r, g, b] = tessera_ui::accent::parse_hex_rgb(hex)?;
    let unit = |c: u8| f64::from(c) / 255.0;
    Some(NSColor::colorWithSRGBRed_green_blue_alpha(
        unit(r),
        unit(g),
        unit(b),
        1.0,
    ))
}

/// `color` as the stored `#rrggbb`, read in sRGB.
pub(super) fn hex_of_color(color: &NSColor) -> Option<String> {
    let srgb = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let byte = |c: f64| (c * 255.0).round().clamp(0.0, 255.0) as u8;
    Some(tessera_ui::accent::to_hex([
        byte(srgb.redComponent()),
        byte(srgb.greenComponent()),
        byte(srgb.blueComponent()),
    ]))
}

#[cfg(test)]
mod color_tests {
    use super::*;

    #[test]
    fn a_colour_well_colour_round_trips_through_hex() {
        for hex in ["#336699", "#000000", "#ffffff", "#ff8000"] {
            let color = color_of_hex(hex).expect("valid hex");
            assert_eq!(hex_of_color(&color).as_deref(), Some(hex));
        }
        assert!(color_of_hex("blue").is_none());
    }
}

/// The SF Symbols name of a core symbol a button or a picture of a page draws (the
/// system's names of its own symbols). A section is the symbol its row of the sidebar draws.
/// `None` for a symbol another table draws: the drawn parts their own marks.
pub(super) fn sf_symbol(symbol: Symbol) -> Option<&'static str> {
    match symbol {
        Symbol::Section(_) => nav_symbol(symbol),
        Symbol::Copy => Some("doc.on.doc"),
        Symbol::Plus => Some("plus"),
        Symbol::Edit => Some("pencil"),
        Symbol::Remove => Some("trash"),
        Symbol::Target => Some("scope"),
        Symbol::Grip => Some("line.3.horizontal"),
        Symbol::Regex => Some("chevron.left.forwardslash.chevron.right"),
        Symbol::MoveEarlier => Some("chevron.up"),
        Symbol::MoveLater => Some("chevron.down"),
        // One SF Symbol per kind of application; a plain window for one the core cannot tell.
        Symbol::Application(glyph) => Some(match glyph {
            AppGlyph::Browser => "safari",
            AppGlyph::Terminal => "terminal",
            AppGlyph::Editor => "square.and.pencil",
            AppGlyph::Calculator => "plus.forwardslash.minus",
            AppGlyph::Folder => "folder",
            AppGlyph::Music => "music.note",
            AppGlyph::Window => "macwindow",
        }),
        Symbol::Monitor => Some("display"),
        Symbol::Clear => Some("xmark"),
        // The glyph a banner leads with: the status of a permission, or its level.
        // The core name identifies the state; SF Symbols owns the platform glyph.
        Symbol::StatusGranted | Symbol::Level(Level::Success) => Some("checkmark.circle.fill"),
        Symbol::StatusDenied => Some("nosign"),
        Symbol::Warning | Symbol::Level(Level::Failure | Level::Warning) => {
            Some("exclamationmark.triangle")
        }
        Symbol::Level(Level::Info) => Some("info.circle"),
        Symbol::StatusUnknown
        | Symbol::StatusRevoked
        | Symbol::BenefitArrange
        | Symbol::BenefitNoRecording
        | Symbol::BenefitLocal
        | Symbol::BrandMark
        | Symbol::OwnApplication
        | Symbol::Permission
        | Symbol::Disclosure
        | Symbol::Search => None,
    }
}

/// What a button shows beside its title because its node says so: a link (the node opens a
/// section) is a bordered button with the chevron after its text, which the system symbol mirrors
/// in a right-to-left layout, and a node with a symbol shows it before the title. A button
/// with a symbol and no text is an icon button: it draws the symbol alone, and its name is the
/// accessible name of its node.
fn decorate_button(button: &NSButton, node: &ResolvedNode) {
    if node.opens.is_some() {
        // A text link keeps no bezel; a button that opens a section is bordered.
        button.setBordered(node.kind != NodeKind::Link && !node.prominent);
        button.setImage(system_symbol("chevron.right").as_deref());
        button.setImagePosition(NSCellImagePosition::ImageTrailing);
        // It is as wide as its title and chevron, above the 250 at which the text column of a
        // row grows into the room: the room stays between them, the button never stretches.
        button.setContentHuggingPriority_forOrientation(
            NSLayoutPriorityDefaultHigh,
            NSLayoutConstraintOrientation::Horizontal,
        );
    }
    // The symbol of a section is the one its row of the sidebar draws.
    let symbol = node
        .symbol
        .and_then(|symbol| sf_symbol(symbol).or_else(|| nav_symbol(symbol)));
    match (symbol, &node.text) {
        (Some(name), Some(_)) => widgets::symbol_before_title(button, name),
        (Some(name), None) => {
            button.setImage(system_symbol(name).as_deref());
            button.setImagePosition(NSCellImagePosition::ImageOnly);
        }
        (None, _) => {}
    }
}

impl AppKitFactory {
    pub(super) fn button_of(
        &mut self,
        node: &ResolvedNode,
        kind: NodeKind,
        borderless: bool,
    ) -> AppKitPeer {
        // SAFETY: a button with no target and no action is valid; it reports nothing yet.
        let button = unsafe {
            NSButton::buttonWithTitle_target_action(&NSString::new(), None, None, self.mtm)
        };
        button.setBordered(!borderless);
        decorate_button(&button, node);
        cut_at_tail(&button, &self.table);
        self.peer(node, kind, Built::view(button))
    }

    pub(super) fn realize_entry(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let field = NSTextField::textFieldWithString(&NSString::new(), self.mtm);
        if let SizeRule::Metric(width) = child(node).size {
            field
                .widthAnchor()
                .constraintEqualToConstant(f64::from(self.table.metric(width)))
                .setActive(true);
        }
        // The widest the core lets the box grow (its named width across a stack) holds against
        // every stretch of its row.
        if let Some(cap) = child(node).max_width_name {
            field
                .widthAnchor()
                .constraintLessThanOrEqualToConstant(f64::from(self.table.metric(cap)))
                .setActive(true);
        }
        self.reporting(node, NodeKind::Entry, field)
    }

    /// The system's colour well: it opens the colour panel and reports the pick as `#rrggbb`.
    pub(super) fn realize_color(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.reporting(node, NodeKind::Color, NSColorWell::new(self.mtm))
    }

    pub(super) fn realize_button(&mut self, node: &ResolvedNode) -> AppKitPeer {
        // The row that adds an item is a line of accent text, not a bezelled button.
        if node.look == Look::AddRow {
            return self.reporting(
                node,
                NodeKind::Button,
                Retained::into_super(AddRowButton::new(self.mtm)),
            );
        }
        // The borderless button and the disclosure one keep the system's own look; every other
        // button draws the face the core declares, and the main action the accent in force.
        let button = if !node.prominent && (node.look == Look::Borderless || node.opens.is_some()) {
            // SAFETY: a button with no target and no action is valid; `reporting` sets both.
            unsafe {
                NSButton::buttonWithTitle_target_action(&NSString::new(), None, None, self.mtm)
            }
        } else {
            Retained::into_super(FaceButton::new(
                self.mtm,
                node.drawn.clone(),
                node.prominent,
            ))
        };
        decorate_button(&button, node);
        if node.look == Look::Borderless && !node.prominent {
            button.setBordered(false);
            // An unbordered title draws dimmed by default; is the text colour,
            // and AppKit still dims it when the button is disabled.
            button.setContentTintColor(Some(&NSColor::labelColor()));
        }
        cut_at_tail(&button, &self.table);
        // Escape in the dialog the button belongs to presses it, when the dialog's node names
        // this one, and Return presses the default: the press reaches the sink as a click's.
        let role = self.scene.borrow().dialog_buttons.get(&node.id).copied();
        if let Some(content) = self.scene.borrow().escapes.get(&node.id) {
            content.set_escape(&button);
        }
        // A default button that is also the prominent one takes Return itself; one that is not (a
        // question's cancel, beside a prominent confirm) is only pressed by Return.
        if role == Some(DialogButton::Default) {
            if node.prominent {
                button.setKeyEquivalent(&NSString::from_str("\r"));
            } else if let Some(content) = self.scene.borrow().enters.get(&node.id) {
                content.set_enter(&button);
            }
        }
        button.setHasDestructiveAction(role == Some(DialogButton::Destructive));
        // `.btn` keeps a min-height the button's own bezel is under.
        button
            .heightAnchor()
            .constraintGreaterThanOrEqualToConstant(f64::from(node.drawn.button_min_height))
            .setActive(true);
        self.reporting(node, NodeKind::Button, button)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GLYPHS: [AppGlyph; 7] = [
        AppGlyph::Browser,
        AppGlyph::Terminal,
        AppGlyph::Editor,
        AppGlyph::Calculator,
        AppGlyph::Folder,
        AppGlyph::Music,
        AppGlyph::Window,
    ];

    /// Every kind of application has its own SF Symbol, and the system knows it.
    #[test]
    fn each_app_glyph_has_a_distinct_system_symbol() {
        let mut names = Vec::new();
        for glyph in GLYPHS {
            let name = sf_symbol(Symbol::Application(glyph)).expect("a name");
            assert!(
                system_symbol(name).is_some(),
                "{name} missing on this system"
            );
            names.push(name);
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), GLYPHS.len());
    }

    /// A section a page draws (the glyph of a Pro benefit) is the symbol of its sidebar row.
    #[test]
    fn a_section_symbol_is_the_symbol_of_its_sidebar_row() {
        use tessera_ui::preferences::navigation::SectionId;
        let symbol = Symbol::Section(SectionId::Layouts);
        let name = sf_symbol(symbol).expect("a section has an SF symbol");
        assert_eq!(Some(name), nav_symbol(symbol));
        assert!(
            system_symbol(name).is_some(),
            "{name} missing on this system"
        );
    }
}

#[cfg(test)]
mod accent_tests {
    use objc2_app_kit::{NSColor, NSColorSpace};
    use tessera_ui::accent::painted_accent;
    use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};
    use tessera_ui::wcag::contrast_ratio;

    fn rgb(color: &NSColor) -> [u8; 3] {
        let srgb = color
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("sRGB form");
        [
            srgb.redComponent(),
            srgb.greenComponent(),
            srgb.blueComponent(),
        ]
        .map(|c| (c * 255.0).round() as u8)
    }

    /// The accent the provider paints (focus ring, accent text) holds 3:1 on the core's surfaces of
    /// each scheme, whatever accent the host has.
    #[test]
    fn the_painted_accent_holds_three_to_one_on_the_surfaces_of_its_scheme() {
        let raw = rgb(&NSColor::controlAccentColor());
        for (dark, scheme) in [(false, ColorScheme::Light), (true, ColorScheme::Dark)] {
            let painted = rgb(&super::accent_for(dark));
            assert_eq!(painted, painted_accent(raw, dark));
            let card = DefaultThemePalette.color(Color::Card, scheme);
            let card = [card.red, card.green, card.blue].map(f64::from);
            let ratio = contrast_ratio(painted.map(f64::from), card);
            let raw_ratio = contrast_ratio(raw.map(f64::from), card);
            eprintln!(
                "focus ring dark={dark}: raw {raw:?} {raw_ratio:.2}:1, painted {painted:?} {ratio:.2}:1"
            );
            assert!(ratio >= 3.0, "{dark}: {ratio}");
        }
    }

    /// A custom accent is the fill the settable controls take, the same accent every other
    /// surface paints; following the system again hands the fill back to AppKit.
    #[test]
    fn a_custom_accent_is_the_fill_of_the_settable_controls_until_the_system_is_followed() {
        use tessera_ui_test_support::assert_eq;
        tessera_ui::plugin::notify_accent(Some([0x28, 0xa7, 0x45]));
        let fill = super::user_accent_color().map(|color| rgb(&color));
        assert_eq!(fill, Some(rgb(&super::accent_color())));
        tessera_ui::plugin::notify_accent(None);
        assert_eq!(super::user_accent_color().map(|color| rgb(&color)), None);
    }
}

#[cfg(test)]
mod accent_paint {
    use super::*;
    use objc2_app_kit::{NSColor, NSColorSpace};

    #[test]
    fn accent_paints_the_supported_native_parts() {
        use tessera_ui::accent::{AccentPaint, accent_fill, painted_accent};
        let previous = tessera_ui::accent::user_accent();
        for dark in [false, true] {
            let card = tessera_ui::toolkit::names::Color::Card.srgb(dark);
            for pick in [[205, 77, 32], [53, 132, 228], [175, 255, 0], [30, 170, 70]] {
                tessera_ui::plugin::notify_accent(Some(pick));
                let mark = AccentPaint::new(painted_accent(pick, dark), dark, card).mark();
                assert_eq!(super::super::number::track_rgb(dark, card), mark);
                assert_eq!(
                    super::accent_paint(dark, card).action(true),
                    accent_fill(pick)
                );
            }
        }
        tessera_ui::plugin::notify_accent(previous);
    }

    #[test]
    fn permission_and_secondary_paint() {
        use super::super::{helpers::system_color, segmented::permission_colors};
        use objc2_app_kit::{
            NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSWorkspace,
        };
        use tessera_ui::toolkit::names::Color;
        use tessera_ui::wcag::composite;

        let high = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
        let secondary = system_color(Color::SecondaryText);
        let painted = |color: &NSColor, ground| {
            let srgb = color
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("label in sRGB");
            let bytes = [
                srgb.redComponent(),
                srgb.greenComponent(),
                srgb.blueComponent(),
            ]
            .map(|value| (value * 255.0).round() as u8);
            composite(bytes, ground, srgb.alphaComponent())
        };

        // SAFETY: AppKit defines both appearance names for the process lifetime.
        let names = unsafe {
            [
                (false, NSAppearanceNameAqua),
                (true, NSAppearanceNameDarkAqua),
            ]
        };
        for (dark, name) in names {
            let appearance = NSAppearance::appearanceNamed(name).expect("a system appearance");
            appearance.performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
                let ground = card_rgb(dark);
                let text = Color::Text.srgb(dark);
                tessera_ui_test_support::conformance::assert_permission_paint(
                    accent_paint(dark, ground),
                    text,
                    high,
                    painted(&secondary, ground),
                    &[ground],
                    |chosen| permission_colors(dark, chosen, text),
                );
            }));
        }
    }
}
