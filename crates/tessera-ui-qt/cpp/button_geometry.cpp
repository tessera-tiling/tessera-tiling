// SPDX-License-Identifier: GPL-3.0-or-later
#include "button_geometry.h"
#include <QtCore/QUrl>
#include <QtGui/QIcon>

namespace tessera_qt {

bool button_icon_present(const QVariant &property) {
    if (property.typeId() == QMetaType::QIcon)
        return !property.value<QIcon>().isNull();
    if (property.typeId() != QMetaType::QUrl && property.typeId() != QMetaType::QString)
        return false;
    QString source = property.toString();
    if (source.startsWith(QStringLiteral("qrc:/")))
        source = source.mid(3);
    else if (source.startsWith(QStringLiteral("file:/")))
        source = QUrl(source).toLocalFile();
    const QIcon icon = source.contains(QLatin1Char('/')) ? QIcon(source) : QIcon::fromTheme(source);
    return !icon.isNull();
}

}
