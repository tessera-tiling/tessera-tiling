// SPDX-License-Identifier: GPL-3.0-or-later
// A band the core puts over a page: its picture, its lines and the buttons it has. The native
// message draws the frame and the glyph of a failure or a warning; an offer has the tint of a
// notice. The parts over it stand where the core places them.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Item {
    id: bandItem
    property var band: null
    // The values, the tint and the picture form of the page the band stands on.
    property var drawn: null
    property color tone: Ui.accentColor
    property bool dark: Ui.dark
    property bool moreContrast: Translation.moreContrast
    signal pressed(string node)

    readonly property string nodeId: band ? band.id : ""
    readonly property bool failed: band !== null && band.level === "failure"
    readonly property bool warned: band !== null && band.level === "warning"
    readonly property string text: band ? (band.accessibleName ?? "") : ""
    visible: band !== null
    Accessible.role: failed ? Accessible.AlertMessage : Accessible.StatusBar
    Accessible.name: text

    Kirigami.InlineMessage {
        anchors.fill: parent
        objectName: bandItem.objectName + "-message"
        visible: bandItem.failed || bandItem.warned
        type: bandItem.failed ? Kirigami.MessageType.Error : Kirigami.MessageType.Warning
        Accessible.ignored: true
    }

    Rectangle {
        readonly property var metrics: bandItem.drawn?.notice
        anchors.fill: parent
        visible: !bandItem.failed && !bandItem.warned
        radius: metrics?.radius ?? 0
        color: Qt.tint(Kirigami.Theme.backgroundColor, Qt.alpha(bandItem.tone, metrics?.fill ?? 0))
        border.width: metrics?.width ?? 0
        border.color: Qt.alpha(bandItem.tone, metrics?.outline ?? 0)
    }

    // An image cannot be given its implicit size, so the slot around it has it.
    Item {
        id: bandPicture
        readonly property var picture: Ui.part(bandItem.band, "preview")
        readonly property string nodeId: picture?.id ?? ""
        visible: !!picture
        implicitWidth: picture?.preview?.capWidth ?? 0
        implicitHeight: implicitWidth * (picture?.preview?.aspect ?? 0)
        ArtworkView {
            anchors.fill: parent
            objectName: bandItem.objectName + "-preview"
            pictureKey: bandPicture.picture?.preview?.artwork ?? null
            dark: bandItem.dark
            contrast: bandItem.moreContrast
            reducedMotion: Translation.lessMotion
            Accessible.ignored: true
        }
    }

    ColumnLayout {
        readonly property var group: Ui.part(bandItem.band, "text")
        readonly property string nodeId: group ? group.id : ""
        Repeater {
            model: Ui.parts(parent.group, "line")
            QQC2.Label {
                textFormat: Text.PlainText
                required property var modelData
                required property int index
                readonly property string nodeId: modelData.id
                readonly property bool detail: ShellActions.bannerLineMuted(index)
                readonly property font face: detail ? Kirigami.Theme.smallFont : Kirigami.Theme.defaultFont
                objectName: bandItem.objectName + "-line-" + index
                Layout.fillWidth: true
                text: Ui.text(modelData)
                font.family: face.family
                font.pointSize: face.pointSize
                font.weight: Ui.weight(modelData)
                color: detail ? Ui.mutedText : Kirigami.Theme.textColor
                wrapMode: Text.Wrap
                Accessible.ignored: true
            }
        }
    }

    Repeater {
        model: bandItem.band ? bandItem.band.children.filter(item => item.kind === "Button") : []
        QQC2.Button {
            required property var modelData
            readonly property string nodeId: modelData.id
            objectName: bandItem.objectName + "-" + modelData.name
            text: Ui.text(modelData)
            Accessible.name: modelData.accessibleName || text
            enabled: modelData.enabled
            onClicked: bandItem.pressed(nodeId)
        }
    }
}
