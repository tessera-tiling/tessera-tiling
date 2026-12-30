// SPDX-License-Identifier: GPL-3.0-or-later
// The symbol of a node: the neutral raster of its `symbolArt`, else the theme icon of a symbol
// the core draws no artwork for.

import QtQuick
import QtQuick.Window
import org.kde.kirigami as Kirigami

Item {
    id: root
    property var art: null
    property string symbol: ""
    property bool dark: Ui.dark
    property color themedColor: Ui.textColor
    readonly property string source: root.art ? Ui.symbolSource(root.art, root.dark, Screen.devicePixelRatio)
                                              : Ui.themedSymbol(root.symbol)

    implicitWidth: root.art ? image.sourceSize.width / Screen.devicePixelRatio : Translation.iconSmall
    implicitHeight: root.art ? image.sourceSize.height / Screen.devicePixelRatio : Translation.iconSmall

    Image {
        id: image
        objectName: root.objectName ? root.objectName + "-raster" : ""
        anchors.fill: parent
        source: root.art ? root.source : ""
        fillMode: Image.PreserveAspectFit
    }
    Kirigami.Icon {
        anchors.fill: parent
        visible: !root.art && root.source !== ""
        source: visible ? root.source : ""
        isMask: true
        color: root.themedColor
    }
}
