#include "shim.h"
#include <cmath>
#include "shim_probe.h"

#include <QtCore/QByteArray>
#include <QtCore/QByteArrayList>
#include <QtCore/QCoreApplication>
#include <QtCore/QEventLoop>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QMetaObject>
#include <QtCore/QMetaEnum>
#include <QtCore/QMetaProperty>
#include <QtCore/QObject>
#include <QtCore/QUrl>
#include <QtCore/QSet>
#include <QtCore/QTimer>
#include <QtGui/QAccessible>
#include <QtGui/QClipboard>
#include <QtGui/QColor>
#include <QtGui/QFont>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QImage>
#include <QtGui/QKeyEvent>
#include <QtGui/QMouseEvent>
#include <QtGui/QPalette>
#include <QtGui/QScreen>
#include <QtGui/QWindow>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QQuickItemGrabResult>

#include <cstdlib>
#include <functional>
#include <optional>
#include <vector>
#include <algorithm>

#include <KLocalizedString>

// Exported by QtGui for QtTest, without a public header: the input path of the platform.
extern Q_GUI_EXPORT void qt_handleKeyEvent(QWindow *window, QEvent::Type type, int key, Qt::KeyboardModifiers modifiers,
                                           const QString &text, bool repeated, ushort count);

using tessera_qt::complete_icon_theme;
using tessera_qt::copy_out;
using tessera_qt::find;

namespace {

bool is_button(const QObject *object) {
    for (auto *meta = object->metaObject(); meta; meta = meta->superClass()) {
        if (qstrcmp(meta->className(), "QQuickAbstractButton") == 0) {
            return true;
        }
    }
    return false;
}

// The buttons below `object` (its QObject children and its visual children, which a view's
// delegates are) whose `text` is `text`; each object is counted once.
int count_buttons(QObject *object, const QString &text, QSet<QObject *> &seen) {
    if (!object || seen.contains(object)) {
        return 0;
    }
    seen.insert(object);
    int count = is_button(object) && object->property("text").toString() == text ? 1 : 0;
    for (auto *child : object->children()) {
        count += count_buttons(child, text, seen);
    }
    if (auto *window = qobject_cast<QQuickWindow *>(object)) {
        count += count_buttons(window->contentItem(), text, seen);
    } else if (auto *item = qobject_cast<QQuickItem *>(object)) {
        for (auto *child : item->childItems()) {
            count += count_buttons(child, text, seen);
        }
    }
    return count;
}

// What `QAccessibleAnnouncementEvent`s said while a test records them: one line each, the
// politeness (`QAccessible::AnnouncementPoliteness`) then a tab and the message.
QByteArray announcements;

void record_announcement(QAccessibleEvent *event) {
    if (event->type() != QAccessible::Announcement) {
        return;
    }
    const auto *said = static_cast<QAccessibleAnnouncementEvent *>(event);
    announcements += QByteArray::number(int(said->politeness())) + '\t' +
                     said->message().toUtf8() + '\n';
}

} // namespace

extern "C" {

int tessera_qt_icon_resolves(const char *name) {
    complete_icon_theme();
    // KDE's icon loader, which Kirigami uses under Plasma, searches icon themes only: the
    // unthemed fallback paths are left out of the lookup, as it leaves them out.
    const QStringList fallback = QIcon::fallbackSearchPaths();
    QIcon::setFallbackSearchPaths({});
    const bool found = !QIcon::fromTheme(QString::fromUtf8(name)).isNull();
    QIcon::setFallbackSearchPaths(fallback);
    return found ? 1 : 0;
}

int tessera_qt_scheme_path(char *out, int capacity) {
    return copy_out(qApp->property("KDE_COLOR_SCHEME_PATH").toString().toUtf8(), out, capacity);
}

int tessera_qt_clipboard_text(char *out, int capacity) {
    auto *clipboard = QGuiApplication::clipboard();
    return clipboard ? copy_out(clipboard->text().toUtf8(), out, capacity) : -1;
}

int tessera_qt_translate_qt(const char *context, const char *text, char *out, int capacity) {
    return copy_out(QCoreApplication::translate(context, text).toUtf8(), out, capacity);
}

int tessera_qt_translate_ki18n(const char *domain, const char *text, char *out, int capacity) {
    return copy_out(ki18nd(domain, text).toString().toUtf8(), out, capacity);
}

int tessera_qt_set_bool(void *object, const char *name, int value) {
    auto *target = static_cast<QObject *>(object);
    return target && target->setProperty(name, value != 0) ? 1 : 0;
}

int tessera_qt_window_has_maximize_button(void *object) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(object));
    if (!window) {
        return -1;
    }
    return window->flags().testFlag(Qt::WindowMaximizeButtonHint) ? 1 : 0;
}

int tessera_qt_window_accepts_pointer(void *object) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(object));
    if (!window) {
        return -1;
    }
    return window->flags().testFlag(Qt::WindowTransparentForInput) ? 0 : 1;
}

int tessera_qt_window_is_tool(void *object) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(object));
    return window ? (window->type() == Qt::Tool ? 1 : 0) : -1;
}

int tessera_qt_window_accepts_keyboard(void *object) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(object));
    return window ? (window->flags().testFlag(Qt::WindowDoesNotAcceptFocus) ? 0 : 1) : -1;
}

int tessera_qt_window_is_maximized(void *object) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(object));
    if (!window) {
        return -1;
    }
    return window->visibility() == QWindow::Maximized ? 1 : 0;
}

int tessera_qt_window_is_fullscreen(void *object) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(object));
    if (!window) {
        return -1;
    }
    return window->visibility() == QWindow::FullScreen ? 1 : 0;
}

int tessera_qt_window_is_active(void *object) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(object));
    if (!window || !window->isVisible()) {
        return -1;
    }
    return window->isActive() ? 1 : 0;
}

