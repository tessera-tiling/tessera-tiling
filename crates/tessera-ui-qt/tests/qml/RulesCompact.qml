// SPDX-License-Identifier: GPL-3.0-or-later
// RulesCompact.qml
// The rules page in a window that says it is compact (`PreferencesWindow.compact`) and is
// 430 px wide, the narrowest the Preferences window gets: the buttons of a rule go under its
// sentence.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    width: 430
    height: 900
    visible: true

    property bool compact: true

    RulesPagePanel {
        anchors.fill: parent
    }
}
