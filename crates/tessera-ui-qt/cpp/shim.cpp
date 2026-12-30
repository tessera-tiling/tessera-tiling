#include "shim.h"
#include "artwork_item.h"

#include <QtCore/QByteArray>
#include <QtCore/QCoreApplication>
#include <QtCore/QDir>
#include <QtCore/QFile>
#include <QtCore/QEvent>
#include <QtCore/QStandardPaths>
#include "scheme_folder.h"
#include <QtCore/QMetaObject>
#include <QtCore/QObject>
#include <QtCore/QSocketNotifier>
#include <QtCore/QPointer>
#include <QtCore/QTimer>
#include <QtCore/QTranslator>
#include <QtCore/QLibraryInfo>
#include <QtCore/QLocale>
#include <QtCore/QUrl>
#include <QtCore/QHash>
#include <QtCore/QMutex>
#include <QtCore/QMutexLocker>
#include <QtCore/QFileInfo>
#include <QtGui/QClipboard>
#include <QtGui/QColor>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QImage>
#include <QtGui/QIconEngine>
#include <QtGui/QKeyEvent>
#include <QtGui/QPalette>
#include <QtGui/QStyleHints>
#include <QtGui/QWindow>
#include <QtQml/QQmlProperty>
#include <QtQml/QQmlApplicationEngine>
#include <QtQml/QQmlComponent>
#include <QtQml/QQmlContext>
#include <QtQuick/QQuickItem>
#include <QtQuick/QQuickWindow>
#include <QtQuick/QQuickImageProvider>
#if QT_VERSION >= QT_VERSION_CHECK(6, 10, 0)
#include <QtGui/QAccessibilityHints>
#endif
#include <algorithm>

#include <clocale>
#include <cstring>
#include <memory>
#include <vector>

#include <KLocalizedQmlContext>
#include <KLocalizedString>

using namespace tessera_qt;

namespace {

// argc/argv must outlive the QGuiApplication.
struct Arguments {
    std::vector<QByteArray> storage;
    std::vector<char *> pointers;
    int count = 0;
};

Arguments &arguments() {
    static Arguments *value = new Arguments();
    return *value;
}

QQmlApplicationEngine *g_engine = nullptr;

QMutex g_swap_mutex;
QHash<QString, QImage> g_swap_frames;

class SwapImageProvider final : public QQuickImageProvider {
public:
    SwapImageProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &) override {
        QMutexLocker locker(&g_swap_mutex);
        const QImage image = g_swap_frames.value(id);
        if (size) *size = image.size();
        return image;
    }
};

// The neutral symbol pictures (`symbols.rs`): the core paints, this only copies the pixels.
extern "C" void tessera_qt_symbol_raster(const char *id, void *context,
                                         void (*pixels)(void *, const unsigned char *, int, int));

class SymbolImageProvider final : public QQuickImageProvider {
public:
    SymbolImageProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}
    QImage requestImage(const QString &id, QSize *size, const QSize &) override {
        QImage image;
        tessera_qt_symbol_raster(
            id.toUtf8().constData(), &image,
            [](void *out, const unsigned char *rgba, int width, int height) {
                *static_cast<QImage *>(out) =
                    QImage(rgba, width, height, width * 4, QImage::Format_RGBA8888).copy();
            });
        if (size) *size = image.size();
        return image;
    }
};

// The roots this file created itself (the engine owns the ones it loaded): they live as long
// as the process, as every root the shim hands out does.
std::vector<QObject *> g_roots;

// Why the last `tessera_qt_load_with_int_properties` failed: QML's own error text.
QByteArray g_load_error;

// The colour of one `0xRRGGBB` value the core sends.
QColor rgb(int value) {
    return QColor((value >> 16) & 0xFF, (value >> 8) & 0xFF, value & 0xFF);
}

// The platform palette, captured once the application exists: what the light and system
// schemes put back. Never deleted, like the controller. The window roles and scheme path the
// theme started with are kept beside it: `publish_window_roles` puts those back at the roles
// the theme began with, whatever appearance a scheme choice asked for in between.
QPalette *g_native_palette = nullptr;
static QVariant g_theme_scheme;
static QPalette g_startup_palette;

void capture_native_palette() {
    if (!g_native_palette) {
        g_native_palette = new QPalette(QGuiApplication::palette());
        g_startup_palette = *g_native_palette;
        g_theme_scheme = qApp->property("KDE_COLOR_SCHEME_PATH");
    }
}

// `component.errors()` as one text, one `url:line:column: message` per line.
QByteArray component_errors(const QQmlComponent &component) {
    return component.errorString().trimmed().toUtf8();
}

void register_icons() {
    static bool registered = false;
    if (registered) {
        return;
    }
    registered = true;
    // The icons are in `:/icons/hicolor` (`icons.qrc`), where Qt's and KDE's icon loaders both look
    // for the hicolor theme; KDE's reads the fallback paths last, after shorter names. A host with
    // no hicolor index still finds them through the fallback path.
    auto fallback = QIcon::fallbackSearchPaths();
    fallback.append(QStringLiteral(":/icons/hicolor/scalable/apps"));
    QIcon::setFallbackSearchPaths(fallback);
    complete_icon_theme();
}

// Kirigami's own strings (`qsTr` in its QML) come from `libkirigami6_qt.qm`, which its plugin
// installs for the *system* locale only. The catalogs here are the ones of the language Tessera
// resolved: ours are installed instead of the plugin's, and swapped on a runtime switch.
constexpr auto kKirigamiCatalog = "libkirigami6_qt";
QString g_language;
std::vector<QTranslator *> g_catalogs;

bool install_catalog(const QString &directory) {
    const QString path = QStandardPaths::locate(
        QStandardPaths::GenericDataLocation,
        QStringLiteral("locale/%1/LC_MESSAGES/%2.qm").arg(directory, QLatin1String(kKirigamiCatalog)));
    if (path.isEmpty()) {
        return false;
    }
    auto *translator = new QTranslator(QCoreApplication::instance());
    if (!translator->load(path)) {
        delete translator;
        return false;
    }
    QCoreApplication::installTranslator(translator);
    g_catalogs.push_back(translator);
    return true;
}