namespace {

class KeyTrace final : public QObject {
public:
    QByteArrayList lines;
    struct Entry {
        int type;
        int key;
        QWindow *win;
        bool spontaneous;
    };
    QList<Entry> entries;

protected:
    bool eventFilter(QObject *watched, QEvent *event) override {
        const auto type = event->type();
        if (type == QEvent::KeyPress || type == QEvent::KeyRelease || type == QEvent::ShortcutOverride
            || type == QEvent::Shortcut) {
            const int key = type == QEvent::Shortcut ? 0 : static_cast<QKeyEvent *>(event)->key();
            // The receiving surface at capture: a window itself, or the window showing a
            // watched item. An object name is not compared: names repeat across windows.
            QWindow *win = nullptr;
            if (auto *window = qobject_cast<QWindow *>(watched)) {
                win = window;
            } else if (auto *item = qobject_cast<QQuickItem *>(watched)) {
                win = item->window();
            }
            entries << Entry{int(type), key, win, event->spontaneous()};
            lines << QByteArray::number(int(type)) + " key " + QByteArray::number(key, 16) + " to "
                    + watched->metaObject()->className() + " '" + watched->objectName().toUtf8() + "'"
                    + (event->spontaneous() ? " spontaneous" : "");
        }
        return false;
    }
};

KeyTrace *g_key_trace = nullptr;

// The window `root` shows in: the window itself, or the window showing the item.
static QWindow *trace_window_of(void *root) {
    auto *object = static_cast<QObject *>(root);
    if (auto *window = qobject_cast<QWindow *>(object)) {
        return window;
    }
    if (auto *item = qobject_cast<QQuickItem *>(object)) {
        return item->window();
    }
    return nullptr;
}

} // namespace

int tessera_qt_key_trace(int on, char *out, int capacity) {
    if (on) {
        if (!g_key_trace) {
            g_key_trace = new KeyTrace;
        }
        g_key_trace->lines.clear();
        g_key_trace->entries.clear();
        QCoreApplication::instance()->installEventFilter(g_key_trace);
        return 0;
    }
    if (!g_key_trace) {
        return -1;
    }
    QCoreApplication::instance()->removeEventFilter(g_key_trace);
    const int length = copy_out(g_key_trace->lines.join('\n'), out, capacity);
    // The caller asks again with a larger buffer when the record does not fit.
    if (length < capacity) {
        delete g_key_trace;
        g_key_trace = nullptr;
    }
    return length;
}

// Whether the running record holds the injected Shift press and later release, both
// compositor-delivered (`spontaneous`) to the window `root` shows in. Pointer equality
// against the `QWindow` taken at event capture: never an object name. Peeks: the record
// keeps running so a press and release split across pumps still pair.
int tessera_qt_key_shift_pair_for(void *root) {
    if (!g_key_trace) {
        return 0;
    }
    QWindow *expected = trace_window_of(root);
    if (!expected) {
        return 0;
    }
    constexpr int shift = 0x01000020;
    bool press = false;
    for (const auto &entry : g_key_trace->entries) {
        if (entry.win != expected || !entry.spontaneous || entry.key != shift) {
            continue;
        }
        if (!press && entry.type == int(QEvent::KeyPress)) {
            press = true;
        } else if (press && entry.type == int(QEvent::KeyRelease)) {
            return 1;
        }
    }
    return 0;
}

int tessera_qt_windows(char *out, int capacity) {
    QByteArrayList lines;
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        lines << window->objectName().toUtf8() + " " + window->metaObject()->className()
                + (window->isVisible() ? " shown" : " hidden") + (window->isActive() ? " active" : "")
                + (window == QGuiApplication::focusWindow() ? " focus" : "");
    }
    return copy_out(lines.join('\n'), out, capacity);
}

int tessera_qt_emit(void *root, const char *object_name, const char *method) {
    auto *object = find(root, object_name);
    return object && QMetaObject::invokeMethod(object, method, Qt::DirectConnection) ? 1 : 0;
}

int tessera_qt_emit_int(void *root, const char *object_name, const char *method, int value) {
    auto *object = find(root, object_name);
    return object && QMetaObject::invokeMethod(object, method, Qt::DirectConnection, Q_ARG(int, value)) ? 1 : 0;
}

int tessera_qt_activate(void *root, const char *object_name, int index) {
    auto *object = find(root, object_name);
    return object && QMetaObject::invokeMethod(object, "activated", Qt::DirectConnection, Q_ARG(int, index)) ? 1 : 0;
}

// Opaque identity, including unnamed delegates. Region 1 is navigation and 2 is content.
uintptr_t tessera_qt_tab_focus(void *root, int start, int *region) {
    auto *window = qobject_cast<QQuickWindow *>(static_cast<QObject *>(root));
    auto *list = qobject_cast<QQuickItem *>(find(root, "sections"));
    if (!window || !list) {
        return 0;
    }
    if (start) {
        list->forceActiveFocus();
    }
    auto *focus = window->activeFocusItem();
    for (auto *item = focus; item; item = item->parentItem()) {
        if (item == list) {
            *region = 1;
        } else if (item != focus && item->objectName() == QStringLiteral("page-column")) {
            *region = 2;
        }
    }
    return reinterpret_cast<uintptr_t>(focus);
}

int tessera_qt_key(void *root, const char *object_name, int key, int modifiers, const char *text) {
    // No name: the window itself, which hands the press to its focus item and, when the item
    // lets it pass, moves the focus on (Tab).
    auto *object = *object_name ? find(root, object_name) : static_cast<QObject *>(root);
    if (!object) {
        return 0;
    }
    QKeyEvent event(QEvent::KeyPress, key, Qt::KeyboardModifiers(modifiers), QString::fromUtf8(text));
    event.setAccepted(true);
    QCoreApplication::sendEvent(object, &event);
    return event.isAccepted() ? 1 : 0;
}

