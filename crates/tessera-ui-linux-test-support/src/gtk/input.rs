// SPDX-License-Identifier: GPL-3.0-or-later
//! Input the tests hand to a window: key events delivered to controllers, text confirmed in a
//! field, and the real X pointer and keyboard (xdotool, XTest) of a the `x11` live session session.

use std::process::Command;
use std::time::Duration;

use gtk4::glib::translate::IntoGlib;
use gtk4::prelude::*;

use super::{find_typed, settle, settle_for, wait_until};

/// Hands `key` with `state` to every key controller of `widget`, the way GTK delivers it
/// (`key-pressed` is the signal `connect_key_pressed` attaches to); how many claimed it.
pub fn press_key(
    widget: &impl IsA<gtk4::Widget>,
    key: gtk4::gdk::Key,
    state: gtk4::gdk::ModifierType,
) -> usize {
    let controllers = widget.observe_controllers();
    (0..controllers.n_items())
        .filter_map(|index| {
            controllers
                .item(index)
                .and_then(|item| item.downcast::<gtk4::EventControllerKey>().ok())
        })
        .filter(|controller| {
            controller.emit_by_name::<bool>("key-pressed", &[&key, &0_u32, &state])
        })
        .count()
}

/// Records `key` with `state` on the shortcut row whose Change button is `change`, as the reader
/// would: "Change" starts the recording in the row, and the key press is handed to the button's
/// key controllers the way GTK delivers it; the recorded combination is confirmed at once.
pub fn record_shortcut(change: &gtk4::Button, key: gtk4::gdk::Key, state: gtk4::gdk::ModifierType) {
    change.emit_clicked();
    settle();
    press_key(change, key, state);
    settle();
}

/// Types `text` in the number field `field` and confirms it as the reader would: Enter is
/// `activate` on an entry and `entry-activated` on an `AdwEntryRow`, and the spin button of an
/// `AdwSpinRow` parses on `update`.
pub fn confirm_number(field: &gtk4::Widget, text: &str) {
    field
        .downcast_ref::<gtk4::Editable>()
        .expect("a number row holds an editable")
        .set_text(text);
    if let Some(entry) = field.downcast_ref::<gtk4::Entry>() {
        entry.emit_activate();
    } else if let Some(spin) = find_typed::<gtk4::SpinButton>(field) {
        spin.update();
    } else {
        field.emit_by_name::<()>("entry-activated", &[]);
    }
    settle();
}

/// Whether the focus of `window` is `widget` or inside it: a `GtkSearchEntry` focuses its inner text.
pub fn focus_is_inside(window: &gtk4::ApplicationWindow, widget: &impl IsA<gtk4::Widget>) -> bool {
    gtk4::prelude::RootExt::focus(window).is_some_and(|focus| {
        focus == *widget.upcast_ref::<gtk4::Widget>() || focus.is_ancestor(widget)
    })
}

/// Presses `keys` on the active preferences window through the live desktop session.
/// X11 uses `xdotool`; GNOME Wayland uses Mutter's session-bus RemoteDesktop API, which
/// injects the same key events without opening a portal or waiting for user consent.
pub fn press_keys(window: &impl IsA<gtk4::Window>, keys: &[&str]) {
    let input = KeyboardInput::new(window);
    for key in keys {
        input.press(key);
    }
}

/// Answers the prompt GNOME Shell puts up when `window` asks to inhibit the system shortcuts (a
/// window without a desktop entry is asked every time): the reader presses "Allow", the default
/// button. The prompt takes the activation from the window until it is answered, so the keys of
/// a recording are sent only after it. Nothing to answer on X11, where no one is asked.
pub fn allow_shortcut_inhibition(window: &impl IsA<gtk4::Window>) {
    let window = window.upcast_ref::<gtk4::Window>();
    let display = gtk4::gdk::Display::default().expect("GTK display is available");
    if display.type_().name() != "GdkWaylandDisplay" {
        return;
    }
    let toplevel = window
        .surface()
        .and_then(|surface| surface.downcast::<gtk4::gdk::Toplevel>().ok())
        .expect("the window has a toplevel surface");
    assert!(
        wait_until(|| toplevel.is_shortcuts_inhibited() || !window.is_active()),
        "the shell grants the shortcuts or asks to allow inhibiting them"
    );
    if !toplevel.is_shortcuts_inhibited() {
        MutterKeyboard::new().press(&[], gdk_keysym("Return"));
        assert!(
            wait_until(|| toplevel.is_shortcuts_inhibited() && window.is_active()),
            "allowing the inhibition gives the window the system shortcuts and the activation"
        );
    }
}

