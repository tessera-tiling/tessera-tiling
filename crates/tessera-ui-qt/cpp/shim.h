// The few Qt calls the provider needs that cxx-qt-lib has no binding for: the application
// object, the shared QML engine, timers, descriptor watches and the clipboard. Everything is
// a plain C function over plain C data, so the Rust side declares it with `extern "C"` and
// no Qt type crosses the boundary. All of it runs on the thread that created the application.
#ifndef TESSERA_QT_SHIM_H
#define TESSERA_QT_SHIM_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// A callback of the Rust side: returns non-zero to be called again.
typedef int (*tessera_qt_tick)(void *context);
// Releases the context of a callback: called once, when the timer or watch is gone.
typedef void (*tessera_qt_release)(void *context);
// Calls that hand back text (`char *out, int capacity`) share one rule: they return the length
// of the text in bytes without the NUL, or -1 when there is none, and copy the text and a NUL
// into `out` only when `capacity` is greater than the length. A text of any length comes whole
// by calling again with a buffer of length + 1.

// Copies one RGBA frame into Qt's native image cache, keyed by an announcement id and frame.
int tessera_qt_swap_put(const char *key, const uint8_t *rgba, int width, int height, int length);
void tessera_qt_swap_clear(const char *prefix);
// Creates the QGuiApplication (once) and the shared QML engine. `args` are the process
// arguments, `desktop_file_name` the application id, `fallback_icon_name` the icon the core
// names for the window when the theme has none for the application id. Returns 0 when it
// cannot.
int tessera_qt_app_new(const char *const *args, int count, const char *desktop_file_name,
                       const char *fallback_icon_name);
// The accent of the platform theme in force, as `0xRRGGBB`.
int tessera_qt_highlight(void);
int tessera_qt_window_background(void);
void tessera_qt_set_window_background(int value);
int tessera_qt_window_text(void);
void tessera_qt_set_window_text(int value);
// The platform theme publishing another accent: `value` (`0xRRGGBB`) becomes the highlight.
void tessera_qt_set_highlight(int value);
// The platform theme's accent and the ink over it come back (the user accent is out).
void tessera_qt_restore_native_accent(void);
// The accent the application paints over the platform's: `highlight` and the ink over it,
// `text` (`0xRRGGBB`), become the highlight and the highlighted text.
void tessera_qt_paint_accent(int highlight, int text);
// The accent the platform publishes, as `0xRRGGBB`, whatever the application paints over it.
int tessera_qt_native_highlight(void);
// Calls `tick` (once the loop turns) each time the platform publishes another accent: the
// application palette changing under the application, or a theme change. Replaces the watch
// installed before. Returns 0 when there is no application to watch.
int tessera_qt_watch_palette(tessera_qt_tick tick, tessera_qt_release release, void *context);
// Deletes every object still waiting on `deleteLater`. The application is leaked, so a delete
// left pending at exit would run in Qt Core's static destructors, after Qt Gui is gone.
void tessera_qt_flush_deferred_deletes(void);
// The colours of one appearance as `0xRRGGBB` values: the window face, the ink over every face,
// the face of a field, the face of a control, the ink of a text that is weak or disabled, and the ink of a link.
typedef struct {
    int window;
    int ink;
    int field;
    int control;
    int weak_ink;
    int link;
} tessera_qt_appearance;
// Puts the appearance `code` names (0 System, 1 Light, 2 Dark) in force and publishes the
// window roles of that palette to Kirigami. `fallback` holds the colours of that appearance for
// a desktop that has none of its own.
void tessera_qt_apply_scheme(int code, tessera_qt_appearance fallback);
// Runs the event loop until `tessera_qt_quit`. The exit code of the loop.
int tessera_qt_exec(void);
void tessera_qt_quit(void);
// Adds the icon root `root` of the icons the extensions registered: its hicolor directory to
// the theme paths and its application icons to the fallback paths.
void tessera_qt_add_icon_root(const char *root);
// Puts Kirigami's translation catalog of the language `tag` (`pt-BR`) in force, in place of
// the one its plugin loads for the system locale, and retranslates the engine's QML.
void tessera_qt_set_language(const char *tag);

void tessera_qt_every(int milliseconds, tessera_qt_tick tick, tessera_qt_release release, void *context);
void tessera_qt_once(int milliseconds, tessera_qt_tick tick, tessera_qt_release release, void *context);
// Calls `tick` whenever `fd` is readable. Returns 0 when it cannot watch.
int tessera_qt_watch(int fd, tessera_qt_tick tick, tessera_qt_release release, void *context);