int tessera_qt_type_key(void *root, int key, int modifiers, const char *text) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(root));
    if (!window || !window->isActive()) {
        return 0;
    }
    for (const auto type : {QEvent::KeyPress, QEvent::KeyRelease}) {
        qt_handleKeyEvent(window, type, key, Qt::KeyboardModifiers(modifiers), QString::fromUtf8(text), false, 1);
    }
    return 1;
}

void tessera_qt_key_release(void *root, int key, int modifiers) {
    QKeyEvent event(QEvent::KeyRelease, key, Qt::KeyboardModifiers(modifiers));
    QCoreApplication::sendEvent(static_cast<QObject *>(root), &event);
}

int tessera_qt_point_at(void *root, const char *object_name, int down) {
    auto *window = qobject_cast<QQuickWindow *>(static_cast<QObject *>(root));
    auto *item = qobject_cast<QQuickItem *>(find(root, object_name));
    if (!window || !item || item->window() != window) {
        return 0;
    }
    const QPointF at = item->mapToScene(QPointF(item->width() / 2, item->height() / 2));
    const QPointF global = window->mapToGlobal(at);
    QMouseEvent move(QEvent::MouseMove, at, global, Qt::NoButton, Qt::NoButton, Qt::NoModifier);
    QCoreApplication::sendEvent(window, &move);
    if (down) {
        QMouseEvent press(QEvent::MouseButtonPress, at, global, Qt::LeftButton, Qt::LeftButton, Qt::NoModifier);
        QCoreApplication::sendEvent(window, &press);
        if (down == 2) {
            QMouseEvent release(QEvent::MouseButtonRelease, at, global, Qt::LeftButton, Qt::NoButton, Qt::NoModifier);
            QCoreApplication::sendEvent(window, &release);
        }
    }
    return 1;
}

int tessera_qt_leave_pointer(void *root) {
    auto *window = qobject_cast<QQuickWindow *>(static_cast<QObject *>(root));
    if (!window) {
        return 0;
    }
    const QPointF outside(-1, -1);
    const QPointF global = window->mapToGlobal(outside);
    QMouseEvent move(QEvent::MouseMove, outside, global, Qt::NoButton, Qt::NoButton, Qt::NoModifier);
    QCoreApplication::sendEvent(window, &move);
    QEvent leave(QEvent::Leave);
    QCoreApplication::sendEvent(window, &leave);
    return 1;
}

int tessera_qt_type_of(void *root, const char *object_name, char *out, int capacity) {
    auto *object = find(root, object_name);
    if (!object) {
        return -1;
    }
    // A QML type is registered as `Name`; an instance of a QML file is `Name_QMLTYPE_n`
    // and a derived one `Name_QML_n`.
    QByteArray name = object->metaObject()->className();
    for (const char *marker : {"_QMLTYPE_", "_QML_"}) {
        const auto position = name.indexOf(marker);
        if (position >= 0) {
            name.truncate(position);
        }
    }
    return copy_out(name, out, capacity);
}

static int accessible_text(void *root, const char *object_name, QAccessible::Text text, char *out,
                           int capacity) {
    auto *object = find(root, object_name);
    if (!object) {
        return -1;
    }
    QAccessibleInterface *interface = QAccessible::queryAccessibleInterface(object);
    if (!interface) {
        return -1;
    }
    return copy_out(interface->text(text).toUtf8(), out, capacity);
}

int tessera_qt_accessible_name(void *root, const char *object_name, char *out, int capacity) {
    return accessible_text(root, object_name, QAccessible::Name, out, capacity);
}

// One line for `item` and one for each part below it, without the parts a reader never meets.
static void describe_accessible(QAccessibleInterface *item, int depth, QByteArrayList &lines) {
    const QAccessible::State state = item->state();
    if (!state.invisible) {
        const auto field = [](QString text) {
            return text.replace('\t', ' ').replace('\n', ' ').toUtf8();
        };
        auto *number = item->valueInterface();
        const QString value =
            number ? number->currentValue().toString() : item->text(QAccessible::Value);
        const QByteArrayList fields{
            QByteArray::number(depth),
            field(item->object() ? item->object()->objectName() : QString()),
            QByteArray::number(static_cast<int>(item->role())),
            state.disabled ? "1" : "0",
            !state.checkable ? "" : state.checked ? "1" : "0",
            field(value),
            field(item->text(QAccessible::Name)),
            field(item->text(QAccessible::Description)),
        };
        lines.append(fields.join('\t'));
    }
    for (int index = 0, count = item->childCount(); index < count; ++index) {
        if (auto *child = item->child(index)) {
            describe_accessible(child, depth + 1, lines);
        }
    }
}

int tessera_qt_accessible_dump(void *root, char *out, int capacity) {
    auto *window = QAccessible::queryAccessibleInterface(static_cast<QObject *>(root));
    if (!window) {
        return -1;
    }
    QByteArrayList lines;
    describe_accessible(window, 0, lines);
    return copy_out(lines.join('\n'), out, capacity);
}

static void collect_accessible_names(QAccessibleInterface *item, QByteArrayList &names) {
    if (!item || item->state().invisible) {
        return;
    }
    const auto name = item->text(QAccessible::Name).toUtf8();
    if (!name.isEmpty()) {
        names.append(name);
    }
    for (int index = 0, count = item->childCount(); index < count; ++index) {
        collect_accessible_names(item->child(index), names);
    }
}

int tessera_qt_accessible_names(void *root, const char *object_name, char *out, int capacity) {
    auto *object = find(root, object_name);
    if (!object) {
        return -1;
    }
    QByteArrayList names;
    collect_accessible_names(QAccessible::queryAccessibleInterface(object), names);
    return copy_out(names.join('\n'), out, capacity);
}

