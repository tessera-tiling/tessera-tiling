// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

Item {
    id: diagram
    required property string shapes
    required property string description
    property bool decorative: false
    property bool lessMotion: Translation.lessMotion
    readonly property var model: shapes !== "" ? JSON.parse(shapes) : null
    readonly property real gridWidth: model ? model.width : 0
    readonly property real gridHeight: model ? model.height : 0
    readonly property bool dark: !!(QQC2.ApplicationWindow.window && QQC2.ApplicationWindow.window.dark)
    readonly property bool compact: Ui.compact
    readonly property bool drawn: SettingsPolicy.switchDiagram(model !== null, compact)
    readonly property var artwork: model ? model.artwork : null
    objectName: "diagram"
    visible: drawn
    implicitWidth: drawn ? gridWidth : 0
    implicitHeight: drawn ? gridHeight : 0
    width: implicitWidth
    height: implicitHeight
    Accessible.role: Accessible.Graphic
    Accessible.name: description
    Accessible.ignored: !drawn || decorative

    ArtworkView {
        anchors.fill: parent
        objectName: diagram.objectName + "-artwork"
        visible: diagram.artwork !== null
        pictureKey: diagram.artwork
        dark: diagram.dark
        contrast: Translation.moreContrast
        reducedMotion: diagram.lessMotion
        Accessible.ignored: true
    }
    PaintedPicture {
        anchors.fill: parent
        visible: diagram.artwork === null
        ops: diagram.model ? diagram.model[diagram.dark ? "dark" : "light"] : []
        Accessible.ignored: true
    }
    Component.onCompleted: Ui.host = QQC2.ApplicationWindow.window ?? Ui.host
}