// Removes the Kirigami catalogs the plugin installed for the system locale, once it is loaded.
bool drop_foreign_catalogs() {
    bool dropped = false;
    for (auto *translator : QCoreApplication::instance()->findChildren<QTranslator *>(Qt::FindDirectChildrenOnly)) {
        if (translator->filePath().contains(QLatin1String(kKirigamiCatalog)) &&
            std::find(g_catalogs.begin(), g_catalogs.end(), translator) == g_catalogs.end()) {
            QCoreApplication::removeTranslator(translator);
            delete translator;
            dropped = true;
        }
    }
    return dropped;
}

void retranslate_if(bool changed) {
    if (changed && g_engine) {
        g_engine->retranslate();
    }
}

// Qt's own catalogs (`qtbase`: standard dialog buttons, `qt`: the meta catalog) are looked up
// by locale name in Qt's translations directory.
void install_qt_catalogs(const QString &name) {
    const QString directory = QLibraryInfo::path(QLibraryInfo::TranslationsPath);
    for (const char *base : {"qt", "qtbase"}) {
        auto *translator = new QTranslator(QCoreApplication::instance());
        if (!translator->load(QLocale(name), QLatin1String(base), QStringLiteral("_"), directory)) {
            delete translator;
            continue;
        }
        QCoreApplication::installTranslator(translator);
        g_catalogs.push_back(translator);
    }
}

void apply_language() {
    for (auto *translator : g_catalogs) {
        QCoreApplication::removeTranslator(translator);
        delete translator;
    }
    g_catalogs.clear();
    drop_foreign_catalogs();
    // `en` first: Qt's plural forms need it; the language then goes in front of it.
    install_catalog(QStringLiteral("en"));
    QString name = g_language;
    name.replace(QLatin1Char('-'), QLatin1Char('_'));
    if (name != QLatin1String("en") && !install_catalog(name)) {
        const auto separator = name.indexOf(QLatin1Char('_'));
        if (separator > 0) {
            install_catalog(name.left(separator));
        }
    }
    if (name != QLatin1String("en")) {
        install_qt_catalogs(name);
    }
    // KI18n (Kirigami Addons' `i18nd`) reads gettext catalogs for these languages, not the
    // system's. gettext ignores LANGUAGE, which KI18n sets, while LC_MESSAGES is "C" or
    // "C.UTF-8" (a process that never called setlocale, runs with LANG unset, or with
    // LC_ALL=C.UTF-8); it then needs any installed locale, and a host with none keeps its
    // source strings.
    if (const char *current = std::setlocale(LC_MESSAGES, nullptr);
        !current || std::strcmp(current, "C") == 0 || std::strncmp(current, "C.", 2) == 0 ||
        std::strcmp(current, "POSIX") == 0) {
        std::setlocale(LC_MESSAGES, "en_US.UTF-8");
    }
    // KI18n names its source language `en_US`.
    QStringList languages{name == QLatin1String("en") ? QStringLiteral("en_US") : name};
    if (const auto separator = name.indexOf(QLatin1Char('_')); separator > 0) {
        languages.append(name.left(separator));
    }
    KLocalizedString::setLanguages(languages);
    retranslate_if(true);
}

// Hands a key press or release to the nearest QML ancestor of the focused item that declares
// `captureKey(key, modifiers, pressed)`, before any filter of the window sees it: KDE's
// `KeySequenceItem` reads keys in a filter on its window, and the meaning of a press while a
// shortcut records is the core's grammar, not KDE's. The press goes on when the function
// answers false. The repeats and the release of a press that was taken go nowhere either: the
// control that has the focus after a recording must not answer the key that ended it.
class CaptureKeys final : public QObject {
public:
    using QObject::QObject;

protected:
    bool eventFilter(QObject *watched, QEvent *event) override {
        const bool pressed = event->type() == QEvent::KeyPress;
        if (!pressed && event->type() != QEvent::KeyRelease) {
            return false;
        }
        auto *window = qobject_cast<QQuickWindow *>(watched);
        if (!window) {
            return false;
        }
        const auto *key = static_cast<QKeyEvent *>(event);
        const bool same = key->key() == m_taken;
        const bool rest = same && (!pressed || key->isAutoRepeat());
        if (same && !key->isAutoRepeat()) {
            m_taken = 0;
        }
        for (QObject *object = window->activeFocusItem(); object; object = object->parent()) {
            if (object->metaObject()->indexOfMethod("captureKey(QVariant,QVariant,QVariant)") < 0) {
                continue;
            }
            QVariant taken;
            QMetaObject::invokeMethod(object, "captureKey", Q_RETURN_ARG(QVariant, taken),
                                      Q_ARG(QVariant, key->key()),
                                      Q_ARG(QVariant, int(key->modifiers())),
                                      Q_ARG(QVariant, pressed));
            if (pressed && taken.toBool()) {
                m_taken = key->key();
            }
            return rest || taken.toBool();
        }
        return rest;
    }

private:
    int m_taken = 0;
};

// The shared engine. KDE's QML components (kirigamiaddons) call the KI18n globals (`i18n`,
// `i18ndc`, ...) unqualified; they exist only where the root context's object is a
// `KLocalizedQmlContext`, which an application installs on its engine itself.
QQmlApplicationEngine *new_engine() {
    register_icons();
    auto *engine = new QQmlApplicationEngine();
    engine->addImageProvider(QStringLiteral("tessera-swap"), new SwapImageProvider());
    engine->addImageProvider(QStringLiteral("tessera-symbol"), new SymbolImageProvider());
    auto *context = new KLocalizedQmlContext(engine);
    engine->rootContext()->setContextObject(context);
    QQmlEngine::setContextForObject(context, engine->rootContext());
    QCoreApplication::instance()->installEventFilter(new CaptureKeys(engine));
    return engine;
}

class NamedFallbackIconEngine final : public QIconEngine {
public:
    NamedFallbackIconEngine(QString name, QIcon fallback)
        : m_name(std::move(name)), m_fallback(std::move(fallback)) {}

    void paint(QPainter *painter, const QRect &rect, QIcon::Mode mode, QIcon::State state) override {
        m_fallback.paint(painter, rect, Qt::AlignCenter, mode, state);
    }
    QPixmap pixmap(const QSize &size, QIcon::Mode mode, QIcon::State state) override {
        return m_fallback.pixmap(size, mode, state);
    }
    QSize actualSize(const QSize &size, QIcon::Mode mode, QIcon::State state) override {
        return m_fallback.actualSize(size, mode, state);
    }
    QString iconName() override { return m_name; }
    bool isNull() override { return m_fallback.isNull(); }
    QIconEngine *clone() const override { return new NamedFallbackIconEngine(m_name, m_fallback); }

private:
    QString m_name;
    QIcon m_fallback;
};
// The Rust callback with its context, released with the last holder.
struct Callback {
    tessera_qt_tick tick;
    tessera_qt_release release;
    void *context;

