// SPDX-License-Identifier: GPL-3.0-or-later
// FormDelegateCollapsible.qml
// A section that opens and closes, as fold: its title,
// a short summary of what is inside aligned right, and the neutral chevron, down while closed.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import app.tesseratiling.tessera

FormCard.AbstractFormDelegate {
    id: control

    leftPadding: Translation.values.spacingControlPadH
    rightPadding: Translation.values.spacingControlPadH
    topPadding: Translation.values.spacingControlPadV
    bottomPadding: Translation.values.spacingControlPadV
    implicitHeight: Math.max(contentItem.implicitHeight + topPadding + bottomPadding, Translation.measureFoldMinHeight)

    property string label: ""
    // page): the click then does not flip `collapsed` and break the owner's binding.
    property bool selfToggle: true
    property string statusMessage: ""
    // A note a reader hears with the title that the header does not draw; empty hears the
    // status message, then the summary.
    property string spokenNote: ""
    // What the section holds, in a few words beside the title; empty draws nothing.
    property string summary: ""
    // The neutral raster of the fold node's chevron.
    property var art: null
    property bool collapsed: true
    default property alias content: innerContent.data

    // The header is a button that opens and closes the section: a reader hears its title, the
    // privacy note under it, and whether the section is open. Qt 6.12 has the expandable and
    // expanded states for that; Qt 6.11 (Ubuntu 26.10) has no such properties, and assigning
    // them in the file makes the whole component fail to load. They are bound by name, only
    // where they exist; older Qt says "checked", the closest state it has.
    readonly property bool hasExpandedState: "expanded" in control.Accessible

    Accessible.role: Accessible.Button
    Accessible.name: control.label
    Accessible.description: control.spokenNote !== "" ? control.spokenNote : control.statusMessage !== "" ? control.statusMessage : control.summary

    Binding {
        when: control.hasExpandedState
        target: control.Accessible
        property: "expandable"
        value: true
    }

    Binding {
        when: control.hasExpandedState
        target: control.Accessible
        property: "expanded"
        value: !control.collapsed
    }

    // Qt 6.11 has no expanded state: the header is read as a checkable button that is checked
    // while the section is open. A press never toggles `checked` itself: the section opens or
    // closes by `collapsed`, and `checked` follows it.
    checkable: !control.hasExpandedState
    // The press toggled it: put it back, `collapsed` says it.
    onCheckedChanged: {
        if (!control.hasExpandedState && control.checked === control.collapsed)
            control.checked = !control.collapsed;
    }

    Binding {
        when: !control.hasExpandedState
        target: control
        property: "checked"
        value: !control.collapsed
    }

    // The button hands its checkable and checked states to the reader only when accessibility
    // was already on as they were set; the header states them itself.
    Binding {
        when: !control.hasExpandedState
        target: control.Accessible
        property: "checkable"
        value: true
    }

    Binding {
        when: !control.hasExpandedState
        target: control.Accessible
        property: "checked"
        value: !control.collapsed
    }

    contentItem: ColumnLayout {
        spacing: Translation.values.spacingTight

        RowLayout {
            Layout.fillWidth: true
            spacing: Translation.values.spacingTight

            QQC2.Label {
                textFormat: Text.PlainText
                objectName: control.objectName + "-title"
                text: control.label
                // Let the summary wrap first, leaving room for a long title to wrap as well.
                Layout.minimumWidth: ShellActions.collapsibleTitleWidth(implicitWidth, control.availableWidth)
                Layout.fillWidth: true
                font.pointSize: Translation.fontPointSizeBody
                font.weight: Font.Medium
                wrapMode: Text.Wrap
                elide: Text.ElideNone
            }

            QQC2.Label {
                textFormat: Text.PlainText
                objectName: control.objectName + "-summary"
                visible: control.summary !== ""
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignRight
                text: control.summary
                font.pointSize: Translation.fontPointSizeBody
                color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                wrapMode: Text.Wrap
                elide: Text.ElideNone
                Accessible.ignored: true
            }

            SymbolIcon {
                objectName: control.objectName + "-chevron"
                art: control.art
                // The neutral chevron points to the reading end: down while closed, up while open.
                rotation: (control.collapsed ? 90 : -90) * (control.mirrored ? -1 : 1)
                Accessible.ignored: true
            }
        }

        // A long warning wraps under the header instead of running off the card.
        QQC2.Label {
            textFormat: Text.PlainText
            Layout.fillWidth: true
            text: control.statusMessage
            font.pointSize: Translation.fontPointSizeBody
            color: Kirigami.Theme.disabledTextColor
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            visible: text !== ""
        }

        Item {
            id: innerContent
            Layout.fillWidth: true
            visible: !control.collapsed
            implicitHeight: childrenRect.height
        }
    }

    // The header toggles; a covering MouseArea would keep the reader from selecting the text
    // inside.
    onClicked: {
        if (control.selfToggle) {
            control.collapsed = !control.collapsed;
        }
    }
}
