// SPDX-License-Identifier: GPL-3.0-or-later
// TreeNodeView.qml
// One node of a page tree that has no form rows (a contributed page's panel, its notes, its
// buttons, its key field and a control outside any row), drawn by its kind under the node's id as
// its object name, with its children drawn the same way. It takes the node and the page's
// controller, and tells the controller what the reader did to a node: every text, every order and
// every value is the tree's.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Item {
    readonly property string nodeId: node?.id ?? ""
    id: view

    property var node: null
    property var controller: null
    readonly property string kind: node ? node.kind : ""
    readonly property bool container: kind === "Group" || kind === "Card" || kind === "ListRow"
    // A row of children stacks once two columns do not fit, as the tree declares.
    readonly property bool across: container && node.axis === "horizontal" && !(Ui.compact && node.stack)
    // The search key a search answer reveals this node by; empty for a node without one.
    readonly property string searchAnchor: node && node.searchAnchor ? node.searchAnchor : ""

    // A search answer named this node: its control takes the focus.
    function focusControl() {
        if (loader.item)
            loader.item.forceActiveFocus();
    }

    Layout.fillWidth: kind !== "Button" && kind !== "Link" && kind !== "Diagram"
    implicitWidth: loader.item ? loader.item.implicitWidth : 0
    implicitHeight: loader.item ? loader.item.implicitHeight : 0
    // The name of a control outside any row: its text, else what a reader hears.
    readonly property string label: Ui.text(node) || (node && node.accessibleName ? node.accessibleName : "")
    // Whether the tree gave this view a node of a kind it draws.
    readonly property bool drawn: loader.sourceComponent !== null

    visible: drawn

    Loader {
        id: loader
        width: view.width
        sourceComponent: {
            if (view.container)
                return groupPart;
            switch (view.kind) {
            case "Info": return view.node.headingLevel ? headingPart : (view.node.tag ? tagPart : labelPart);
            case "Note":
            case "Banner": return labelPart;
            case "Chip":
            case "Radio":
            case "Button":
            case "Link": return buttonPart;
            case "TextField": return fieldPart;
            case "Switch": return switchPart;
            case "Choice": return choicePart;
            case "Number": return numberPart;
            case "Entry": return entryPart;
            case "Color": return colorPart;
            case "Diagram": return view.node.diagram ? picturePart : (view.node.iconTile ? iconTilePart : (Ui.symbol(view.node.symbol) !== "" ? glyphPart : null));
            default: return null;
            }
        }
    }

    Component {
        id: groupPart

        GridLayout {
            objectName: view.node.id
            columns: view.across ? Math.max(1, view.node.children.length) : 1
            columnSpacing: Ui.space(view.node.gap)
            rowSpacing: Ui.space(view.node.gap)

            Repeater {
                // A count, not the array: a new tree keeps the drawn nodes (and a field's caret)
                // while the number of children holds.
                model: view.node.children.length

                // A file may not name itself, so a child view comes through a Loader.
                Loader {
                    required property int index
                    source: "TreeNodeView.qml"
                    visible: item ? item.drawn : false
                    Layout.fillWidth: item ? item.Layout.fillWidth : false
                    Layout.alignment: Ui.alignment(view.node, view.across)
                    onLoaded: {
                        item.node = Qt.binding(() => view.node ? (view.node.children[index] ?? null) : null);
                        item.controller = Qt.binding(() => view.controller);
                    }
                }
            }
        }
    }

    Component {
        id: headingPart

        Kirigami.Heading {
            textFormat: Text.PlainText
            objectName: view.node.id
            level: Ui.heading(view.node)
            text: Ui.text(view.node)
            wrapMode: Text.Wrap
        }
    }

    Component {
        id: labelPart

        QQC2.Label {
            textFormat: Text.PlainText
            objectName: view.node.id
            text: Ui.text(view.node)
            font.weight: Ui.weight(view.node)
            font.pointSize: view.node.brand ? Translation.fontPointSizeBrand : Kirigami.Theme.defaultFont.pointSize
            wrapMode: Text.Wrap
            color: view.node.failure ? Translation.stateText(Kirigami.Theme.negativeTextColor, Kirigami.Theme.backgroundColor) : view.kind === "Note" ? Ui.mutedText : Kirigami.Theme.textColor
            Accessible.name: text
            // A live text is a status (polite) or an alert (assertive), as the tree declares.
            Accessible.role: view.node.live === "polite" ? Accessible.StatusBar : view.node.live === "assertive" ? Accessible.AlertMessage : Accessible.StaticText
        }
    }

    Component {
        id: tagPart

        Item {
            implicitWidth: pill.implicitWidth
            implicitHeight: pill.implicitHeight

            Pill {
                id: pill
                width: Math.min(parent.width, implicitWidth)
                objectName: view.node.id
                values: view.node.tag
                text: view.label
                tone: values.brand ? Ui.tagInk : Ui.mutedText
                ink: values.textInk ? Ui.textColor : tone
                Accessible.ignored: false
                Accessible.name: text
                Accessible.role: view.node.live === "polite" ? Accessible.StatusBar : view.node.live === "assertive" ? Accessible.AlertMessage : Accessible.StaticText
            }
        }
    }

    Component {
        id: buttonPart

        ActionButton {
            primary: view.node.prominent === true
            objectName: view.node.id
            text: view.label
            checkable: view.kind === "Radio" || view.kind === "Chip"
            checked: view.node.checked === true
            enabled: view.node.enabled
            Accessible.name: text
            // Qt clears the mark on a press; the page decides which entry is chosen.
            onClicked: {
                checked = Qt.binding(() => view.node.checked === true);
                view.controller.press(view.node.id);
            }
        }
    }

    Component {
        id: fieldPart

        QQC2.TextField {
            id: field
            objectName: view.node.id
            Accessible.name: view.node.accessibleName ?? ""
            enabled: view.node.enabled
            // The field keeps its own caret: the tree's text only replaces it when they differ
            // (the core emptied it).
            Component.onCompleted: text = view.node.value ?? ""
            onTextEdited: view.controller.edit(view.node.id, text)
            Connections {
                target: view
                function onNodeChanged() {
                    const value = view.node ? (view.node.value ?? "") : "";
                    if (field.text !== value)
                        field.text = value;
                }
            }
        }
    }

    // A control outside any row is the form row of its kind, with its own name as the label.
    Component {
        id: switchPart

        SwitchRow {
            objectName: view.node.id
            formRow: true
            label: view.label
            enabled: view.node.enabled
            checked: view.node.checked === true
            Accessible.name: label
            onToggled: {
                view.controller.toggle(view.node.id, checked);
                checked = Qt.binding(() => view.node.checked === true);
            }
        }
    }

    Component {
        id: choicePart

        ChoiceRow {
            objectName: view.node.id
            formRow: true
            label: view.label
            enabled: view.node.enabled
            textRole: "text"
            model: view.node.options.map(option => ({ text: option.text }))
            selected: view.node.selected ?? -1
            Accessible.name: label
            onActivated: position => view.controller.choose(view.node.id, position)
        }
    }

    Component {
        id: numberPart

        NumberRow {
            readonly property var number: view.node.number
            objectName: view.node.id
            formRow: true
            label: view.label
            enabled: view.node.enabled
            from: number ? number.low : 0
            to: number ? number.high : 0
            value: number ? number.value : 0
            typed: number ? (number.draft ?? String(number.value)) : ""
            Accessible.name: label
            onValueModified: {
                view.controller.number(view.node.id, value);
                value = Qt.binding(() => number ? number.value : 0);
            }
            onTextEdited: text => view.controller.edit(view.node.id, text)
            onEscaped: view.controller.escape()
        }
    }

    Component {
        id: entryPart

        EntryRow {
            objectName: view.node.id
            formRow: true
            label: view.label
            enabled: view.node.enabled
            text: view.node.value ?? ""
            Accessible.name: label
            onEditingFinished: {
                view.controller.edit(view.node.id, text);
                text = Qt.binding(() => view.node.value ?? "");
            }
            onEscaped: {
                view.controller.escape();
                text = Qt.binding(() => view.node.value ?? "");
            }
        }
    }

    Component {
        id: colorPart

        ColorRow {
            objectName: view.node.id
            formRow: true
            label: view.label
            enabled: view.node.enabled
            value: view.node.value ?? ""
            swatchValue: view.node.swatch ?? ""
            Accessible.name: label
            onPicked: hex => view.controller.edit(view.node.id, hex)
            onEscaped: view.controller.escape()
        }
    }

    Component {
        id: iconTilePart

        Rectangle {
            readonly property var tile: view.node.iconTile
            readonly property bool moreContrast: Translation.moreContrast
            objectName: view.node.id
            implicitWidth: tile.side
            implicitHeight: tile.side
            radius: tile.radius
            color: Qt.tint(Translation.colorAccent, Qt.alpha(Translation.colorCard, tile.cardShare / 100))
            border.width: moreContrast ? tile.edge : 0
            border.color: Translation.colorText
            Accessible.ignored: true

            Kirigami.Icon {
                anchors.centerIn: parent
                width: Translation.iconSmall
                height: width
                source: Ui.symbol(view.node.symbol)
                isMask: true
                color: parent.moreContrast ? Translation.colorText
                    : Qt.tint(Translation.colorAccent, Qt.alpha(Translation.colorText, parent.tile.textShare / 100))
                Accessible.ignored: true
            }
        }
    }

    Component {
        id: glyphPart

        Kirigami.Icon {
            objectName: view.node.id
            implicitWidth: Translation.iconSmall
            implicitHeight: Translation.iconSmall
            source: Ui.symbol(view.node.symbol)
            Accessible.ignored: true
        }
    }

    Component {
        id: picturePart

        RowDiagram {
            objectName: view.node.id
            shapes: view.node.diagram
            decorative: view.node.decorative ?? false
            description: ""
        }
    }
}