    Callback(tessera_qt_tick t, tessera_qt_release r, void *c) : tick(t), release(r), context(c) {}
    Callback(const Callback &) = delete;
    Callback &operator=(const Callback &) = delete;
    ~Callback() { release(context); }
};

// Whether the shim itself is writing the application palette (the accent it paints, the platform
// palette it puts back): such a change is no publication of the platform.
bool g_painting = false;

struct Painting {
    Painting() { g_painting = true; }
    Painting(const Painting &) = delete;
    Painting &operator=(const Painting &) = delete;
    ~Painting() { g_painting = false; }
};

// The highlight the shim painted last: while the application palette shows it, the platform's
// own accent is the one kept in `g_native_palette`.
QColor g_painted;
// The platform accent the watch announced last, so a change is announced once.
QColor g_announced;
bool g_announce_pending = false;
bool g_theme_pending = false;

class PaletteWatch;
PaletteWatch *g_watch = nullptr;

// Hears the platform publish another palette (the application palette changing under it, or a
// theme change) and calls the Rust side once the accent it publishes has changed.
class PaletteWatch : public QObject {
public:
    explicit PaletteWatch(std::shared_ptr<Callback> callback)
        : QObject(QCoreApplication::instance()), callback_(std::move(callback)) {}

    void announce() { callback_->tick(callback_->context); }

protected:
    bool eventFilter(QObject *watched, QEvent *event) override;

private:
    std::shared_ptr<Callback> callback_;
};

// Calls the watch, once the loop turns, when the platform accent differs from the one announced.
void announce_if_changed() {
    const QColor accent = g_native_palette->color(QPalette::Highlight);
    if (accent == g_announced) {
        return;
    }
    g_announced = accent;
    if (!g_watch || g_announce_pending) {
        return;
    }
    g_announce_pending = true;
    QTimer::singleShot(0, QCoreApplication::instance(), [] {
        g_announce_pending = false;
        if (g_watch) {
            g_watch->announce();
        }
    });
}

// The application palette changed and the shim did not write it: the platform published it. Its
// highlight is the platform's accent unless it is the one the shim painted.
void palette_published() {
    if (g_painting || !g_native_palette) {
        return;
    }
    const QColor highlight = QGuiApplication::palette().color(QPalette::Highlight);
    if (g_painted.isValid() && highlight == g_painted) {
        return;
    }
    g_native_palette->setColor(QPalette::Highlight, highlight);
    announce_if_changed();
}

// The platform theme changed. The application palette keeps the accent the shim painted over
// it, so the theme's own palette is read by resolving an empty palette against it, and the
// application palette is put back.
void theme_changed() {
    if (g_theme_pending || !g_native_palette) {
        return;
    }
    g_theme_pending = true;
    QTimer::singleShot(0, QCoreApplication::instance(), [] {
        g_theme_pending = false;
        QPalette theme;
        {
            Painting painting;
            const QPalette kept = QGuiApplication::palette();
            QGuiApplication::setPalette(QPalette());
            theme = QGuiApplication::palette();
            QGuiApplication::setPalette(kept);
        }
        *g_native_palette = theme;
        announce_if_changed();
    });
}

bool PaletteWatch::eventFilter(QObject *watched, QEvent *event) {
    if (event->type() == QEvent::ApplicationPaletteChange && watched == QCoreApplication::instance()) {
        palette_published();
    } else if (event->type() == QEvent::ThemeChange) {
        theme_changed();
    }
    return false;
}

QQuickWindow *preferences_owner() {
    auto named = [](QObject *object) -> QQuickWindow * {
        auto *window = qobject_cast<QQuickWindow *>(object);
        if (window && window->objectName() == QLatin1String("preferences")) {
            return window;
        }
        return nullptr;
    };
    for (QObject *root : g_roots) {
        if (auto *window = named(root)) {
            return window;
        }
    }
    if (!g_engine) {
        return nullptr;
    }
    const auto roots = g_engine->rootObjects();
    for (QObject *root : roots) {
        if (auto *window = named(root)) {
            return window;
        }
    }
    return nullptr;
}

// One in-flight directory dialog. `finish` runs `done` once; destruction without an answer is a
// cancel, so a closed owner does not look like a dialog error. A QObject child of `watch` so
// the request outlives any queued timer event: every slot below runs on `watch`.
struct FolderRequest : public QObject {
    tessera_qt_folder_done done = nullptr;
    void *context = nullptr;
    bool answered = false;

    FolderRequest(tessera_qt_folder_done callback, void *ctx, QObject *parent)
        : QObject(parent), done(callback), context(ctx) {}

    void finish(QObject *dialog, int code, const QByteArray &path) {
        if (answered || !done) {
            return;
        }
        answered = true;
        // Drop the owner link before the callback: it may close the window, and a child
        // would then be destroyed under this call.
        auto callback = done;
        auto *ctx = context;
        done = nullptr;
        const QByteArray kept = path;
        if (dialog) {
            dialog->setParent(nullptr);
            dialog->deleteLater();
        }
        callback(ctx, code, kept.isEmpty() ? nullptr : kept.constData(),
                 static_cast<int>(kept.size()));
    }
};

} // namespace