int tessera_qt_accessible_description(void *root, const char *object_name, char *out, int capacity) {
    return accessible_text(root, object_name, QAccessible::Description, out, capacity);
}

int tessera_qt_count_buttons(void *root, const char *object_name, const char *text) {
    auto *object = *object_name ? find(root, object_name) : static_cast<QObject *>(root);
    QSet<QObject *> seen;
    return object ? count_buttons(object, QString::fromUtf8(text), seen) : 0;
}

// Calls `visit` on every visible item below `item` in the visual tree, `item` included; a
// `false` from `visit` skips the item's children.
static void each_visible(QQuickItem *item, const std::function<bool(QQuickItem *)> &visit) {
    if (!item || !item->isVisible() || !visit(item)) {
        return;
    }
    for (auto *child : item->childItems()) {
        each_visible(child, visit);
    }
}

// How a report names `item`: its class, the nearest object name up its parents and its text.
static QByteArray describe(QQuickItem *item) {
    QString name;
    for (auto *at = item; at && name.isEmpty(); at = at->parentItem()) {
        name = at->objectName();
    }
    return QByteArray(item->metaObject()->className()) + " in " + name.toUtf8() + ": " +
           item->property("text").toString().toUtf8();
}

// The lines `check` reports for the visible items of the window `root`, joined by newlines.
static int report_visible(void *root, char *out, int capacity,
                          const std::function<bool(QQuickItem *, QByteArrayList &)> &check) {
    auto *window = qobject_cast<QQuickWindow *>(static_cast<QObject *>(root));
    if (!window) {
        return -1;
    }
    QByteArrayList lines;
    each_visible(window->contentItem(), [&](QQuickItem *item) { return check(item, lines); });
    return copy_out(lines.join('\n'), out, capacity);
}

int tessera_qt_cut_items(void *root, char *out, int capacity) {
    return report_visible(root, out, capacity, [](QQuickItem *item, QByteArrayList &lines) {
        if (item->inherits("QQuickText") && item->property("truncated").toBool()) {
            lines << describe(item);
        } else if (item->inherits("QQuickFlickable") &&
                   item->property("contentWidth").toReal() > item->width() + 1) {
            lines << describe(item) + " scrolls sideways";
        }
        return true;
    });
}

int tessera_qt_overflowing_texts(void *root, char *out, int capacity) {
    return report_visible(root, out, capacity, [](QQuickItem *item, QByteArrayList &lines) {
        if (item->opacity() == 0) {
            return false;
        }
        const auto number = [item](const char *name) { return item->property(name).toReal(); };
        if (item->inherits("QQuickText") &&
            number("contentWidth") >
                item->width() - number("leftPadding") - number("rightPadding") + 1) {
            lines << describe(item);
        }
        return true;
    });
}

// Whether `item` opted out of the accessibility tree (`Accessible.ignored: true`): a reader never
// meets it, so it needs no name (the indicator inside a named delegate is such an item).
static bool accessibility_ignored(QQuickItem *item) {
    for (auto *child : item->children()) {
        if (qstrcmp(child->metaObject()->className(), "QQuickAccessibleAttached") == 0) {
            return child->property("ignored").toBool();
        }
    }
    return false;
}

int tessera_qt_unnamed_controls(void *root, char *out, int capacity) {
    return report_visible(root, out, capacity, [](QQuickItem *item, QByteArrayList &lines) {
        const bool editable = (item->inherits("QQuickTextInput") || item->inherits("QQuickTextEdit")) &&
                              !item->property("readOnly").toBool();
        // A combo box's or spin box's own text field is part of the control, not a second one.
        const bool compound = item->inherits("QQuickComboBox") || item->inherits("QQuickSpinBox");
        // KDE's key sequence control is one control, named on its own item; its buttons are parts.
        if (QByteArray(item->metaObject()->className()).startsWith("KeySequenceItem")) {
            return false;
        }
        if ((editable || compound || is_button(item) || item->inherits("QQuickSlider")) &&
            !accessibility_ignored(item)) {
            QAccessibleInterface *interface = QAccessible::queryAccessibleInterface(item);
            if (!interface || interface->text(QAccessible::Name).trimmed().isEmpty()) {
                lines << describe(item);
            }
        }
        return !compound;
    });
}

// The icon source of `item`: a QML Image or Kirigami icon's source, or a control's icon name.
static QString icon_name(QQuickItem *item) {
    const QVariant source = item->property("source");
    if ((item->inherits("QQuickImage") ||
         QByteArray(item->metaObject()->className()).contains("Icon")) &&
        source.isValid()) {
        return source.toString();
    }
    const QVariant icon = item->property("icon");
    // A Qt control holds its icon as a gadget, a Kirigami message as an object.
    if (icon.metaType().flags().testFlag(QMetaType::PointerToQObject)) {
        const auto *group = icon.value<QObject *>();
        return group ? group->property("name").toString() : QString();
    }
    const QMetaObject *gadget = icon.isValid() ? icon.metaType().metaObject() : nullptr;
    const int index = gadget ? gadget->indexOfProperty("name") : -1;
    return index < 0 ? QString() : gadget->property(index).readOnGadget(icon.constData()).toString();
}

