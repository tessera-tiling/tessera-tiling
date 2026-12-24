// SPDX-License-Identifier: GPL-3.0-or-later
#pragma once

#include <QtCore/QDir>
#include <QtCore/QStandardPaths>
#include <QtCore/QTemporaryDir>

// Keep the scheme files for the lifetime of the application.
static const QTemporaryDir &scheme_folder() {
    static const QString runtime = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (!runtime.isEmpty()) {
        static const QTemporaryDir folder(QDir(runtime).filePath(QStringLiteral("tessera-XXXXXX")));
        if (folder.isValid())
            return folder;
    }
    static const QTemporaryDir fallback;
    return fallback;
}