/// A key input route held open while a test checks focus between presses.
pub struct KeyboardInput {
    mutter: Option<MutterKeyboard>,
}

impl KeyboardInput {
    pub fn new(window: &impl IsA<gtk4::Window>) -> Self {
        Self::with_pointer_parking(window, true)
    }

    /// Opens a key route without moving a pointer controlled by another input fixture.
    pub fn keeping_pointer(window: &impl IsA<gtk4::Window>) -> Self {
        Self::with_pointer_parking(window, false)
    }

    fn with_pointer_parking(window: &impl IsA<gtk4::Window>, park: bool) -> Self {
        let window = window.upcast_ref::<gtk4::Window>().clone();
        let display = gtk4::gdk::Display::default().expect("GTK display is available");
        let mutter = match display.type_().name() {
            "GdkX11Display" => {
                focus_window(&window);
                // A pointer resting over a popup hover-selects its rows and fights the keys:
                // the X server clamps the motion to the bottom-right corner of the screen.
                if park {
                    run_xdotool(&["mousemove", "100000", "100000"]);
                }
                None
            }
            "GdkWaylandDisplay" => {
                window.present();
                assert!(
                    wait_until(|| window.is_active()),
                    "test window becomes active"
                );
                let mutter = MutterKeyboard::new();
                // A pointer resting over a popup hover-selects its rows and fights the keys.
                if park {
                    mutter.park_pointer();
                }
                Some(mutter)
            }
            backend => panic!("keyboard test input does not support {backend}"),
        };
        Self { mutter }
    }

    pub fn press(&self, name: &str) {
        if let Some(mutter) = &self.mutter {
            let mut chord = name.split('+');
            let key = gdk_keysym(chord.next_back().expect("a key chord has a key"));
            let modifiers = chord.map(gdk_keysym).collect::<Vec<_>>();
            mutter.press(&modifiers, key);
        } else {
            run_xdotool(&["key", "--clearmodifiers", name]);
        }
        settle_for(5, Duration::from_millis(10));
    }

    /// Holds `modifiers` (`ctrl`, `alt`, `shift`, `super`), presses `key` and lets them go,
    /// each its own key event: the key keeps the keycode of its first level, so the modifiers
    /// held are the only ones the press carries.
    pub fn press_held(&self, modifiers: &[&str], key: &str) {
        if self.mutter.is_some() {
            let mut chord = modifiers.to_vec();
            chord.push(key);
            self.press(&chord.join("+"));
            return;
        }
        let held: Vec<u32> = modifiers.iter().map(|name| gdk_keysym(name)).collect();
        xtest_press_held(&held, gdk_keysym(key));
        settle_for(5, Duration::from_millis(10));
    }
}

/// Holds the keys of `held`, presses the key of `key` and lets them go through XTest, each on
/// the keycode whose first level carries it. xdotool picks the last level it finds a keysym
/// on and adds that level's modifier: Alt for a function key of the xkb `CTRL+ALT` type.
fn xtest_press_held(held: &[u32], key: u32) {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
    use x11rb::protocol::xtest::ConnectionExt as _;

    let (connection, screen) = x11rb::connect(None).expect("the X display is reachable");
    let setup = connection.setup();
    let root = setup.roots[screen].root;
    let min_keycode = setup.min_keycode;
    let mapping = connection
        .get_keyboard_mapping(min_keycode, setup.max_keycode - min_keycode + 1)
        .expect("get_keyboard_mapping is sent")
        .reply()
        .expect("the server answers get_keyboard_mapping");
    let keycode = |keysym| {
        first_level_keycode(
            &mapping.keysyms,
            mapping.keysyms_per_keycode,
            min_keycode,
            keysym,
        )
        .unwrap_or_else(|| panic!("no keycode carries keysym {keysym:#x} on its first level"))
    };
    let held: Vec<u8> = held.iter().map(|&keysym| keycode(keysym)).collect();
    let key = keycode(key);
    let events = held
        .iter()
        .map(|&code| (KEY_PRESS_EVENT, code))
        .chain([(KEY_PRESS_EVENT, key), (KEY_RELEASE_EVENT, key)])
        .chain(held.iter().rev().map(|&code| (KEY_RELEASE_EVENT, code)));
    for (kind, code) in events {
        connection
            .xtest_fake_input(kind, code, 0, root, 0, 0, 0)
            .expect("the XTest event is sent")
            .check()
            .expect("the server takes the XTest event");
    }
}