// Empty sources and URLs outside QML Image are not evidence of a loaded or failed icon. The icon of
// an extension is the path of its file.
static std::optional<bool> icon_loaded(QQuickItem *item, const QByteArray &icon) {
    if (icon.isEmpty()) {
        return std::nullopt;
    }
    if (item->inherits("QQuickImage")) {
        const int index = item->metaObject()->indexOfProperty("status");
        if (index < 0) {
            return std::nullopt;
        }
        const QMetaProperty status_property = item->metaObject()->property(index);
        const char *status = status_property.enumerator().valueToKey(item->property("status").toInt());
        if (status && qstrcmp(status, "Ready") == 0) {
            return true;
        }
        if (status && qstrcmp(status, "Error") == 0) {
            return false;
        }
        return std::nullopt;
    }
    if (icon.startsWith('/')) {
        return !QImage(QString::fromUtf8(icon)).isNull();
    }
    const QUrl source(QString::fromUtf8(icon));
    if (!source.scheme().isEmpty() || icon.contains('/')) {
        return std::nullopt;
    }
    return tessera_qt_icon_resolves(icon.constData()) != 0;
}
// The rendered size of the font of `item`, in px (empty when it names none). A point size
// becomes px through the dots per inch of the screen showing it (96 when there is none),
// the same rule the GTK measure uses; a pixel size is already px.
static QByteArray font_px(QQuickItem *item) {
    const QVariant styled = item->property("font");
    if (!styled.isValid() || !styled.canConvert<QFont>()) {
        return QByteArray();
    }
    const QFont font = qvariant_cast<QFont>(styled);
    if (font.pixelSize() > 0) {
        return QByteArray::number(font.pixelSize());
    }
    const qreal points = font.pointSizeF();
    if (!(points > 0)) {
        return QByteArray();
    }
    qreal dpi = 96.0;
    if (QWindow *window = item->window()) {
        if (QScreen *screen = window->screen()) {
            dpi = screen->logicalDotsPerInch();
        }
    }
    if (!(dpi > 0)) {
        dpi = 96.0;
    }
    return QByteArray::number(points * dpi / 72.0);
}
// A QML `color` read through `name` on `object`, as `r,g,b,a` in 0-255 (the adapter splits on
// commas); empty when the property names no color. Only true QColors count: a string or a number
// a binding holds is not the painted value.
static QByteArray color_property(const QObject *object, const char *name) {
    const QVariant value = object ? object->property(name) : QVariant();
    if (value.metaType() != QMetaType::fromType<QColor>()) {
        return QByteArray();
    }
    const QColor color = qvariant_cast<QColor>(value);
    if (!color.isValid()) {
        return QByteArray();
    }
    return QByteArray::number(color.red()) + ',' + QByteArray::number(color.green()) + ',' +
           QByteArray::number(color.blue()) + ',' + QByteArray::number(color.alpha());
}
static bool is_text_item(const QObject *object) {
    return object && (object->inherits("QQuickText") || object->inherits("QQuickTextEdit") ||
                      object->inherits("QQuickTextInput"));
}
// The ink of `item`: the `color` of a text item, or of the label a control draws (its
// `contentItem`); empty when the item draws no text of its own.
static QByteArray foreground_color(QQuickItem *item) {
    if (is_text_item(item)) {
        return color_property(item, "color");
    }
    if (QObject *label = item->property("contentItem").value<QObject *>()) {
        if (is_text_item(label)) {
            return color_property(label, "color");
        }
    }
    return QByteArray();
}
// Where a text item draws its text in the window, how wide, and the width that Qt needs to draw it whole:
// three columns, empty for any other item. A wrapped text needs the lines it has.
static QByteArray text_extent(QQuickItem *item, qreal left) {
    if (!is_text_item(item)) {
        return QByteArrayLiteral("\t\t");
    }
    const qreal start = item->property("leftPadding").toReal();
    const qreal room = item->width() - start - item->property("rightPadding").toReal();
    const qreal content = item->property("contentWidth").toReal();
    const bool wrapped = item->property("lineCount").toInt() > 1;
    const qreal need = item->inherits("QQuickText") && !wrapped
        ? item->property("implicitWidth").toReal() - item->width() + room : content;
    const qreal drawn = std::min(content, room);
    const int side = item->property("effectiveHorizontalAlignment").toInt();
    const qreal before = side & Qt::AlignHCenter ? (room - drawn) / 2 : side & Qt::AlignRight ? room - drawn : 0;
    return QByteArray::number(left + start + before) + '\t' + QByteArray::number(drawn) + '\t' + QByteArray::number(need);
}
// The face of `item`: its own `fill` (the card convention), the `color` of a rectangle, or the
// `color` of the face a control draws (`background`, then `indicator`); empty when the item
// paints no face of its own. A text item's `color` is its ink, never its face. The window
// (depth 0) draws its face from the style, out of the item tree: its `palette` names the
// painted window color once no `background` item covers it.
static QByteArray fill_color(QQuickItem *item, int depth) {
    if (QByteArray fill = color_property(item, "fill"); !fill.isEmpty()) {
        return fill;
    }
    if (item->inherits("QQuickRectangle") && !is_text_item(item)) {
        if (QByteArray face = color_property(item, "color"); !face.isEmpty()) {
            return face;
        }
    }
    for (const char *part : {"background", "indicator"}) {
        QObject *face = item->property(part).value<QObject *>();
        if (face && !is_text_item(face)) {
            if (QByteArray fill = color_property(face, "color"); !fill.isEmpty()) {
                return fill;
            }
        }
    }
    if (depth == 0) {
        if (QQuickWindow *window = item->window()) {
            QObject *face = window->property("background").value<QObject *>();
            if (face && !is_text_item(face)) {
                if (QByteArray fill = color_property(face, "color"); !fill.isEmpty()) {
                    return fill;
                }
            }
            if (QObject *palette = window->property("palette").value<QObject *>()) {
                return color_property(palette, "window");
            }
        }
    }
    return QByteArray();
}

