// The part of a window that takes the mouse: the rest of it, drawn or clear, lets a click through.
#include "shim.h"

#include <QtCore/QLibrary>
#include <QtGui/QGuiApplication>
#include <QtGui/QWindow>
#if QT_CONFIG(xcb)
#include <QtGui/qguiapplication_platform.h>
#endif

namespace {

#if QT_CONFIG(xcb)
// `xcb_shape_rectangles` and its types, from the library the xcb platform plugin links: this file
// needs no header or link of its own for it.
struct Rectangle {
    int16_t x, y;
    uint16_t width, height;
};
struct Cookie {
    unsigned int sequence;
};
using ShapeRectangles = Cookie (*)(xcb_connection_t *, uint8_t operation, uint8_t kind,
                                   uint8_t ordering, uint32_t window, int16_t x_offset,
                                   int16_t y_offset, uint32_t count, const Rectangle *);
constexpr uint8_t kShapeSet = 0;
constexpr uint8_t kShapeInput = 2;
constexpr uint8_t kUnsorted = 0;

// `QWindow::setMask` cuts the drawing on X11 too, so the input shape is set directly.
void set_x11_input(QWindow *window, const QRect &area) {
    const auto *x11 = qGuiApp->nativeInterface<QNativeInterface::QX11Application>();
    static const auto shape = reinterpret_cast<ShapeRectangles>(
        QLibrary::resolve(QStringLiteral("xcb-shape"), 0, "xcb_shape_rectangles"));
    // Qt keeps the shape of a window that takes no click at all.
    if (!x11 || !shape || !window->handle() || window->flags().testFlag(Qt::WindowTransparentForInput)) {
        return;
    }
    const qreal scale = window->devicePixelRatio();
    const Rectangle pixels{
        static_cast<int16_t>(qRound(area.x() * scale)), static_cast<int16_t>(qRound(area.y() * scale)),
        static_cast<uint16_t>(qRound(area.width() * scale)),
        static_cast<uint16_t>(qRound(area.height() * scale))};
    shape(x11->connection(), kShapeSet, kShapeInput, kUnsorted,
          static_cast<uint32_t>(window->winId()), 0, 0, 1, &pixels);
}
#endif

// Whether the display blends a clear part of a window: on X11 a compositing manager owns the
// `_NET_WM_CM_S<screen>` selection; Wayland always blends.
bool composited() {
#if QT_CONFIG(xcb)
    if (QGuiApplication::platformName() == QLatin1String("xcb")) {
        const auto *x11 = qGuiApp->nativeInterface<QNativeInterface::QX11Application>();
        using InternAtom = unsigned long (*)(void *, const char *, int);
        using Owner = unsigned long (*)(void *, unsigned long);
        using Screen = int (*)(void *);
        const auto atom = reinterpret_cast<InternAtom>(
            QLibrary::resolve(QStringLiteral("X11"), 6, "XInternAtom"));
        const auto owner = reinterpret_cast<Owner>(
            QLibrary::resolve(QStringLiteral("X11"), 6, "XGetSelectionOwner"));
        const auto screen = reinterpret_cast<Screen>(
            QLibrary::resolve(QStringLiteral("X11"), 6, "XDefaultScreen"));
        if (x11 && atom && owner && screen) {
            const QByteArray name = "_NET_WM_CM_S" + QByteArray::number(screen(x11->display()));
            return owner(x11->display(), atom(x11->display(), name.constData(), 0)) != 0;
        }
    }
#endif
    return true;
}

} // namespace

extern "C" int tessera_qt_composited() {
    return composited() ? 1 : 0;
}

extern "C" void tessera_qt_set_input_area(void *object, int x, int y, int width, int height) {
    auto *window = qobject_cast<QWindow *>(static_cast<QObject *>(object));
    if (!window) {
        return;
    }
    const QRect area(x, y, width, height);
#if QT_CONFIG(xcb)
    if (QGuiApplication::platformName() == QLatin1String("xcb")) {
        set_x11_input(window, area);
        return;
    }
#endif
    window->setMask(area);
}