/// The first keycode of a `GetKeyboardMapping` table (`keysyms`, `per` keysyms a keycode from
/// `min_keycode`) whose first level is `keysym`.
fn first_level_keycode(keysyms: &[u32], per: u8, min_keycode: u8, keysym: u32) -> Option<u8> {
    if per == 0 {
        return None;
    }
    let index = keysyms
        .chunks_exact(usize::from(per))
        .position(|syms| syms[0] == keysym)?;
    min_keycode.checked_add(u8::try_from(index).ok()?)
}

/// The keysym name of the left key of a modifier `ctrl`, `alt`, `shift` or `super`.
fn modifier_keysym(name: &str) -> &str {
    if name.eq_ignore_ascii_case("ctrl") || name.eq_ignore_ascii_case("control") {
        "Control_L"
    } else if name.eq_ignore_ascii_case("alt") {
        "Alt_L"
    } else if name.eq_ignore_ascii_case("shift") {
        "Shift_L"
    } else if name.eq_ignore_ascii_case("super") {
        "Super_L"
    } else if name.eq_ignore_ascii_case("meta") {
        "Meta_L"
    } else {
        name
    }
}

fn gdk_keysym(name: &str) -> u32 {
    let name = modifier_keysym(name);
    gtk4::gdk::Key::from_name(name)
        .unwrap_or_else(|| panic!("unknown GDK key name: {name}"))
        .into_glib()
}

const MUTTER_REMOTE_DESKTOP: &str = "org.gnome.Mutter.RemoteDesktop";
const MUTTER_REMOTE_DESKTOP_PATH: &str = "/org/gnome/Mutter/RemoteDesktop";

struct MutterKeyboard {
    connection: zbus::Connection,
    session: zbus::OwnedObjectPath,
}

impl MutterKeyboard {
    fn new() -> Self {
        let connection =
            zbus::block_on(zbus::Connection::session()).expect("session D-Bus is available");
        let session: zbus::OwnedObjectPath = zbus::block_on(async {
            let remote = zbus::Proxy::new(
                &connection,
                MUTTER_REMOTE_DESKTOP,
                MUTTER_REMOTE_DESKTOP_PATH,
                MUTTER_REMOTE_DESKTOP,
            )
            .await?;
            remote.call("CreateSession", &()).await
        })
        .expect("Mutter creates a remote keyboard session");
        zbus::block_on(async {
            let remote = zbus::Proxy::new(
                &connection,
                MUTTER_REMOTE_DESKTOP,
                session.as_str(),
                "org.gnome.Mutter.RemoteDesktop.Session",
            )
            .await?;
            let _: () = remote.call("Start", &()).await?;
            Ok::<(), zbus::Error>(())
        })
        .expect("Mutter starts the remote keyboard session");
        Self {
            connection,
            session,
        }
    }

    /// Moves the pointer to the bottom-right corner of the layout, where GNOME has no hot corner
    /// and no test window reaches: Mutter clamps the relative motion to the monitors.
    fn park_pointer(&self) {
        zbus::block_on(async {
            let remote = zbus::Proxy::new(
                &self.connection,
                MUTTER_REMOTE_DESKTOP,
                self.session.as_str(),
                "org.gnome.Mutter.RemoteDesktop.Session",
            )
            .await?;
            remote
                .call::<_, _, ()>("NotifyPointerMotionRelative", &(1.0e5_f64, 1.0e5_f64))
                .await
        })
        .expect("Mutter moves the remote pointer");
    }

    fn press(&self, modifiers: &[u32], keysym: u32) {
        zbus::block_on(async {
            let remote = zbus::Proxy::new(
                &self.connection,
                MUTTER_REMOTE_DESKTOP,
                self.session.as_str(),
                "org.gnome.Mutter.RemoteDesktop.Session",
            )
            .await?;
            for modifier in modifiers {
                let _: () = remote
                    .call("NotifyKeyboardKeysym", &(*modifier, true))
                    .await?;
            }
            for pressed in [true, false] {
                let _: () = remote
                    .call("NotifyKeyboardKeysym", &(keysym, pressed))
                    .await?;
            }
            for modifier in modifiers.iter().rev() {
                let _: () = remote
                    .call("NotifyKeyboardKeysym", &(*modifier, false))
                    .await?;
            }
            Ok::<(), zbus::Error>(())
        })
        .expect("Mutter delivers the remote keyboard event");
    }
}