// The corner radius `item` paints (empty when it names none): its own `radius`
// first — card segments are plain items carrying the token — then the
// `background` rectangle a control paints through (a QQC2 button carries no
// radius of its own; its background rectangle does, and the gate matches the
// button row, never that rectangle on its own).
static QByteArray corner_radius(QQuickItem *item) {
    const auto radius_of = [](QObject *at) {
        const QVariant styled = at ? at->property("radius") : QVariant();
        const QMetaType type = styled.metaType();
        if (type != QMetaType::fromType<qreal>() && type != QMetaType::fromType<int>()) {
            return QByteArray();
        }
        return QByteArray::number(styled.toReal());
    };
    if (QByteArray own = radius_of(item); !own.isEmpty()) {
        return own;
    }
    return radius_of(item->property("background").value<QObject *>());
}

static void dump_item(QQuickItem *item, QQuickItem *content, int depth, QByteArrayList &lines) {
    if (!item || !item->isVisible()) {
        return;
    }
    const QPointF at = item->mapToItem(content, QPointF(0, 0));
    const bool flickable = item->inherits("QQuickFlickable");
    const auto clean = [](QString text) {
        return text.replace('\t', ' ').replace('\n', ' ').toUtf8();
    };
    const QByteArray icon = clean(icon_name(item));
    const auto loaded = icon_loaded(item, icon);
    const QByteArray loaded_field = loaded ? QByteArray::number(*loaded ? 1 : 0) : QByteArray();
    auto *accessible = QAccessible::queryAccessibleInterface(item);
    const QJsonArray name_value{accessible ? QJsonValue(accessible->text(QAccessible::Name)) : QJsonValue(QJsonValue::Null)};
    const QByteArray name_json = QJsonDocument(name_value).toJson(QJsonDocument::Compact);
    const QByteArray accessible_name = name_json.mid(1, name_json.size() - 2);
    lines <<  QByteArray::number(depth) + '\t' + item->metaObject()->className() + '\t' +
                 item->objectName().toUtf8() + '\t' + QByteArray::number(at.x()) + '\t' +
                 QByteArray::number(at.y()) + '\t' + QByteArray::number(item->width()) + '\t' +
                 QByteArray::number(item->height()) + '\t' +
                 clean(item->property("text").toString()) + '\t' + icon + '\t' +
                 (flickable ? QByteArray::number(item->property("contentY").toReal()) : QByteArray()) + '\t' +
                 font_px(item) + '\t' + foreground_color(item) + '\t' + fill_color(item, depth) + '\t' + corner_radius(item) + '\t' +
                 loaded_field + '\t' + text_extent(item, at.x()) + '\t' + accessible_name;
    for (auto *child : item->childItems()) {
        dump_item(child, content, depth + 1, lines);
    }
}

int tessera_qt_tree_dump(void *root, char *out, int capacity) {
    auto *window = qobject_cast<QQuickWindow *>(static_cast<QObject *>(root));
    if (!window) {
        return -1;
    }
    QByteArrayList lines;
    dump_item(window->contentItem(), window->contentItem(), 0, lines);
    return copy_out(lines.join('\n'), out, capacity);
}

int tessera_qt_scroll_to_end(void *root) {
    auto *window = qobject_cast<QQuickWindow *>(static_cast<QObject *>(root));
    if (!window) {
        return 0;
    }
    each_visible(window->contentItem(), [](QQuickItem *item) {
        if (item->inherits("QQuickFlickable")) {
            const qreal end = item->property("contentHeight").toReal() - item->height();
            if (end > 0) {
                item->setProperty("contentY", end);
            }
        }
        return true;
    });
    return 1;
}

int tessera_qt_scroll_to_item(void *root, const char *name) {
    auto *item = qobject_cast<QQuickItem *>(find(root, name));
    if (!item || !item->window()) {
        return 0;
    }
    for (auto *view = item->parentItem(); view; view = view->parentItem()) {
        if (!view->inherits("QQuickFlickable")) {
            continue;
        }
        const qreal y = item->mapToItem(view, QPointF(item->width() / 2, item->height() / 2)).y();
        if (y < 0 || y >= view->height()) {
            const qreal current = view->property("contentY").toReal();
            const qreal end = std::max(0.0, view->property("contentHeight").toReal() - view->height());
            view->setProperty("contentY", std::clamp(current + y - view->height() / 2, 0.0, end));
        }
    }
    return 1;
}

int tessera_qt_grab_png(void *root, const char *path) {
    auto *window = qobject_cast<QQuickWindow *>(static_cast<QObject *>(root));
    if (!window) {
        return 0;
    }
    return window->grabWindow().save(QString::fromUtf8(path), "PNG") ? 1 : 0;
}

int tessera_qt_grab_stats(void *root, int *out) {
    auto *window = qobject_cast<QQuickWindow *>(static_cast<QObject *>(root));
    if (!window || !out) {
        return 0;
    }
    const QImage image = window->grabWindow().convertToFormat(QImage::Format_ARGB32);
    if (image.isNull()) {
        return 0;
    }
    constexpr int max_colors = 4096;
    QSet<QRgb> colors;
    const QRgb background = image.pixel(0, 0);
    int foreground = 0;
    for (int y = 0; y < image.height(); ++y) {
        const auto *row = reinterpret_cast<const QRgb *>(image.constScanLine(y));
        for (int x = 0; x < image.width(); ++x) {
            if (colors.size() < max_colors) {
                colors.insert(row[x]);
            }
            if (row[x] != background) {
                ++foreground;
            }
        }
    }
    out[0] = image.width();
    out[1] = image.height();
    out[2] = static_cast<int>(colors.size());
    out[3] = foreground;
    return 1;
}

static QQuickItem *message_icon(QQuickItem *item) {
    if (!item || !item->isVisible())
        return nullptr;
    if (QByteArray(item->metaObject()->className()).contains("Icon") &&
        item->property("source").isValid() && item->width() > 0)
        return item;
    for (auto *child : item->childItems())
        if (auto *icon = message_icon(child))
            return icon;
    return nullptr;
}

