// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import app.tesseratiling.tessera

RasterArtwork {
    id: root
    player: player
    property var pictureKey: null
    property bool dark: false
    property bool contrast: false
    property bool reducedMotion: false
    readonly property real pixelScale: Screen.devicePixelRatio

    function updatePlayer() {
        player.configure(pictureKey ? JSON.stringify(pictureKey) : "", width, height,
                         pixelScale, dark, contrast, reducedMotion, visible)
    }
    onPictureKeyChanged: updatePlayer()
    onWidthChanged: updatePlayer()
    onHeightChanged: updatePlayer()
    onDarkChanged: updatePlayer()
    onContrastChanged: updatePlayer()
    onPixelScaleChanged: updatePlayer()
    onReducedMotionChanged: updatePlayer()
    onVisibleChanged: updatePlayer()
    Component.onCompleted: updatePlayer()
    ArtworkPlayer { id: player }
}
