// SPDX-License-Identifier: GPL-3.0-or-later
//! The colours the preferences window pins for its own chrome: the sidebar, the selected
//! section, the keyboard focus ring, the shortcut hint and the banner of an edit that was not
//! saved. The neutral ones are the theme's named colours and tints of its text; the teal,
//! the seal tint, the toast and the failure border are the core's, per scheme.

mod contrast;
pub mod legible_accent;
pub mod palette;
pub mod rules;
pub mod scheme;
pub mod segmented_search;
pub mod user_accent;

/// The size a paint test gives the stand-in of a drawn piece, so its pill, seal or fill shows:
/// the toolkit's own fixture, named here so no size sits in a test.
use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Color;

pub use contrast::set_provider_high_contrast;
pub use legible_accent::install as install_legible_accent;
pub use palette::GtkThemePalette;
pub(crate) use palette::live_accent;
use rules::{rules, text_safe_ring, xfce_rules};
pub use scheme::{GtkEnvironmentAppearance, set_provider_dark};
pub(crate) use scheme::{install, install_fallback, is_dark};
use segmented_search::xfce_segmented_rules;
use tessera_ui_tables::gtk::chrome::{FOCUS_DARK, OUTLINE_WIDTH, RING_OUTLINE, TINT_DISABLED_INK};
use tessera_ui_tables::gtk::{DARK_CLASS, GnomeHig};
pub use user_accent::install as install_user_accent;

/// The class every preferences window carries, so the rules that reach controls of the page
/// (the focus ring, the switches) stay out of the other windows of the process.
pub const WINDOW_CLASS: &str = "tessera-preferences";

/// The class a window carries while a modal window stands over it: the scrim of the prototype.
pub const DIMMED_CLASS: &str = "tessera-dimmed";

/// Dims the window `window` is transient for while `window` is a mapped modal: the scrim of the
/// prototype. The owner and the modal flag may arrive after the window maps, so each re-checks.
pub fn dim_owner_while_modal(window: &gtk4::Window) {
    let dimmed: Rc<RefCell<Option<gtk4::glib::WeakRef<gtk4::Window>>>> = Rc::default();
    let sync = move |window: &gtk4::Window, shown: bool| {
        if let Some(owner) = dimmed.take().and_then(|owner| owner.upgrade()) {
            owner.remove_css_class(DIMMED_CLASS);
        }
        if shown
            && window.is_modal()
            && let Some(owner) = window.transient_for()
        {
            owner.add_css_class(DIMMED_CLASS);
            *dimmed.borrow_mut() = Some(owner.downgrade());
        }
    };
    let sync = Rc::new(sync);
    window.connect_map({
        let sync = Rc::clone(&sync);
        move |window| sync(window, true)
    });
    window.connect_unmap({
        let sync = Rc::clone(&sync);
        move |window| sync(window, false)
    });
    window.connect_transient_for_notify({
        let sync = Rc::clone(&sync);
        move |window| sync(window, window.is_mapped())
    });
    window.connect_modal_notify(move |window| sync(window, window.is_mapped()));
}

/// The class a window carries when its provider draws the accent and the sidebar itself
/// (libadwaita): the window keeps the system focus ring, the system colour of a switch that is on
/// and the system colour of the sidebar, with no line between it and the content.
pub const SYSTEM_ACCENT_CLASS: &str = "tessera-adw";

/// The class a window carries when it is drawn with the XFCE design: its measures (Greybird)
/// replace the GNOME ones on that window only, so both designs can share one stylesheet.
pub const XFCE_CLASS: &str = "tessera-xfce";

/// Marks `window` with the class that the rules of `design` ask for; GNOME needs none.
pub(crate) fn mark_design(window: &impl IsA<gtk4::Widget>, design: tessera_ui::Design) {
    if design == tessera_ui::Design::Xfce {
        window.add_css_class(XFCE_CLASS);
    }
}

/// The class of the XFCE toolbar row under the frame of the window manager (`.xf-toolbar`).
pub const XFCE_TOOLBAR_CLASS: &str = "tessera-xfce-toolbar";

/// Leaves the focus ring and the switches of `window` to the system accent of its provider:
/// the teal of the stock palette stays with the plain GTK look.
pub fn use_system_accent(window: &impl IsA<gtk4::Widget>) {
    window.add_css_class(SYSTEM_ACCENT_CLASS);
    install_legible_accent(window);
}

