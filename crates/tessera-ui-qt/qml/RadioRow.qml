// SPDX-License-Identifier: GPL-3.0-or-later
// RadioRow.qml
// A row that offers two or three options as radio buttons, so none is hidden behind a drop-down
// (the rules page's default for the other windows). As `.row.stack`, its title
// is bold above the options, each option with its own help under it. The page's row model owns
// the choice: `chosen` reports a click, and what the row then holds comes back through
// `selected`, which puts a refused choice back.
import app.tesseratiling.tessera
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigamiaddons.formcard as FormCard
import org.kde.kirigami as Kirigami

// An item, not the layout: the box of `boxed` is anchored to the row, which a child of a layout
// may not be.
Item {
    property var optionNodes: []
    property string nodeId: ""
    property string titleNodeId: ""
    id: root

    property string title: ""
    property string description: ""
    // What a reader hears after the title.
    property string spoken: description
    property var options: []
    // The help under each option, by position (`rowOptionHelp`); an option without one shows
    // only its name.
    property var descriptions: []
    // The object name of each option, by position; without one it is `<name>-option-<n>`.
    property var optionNames: []
    property int selected: -1
    // Draw the row in a box of its own (the tools group of the AI agents page), with a gap
    // above and under it.
    property bool boxed: false
    // The padding above and under the options: the gap of the box, or the form row's own.
    readonly property real padV: boxed ? Translation.values.spacingPage : Ui.formRowPadding
    // The form row's inline padding, as every flat row of the form takes it; the box has its own.
    readonly property real padH: boxed ? 0 : Ui.formRowPaddingInline
    readonly property real gap: boxed ? Translation.values.spacingPage : 0
    // Where something drawn under the options goes (the preview of the notice): it declares
    // itself with `parent: root.footerHost`.
    readonly property Item footerHost: footer

    signal chosen(int position)

    readonly property alias hovered: hover.hovered

    implicitWidth: column.implicitWidth + 2 * padH
    implicitHeight: column.implicitHeight + 2 * padV

    HoverHandler {
        id: hover
    }

    CardSegment {
        position: "only"
        gap: root.gap
        bottomGap: root.gap
        card: ({ radius: Translation.values.measureCardRadius, borderWidth: Translation.values.measureCardBorder })
        visible: root.boxed
    }

    ColumnLayout {
        id: column

        anchors.left: parent.left
        anchors.right: parent.right
        anchors.leftMargin: root.padH
        anchors.rightMargin: root.padH
        anchors.top: parent.top
        anchors.topMargin: root.padV
        spacing: root.boxed ? Translation.values.spacingSymbol : Translation.spacingNone

        FormCard.AbstractFormDelegate {
            readonly property string nodeId: root.titleNodeId
            id: titleRow

            Layout.fillWidth: true
            // The legend sits right over its options, a gap of `spacingOptionColumn` between.
            Layout.bottomMargin: root.boxed ? 0 : Translation.values.spacingOptionColumn
            visible: root.title !== ""
            background: null
            // The unboxed row of a form page starts at the page's edge, as stack does.
            verticalPadding: 0
            horizontalPadding: root.boxed ? Translation.values.spacingRowPadH : 0
            focusPolicy: Qt.NoFocus
            Accessible.role: Accessible.StaticText
            Accessible.name: root.title
            Accessible.description: root.spoken
            // The stock delegate pads and floors its height; the form row's legend is its text alone.
            Binding { target: titleRow; property: "verticalPadding"; value: 0; when: !root.boxed }
            Binding { target: titleRow; property: "implicitHeight"; value: titleRow.contentItem.implicitHeight; when: !root.boxed }
            contentItem: FormRow {
                name: root.objectName
                stacked: true
                label: root.title
                description: root.description
            }
        }

        QQC2.ButtonGroup {
            id: group
        }

        // The radio button inside a FormRadioDelegate is a control of its own to a screen
        // reader: it takes the name of the delegate.
        function nameButtonsInside(item, delegate) {
            for (const child of item.children) {
                if (child.indicator !== undefined)
                    child.Accessible.name = Qt.binding(() => delegate.text);
                else
                    nameButtonsInside(child, delegate);
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: Translation.values.spacingOptionColumn

        Repeater {
            model: root.options

            FormCard.FormRadioDelegate {
                readonly property var part: root.optionNodes[index] ?? null
                readonly property string nodeId: part?.id ?? ""
                id: option
                Layout.fillWidth: true
                objectName: root.optionNames[index] ?? root.objectName + "-option-" + index
                // The prototype packs the options: no blank around one, `spacingOptionColumn`
                // between two, and the help right under its line.
                verticalPadding: 0
                horizontalPadding: root.boxed ? Translation.values.spacingRowPadH : 0
                QQC2.ButtonGroup.group: group
                text: modelData
                description: root.descriptions[index] ?? ""
                Accessible.name: text
                Component.onCompleted: column.nameButtonsInside(contentItem, option)
                checked: index === root.selected

                // Kirigami's own row leaves no gap after the indicator and hangs the help under
                // the indicator; spaces the two and starts the help under the
                // option's words. Same parts, laid out by hand (the template delegate draws
                // nothing itself).
                contentItem: Item {
                    implicitWidth: body.implicitWidth
                    implicitHeight: body.implicitHeight

                    Column {
                        id: body

                        width: option.availableWidth
                        spacing: Translation.values.spacingCaption

                        Item {
                            readonly property string nodeId: Ui.part(option.part, "radio")?.id ?? ""
                            id: line

                            width: parent.width
                            implicitHeight: Math.max(Translation.values.measureMinTarget, button.implicitHeight, textLabel.implicitHeight)

                            QQC2.RadioButton {
                                id: button

                                anchors.left: parent.left
                                anchors.verticalCenter: parent.verticalCenter
                                focusPolicy: Qt.NoFocus
                                padding: 0
                                spacing: Translation.spacingNone
                                contentItem: null
                                // Drawn by hand: the style's ring vanishes on the dark surface.
                                indicator: Rectangle {
                                    implicitWidth: Translation.iconSmall
                                    implicitHeight: Translation.iconSmall
                                    radius: width / 2
                                    color: "transparent"
                                    border.width: Translation.values.measureCardBorder
                                    border.color: button.checked ? Kirigami.Theme.highlightColor : Qt.alpha(Kirigami.Theme.textColor, Translation.opacityDescription)
                                    Rectangle {
                                        anchors.centerIn: parent
                                        width: parent.width / 2
                                        height: width
                                        radius: width / 2
                                        color: Kirigami.Theme.highlightColor
                                        visible: button.checked
                                    }
                                }
                                implicitWidth: indicator.implicitWidth
                                implicitHeight: indicator.implicitHeight
                                enabled: option.enabled
                                checked: option.checked
                                onToggled: option.toggled()
                                onClicked: option.clicked()
                                onCheckedChanged: {
                                    option.checked = checked;
                                    checked = Qt.binding(() => option.checked);
                                }
                            }

                            QQC2.Label {
                                textFormat: Text.PlainText
                                id: textLabel

                                anchors.left: button.right
                                anchors.leftMargin: Translation.values.spacingSymbol
                                anchors.right: parent.right
                                anchors.verticalCenter: parent.verticalCenter
                                text: option.text
                                wrapMode: Text.Wrap
                                color: option.enabled ? Kirigami.Theme.textColor : Kirigami.Theme.disabledTextColor
                            }
                        }

                        // The help starts at the option's words, under them.
                        QQC2.Label {
                            textFormat: Text.PlainText
                            readonly property string nodeId: (Ui.part(option.part, "help") ?? Ui.part(option.part, "hint"))?.id ?? ""
                            id: descriptionLabel

                            x: button.width + Translation.values.spacingSymbol
                            width: parent.width - x
                            topPadding: Translation.values.spacingHelp
                            visible: option.description !== ""
                            text: option.description
                            font: Kirigami.Theme.smallFont
                            wrapMode: Text.Wrap
                            color: Ui.mutedText
                        }
                    }
                }

                // How far the help sits under the option's line (the tests read it).
                readonly property real helpPixelSize: fontSize(descriptionLabel.font)
                readonly property real optionPixelSize: fontSize(textLabel.font)
                function fontSize(f) { return f.pixelSize > 0 ? f.pixelSize : f.pointSize; }
                // The ring's colour, and the accent a checked option must wear.
                readonly property color indicatorColor: button.indicator.border.color
                readonly property color accentColor: Kirigami.Theme.highlightColor
                readonly property real helpGap: description === "" ? 0 : descriptionLabel.y - line.height
                // What the option's own parts add up to, for the tests: its line, the gap, the help.
                readonly property real lineHeight: line.height
                readonly property real helpHeight: option.description !== "" ? descriptionLabel.height : 0

                // A choice, however it is made (a click, a key, assistive technology).
                onCheckedChanged: {
                    if (checked && index !== root.selected)
                        root.chosen(index);
                }

                onClicked: {
                    // A click replaces the binding: put the row's own state back, so a refused
                    // choice shows as refused.
                    checked = Qt.binding(() => index === root.selected);
                }
            }
        }
        }

        Item {
            id: footer

            Layout.fillWidth: true
            Layout.topMargin: 0
            implicitHeight: childrenRect.height
            visible: childrenRect.height > 0
        }
    }
}