// What `shim_probe.cpp` shares with this file.
namespace tessera_qt {

// The pictograms the application owns (`icons.qrc`), as plain files of the icon fallback:
// every icon theme, the generic platform theme of a host without a desktop included, finds
// them by name. That theme names no icon theme and no icon directory, so the host's own
// directories and Adwaita (the theme such a host most often has; it inherits hicolor) are
// added, or the standard sidebar icons (`input-mouse-symbolic`) are missing.
// The icon root of the icons the extensions registered (`tessera_qt_add_icon_root`), empty when
// none: its hicolor directory as a theme path, its application icons as loose fallback files.
QString g_contributed_icon_root;

void add_contributed_icons() {
    if (g_contributed_icon_root.isEmpty()) {
        return;
    }
    auto paths = QIcon::themeSearchPaths();
    if (!paths.contains(g_contributed_icon_root)) {
        paths.append(g_contributed_icon_root);
        QIcon::setThemeSearchPaths(paths);
    }
    const QString apps = g_contributed_icon_root + QStringLiteral("/hicolor/scalable/apps");
    auto fallback = QIcon::fallbackSearchPaths();
    if (!fallback.contains(apps)) {
        fallback.append(apps);
        QIcon::setFallbackSearchPaths(fallback);
    }
}

void complete_icon_theme() {
    // Kirigami's import may replace the search paths; the contributed icons stay on them.
    add_contributed_icons();
    // A host without a desktop names no theme (or `hicolor`); Kirigami's import then installs its
    // own `breeze-internal`, which has no directory of the host either.
    const QString theme = QIcon::themeName();
    if (!theme.isEmpty() && theme != QLatin1String("hicolor") && theme != QLatin1String("breeze-internal")) {
        return;
    }
    auto paths = QIcon::themeSearchPaths();
    // Kirigami's import replaces the search paths and drops Qt's default `:/icons`, the root of the
    // hicolor icons the application ships; without it a theme lookup no longer finds them.
    if (!paths.contains(QStringLiteral(":/icons"))) {
        paths.append(QStringLiteral(":/icons"));
    }
    for (const QString &base : QStandardPaths::standardLocations(QStandardPaths::GenericDataLocation)) {
        const QString icons = base + QStringLiteral("/icons");
        if (!paths.contains(icons)) {
            paths.append(icons);
        }
    }
    QIcon::setThemeSearchPaths(paths);
    QIcon::setFallbackThemeName(QStringLiteral("Adwaita"));
}

// The first descendant named `name` in the visual tree below `item`. The delegates of a view
// are children of its content item for painting but not QObject children of anything the
// QObject tree reaches, so `findChild` alone does not see them.
static QObject *find_item(QQuickItem *item, const QString &name) {
    if (!item) {
        return nullptr;
    }
    for (auto *child : item->childItems()) {
        if (child->objectName() == name) {
            return child;
        }
        if (auto *found = find_item(child, name)) {
            return found;
        }
    }
    return nullptr;
}

QObject *find(void *root, const char *object_name) {
    auto *object = static_cast<QObject *>(root);
    if (!object) {
        return nullptr;
    }
    const QString name = QString::fromUtf8(object_name);
    if (object->objectName() == name) {
        return object;
    }
    if (auto *child = object->findChild<QObject *>(name)) {
        return child;
    }
    if (auto *window = qobject_cast<QQuickWindow *>(object)) {
        return find_item(window->contentItem(), name);
    }
    return find_item(qobject_cast<QQuickItem *>(object), name);
}

int copy_out(const QByteArray &bytes, char *out, int capacity) {
    const int length = static_cast<int>(bytes.size());
    if (capacity > length) {
        std::memcpy(out, bytes.constData(), static_cast<size_t>(length));
        out[length] = '\0';
    }
    return length;
}

} // namespace tessera_qt

