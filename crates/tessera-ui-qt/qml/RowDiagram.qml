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
    readonly property var track: artwork ? artwork[dark ? "dark" : "light"] : null
    property int frameIndex: 0
    objectName: "diagram"
    visible: drawn
    implicitWidth: drawn ? gridWidth : 0
    implicitHeight: drawn ? gridHeight : 0
    width: implicitWidth
    height: implicitHeight
    Accessible.role: Accessible.Graphic
    Accessible.name: description
    Accessible.ignored: !drawn || decorative
    onModelChanged: frameIndex = 0
    onDarkChanged: frameIndex = 0

    Image {
        id: artworkImage
        property int retryToken: 0
        anchors.fill: parent
        objectName: diagram.objectName + "-artwork"
        visible: diagram.artwork !== null
        retainWhileLoading: true
        fillMode: Image.PreserveAspectFit
        sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
        sourceSize.height: Math.ceil(height * Screen.devicePixelRatio)
        readonly property string sampledSource: !diagram.track ? "" : diagram.lessMotion || diagram.frameIndex >= diagram.track.frames.length
            ? diagram.track.still : diagram.track.frames[diagram.frameIndex]
        source: {
            retryToken;
            return sampledSource === "" || width <= 0 || height <= 0 ? "" : StyleCatalog.rasterArtwork(sampledSource, Math.ceil(width * Screen.devicePixelRatio), Math.ceil(height * Screen.devicePixelRatio));
        }
        Timer {
            interval: diagram.artwork ? Math.max(1, diagram.artwork.frameMs) : 1
            repeat: true
            running: artworkImage.visible && diagram.visible && artworkImage.sampledSource !== "" && artworkImage.width > 0 && artworkImage.height > 0 && artworkImage.source.toString() === ""
            onTriggered: artworkImage.retryToken++
        }
        Accessible.ignored: true
    }
    PaintedPicture {
        anchors.fill: parent
        visible: diagram.artwork === null
        ops: diagram.model ? diagram.model[diagram.dark ? "dark" : "light"] : []
        Accessible.ignored: true
    }
    Timer {
        interval: diagram.artwork ? Math.max(1, diagram.artwork.frameMs) : 1
        repeat: true
        running: diagram.drawn && !diagram.lessMotion && diagram.track && diagram.frameIndex < diagram.track.frames.length
        onTriggered: diagram.frameIndex++
    }
    Component.onCompleted: Ui.host = QQC2.ApplicationWindow.window ?? Ui.host
}