static double luminance(QRgb value) {
    const auto linear = [](int channel) {
        const double c = channel / 255.0;
        return c <= 0.04045 ? c / 12.92 : std::pow((c + 0.055) / 1.055, 2.4);
    };
    return 0.2126 * linear(qRed(value)) + 0.7152 * linear(qGreen(value)) +
           0.0722 * linear(qBlue(value));
}

double tessera_qt_notice_contrast(void *root, const char *name) {
    auto *icon = message_icon(qobject_cast<QQuickItem *>(find(root, name)));
    if (!icon || !icon->window())
        return 0;
    auto *window = icon->window();
    const auto image = window->grabWindow().convertToFormat(QImage::Format_ARGB32);
    const auto scene = icon->mapRectToScene(icon->boundingRect());
    const qreal scale = image.width() / std::max<qreal>(1, window->width());
    const auto rect = QRectF(scene.x() * scale, scene.y() * scale, scene.width() * scale,
                             scene.height() * scale).toAlignedRect();
    if (rect.isEmpty() || !image.rect().contains(rect.adjusted(0, 0, 2, 0)))
        return 0;
    const double ground = luminance(image.pixel(rect.right() + 2, rect.center().y())) + 0.05;
    double peak = 1;
    for (int y = rect.top(); y <= rect.bottom(); ++y)
        for (int x = rect.left(); x <= rect.right(); ++x) {
            const double ink = luminance(image.pixel(x, y)) + 0.05;
            peak = std::max(peak, std::max(ink, ground) / std::min(ink, ground));
        }
    return peak;
}

int tessera_qt_item_pixel(void *root, const char *object_name, double x, double y, int *out) {
    auto *item = qobject_cast<QQuickItem *>(find(root, object_name));
    if (!item || !out || item->width() <= 0 || item->height() <= 0) {
        return 0;
    }
    // The item alone, over nothing: its own pixels, whatever lies behind it in the window.
    const QSharedPointer<QQuickItemGrabResult> grab = item->grabToImage();
    if (!grab) {
        return 0;
    }
    QEventLoop loop;
    QObject::connect(grab.data(), &QQuickItemGrabResult::ready, &loop, &QEventLoop::quit);
    QTimer::singleShot(5000, &loop, &QEventLoop::quit);
    loop.exec();
    const QImage image = grab->image().convertToFormat(QImage::Format_ARGB32_Premultiplied);
    if (image.isNull()) {
        return 0;
    }
    const int px = std::clamp(static_cast<int>(x * image.width() / item->width()), 0, image.width() - 1);
    const int py = std::clamp(static_cast<int>(y * image.height() / item->height()), 0, image.height() - 1);
    // The raw premultiplied value: `QImage::pixel` would divide the alpha out.
    const QRgb pixel = reinterpret_cast<const QRgb *>(image.constScanLine(py))[px];
    out[0] = qAlpha(pixel);
    out[1] = qRed(pixel);
    out[2] = qGreen(pixel);
    out[3] = qBlue(pixel);
    return 1;
}

int tessera_qt_item_accessible_exposed(void *root, const char *name) {
    auto *target = find(root, name);
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(root));
    if (!target || !window) return -1;
    auto *accessible = QAccessible::queryAccessibleInterface(window);
    if (!accessible) return -1;
    QSet<QAccessibleInterface *> seen;
    std::vector<QAccessibleInterface *> pending{accessible};
    while (!pending.empty()) {
        auto *item = pending.back();
        pending.pop_back();
        if (!item || seen.contains(item)) continue;
        seen.insert(item);
        if (item->object() == target) return 1;
        for (int i = 0; i < item->childCount(); ++i) pending.push_back(item->child(i));
    }
    return 0;
}

double tessera_qt_item_scale(void *root, const char *name) {
    auto *item = qobject_cast<QQuickItem *>(find(root, name));
    return item && item->window() ? item->window()->effectiveDevicePixelRatio() : 0;
}

void tessera_qt_set_right_to_left(int on) {
    QGuiApplication::setLayoutDirection(on ? Qt::RightToLeft : Qt::LeftToRight);
}

int tessera_qt_item_rgba(void *root, const char *name, int width, int height, unsigned char *out) {
    auto *item = qobject_cast<QQuickItem *>(find(root, name));
    if (!item || !item->window() || !out || width <= 0 || height <= 0) return 0;
    const auto scale = item->window()->effectiveDevicePixelRatio();
    if (width != qRound(item->width() * scale) || height != qRound(item->height() * scale)) return 0;
    const auto grab = item->grabToImage(QSize(qRound(item->width()), qRound(item->height())));
    if (!grab) return 0;
    QEventLoop loop;
    QObject::connect(grab.data(), &QQuickItemGrabResult::ready, &loop, &QEventLoop::quit);
    QTimer::singleShot(5000, &loop, &QEventLoop::quit);
    loop.exec();
    const auto image = grab->image().convertToFormat(QImage::Format_RGBA8888);
    if (image.isNull() || image.width() != width || image.height() != height) return 0;
    for (int y = 0; y < height; ++y)
        std::copy_n(image.constScanLine(y), width * 4, out + y * width * 4);
    return 1;
}

// The visible items below `item` whose object name starts with `prefix`, depth first.
static void items_named(QQuickItem *item, const QString &prefix, std::vector<QQuickItem *> &out) {
    if (!item) {
        return;
    }
    for (auto *child : item->childItems()) {
        if (!child->isVisible()) {
            continue;
        }
        if (child->objectName().startsWith(prefix) && child->width() > 0 && child->height() > 0) {
            out.push_back(child);
        }
        items_named(child, prefix, out);
    }
}