extern "C" {
void *tessera_qt_guard_root(void *root) {
    return new QPointer<QObject>(static_cast<QObject *>(root));
}

void *tessera_qt_guarded_root(void *guard) {
    return static_cast<QPointer<QObject> *>(guard)->data();
}

void tessera_qt_free_root_guard(void *guard) {
    delete static_cast<QPointer<QObject> *>(guard);
}


int tessera_qt_swap_put(const char *key, const uint8_t *rgba, int width, int height, int length) {
    if (!key || !rgba || width <= 0 || height <= 0 || static_cast<int64_t>(width) * height * 4 != length) return 0;
    const QImage source(rgba, width, height, width * 4, QImage::Format_RGBA8888);
    QImage image = source.convertToFormat(QImage::Format_ARGB32_Premultiplied);
    if (image.isNull()) return 0;
    QMutexLocker locker(&g_swap_mutex);
    g_swap_frames.insert(QString::fromUtf8(key), std::move(image));
    return 1;
}

void tessera_qt_swap_clear(const char *prefix) {
    if (!prefix) return;
    const QString start = QString::fromUtf8(prefix) + QLatin1Char('/');
    QMutexLocker locker(&g_swap_mutex);
    for (auto it = g_swap_frames.begin(); it != g_swap_frames.end();) {
        if (it.key().startsWith(start)) it = g_swap_frames.erase(it); else ++it;
    }
}

// The prepared frame sets the image provider still holds; playback tests read it.
int tessera_qt_swap_sets(void) {
    QMutexLocker locker(&g_swap_mutex);
    QSet<QString> sets;
    for (auto it = g_swap_frames.cbegin(); it != g_swap_frames.cend(); ++it) sets.insert(it.key().section(QLatin1Char('/'), 0, 0));
    return sets.size();
}

void tessera_qt_flush_deferred_deletes(void) {
    QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
}

// Publishes `palette` with new window roles, as the platform theme does. The KDE platform theme
// draws Kirigami from the colour scheme the application names in `KDE_COLOR_SCHEME_PATH` (the
// way KColorSchemeManager switches schemes), not from the palette, so the roles also go into a
// scheme file of their own; back at the roles the theme started with, the scheme is the theme's.
static void publish_window_roles(const QPalette &palette) {
    const QColor face = palette.color(QPalette::Window);
    const QColor ink = palette.color(QPalette::WindowText);
    const QColor highlight = palette.color(QPalette::Highlight);
    const QColor highlightedText = palette.color(QPalette::HighlightedText);
    if (face == g_startup_palette.color(QPalette::Window) &&
        ink == g_startup_palette.color(QPalette::WindowText)) {
        qApp->setProperty("KDE_COLOR_SCHEME_PATH", g_theme_scheme);
    } else {
        // One file per set of roles: KSharedConfig keeps a file it opened by its name, so a
        // refreshed accent gets a fresh file instead of the cached one.
        // The folder is open to this user only and goes at the end of the program.
        const QString path = scheme_folder().filePath(
            QStringLiteral("tessera-scheme-%1-%2-%3-%4-%5.colors")
                .arg(face.name().mid(1), ink.name().mid(1), highlight.name().mid(1),
                     highlightedText.name().mid(1), palette.color(QPalette::Link).name().mid(1)));
        const auto triple = [](const QColor &color) {
            return QStringLiteral("%1,%2,%3").arg(color.red()).arg(color.green()).arg(color.blue());
        };
        QFile file(path);
        if (file.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
            // Every set Kirigami draws an accent-painted widget from is named here: a set the
            // file leaves out falls back to the Breeze defaults, which is where teal highlight
            // and light cards under forced dark came from.
            const auto group = [&](const char *name, const QColor &background,
                                   const QColor &foreground) {
                file.write(QStringLiteral("[%1]\nBackgroundNormal=%2\nForegroundNormal=%3\n")
                               .arg(QString::fromLatin1(name), triple(background), triple(foreground))
                               .toUtf8());
            };
            const QString link =
                QStringLiteral("ForegroundLink=%1\n").arg(triple(palette.color(QPalette::Link)));
            group("Colors:Window", face, ink);
            file.write(link.toUtf8());
            group("Colors:View", palette.color(QPalette::Base), palette.color(QPalette::Text));
            file.write(link.toUtf8());
            group("Colors:Button", palette.color(QPalette::Button), palette.color(QPalette::ButtonText));
            file.write(link.toUtf8());
            group("Colors:Selection", highlight, highlightedText);
            file.close();
            qApp->setProperty("KDE_COLOR_SCHEME_PATH", path);
        }
    }
    QGuiApplication::setPalette(palette);
}

// A `.colors` scheme `palette_from_color_scheme` can read the face of. Forward: the
// appearance fallback below matches on that face.
static QPalette palette_from_color_scheme(const QString &path);

extern "C" const char *tessera_qt_preferred_scheme(int code, size_t index);
extern "C" bool tessera_qt_palette_dark(double red, double green, double blue);
extern "C" bool tessera_qt_keep_palette(int code, bool dark, bool high_contrast);
extern "C" bool tessera_qt_prefers_high_contrast();

// The `.colors` file of the appearance `code` names (2 Dark, else Light) among KDE's standard
// scheme directories, beside the scheme the theme started with first. Empty when the
// installation has none.
static QString color_scheme_path(int code) {
    QStringList dirs;
    if (g_theme_scheme.canConvert<QString>()) {
        dirs << QFileInfo(g_theme_scheme.toString()).absolutePath();
    }
    const QString configured = qEnvironmentVariable("XDG_DATA_DIRS");
    for (const QString &entry : configured.split(QLatin1Char(':'))) {
        if (!entry.isEmpty()) {
            dirs << entry + QStringLiteral("/color-schemes");
        }
    }
    dirs << QStringLiteral("/usr/share/color-schemes") << QStringLiteral("/usr/share/apps/color-schemes")
         << QDir::homePath() + QStringLiteral("/.local/share/color-schemes");
    for (const QString &dir : dirs) {
        for (size_t index = 0; const char *stem = tessera_qt_preferred_scheme(code, index); ++index) {
            const QString path = dir + QLatin1Char('/') + QString::fromLatin1(stem) + QStringLiteral(".colors");
            if (QFile::exists(path)) {
                return path;
            }
        }
    }
    // Breeze names are not the only ones an installation ships: any installed scheme whose
    // window face matches the appearance will name the colours, and the choice names one.
    const bool want_dark = code == 2;
    for (const QString &dir : dirs) {
        for (const QString &file : QDir(dir).entryList({QStringLiteral("*.colors")}, QDir::Files,
                                                      QDir::Name)) {
            const QString path = dir + QLatin1Char('/') + file;
            const QColor face = palette_from_color_scheme(path).color(QPalette::Window);
            if (!face.isValid()) {
                continue;
            }
            const bool dark = tessera_qt_palette_dark(face.redF(), face.greenF(), face.blueF());
            if (dark == want_dark) {
                return path;
            }
        }
    }
    return QString();
}

// The palette a `.colors` scheme names: the window, view, button and link roles the scheme writes,
// over the palette the platform has now. A scheme names colours; this copies them, never
// invents any.
static QPalette palette_from_color_scheme(const QString &path) {
    QPalette palette = QGuiApplication::palette();
    // Read the INI text directly: QSettings drops keys from sections whose name holds ':',
    // and every `.colors` set is named `[Colors:Window]` and kin.
    const auto role = [path](const char *group, const char *key) {
        QFile scheme(path);
        if (!scheme.open(QIODevice::ReadOnly | QIODevice::Text)) {
            return QColor();
        }
        const QString wanted_group = QLatin1String(group);
        const QString wanted_key = QLatin1String(key);
        bool in_group = false;
        while (!scheme.atEnd()) {
            const QString line = QString::fromUtf8(scheme.readLine()).trimmed();
            if (line.startsWith(QLatin1Char('[')) && line.endsWith(QLatin1Char(']'))) {
                in_group = line.mid(1, line.size() - 2) == wanted_group;
                continue;
            }
            if (!in_group) {
                continue;
            }
            const qsizetype eq = line.indexOf(QLatin1Char('='));
            if (eq < 1 || line.left(eq).trimmed() != wanted_key) {
                continue;
            }
            const QStringList parts = line.mid(eq + 1).split(QLatin1Char(','));
            if (parts.size() != 3) {
                return QColor();
            }
            bool ok[3] = {false, false, false};
            const int channel[3] = {parts[0].trimmed().toInt(&ok[0]), parts[1].trimmed().toInt(&ok[1]),
                                    parts[2].trimmed().toInt(&ok[2])};
            return (ok[0] && ok[1] && ok[2]) ? QColor(channel[0], channel[1], channel[2]) : QColor();
        }
        return QColor();
    };
    if (const QColor face = role("Colors:Window", "BackgroundNormal"); face.isValid()) {
        palette.setColor(QPalette::Window, face);
        palette.setColor(QPalette::Base, face);
    }
    if (const QColor ink = role("Colors:Window", "ForegroundNormal"); ink.isValid()) {
        palette.setColor(QPalette::WindowText, ink);
        palette.setColor(QPalette::Text, ink);
    }
    if (const QColor link = role("Colors:Window", "ForegroundLink"); link.isValid()) {
        palette.setColor(QPalette::Link, link);
    }
    if (const QColor face = role("Colors:View", "BackgroundNormal"); face.isValid()) {
        palette.setColor(QPalette::Base, face);
    }
    if (const QColor ink = role("Colors:View", "ForegroundNormal"); ink.isValid()) {
        palette.setColor(QPalette::Text, ink);
    }
    if (const QColor face = role("Colors:Button", "BackgroundNormal"); face.isValid()) {
        palette.setColor(QPalette::Button, face);
    }
    if (const QColor ink = role("Colors:Button", "ForegroundNormal"); ink.isValid()) {
        palette.setColor(QPalette::ButtonText, ink);
    }
    return palette;
}

// The palette of an appearance the desktop has no colours for. Qt derives the roles `colors`
// does not name from the two faces; the accent stays the one of `theme`.
static QPalette palette_from_appearance(const tessera_qt_appearance &colors, const QPalette &theme) {
    QPalette palette(rgb(colors.control), rgb(colors.window));
    palette.setColor(QPalette::Base, rgb(colors.field));
    for (const auto role : {QPalette::WindowText, QPalette::Text, QPalette::ButtonText}) {
        palette.setColor(role, rgb(colors.ink));
        palette.setColor(QPalette::Disabled, role, rgb(colors.weak_ink));
    }
    palette.setColor(QPalette::PlaceholderText, rgb(colors.weak_ink));
    palette.setColor(QPalette::Link, rgb(colors.link));
    for (const auto role : {QPalette::Highlight, QPalette::HighlightedText, QPalette::Accent}) {
        palette.setColor(role, theme.color(role));
    }
    return palette;
}

// `theme` when it shows the appearance already, and when the reader asked the system for high
// contrast: neither a scheme file nor `fallback` has the contrast of that palette. Else the named
// scheme file, and `fallback` on a desktop that ships none.
extern "C++" QPalette tessera_qt::palette_of_scheme(int code, const QPalette &theme,
                                                    bool high_contrast,
                                                    const tessera_qt_appearance &fallback) {
    const QColor face = theme.color(QPalette::Window);
    const bool dark = tessera_qt_palette_dark(face.redF(), face.greenF(), face.blueF());
    if (tessera_qt_keep_palette(code, dark, high_contrast)) {
        return theme;
    }
    const QString path = color_scheme_path(code);
    return path.isEmpty() ? palette_from_appearance(fallback, theme) : palette_from_color_scheme(path);
}

// Puts the appearance `code` names (0 System, 1 Light, 2 Dark) in force. The platform theme is
// asked for its palette in that appearance; `palette_of_scheme` answers when the hint is ignored.
// Kirigami then draws from the window roles of the palette the same way a theme switch publishes
// them.
void tessera_qt_apply_scheme(int code, tessera_qt_appearance fallback) {
#if QT_VERSION >= QT_VERSION_CHECK(6, 5, 0)
    QGuiApplication::styleHints()->setColorScheme(code == 1   ? Qt::ColorScheme::Light
                                                  : code == 2 ? Qt::ColorScheme::Dark
                                                              : Qt::ColorScheme::Unknown);
#endif
    QPalette theme;
    {
        Painting painting;
        const QPalette kept = QGuiApplication::palette();
        QGuiApplication::setPalette(QPalette());
        theme = QGuiApplication::palette();
        QGuiApplication::setPalette(kept);
    }
    const bool high_contrast = tessera_qt_prefers_high_contrast();
    theme = palette_of_scheme(code, theme, high_contrast, fallback);
    {
        Painting painting;
        *g_native_palette = theme;
    }
    publish_window_roles(*g_native_palette);
}

// The window face the platform theme publishes, as an `0xRRGGBB` value.
int tessera_qt_window_background() {
    return QGuiApplication::palette().color(QPalette::Window).rgb() & 0xFFFFFF;
}

// The platform theme publishing another window face: the application palette with `value` as
// its background.
void tessera_qt_set_window_background(int value) {
    QPalette palette = QGuiApplication::palette();
    palette.setColor(QPalette::Window, rgb(value));
    palette.setColor(QPalette::Base, rgb(value));
    publish_window_roles(palette);
}

// The ink the platform theme publishes over the window face, as an `0xRRGGBB` value.
int tessera_qt_window_text() {
    return QGuiApplication::palette().color(QPalette::WindowText).rgb() & 0xFFFFFF;
}

// The platform theme publishing another ink: the application palette with `value` as its
// window text.
void tessera_qt_set_window_text(int value) {
    QPalette palette = QGuiApplication::palette();
    palette.setColor(QPalette::WindowText, rgb(value));
    palette.setColor(QPalette::Text, rgb(value));
    publish_window_roles(palette);
}

// The accent of the platform theme in force, as an `0xRRGGBB` value.
int tessera_qt_highlight() {
    return QGuiApplication::palette().color(QPalette::Highlight).rgb() & 0xFFFFFF;
}

// The platform theme publishing another accent: the application palette with `value` as its
// highlight.
void tessera_qt_set_highlight(int value) {
    if (g_native_palette) {
        g_native_palette->setColor(QPalette::Highlight, rgb(value));
    }
    QPalette palette = QGuiApplication::palette();
    palette.setColor(QPalette::Highlight, rgb(value));
    publish_window_roles(palette);
}

// Restore the theme's own roles for each colour group, not a copy of the active colours.
void tessera_qt_restore_native_accent() {
    if (!g_native_palette || !g_painted.isValid()) {
        return;
    }
    Painting painting;
    g_painted = QColor();
    QPalette palette = QGuiApplication::palette();
    for (const auto group : {QPalette::Active, QPalette::Inactive, QPalette::Disabled}) {
        for (const auto role : {QPalette::Highlight, QPalette::HighlightedText}) {
            palette.setBrush(group, role, g_native_palette->brush(group, role));
        }
    }
    publish_window_roles(palette);
}

// The accent the application paints, with the ink over it: the application palette with
// `highlight` as its highlight and `text` as its highlighted text. Not a publication of the
// platform: the watch does not hear it, and the platform accent stays the one it published.
void tessera_qt_paint_accent(int highlight, int text) {
    Painting painting;
    QPalette palette = QGuiApplication::palette();
    palette.setColor(QPalette::Highlight, rgb(highlight));
    palette.setColor(QPalette::HighlightedText, rgb(text));
    publish_window_roles(palette);
    g_painted = rgb(highlight);
}

// The accent the platform publishes, whatever the application paints over it.
int tessera_qt_native_highlight() {
    const QPalette &palette = g_native_palette ? *g_native_palette : QGuiApplication::palette();
    return palette.color(QPalette::Highlight).rgb() & 0xFFFFFF;
}

int tessera_qt_watch_palette(tessera_qt_tick tick, tessera_qt_release release, void *context) {
    auto callback = std::make_shared<Callback>(tick, release, context);
    if (!QCoreApplication::instance() || !g_native_palette) {
        return 0;
    }
    if (g_watch) {
        QCoreApplication::instance()->removeEventFilter(g_watch);
        delete g_watch;
    }
    g_watch = new PaletteWatch(std::move(callback));
    g_announced = g_native_palette->color(QPalette::Highlight);
    QCoreApplication::instance()->installEventFilter(g_watch);
    return 1;
}

int tessera_qt_app_new(const char *const *args, int count, const char *desktop_file_name,
                       const char *fallback_icon_name) {
    register_tessera_artwork_item();
    if (QCoreApplication::instance() != nullptr) {
        // A host that already has an application (a test) shares it.
        if (QGuiApplication::platformName().isEmpty()) {
            return 0;
        }
        capture_native_palette();
        if (!g_engine) {
            g_engine = new_engine();
        }
        return 1;
    }
    auto &stored = arguments();
    for (int index = 0; index < count; ++index) {
        stored.storage.emplace_back(args[index]);
    }
    for (auto &argument : stored.storage) {
        stored.pointers.push_back(argument.data());
    }
    stored.pointers.push_back(nullptr);
    stored.count = static_cast<int>(stored.storage.size());

    // Never deleted: the controller lives as long as the process.
    // Qt aborts (qFatal) on a missing display or unknown QPA platform; the Rust provider
    // refuses both before this call, so none is recoverable here.
    new QGuiApplication(stored.count, stored.pointers.data());

    if (QGuiApplication::platformName().isEmpty()) {
        return 0;
    }
    capture_native_palette();

    QGuiApplication::setDesktopFileName(QString::fromUtf8(desktop_file_name));
    register_icons();
    const QString icon_name = QString::fromUtf8(desktop_file_name);
    QIcon icon = QIcon::fromTheme(icon_name);
    if (icon.isNull()) {
        QIcon fallback = QIcon::fromTheme(QString::fromUtf8(fallback_icon_name));
        if (!fallback.isNull()) {
            icon = QIcon(new NamedFallbackIconEngine(icon_name, std::move(fallback)));
        }
    }
    // The window icon is the brand icon named like the desktop file; without it KWin shows the generic one.
    QGuiApplication::setWindowIcon(icon);
    // The controller has no window of its own to keep the loop alive.
    QGuiApplication::setQuitOnLastWindowClosed(false);
    g_engine = new_engine();
    return 1;
}

int tessera_qt_exec(void) { return QGuiApplication::exec(); }

void tessera_qt_add_icon_root(const char *root) {
    tessera_qt::g_contributed_icon_root = QString::fromUtf8(root);
    tessera_qt::add_contributed_icons();
}

void tessera_qt_set_language(const char *tag) {
    g_language = QString::fromUtf8(tag);
    apply_language();
}

// Not `quit()`: it asks each window to close, and one that refuses keeps the program running. The
// windows still go while the loop runs, as `quit()` takes them away, so no frame is drawn after it.
void tessera_qt_quit(void) {
    for (QWindow *window : QGuiApplication::topLevelWindows()) {
        window->destroy();
    }
    QCoreApplication::exit(0);
}

void tessera_qt_every(int milliseconds, tessera_qt_tick tick, tessera_qt_release release, void *context) {
    auto callback = std::make_shared<Callback>(tick, release, context);
    auto *timer = new QTimer(QCoreApplication::instance());
    timer->setInterval(milliseconds);
    QObject::connect(timer, &QTimer::timeout, timer, [timer, callback] {
        if (!callback->tick(callback->context)) {
            timer->stop();
            timer->deleteLater();
        }
    });
    timer->start();
}

void tessera_qt_once(int milliseconds, tessera_qt_tick tick, tessera_qt_release release, void *context) {
    auto callback = std::make_shared<Callback>(tick, release, context);
    auto *timer = new QTimer(QCoreApplication::instance());
    timer->setSingleShot(true);
    timer->setInterval(milliseconds);
    QObject::connect(timer, &QTimer::timeout, timer, [timer, callback] {
        callback->tick(callback->context);
        timer->deleteLater();
    });
    timer->start();
}

int tessera_qt_watch(int fd, tessera_qt_tick tick, tessera_qt_release release, void *context) {
    if (fd < 0) {
        return 0;
    }
    auto callback = std::make_shared<Callback>(tick, release, context);
    auto *notifier = new QSocketNotifier(fd, QSocketNotifier::Read, QCoreApplication::instance());
    QObject::connect(notifier, &QSocketNotifier::activated, notifier, [notifier, callback] {
        if (!callback->tick(callback->context)) {
            notifier->setEnabled(false);
            notifier->deleteLater();
        }
    });
    return 1;
}

void tessera_qt_clipboard_set(const char *text) {
    if (auto *clipboard = QGuiApplication::clipboard()) {
        clipboard->setText(QString::fromUtf8(text));
    }
}

int tessera_qt_clipboard_owned(void) {
    auto *clipboard = QGuiApplication::clipboard();
    return clipboard && clipboard->ownsClipboard() ? 1 : 0;
}

void *tessera_qt_load(const char *url) {
    if (!g_engine) {
        return nullptr;
    }
    const auto before = g_engine->rootObjects().size();
    g_engine->load(QUrl(QString::fromUtf8(url)));
    // Kirigami's first import replaces the theme of a host without one.
    complete_icon_theme();
    retranslate_if(!g_language.isEmpty() && drop_foreign_catalogs());
    const auto roots = g_engine->rootObjects();
    return roots.size() > before ? roots.last() : nullptr;
}

int tessera_qt_load_error(char *out, int capacity) {
    return copy_out(g_load_error, out, capacity);
}

void *tessera_qt_load_with_int_properties(const char *url, int count, const char *const *names,
                                           const int *values) {
    g_load_error.clear();
    if (!g_engine) {
        // The catalog id, not words: C++ shares no binding of `tessera-i18n`, so the Rust side
        // maps this literal (`tessera_i18n::UI_QT_QML_ENGINE_NOT_RUNNING` names it) and translates.
        g_load_error = "error-ui-qt-qml-engine-not-running";
        return nullptr;
    }
    QQmlComponent component(g_engine, QUrl(QString::fromUtf8(url)));
    if (component.isError()) {
        g_load_error = component_errors(component);
        return nullptr;
    }
    QVariantMap initial;
    for (int index = 0; index < count; ++index) {
        initial.insert(QString::fromUtf8(names[index]), values[index]);
    }
    QObject *object = component.createWithInitialProperties(initial);
    if (!object) {
        g_load_error = component_errors(component);
        return nullptr;
    }
    // The shim never destroys a root; this one is ours to keep.
    QQmlEngine::setObjectOwnership(object, QQmlEngine::CppOwnership);
    g_roots.push_back(object);
    complete_icon_theme();
    retranslate_if(!g_language.isEmpty() && drop_foreign_catalogs());
    return object;
}

int tessera_qt_invoke_text(void *object, const char *method, const char *text, int number) {
    auto *target = static_cast<QObject *>(object);
    if (!target) {
        return 0;
    }
    // A QML (JavaScript) function is a method with `QVariant` parameters.
    return QMetaObject::invokeMethod(target, method, Qt::DirectConnection,
                                     Q_ARG(QVariant, QVariant(QString::fromUtf8(text))),
                                     Q_ARG(QVariant, QVariant(number)))
               ? 1
               : 0;
}

int tessera_qt_invoke(void *object, const char *method) {
    auto *target = static_cast<QObject *>(object);
    if (!target) {
        return 0;
    }
    return QMetaObject::invokeMethod(target, method, Qt::DirectConnection) ? 1 : 0;
}

int tessera_qt_set_text(void *root, const char *object_name, const char *name, const char *value) {
    auto *object = find(root, object_name);
    return object && object->setProperty(name, QString::fromUtf8(value)) ? 1 : 0;
}

uint64_t tessera_qt_window_id(void *object) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(object));
    return window ? static_cast<uint64_t>(window->winId()) : 0;
}