impl Drop for MutterKeyboard {
    fn drop(&mut self) {
        let _ = zbus::block_on(async {
            let remote = zbus::Proxy::new(
                &self.connection,
                MUTTER_REMOTE_DESKTOP,
                self.session.as_str(),
                "org.gnome.Mutter.RemoteDesktop.Session",
            )
            .await?;
            let _: () = remote.call("Stop", &()).await?;
            Ok::<(), zbus::Error>(())
        });
    }
}
/// Clicks the centre of `widget` with the real pointer: an X button press and release, so GTK
/// runs its gesture handling exactly as for a mouse. The window must be the topmost window of
/// the display at that spot, and the widget must be on screen: one scrolled out of view never
/// becomes hittable, so the call fails instead of clicking on something else.
///
/// The pointer belongs to the whole display, so the call refuses to run outside
/// the live-session harness. Needs the `x11` live session (private Xvfb and xfwm4) and `xdotool`;
/// neither is optional.
pub fn click_widget(window: &impl IsA<gtk4::Window>, widget: &impl IsA<gtk4::Widget>) {
    hover_widget(window, widget);
    run_xdotool(&["click", "1"]);
    settle_for(5, Duration::from_millis(10));
}

/// Moves the XTest pointer onto the widget without pressing a button.
pub fn hover_widget(window: &impl IsA<gtk4::Window>, widget: &impl IsA<gtk4::Widget>) {
    assert!(
        std::env::var_os("TESSERA_TEST_ENV").is_some(),
        "hover_widget moves the X pointer: run it under the live-session harness, never on a real session"
    );
    let window = window.upcast_ref::<gtk4::Window>();
    let widget = widget.upcast_ref::<gtk4::Widget>();
    // The first press on an unfocused window reaches GTK at (0, 0) whatever the pointer position
    // (observed under xfwm4), so the window takes the focus before the pointer moves.
    focus_window(window);
    let mut centre = None;
    assert!(
        wait_until(|| {
            centre = hittable_centre(window, widget);
            centre.is_some()
        }),
        "the centre of the widget is laid out and hittable in the window"
    );
    let (x, y) = centre.expect("hittable, checked above");
    // The X window is the GDK surface, which also holds the client-side shadow around the GtkWindow.
    // shortcut: assumes a scale factor of 1 (the test Xvfb); multiply by `window.scale_factor()` on a scaled display.
    let (shadow_x, shadow_y) = window.surface_transform();
    run_xdotool(&[
        "mousemove",
        "--window",
        &x11_window_id(window),
        &((x + shadow_x) as i32).to_string(),
        &((y + shadow_y) as i32).to_string(),
    ]);
}

/// Presses the real pointer at `from` and lets it go at `to`, both from the corner of `widget`: a click
/// when they are the same point, else a drag. Needs what [`click_widget`] needs.
pub fn press_and_release(
    window: &impl IsA<gtk4::Window>,
    widget: &impl IsA<gtk4::Widget>,
    from: (f64, f64),
    to: (f64, f64),
) {
    hover_widget(window, widget);
    let window = window.upcast_ref::<gtk4::Window>();
    let id = x11_window_id(window);
    let (shadow_x, shadow_y) = window.surface_transform();
    let corner = widget
        .compute_bounds(window)
        .expect("the widget is inside the window");
    let move_to = |x: f64, y: f64| {
        run_xdotool(&[
            "mousemove",
            "--window",
            &id,
            &((f64::from(corner.x()) + x + shadow_x) as i32).to_string(),
            &((f64::from(corner.y()) + y + shadow_y) as i32).to_string(),
        ]);
        settle_for(5, Duration::from_millis(10));
    };
    move_to(from.0, from.1);
    run_xdotool(&["mousedown", "1"]);
    settle_for(5, Duration::from_millis(10));
    if from != to {
        // A drag moves through the way between, as a hand does.
        move_to(f64::midpoint(from.0, to.0), f64::midpoint(from.1, to.1));
        move_to(to.0, to.1);
    }
    run_xdotool(&["mouseup", "1"]);
    settle_for(5, Duration::from_millis(10));
}