int tessera_qt_items_painting(void *root, const char *prefix, int rgb) {
    auto *window = qobject_cast<QQuickWindow *>(static_cast<QObject *>(root));
    if (!window) {
        return -1;
    }
    std::vector<QQuickItem *> items;
    items_named(window->contentItem(), QString::fromUtf8(prefix), items);
    if (items.empty()) {
        return -1;
    }
    // The window as it renders now: each item is read where it lies in it.
    const QImage image = window->grabWindow().convertToFormat(QImage::Format_ARGB32);
    if (image.isNull()) {
        return -1;
    }
    const qreal scale = image.width() / std::max<qreal>(1.0, window->width());
    const int red = (rgb >> 16) & 0xFF, green = (rgb >> 8) & 0xFF, blue = rgb & 0xFF;
    const auto near = [](int a, int b) { return std::abs(a - b) <= 1; };
    int painting = 0;
    for (auto *item : items) {
        const QRectF scene = item->mapRectToScene(QRectF(0, 0, item->width(), item->height()));
        const QRect pixels = QRectF(scene.x() * scale, scene.y() * scale, scene.width() * scale,
                                    scene.height() * scale)
                                 .toAlignedRect()
                                 .intersected(image.rect());
        bool found = false;
        for (int y = pixels.top(); y <= pixels.bottom() && !found; ++y) {
            const auto *row = reinterpret_cast<const QRgb *>(image.constScanLine(y));
            for (int x = pixels.left(); x <= pixels.right(); ++x) {
                const QRgb pixel = row[x];
                if (qAlpha(pixel) == 255 && near(qRed(pixel), red) && near(qGreen(pixel), green) &&
                    near(qBlue(pixel), blue)) {
                    found = true;
                    break;
                }
            }
        }
        painting += found ? 1 : 0;
    }
    return painting;
}

void *tessera_qt_top_window(const char *object_name) {
    const QString name = QString::fromUtf8(object_name);
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        if (window->objectName() == name) {
            return window;
        }
    }
    return nullptr;
}

int tessera_qt_accessible_selected(void *root, const char *object_name) {
    auto *object = find(root, object_name);
    auto *interface = object ? QAccessible::queryAccessibleInterface(object) : nullptr;
    if (!interface) {
        return -1;
    }
    return interface->state().selected ? 1 : 0;
}

int tessera_qt_accessible_press(void *root, const char *object_name) {
    auto *object = find(root, object_name);
    auto *interface = object ? QAccessible::queryAccessibleInterface(object) : nullptr;
    auto *actions = interface ? interface->actionInterface() : nullptr;
    const QString press = QAccessibleActionInterface::pressAction();
    if (!actions || !actions->actionNames().contains(press)) {
        return 0;
    }
    actions->doAction(press);
    return 1;
}

int tessera_qt_accessible_expanded(void *root, const char *object_name) {
    auto *object = find(root, object_name);
    if (!object) {
        return -1;
    }
    QAccessibleInterface *interface = QAccessible::queryAccessibleInterface(object);
    if (!interface) {
        return -2;
    }
    const QAccessible::State state = interface->state();
    if (state.expandable) {
        return state.expanded ? 1 : 0;
    }
    // Qt before 6.12 has no accessible expanded state; the collapsible header says "checked".
    if (state.checkable) {
        return state.checked ? 1 : 0;
    }
    return -3;
}

int tessera_qt_accessible_role(void *root, const char *object_name) {
    auto *object = find(root, object_name);
    if (!object) {
        return -1;
    }
    QAccessibleInterface *interface = QAccessible::queryAccessibleInterface(object);
    return interface ? static_cast<int>(interface->role()) : -1;
}

int tessera_qt_item_rect(void *root, const char *object_name, double *out) {
    auto *item = qobject_cast<QQuickItem *>(find(root, object_name));
    if (!item || !item->window()) {
        return 0;
    }
    // Window coordinates of the item, in logical pixels.
    const QPointF origin = item->mapToScene(QPointF(0, 0));
    out[0] = origin.x();
    out[1] = origin.y();
    out[2] = item->width();
    out[3] = item->height();
    return 1;
}

void tessera_qt_scheme_on_desktop(int code, tessera_qt_appearance fallback, int face, int ink,
                                  int high_contrast, int *out) {
    QPalette desktop;
    desktop.setColor(QPalette::Window, QColor(QRgb(face)));
    desktop.setColor(QPalette::WindowText, QColor(QRgb(ink)));
    const QPalette drawn =
        tessera_qt::palette_of_scheme(code, desktop, high_contrast != 0, fallback);
    out[0] = int(drawn.color(QPalette::Window).rgb() & 0xFFFFFF);
    out[1] = int(drawn.color(QPalette::WindowText).rgb() & 0xFFFFFF);
    out[2] = int(drawn.color(QPalette::Link).rgb() & 0xFFFFFF);
}

void tessera_qt_process_events(int milliseconds) {
    QTimer timer;
    timer.setSingleShot(true);
    QEventLoop loop;
    QObject::connect(&timer, &QTimer::timeout, &loop, &QEventLoop::quit);
    timer.start(milliseconds);
    loop.exec();
}

void tessera_qt_record_announcements(int on) {
    // The handler takes every accessibility update in place of the platform bridge, so it is
    // installed only while a test listens and the previous one comes back after.
    static QAccessible::UpdateHandler previous = nullptr;
    static bool installed = false;
    announcements.clear();
    if (on && !installed) {
        previous = QAccessible::installUpdateHandler(record_announcement);
        installed = true;
    } else if (!on && installed) {
        QAccessible::installUpdateHandler(previous);
        installed = false;
    }
}

int tessera_qt_take_announcements(char *out, int capacity) {
    const int length = copy_out(announcements, out, capacity);
    if (length >= 0 && length < capacity) {
        announcements.clear();
    }
    return length;
}

} // extern "C"