// A property of `object`; a dotted name (`icon.name`) reads a grouped one, which `property()` cannot.
static QVariant read_property(QObject *object, const char *name) {
    return std::strchr(name, '.') ? QQmlProperty(object, QString::fromUtf8(name)).read() : object->property(name);
}

int tessera_qt_text_of(void *root, const char *object_name, const char *name, char *out, int capacity) {
    auto *object = find(root, object_name);
    if (!object) {
        return -1;
    }
    const QVariant value = read_property(object, name);
    if (!value.isValid()) {
        return -1;
    }
    return copy_out(value.toString().toUtf8(), out, capacity);
}

int tessera_qt_has_layer_shell(void *root) {
    auto *object = static_cast<QObject *>(root);
    if (!object) {
        return 0;
    }
    const auto children = object->findChildren<QObject *>();
    for (auto *child : children) {
        if (std::strcmp(child->metaObject()->className(), "LayerShellQt::Window") == 0) {
            return 1;
        }
    }
    return 0;
}

int tessera_qt_platform_name(char *out, int capacity) {
    if (QCoreApplication::instance() == nullptr) {
        return -1;
    }
    return copy_out(QGuiApplication::platformName().toUtf8(), out, capacity);
}

int tessera_qt_desktop_file_name(char *out, int capacity) {
    if (QCoreApplication::instance() == nullptr) {
        return -1;
    }
    return copy_out(QGuiApplication::desktopFileName().toUtf8(), out, capacity);
}

