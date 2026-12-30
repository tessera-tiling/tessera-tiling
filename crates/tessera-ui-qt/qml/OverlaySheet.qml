// SPDX-License-Identifier: GPL-3.0-or-later
// A sheet the core declares (`Kind::Sheet`): its title, a body for the rows the node holds and
// its buttons, in the order and under the ids the node gives them (the first, `close`, ends the
// sheet). The card is as wide and as tall as the measures the node names (`Ui.measure`); the
// host realizes the node's other children inside the body and hears a press on `pressed`.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.Dialog {
    id: sheet

    background: Rectangle {
        objectName: "sheet-background"
        color: Kirigami.Theme.backgroundColor
        radius: Translation.values.measureCardRadius
        border.width: Translation.values.measureCardBorder
        border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutlineSoft)
    }

    // The sheet node as `widgets.rs` passes it: `text`, `size`, `minHeight`, `pad`, `children`.
    property var node: null
    // The buttons of the node, in tree order; each one is `{id, name, text}`.
    readonly property var buttons: node ? node.children.filter(child => child.kind === "Button") : []
    // What the body holds: the rows the host puts there.
    default property alias body: bodyColumn.data

    // The id of the button the reader pressed.
    signal pressed(string id)

    readonly property real sheetWidth: Ui.measure(node ? node.size : null)
    readonly property real sheetMinHeight: Ui.measure(node ? node.minHeight : null)

    // How the sheet acts as a window, as the core declares it (`dialog`): modal or not, and the
    // button Escape presses. A sheet that declares none has no Escape.
    readonly property var escapeId: node && node.dialog ? node.dialog.escape : null

    parent: QQC2.Overlay.overlay
    // Where the core anchors the sheet (`anchor`): at the centre of the window. A node that
    // declares none gets no placement rule here.
    anchors.centerIn: node && node.anchor && node.anchor.kind === "center" ? parent : undefined
    modal: !!(node && node.dialog && node.dialog.modal)
    closePolicy: escapeId ? QQC2.Popup.CloseOnEscape : QQC2.Popup.NoAutoClose
    // The overlay adopts the sheet a frame after creation; unclamped until it does.
    width: sheetWidth > 0 ? Math.min(sheetWidth, parent ? parent.width : Number.POSITIVE_INFINITY) : implicitWidth
    height: Math.min(sheetMinHeight > 0 ? Math.max(sheetMinHeight, implicitHeight) : implicitHeight, parent ? parent.height : Number.POSITIVE_INFINITY)
    padding: Ui.space(node ? node.pad : null)
    title: Ui.text(node)
    Binding {
        target: scroll.parent
        property: "Accessible.name"
        value: sheet.title
    }

    // Escape presses the button the core names for it; the core closes the sheet.
    onRejected: if (escapeId) sheet.pressed(escapeId)

    contentItem: QQC2.ScrollView {
        id: scroll
        objectName: "sheet-scroll"
        clip: true
        implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                                bodyColumn.implicitWidth + leftPadding + rightPadding)
        contentWidth: availableWidth
        contentHeight: bodyColumn.implicitHeight

        ColumnLayout {
            id: bodyColumn
            width: scroll.availableWidth
            spacing: Ui.space(sheet.node ? sheet.node.gap : null)
        }
    }

    header: RowLayout {
        objectName: "sheet-header"
        spacing: Translation.values.spacingRelated

        QQC2.Label {
            textFormat: Text.PlainText
            Layout.margins: Translation.values.spacingRelated
            Layout.fillWidth: true
            text: sheet.title
        }

        Repeater {
            model: sheet.buttons

            ActionButton {
                required property var modelData

                Layout.margins: Translation.values.spacingRelated
                objectName: modelData.id
                enabled: modelData.enabled !== false
                text: modelData.text
                // The core's `Clear` on the sheet's close button is a dismiss `×`; Breeze draws
                // `edit-clear` (the symbol `Ui.symbol` gives it, for a search field) as `⌫`.
                icon.source: Ui.symbolSource(modelData.symbolArt, Ui.dark, Screen.devicePixelRatio)
                icon.color: "transparent"
                icon.width: Translation.iconSmall
                icon.height: Translation.iconSmall
                Accessible.name: modelData.accessibleName || text
                // The button Enter presses is the one the core names for the sheet.
                primary: modelData.id === sheet.node.defaultButton
                onClicked: sheet.pressed(modelData.id)
            }
        }
    }
}
