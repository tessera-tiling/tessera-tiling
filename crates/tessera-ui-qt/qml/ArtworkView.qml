// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Window
import app.tesseratiling.tessera

RasterArtwork {
    id: root
    player: player
    property var pictureKey: null
    property bool dark: false
    property bool contrast: false
    property bool reducedMotion: false
    readonly property real pixelScale: Screen.devicePixelRatio
    readonly property var hostingWindow: Window.window

    function updatePlayer() {
        player.configure(pictureKey ? JSON.stringify(pictureKey) : "", width, height,
                         pixelScale, dark, contrast, reducedMotion,
                         visible && hostingWindow !== null && hostingWindow.visible)
    }
    onPictureKeyChanged: updatePlayer()
    onWidthChanged: updatePlayer()
    onHeightChanged: updatePlayer()
    onDarkChanged: updatePlayer()
    onContrastChanged: updatePlayer()
    onPixelScaleChanged: updatePlayer()
    onReducedMotionChanged: updatePlayer()
    onVisibleChanged: updatePlayer()
    onHostingWindowChanged: updatePlayer()
    Component.onCompleted: updatePlayer()
    onWake: player.wake()
    ArtworkPlayer { id: player }
    Connections {
        target: root.Window.window
        function onVisibleChanged() { root.updatePlayer() }
    }
}