/// The whole stylesheet: the light rules, then the dark ones, which win by
/// their extra class while the window carries it, then the chrome the table draws, which follows
/// every rule above. The rows and results of the sidebar take their ring at once: the theme's
/// transition would fade it in from the text colour of the row. A window that leaves the accent
/// to its provider rings those rows and the current card in the system accent, not the brand,
/// and tints the chips in the soft system accent.
pub fn stylesheet(drawn: &DrawnValues) -> String {
    rules("", &format!("window.{WINDOW_CLASS}"), &drawn.light, drawn)
        + &rules(
            &format!(".{DARK_CLASS} "),
            &format!("window.{WINDOW_CLASS}.{DARK_CLASS}"),
            &drawn.dark,
            drawn,
        )
        + &GnomeHig.chrome_stylesheet()
        + &xfce_rules()
        + &format!(
            "window.{WINDOW_CLASS}.{DIMMED_CLASS} {{ filter: brightness({}); }}\n",
            DesignValues::GTK_MODAL_OWNER_BRIGHTNESS,
        )
        + &disabled_ink_rules()
        + &xfce_button_rules()
        + &xfce_segmented_rules()
        + &level_rules(drawn)
        // After the library's own key cap: a face that the core declares for the dark scheme.
        + &drawn.keycap.dark_face.map_or_else(String::new, |face| {
            format!(
                "window.{WINDOW_CLASS}.{DARK_CLASS} .keycap {{ background-color: alpha({}, {:.2}); }}\n",
                GnomeHig.color(face.role),
                f64::from(face.alpha) / 100.0
            )
        })
        + &[".navigation-sidebar row", ".navigation-results button"]
            .map(|target| {
                format!("window.{WINDOW_CLASS} .tessera-sidebar {target} {{ transition: none; }}\n")
            })
            .concat()
        + &system_accent_rings()
}

/// Selector shared by the drawn and accent permission fills.
pub(super) fn level_selector() -> String {
    format!("button{}", ".permission-level".repeat(8))
}

/// The subject button overrides the flat button padding, including the XFCE rule.
/// The repeated level class gives the chosen fill precedence over the segmented container.
/// An unchosen level keeps the fill of its parent so its text reads on the same ground.
/// The outline takes the text colour here, and the accent rules replace it with the accent.
pub fn level_rules(drawn: &DrawnValues) -> String {
    let (_, chosen, ink) = drawn.levels();
    let level = level_selector();
    format!(
        "button.tessera-flush-button, window.{WINDOW_CLASS}.{XFCE_CLASS} button.tessera-plain-button.flat.tessera-flush-button {{ padding: 0; border-width: 0; min-width: 0; }}\n\
         {level}:checked {{ background-image: none; background-color: {}; color: {}; {} }}\n",
        GnomeHig.color(chosen),
        GnomeHig.color(ink),
        tessera_ui_tables::gtk::accent_rules::level_outline(&GnomeHig.color(Color::Text))
    )
}

/// A disabled row keeps the ink of its text, a little softened, not the theme's faded
/// insensitive colour: the Appearance padding row reads the same while its sides differ.
pub fn disabled_ink_rules() -> String {
    let window = format!("window.{WINDOW_CLASS}");
    format!(
        "\
{window}:not(.{SYSTEM_ACCENT_CLASS}) button:disabled,
{window}:not(.{SYSTEM_ACCENT_CLASS}) button:disabled label,
{window}:not(.{SYSTEM_ACCENT_CLASS}) button:disabled image {{ opacity: 1; color: alpha(@theme_fg_color, {plain_ink}); }}
{window} row:disabled label, {window} label:disabled {{ opacity: 1; color: alpha(@theme_fg_color, {TINT_DISABLED_INK}); }}
",
        plain_ink = DesignValues::GTK_PLAIN_DISABLED_INK,
    )
}

/// On the XFCE window a disabled plain button keeps the ink of its text, a little softened, not the theme's faded
/// insensitive colour: the footer of the Layouts page reads the same with `Before` off.
pub fn xfce_button_rules() -> String {
    let window = format!("window.{WINDOW_CLASS}.{XFCE_CLASS}");
    format!(
        "\
{window} button.tessera-plain-button:disabled {{ opacity: 1; color: alpha(@theme_fg_color, {TINT_DISABLED_INK}); }}
"
    )
}

/// The row and result rings of the sidebar and the ring of the current card. A window that
/// leaves the accent to its provider takes them in the system accent. The plain look rings
/// them in the brand. The verdict of the rules test and the chips (`Abrir em X`) take the
/// system accent too: the tint is the translucent accent, the ink and the border the focus accent.
pub fn system_accent_rings() -> String {
    let accent = GnomeHig.color(Color::Accent);
    let soft = GnomeHig.color(Color::Selection);
    let ink = GnomeHig.color(Color::Focus);
    let ring = text_safe_ring(&accent);
    format!(
        "\
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-sidebar .navigation-sidebar row:focus-visible, \
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-sidebar .navigation-results button:focus-visible \
{{ outline: {OUTLINE_WIDTH} solid {ring}; outline-offset: -{OUTLINE_WIDTH}; }}
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-area-current:not(.tessera-cycle-row) {{ background-color: {soft}; }}
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-area-current:not(.tessera-cycle-row):focus-visible \
{{ box-shadow: {RING_OUTLINE} {accent}; }}
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} button.tessera-add-row, \
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} button.tessera-add-row label, \
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} button.tessera-add-row image {{ color: {ink}; }}
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-pill-effect, \
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-tag-brand {{ background-color: {soft}; }}
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-pill-effect, \
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-pill-brand, \
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-pill-here, \
window.{WINDOW_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-tag-brand {{ color: {ink}; border-color: {ink}; }}
window.{WINDOW_CLASS}.{DARK_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-sidebar .navigation-sidebar row:focus-visible, \
window.{WINDOW_CLASS}.{DARK_CLASS}.{SYSTEM_ACCENT_CLASS} .tessera-sidebar .navigation-results button:focus-visible \
{{ outline: {OUTLINE_WIDTH} solid {FOCUS_DARK}; outline-offset: -{OUTLINE_WIDTH}; }}
"
    )
}
