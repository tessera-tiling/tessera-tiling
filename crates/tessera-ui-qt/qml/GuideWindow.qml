// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls

Window {
    id: guide
    objectName: "guide"
    flags: Qt.Tool | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    color: "transparent"
    property string payload: "{}"
    readonly property var scene: JSON.parse(payload)
    property string answer: ""
    property string held: "0"
    function modifiers(flags) {
        held = String((flags & Qt.ControlModifier ? 1 : 0) + (flags & Qt.AltModifier ? 2 : 0)
                    + (flags & Qt.ShiftModifier ? 4 : 0) + (flags & Qt.MetaModifier ? 8 : 0))
    }
    title: scene.title || ""
    width: Math.min(scene.w || 1, screen.width - 32)
    height: Math.min(scene.h || 1, screen.height - 64)
    x: screen.virtualX + (screen.width - width) / 2
    y: screen.virtualY + (screen.height - height) / 2
    function present() { show(); requestActivate(); canvas.forceActiveFocus() }
    function dismiss() { hide() }
    function finish(result) { answer = result; hide() }
    onActiveChanged: if (!active && visible && answer === "") finish("close")
    onClosing: if (answer === "") answer = "close"
    Flickable {
        id: canvas
        anchors.fill: parent
        contentWidth: guide.scene.w || 1
        contentHeight: guide.scene.h || 1
        clip: true
        Accessible.role: Accessible.Dialog
        Accessible.name: guide.title
        Keys.onPressed: event => guide.modifiers(event.modifiers)
        Keys.onReleased: event => guide.modifiers(event.modifiers)
        Keys.onEscapePressed: guide.finish("close")
        ScrollBar.vertical: ScrollBar {}
        ScrollBar.horizontal: ScrollBar {}
        Repeater {
            model: guide.scene.cells || []
            delegate: Rectangle {
                id: cell
                required property var modelData
                x: modelData.x
                y: modelData.y
                width: modelData.w
                height: modelData.h
                radius: modelData.radius
                color: modelData.fill || "transparent"
                Accessible.name: modelData.name
                Accessible.role: modelData.edit ? Accessible.Button : Accessible.StaticText
                Accessible.onPressAction: if (modelData.edit) guide.finish("change")
                Text {
                    anchors.fill: parent
                    text: cell.modelData.text
                    textFormat: Text.PlainText
                    color: cell.modelData.ink
                    font.pixelSize: cell.modelData.size
                    horizontalAlignment: cell.modelData.fill ? Text.AlignHCenter : Text.AlignLeft
                    verticalAlignment: Text.AlignVCenter
                    wrapMode: Text.Wrap
                    elide: Text.ElideRight
                }
                TapHandler {
                    enabled: cell.modelData.edit
                    onTapped: guide.finish("change")
                }
            }
        }
    }
}
