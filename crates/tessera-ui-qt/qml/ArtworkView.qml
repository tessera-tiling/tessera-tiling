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
    // `Window.window` read through a declared property: a bare `onWindowChanged`
    // handler does not resolve on this hand-registered type under module 1.0.
    readonly property var attachedWindow: Window.window

    function updatePlayer() {
        player.configure(pictureKey ? JSON.stringify(pictureKey) : "", width, height,
                         pixelScale, dark, contrast, reducedMotion,
                         visible && Window.window !== null && Window.window.visible,
                         exposed)
    }
    onPictureKeyChanged: updatePlayer()
    onWidthChanged: updatePlayer()
    onHeightChanged: updatePlayer()
    onDarkChanged: updatePlayer()
    onContrastChanged: updatePlayer()
    onPixelScaleChanged: updatePlayer()
    onReducedMotionChanged: updatePlayer()
    onVisibleChanged: updatePlayer()
    onExposedChanged: updatePlayer()
    onAttachedWindowChanged: updatePlayer()
    Component.onCompleted: updatePlayer()
    onWake: player.wake()
    ArtworkPlayer { id: player }
    Connections {
        target: root.Window.window
        function onVisibleChanged() { root.updatePlayer() }
    }
}
