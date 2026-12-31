// The test driver of the shim: calls that read, drive and render the QML the provider loads.
// Built only with the `probe` feature, which the crate's tests turn on, so the shipped plugin
// exports none of them. Same rules as `shim.h`: plain C functions over plain C data, run on
// the thread that created the application.
#ifndef TESSERA_QT_SHIM_PROBE_H
#define TESSERA_QT_SHIM_PROBE_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Text calls follow the rule of `shim.h`: the length of the text, or -1 when there is none.
// The published desktop colour scheme path and the clipboard text.
int tessera_qt_scheme_path(char *out, int capacity);
int tessera_qt_clipboard_text(char *out, int capacity);
// What Qt's own catalogs (`context`, `text`) or a KI18n domain's catalog (`domain`, `text`)
// make of `text` now.
int tessera_qt_translate_qt(const char *context, const char *text, char *out, int capacity);
int tessera_qt_translate_ki18n(const char *domain, const char *text, char *out, int capacity);

int tessera_qt_set_bool(void *object, const char *name, int value);
// Whether the title bar of the window `object` offers a maximize button: 1 yes, 0 no, -1 when
// `object` is not a window.
int tessera_qt_window_has_maximize_button(void *object);
// Whether the window `object` takes the pointer (1) or lets it through (0); -1 when `object` is
// not a window.
int tessera_qt_window_accepts_pointer(void *object);
int tessera_qt_window_is_tool(void *object);
int tessera_qt_window_accepts_keyboard(void *object);
// Whether the window `object` is in the maximized (1) or fullscreen (1) state, 0 when it is
// not, -1 when `object` is not a window.
int tessera_qt_window_is_maximized(void *object);
int tessera_qt_window_is_fullscreen(void *object);
// Whether the window `object` holds the keyboard focus of the session: 1 yes, 0 not yet, -1
// when `object` is not a shown window (it never becomes active).
int tessera_qt_window_is_active(void *object);
// The top-level windows of the application, one line each: object name, class, whether shown,
// whether active, and which one is the focus window (keys from `QtTest` go there).
int tessera_qt_windows(char *out, int capacity);
// With `on` set, starts recording every key press, release, shortcut override and shortcut event
// the application delivers (type, key, receiver, accepted); without, stops and copies the record
// into `out`.
int tessera_qt_key_trace(int on, char *out, int capacity);
// Whether the running key record holds the injected Shift press and later release, both
// compositor-delivered to the window `root` shows in (pointer equality at event capture,
// never an object name). Peeks without stopping the record.
int tessera_qt_key_shift_pair_for(void *root);
// Emits (calls) the signal or function `method` of the child `object_name` of `root`.
int tessera_qt_emit(void *root, const char *object_name, const char *method);
// As `tessera_qt_emit` for a signal or function taking one `int` (`activated(int index)`).
int tessera_qt_emit_int(void *root, const char *object_name, const char *method, int value);
// Emits the `activated(int)` signal of the child `object_name` of `root`, as a reader choosing
// the entry `index` of a combo box does; 0 when there is no such object or signal.
int tessera_qt_activate(void *root, const char *object_name, int index);
// Delivers a key press (`Qt::Key`, `Qt::KeyboardModifiers`) to the child `object_name` of
// `root` (an empty name: `root` itself, a window, which delivers it to its focus item and
// moves the focus on when the item lets Tab pass); `text` is what the key types; 1 when the press was accepted.
// Puts the pointer over the middle of the item `object_name` and, with `down`, holds the left button;
// 0 when the root is no window or the item is not in it.
int tessera_qt_point_at(void *root, const char *object_name, int down);
// Moves the pointer outside the window `root` and sends a leave event so hover ends;
// 0 when the root is no window.
int tessera_qt_leave_pointer(void *root);
// Opaque identity, including unnamed delegates. Region 1 is navigation and 2 is content.
uintptr_t tessera_qt_tab_focus(void *root, int start, int *region);
int tessera_qt_key(void *root, const char *object_name, int key, int modifiers, const char *text);
// Delivers the release of a key to the window `root`, which hands it to its focus item.
void tessera_qt_key_release(void *root, int key, int modifiers);
// Types a key into the active window `root` as the platform does: a shortcut that takes the press
// keeps it from the focus item. `tessera_qt_key` gives one press to both. 0 when `root` is not active.
int tessera_qt_type_key(void *root, int key, int modifiers, const char *text);
// The QML type name of the child of `root` named `object_name` (`FormSwitchDelegate`, not
// the generated `FormSwitchDelegate_QMLTYPE_3`) copied into `out`; -1 when there is none.
int tessera_qt_type_of(void *root, const char *object_name, char *out, int capacity);
// The accessible name (`Accessible.name`) of the child `object_name` of `root` as UTF-8 text;
// -1 when there is none.
int tessera_qt_accessible_name(void *root, const char *object_name, char *out, int capacity);
int tessera_qt_accessible_names(void *root, const char *object_name, char *out, int capacity);
// What the window `root` exposes to a screen reader, depth first, one tab-separated line each: depth,
// object name, role, disabled, checked (empty when it has no such state), value, name and
// description; -1 when `root` has no accessible interface.
int tessera_qt_accessible_dump(void *root, char *out, int capacity);
// As `tessera_qt_accessible_name` for the accessible description (`Accessible.description`).
int tessera_qt_accessible_description(void *root, const char *object_name, char *out, int capacity);
// How many buttons below the child `object_name` of `root` (`root` itself for an empty name;
// children and visual children, recursively) carry exactly `text` as their label.
int tessera_qt_count_buttons(void *root, const char *object_name, const char *text);
// The visible texts of the window `root` that are cut (`truncated`) and its visible views whose
// content is wider than they are, one line each, copied into `out`; -1 when `root` is no window.
int tessera_qt_cut_items(void *root, char *out, int capacity);
// The drawn texts of the window `root` with a line wider than their room, which no elision marks as
// cut, one line each; -1 when `root` is no window.
int tessera_qt_overflowing_texts(void *root, char *out, int capacity);
// The visible controls (buttons, text fields, combo and spin boxes, sliders) of the window
// `root` whose accessible name is empty, one line each; -1 when `root` is no window.
int tessera_qt_unnamed_controls(void *root, char *out, int capacity);
// Every visible item of the window `root`, depth first, one tab-separated line each: depth,
// class, object name, x, y, width, height (window coordinates), text, icon name and a
// flickable's vertical content offset (empty for other items); -1 when `root` is no window.
int tessera_qt_tree_dump(void *root, char *out, int capacity);
// Scrolls every visible flickable of the window `root` to its end; 0 when `root` is no window.
int tessera_qt_scroll_to_end(void *root);
// Scrolls the views above the item `name` until its centre is in their viewport; 0 when there is
// no such item.
int tessera_qt_scroll_to_item(void *root, const char *name);
// Renders the window `root` to a PNG file at `path` (what the reader would see). Returns 0
// when `root` is no window or the file cannot be written.
int tessera_qt_grab_png(void *root, const char *path);
// Renders the window `root` and counts its pixels into `out[0..4]`: width, height, distinct
// colors (counted up to 4096), and pixels that differ from the top-left one. Returns 0 when
// `root` is no window or the grab is empty.
int tessera_qt_grab_stats(void *root, int *out);
// Renders the item `object_name` of `root` alone (transparent behind it) and writes the pixel at
// (`x`, `y`), in the item's own coordinates, into `out[0..4]` as premultiplied alpha, red, green,
// blue. Returns 0 when there is no such item, it is empty, or the grab does not finish.
double tessera_qt_notice_contrast(void *root, const char *name);
int tessera_qt_item_pixel(void *root, const char *object_name, double x, double y, int *out);
int tessera_qt_item_rgba(void *root, const char *name, int width, int height, unsigned char *out);
double tessera_qt_item_scale(void *root, const char *name);
void tessera_qt_set_right_to_left(int on);
int tessera_qt_item_accessible_exposed(void *root, const char *name);
// How many visible QQuick items of the window `root` whose object name starts with `prefix`
// paint an opaque pixel of `0xRRGGBB` `rgb` (each channel within one step) where they lie in the
// rendered window; -1 when no such item is visible or the window does not render.
int tessera_qt_items_painting(void *root, const char *prefix, int rgb);
// The top-level window of the application named `object_name`, or null when there is none.
void *tessera_qt_top_window(const char *object_name);
// Whether the accessible interface of the child `object_name` is expanded (1), collapsed (0),
// or missing or not expandable (-1).
int tessera_qt_accessible_expanded(void *root, const char *object_name);
int tessera_qt_accessible_selected(void *root, const char *object_name);
// Presses the child as a screen reader does. 0: the child offers no press.
int tessera_qt_accessible_press(void *root, const char *object_name);
// The `QAccessible::Role` of the child `object_name` of `root`, or -1 when it is missing or
// has no accessible interface.
int tessera_qt_accessible_role(void *root, const char *object_name);
// Writes `x, y, width, height` of the QQuick item `object_name` in its window (logical pixels)
// to `out[4]`; 0 when the item is missing or has no window.
int tessera_qt_item_rect(void *root, const char *object_name, double *out);
// Whether an icon theme resolves `name` to an icon, without the unthemed fallback paths.
int tessera_qt_icon_resolves(const char *name);
// The window face, the ink over it and the ink of a link (`0xRRGGBB`, into `out[0..3]`) of the appearance `code` names
// on a desktop that draws `face` and `ink`; arguments as `tessera_qt_apply_scheme` takes them.
void tessera_qt_scheme_on_desktop(int code, tessera_qt_appearance fallback, int face, int ink,
                                  int high_contrast, int *out);
// Runs the event loop for `milliseconds`, so queued QML work finishes.
void tessera_qt_process_events(int milliseconds);
// Starts (1) or stops (0) recording the announcements the application sends to the screen
// reader, dropping what was recorded; while it records, the platform bridge hears none.
void tessera_qt_record_announcements(int on);
// The announcements recorded since the last call, one line each: the politeness (0 polite,
// 1 assertive), a tab and the message. Empties the record once copied.
int tessera_qt_take_announcements(char *out, int capacity);

#ifdef __cplusplus
}
#endif

#endif
