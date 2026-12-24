#pragma once

#include <QtCore/QDir>
#include <QtCore/QStandardPaths>
#include <QtCore/QTemporaryDir>
#include <QtCore/QTemporaryFile>
#include <QtGui/QPalette>

namespace tessera_qt {

// KSharedConfig caches by path. Give each publication a fresh file and keep it
// available for late readers until the private directory is removed at exit.
inline QString write_colour_scheme(const QPalette &palette) {
    const QString runtime = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (runtime.isEmpty()) {
        return {};
    }
    static const QTemporaryDir folder(QDir(runtime).filePath(QStringLiteral("tessera-XXXXXX")));
    if (!folder.isValid()) {
        return {};
    }
    const QColor face = palette.color(QPalette::Window);
    const QColor ink = palette.color(QPalette::WindowText);
    const QColor highlight = palette.color(QPalette::Highlight);
    const QColor highlightedText = palette.color(QPalette::HighlightedText);
    QTemporaryFile file(folder.filePath(
        QStringLiteral("tessera-scheme-%1-%2-%3-%4-%5-XXXXXX.colors")
            .arg(face.name().mid(1), ink.name().mid(1), highlight.name().mid(1),
                 highlightedText.name().mid(1), palette.color(QPalette::Link).name().mid(1))));
    if (!file.open()) {
        return {};
    }
    const auto triple = [](const QColor &color) {
        return QStringLiteral("%1,%2,%3").arg(color.red()).arg(color.green()).arg(color.blue());
    };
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
    if (!file.flush() || file.error() != QFileDevice::NoError) {
        return {};
    }
    const QString path = file.fileName();
    file.setAutoRemove(false);
    return path;
}

} // namespace tessera_qt
