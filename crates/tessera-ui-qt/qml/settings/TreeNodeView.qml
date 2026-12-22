// SPDX-License-Identifier: GPL-3.0-or-later
// TreeNodeView.qml
// One node of a page tree that has no form rows (a contributed page's panel, its notes, its
// buttons and its key field), drawn by its kind under the node's id as its object name, with its children drawn the same way. It takes
// the node and the page's controller, and tells the controller what the reader did to a node:
// every text, every order and every value is the tree's.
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
    readonly property bool container: kind === "Group" || kind === "Card"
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
            case "Info": return view.node.headingLevel ? headingPart : labelPart;
            case "Note":
            case "Banner": return labelPart;
            case "Button":
            case "Link": return buttonPart;
            case "TextField": return fieldPart;
            case "Diagram": return view.node.diagram ? picturePart : (Ui.symbol(view.node.symbol) !== "" ? glyphPart : null);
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
            objectName: view.node.id
            level: Ui.heading(view.node)
            text: Ui.text(view.node)
            wrapMode: Text.Wrap
        }
    }

    Component {
        id: labelPart

        QQC2.Label {
            objectName: view.node.id
            text: Ui.text(view.node)
            font.weight: Ui.weight(view.node)
            font.pointSize: view.node.brand ? Translation.fontPointSizeBrand : Kirigami.Theme.defaultFont.pointSize
            wrapMode: Text.Wrap
            color: view.node.failure ? Kirigami.Theme.negativeTextColor : view.kind === "Note" ? Ui.mutedText : Kirigami.Theme.textColor
            Accessible.name: text
            // A live text is a status (polite) or an alert (assertive), as the tree declares.
            Accessible.role: view.node.live === "polite" ? Accessible.StatusBar : view.node.live === "assertive" ? Accessible.AlertMessage : Accessible.StaticText
        }
    }

    Component {
        id: buttonPart

        QQC2.Button {
            objectName: view.node.id
            text: Ui.text(view.node)
            enabled: view.node.enabled
            highlighted: view.node.prominent
            Accessible.name: text
            onClicked: view.controller.press(view.node.id)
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
            description: ""
        }
    }
}
