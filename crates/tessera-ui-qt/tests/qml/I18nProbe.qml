// SPDX-License-Identifier: GPL-3.0-or-later
// I18nProbe.qml
// Calls the KI18n global that KDE's QML components (kirigamiaddons) call: `i18ndc` exists only
// where the engine's root context carries a `KLocalizedQmlContext`.
import QtQuick

Window {
    width: 100
    height: 100
    visible: true

    Item {
        objectName: "i18n-probe"
        property string translated: i18ndc("tessera", "a test context", "Hello")
    }
}