int tessera_qt_window_icon_name(char *out, int capacity) {
    if (QCoreApplication::instance() == nullptr) {
        return -1;
    }
    return copy_out(QGuiApplication::windowIcon().name().toUtf8(), out, capacity);
}

int tessera_qt_window_icon_is_null() {
    if (QCoreApplication::instance() == nullptr) {
        return 1;
    }
    return QGuiApplication::windowIcon().isNull();
}

int tessera_qt_runtime_version(char *out, int capacity) {
    return copy_out(QByteArray(qVersion()), out, capacity);
}

void tessera_qt_choose_folder(const char *title, const char *initial, int initial_length,
                              int poll_ms, tessera_qt_folder_done done, void *context) {
    if (!done) {
        return;
    }
    QQuickWindow *owner = preferences_owner();
    if (!g_engine || !owner) {
        done(context, -1, nullptr, 0);
        return;
    }
    QQmlComponent component(g_engine);
    component.setData(
        QByteArrayLiteral("import QtQuick\n"
                          "import QtQuick.Dialogs\n"
                          "FolderDialog {\n"
                          "    modality: Qt.WindowModal\n"
                          "}\n"),
        QUrl());
    if (component.isError() || component.status() != QQmlComponent::Ready) {
        done(context, -1, nullptr, 0);
        return;
    }
    QVariantMap properties;
    properties.insert(QStringLiteral("parentWindow"), QVariant::fromValue(owner));
    properties.insert(QStringLiteral("title"), QString::fromUtf8(title ? title : ""));
    if (initial && initial_length > 0) {
        properties.insert(QStringLiteral("currentFolder"),
                          QUrl::fromLocalFile(QFile::decodeName(QByteArray(initial, initial_length))));
    }
    QObject *dialog = component.createWithInitialProperties(properties);
    if (!dialog) {
        done(context, -1, nullptr, 0);
        return;
    }
    QQmlEngine::setObjectOwnership(dialog, QQmlEngine::CppOwnership);
    const QMetaObject *meta = dialog->metaObject();
    if (meta->indexOfSignal("accepted()") < 0 || meta->indexOfSignal("rejected()") < 0) {
        delete dialog;
        done(context, -1, nullptr, 0);
        return;
    }
    dialog->setParent(owner);
    auto *watch = new QObject;
    auto *request = new FolderRequest(done, context, watch);
    // Qt6 has no `connect(sender, SIGNAL(...), receiver, lambda)` overload, so watch the dialog
    // with a timer: when it closes, `result` tells accept from cancel. A missing `result`
    // reads as cancel. Report the native result and any local path separately.
    auto *timer = new QTimer(watch);
    timer->setInterval(poll_ms);
    QObject::connect(timer, &QTimer::timeout, watch, [dialog, request, timer] {
        if (!request->done || dialog->property("visible").toBool()) {
            return;
        }
        timer->stop();
        QByteArray path;
        int code = 0;
        if (dialog->property("result").toInt() == 1 /* QML Dialog.Accepted */) {
            code = 1;
            const QUrl url = dialog->property("selectedFolder").toUrl();
            if (url.isLocalFile()) {
                path = QFile::encodeName(url.toLocalFile());
            }
        }
        request->finish(dialog, code, path);
    });
    timer->start();
    QObject::connect(dialog, &QObject::destroyed, watch, [watch, request] {
        if (request->done) {
            auto callback = request->done;
            auto *ctx = request->context;
            request->done = nullptr;
            request->answered = true;
            callback(ctx, 0, nullptr, 0);
        }
        watch->deleteLater();
    });
    QMetaObject::invokeMethod(dialog, "open");
}

} // extern "C"