// Puts `text` on the clipboard.
void tessera_qt_clipboard_set(const char *text);
// Whether this process still owns the clipboard (a Wayland compositor cancels an offer made
// without an input serial a round trip after `tessera_qt_clipboard_set`).
int tessera_qt_clipboard_owned(void);

// Opens one native directory dialog owned by the preferences window. `done` is called once:
// code 1 when accepted (with any native local path bytes), 0 when cancelled, -1 when the dialog
// cannot be shown. The watcher reads the result every `poll_ms`. `initial` is a native path.
typedef void (*tessera_qt_folder_done)(void *context, int code, const char *path, int length);
void tessera_qt_choose_folder(const char *title, const char *initial, int initial_length,
                              int poll_ms, tessera_qt_folder_done done, void *context);

// Loads the QML file at `url` into the shared engine and returns its root object, or null
// when it fails to load (Qt prints why).
void *tessera_qt_load(const char *url);
void *tessera_qt_guard_root(void *root);
void *tessera_qt_guarded_root(void *guard);
void tessera_qt_free_root_guard(void *guard);
// As `tessera_qt_load`, with the int properties `names` of the root object set to `values`
// before it is created: the object has them from its first layout.
void *tessera_qt_load_with_int_properties(const char *url, int count, const char *const *names,
                                           const int *values);
// Copies the QML errors of the last failed `tessera_qt_load_with_int_properties` into `out`
// (NUL-terminated, only when it fits); returns their length in bytes.
int tessera_qt_load_error(char *out, int capacity);
// Calls `method(QString, int)` of `object` (the QML function of a root object).
int tessera_qt_invoke_text(void *object, const char *method, const char *text, int number);
// Calls the argument-less `method` of `object`.
int tessera_qt_invoke(void *object, const char *method);
// Sets the property `name` of the child `object_name` of `root` (or of `root` itself) from
// UTF-8 text; Qt converts it to the property's type. 0 when there is no such object or
// property.
int tessera_qt_set_text(void *root, const char *object_name, const char *name, const char *value);
// The platform window id of the QWindow `object`, 0 when it has none yet.
uint64_t tessera_qt_window_id(void *object);
// Only this rectangle of the QWindow `object`, in logical pixels, takes the mouse; nothing drawn
// changes (`input_area.cpp`).
void tessera_qt_set_input_area(void *object, int x, int y, int width, int height);
int tessera_qt_composited();
// The property `name` of the child `object_name` of `root` as UTF-8 text; -1 when there is
// no such object or property.
int tessera_qt_text_of(void *root, const char *object_name, const char *name, char *out, int capacity);
// Whether `root` carries a LayerShellQt attached object (a layer-shell surface).
int tessera_qt_has_layer_shell(void *root);
// The desktop entry id used by the compositor and the name of the current window icon.
int tessera_qt_desktop_file_name(char *out, int capacity);
int tessera_qt_window_icon_name(char *out, int capacity);
int tessera_qt_window_icon_is_null(void);
// The version of the Qt library in use (`6.8.1`), from `qVersion()`, copied into `out`: the
// run-time one, not the one built against. Needs no application object.

#ifdef __cplusplus
}
#endif

#ifdef __cplusplus
// What `shim.cpp` shares with `shim_probe.cpp`; C++ only, not part of the C interface above.
class QByteArray;
class QObject;
class QPalette;

namespace tessera_qt {
// The palette of the appearance `code` names, as `tessera_qt_apply_scheme` takes them, on a
// desktop that answers `theme` to the request for it.
QPalette palette_of_scheme(int code, const QPalette &theme, bool high_contrast,
                           const tessera_qt_appearance &fallback);
// Puts the icon theme of a host without a desktop in order (see `shim.cpp`).
void complete_icon_theme();
// The child `object_name` of `root` (`root` itself when it is so named), also searching the
// visual tree; null when there is none.
QObject *find(void *root, const char *object_name);
// Copies `bytes` and a NUL into `out` when they fit (`capacity` greater than their length), and
// returns their length either way: the one copy rule of the text calls above.
int copy_out(const QByteArray &bytes, char *out, int capacity);
} // namespace tessera_qt
#endif

#endif