/// Clicks the point `x`, `y` of the root window with the XTest pointer, whatever window is there.
pub fn click_root(x: u32, y: u32) {
    assert!(
        std::env::var_os("TESSERA_TEST_ENV").is_some(),
        "click_root moves the X pointer: run it under the live-session harness"
    );
    run_xdotool(&["mousemove", &x.to_string(), &y.to_string(), "click", "1"]);
    settle_for(10, Duration::from_millis(20));
}

/// Gives `window` the X input focus and returns once GTK reports it active.
fn focus_window(window: &gtk4::Window) {
    run_xdotool(&["windowfocus", &x11_window_id(window)]);
    assert!(
        wait_until(|| window.is_active()),
        "the window takes the keyboard focus"
    );
}

/// The centre of `widget` in the coordinates of `window`, once the widget is laid out and the
/// pointer would reach it there: not scrolled out of view, clipped or covered. Before the first
/// layout GTK reports placeholder bounds around the origin, which the pick rejects.
pub fn hittable_centre(window: &gtk4::Window, widget: &gtk4::Widget) -> Option<(f64, f64)> {
    let bounds = widget.compute_bounds(window)?;
    let x = f64::from(bounds.x() + bounds.width() / 2.0);
    let y = f64::from(bounds.y() + bounds.height() / 2.0);
    let hit = window.pick(x, y, gtk4::PickFlags::DEFAULT)?;
    (&hit == widget || hit.is_ancestor(widget)).then_some((x, y))
}

/// The X11 id of the window GDK draws `window` on, as the decimal string xdotool and xwininfo take.
pub fn x11_window_id(window: &gtk4::Window) -> String {
    window
        .surface()
        .and_then(|surface| surface.downcast::<gdk4_x11::X11Surface>().ok())
        .expect("the window sits on an X11 surface")
        .xid()
        .to_string()
}

/// The window's rectangle on the root window (x, y, width, height) as `i32`, from `xwininfo`.
pub fn xwininfo_rect(id: impl std::fmt::Display) -> (i32, i32, i32, i32) {
    let id = id.to_string();
    let out = Command::new("xwininfo")
        .args(["-id", &id])
        .output()
        .expect("xwininfo runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let field = |name: &str| -> i32 {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(name))
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or_else(|| panic!("xwininfo reports {name}: {text}"))
    };
    (
        field("Absolute upper-left X:"),
        field("Absolute upper-left Y:"),
        field("Width:"),
        field("Height:"),
    )
}

/// The window's rectangle on the root window (x, y, width, height) as `u32`, from `xwininfo`.
pub fn xwininfo_rect_u32(id: impl std::fmt::Display) -> (u32, u32, u32, u32) {
    let (x, y, width, height) = xwininfo_rect(id);
    (
        u32::try_from(x).unwrap_or(0),
        u32::try_from(y).unwrap_or(0),
        u32::try_from(width).unwrap_or(0),
        u32::try_from(height).unwrap_or(0),
    )
}

/// The window's absolute origin on the root window (x, y) as `u32`, from `xwininfo`.
pub fn xwininfo_origin(id: impl std::fmt::Display) -> (u32, u32) {
    let (x, y, _, _) = xwininfo_rect_u32(id);
    (x, y)
}

fn run_xdotool(args: &[&str]) {
    let status = std::process::Command::new("xdotool")
        .args(args)
        .status()
        .expect("xdotool is required to send real pointer and key events");
    assert!(status.success(), "xdotool {args:?} failed");
}

#[cfg(test)]
mod tests {
    use super::first_level_keycode;

    const F5: u32 = 0xffc2;
    const SWITCH_VT_5: u32 = 0x1008_fe05;
    const ALT_L: u32 = 0xffe9;

    #[test]
    fn a_key_presses_on_the_keycode_whose_first_level_carries_it() {
        // Keycode 8 carries F5 only on its second group, keycode 9 on its first level.
        let keysyms = [ALT_L, 0, F5, F5, F5, F5, F5, SWITCH_VT_5];
        assert_eq!(first_level_keycode(&keysyms, 4, 8, F5), Some(9));
        assert_eq!(first_level_keycode(&keysyms, 4, 8, ALT_L), Some(8));
    }

    #[test]
    fn a_keysym_on_no_first_level_has_no_keycode() {
        let keysyms = [ALT_L, SWITCH_VT_5];
        assert_eq!(first_level_keycode(&keysyms, 2, 8, SWITCH_VT_5), None);
        assert_eq!(first_level_keycode(&keysyms, 0, 8, ALT_L), None);
    }
}
