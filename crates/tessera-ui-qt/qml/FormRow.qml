// SPDX-License-Identifier: GPL-3.0-or-later
// The inside of one row of a page: a Plasma form row, the look Kirigami.FormLayout gives a
// settings page and draws. The label, closed by ":"
// and aligned right, takes the left 40 % of the row; the control and the help under it, the
// rest. Narrower than 20 grid units, or in the compact window whatever its width, the row is
// one column: the label above with its colon, aligned left, the help under it and the control
// last, as a narrow FormLayout puts it. A `stacked` row (a choice of radio buttons)
// always has its bold title above. A `card` row is the
// Mouse option instead: the picture, the bold title with the help under it, and the
// control at the end. A row inside a fold (`rowInFold`) takes the same card row, indented.
//
// A `flow` row is the row `tessera_ui` declares (`ListRow`): one horizontal line, centred, the
// text block (title over help), the picture and the controls, `Spacing::Row`
// apart, no padding of its own (the card around the rows pads) and never under the least row
// height. Only the compact window leaves it for the column above.
//
// Not Kirigami.FormLayout itself: it places its own children in one grid (FormLayout.qml:304
// in Kirigami 6.31), and the rows of a page are separate delegates of a ListView; its
// `FormData` has no help text either (label, labelAlignment, isSection, buddyFor).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

GridLayout {
    id: root

    property string label: ""
    property string description: ""
    property var status: Kirigami.MessageType.Information
    property string statusMessage: ""
    property bool stacked: false
    property bool card: false
    property bool flow: false
    // The help beside the control, not under it: a switch or a button of a form row, as the
    // Plasma form draws them. A number, a choice or an entry keeps it below.
    property bool sideHelp: false
    // The nodes the text block and the controls stand for, when the page maps them (the
    // peer-frame test reads them).
    property string descriptionNodeId: ""
    // The description node the peer-frame probe reads back, mapped to the tree or not.
    property string descriptionProbeNodeId: ""
    property string controlNodeId: ""
    // The row's own title, as the label draws it (`<node>#title`): the size the tree's measure of the title reads.
    property string titleNodeId: ""
    // The object name of the row: its parts are named after it ("row-3-label").
    property string name: ""
    // Where the picture of a card row goes, before its title.
    readonly property Item leadingHost: leadingSlot
    // The row's controls, left to right.
    default property alias content: controls.data

    // The window says it is compact (`PreferencesWindow.compact`), read from `Ui` as every panel
    // reads it.
    readonly property bool compactWindow: Ui.compact
    readonly property bool flowing: flow && !compactWindow
    readonly property bool wide: !stacked && !card && !compactWindow && width >= Translation.values.measureValueWidth
    readonly property bool compactInline: !wide && !stacked && !card && !flowing && !!(parent && parent.checkable)
    readonly property bool helpBeside: sideHelp && wide && description !== ""
    readonly property bool hasLabel: label !== ""
    // What parts the text of a card row from its picture and its controls (`Spacing::Row`).
    readonly property real rowGap: compactWindow ? Translation.values.spacingRowCompact : Translation.values.spacingRow
    readonly property real labelWidth: Math.floor(width * Translation.values.measureFormLabelPercent / 100)

    readonly property int titleWeight: Translation.values[stacked ? "weightStackedRowTitle" : card ? "weightRowTitle" : "weightFormRowTitle"]

    columns: ShellActions.formGridColumns(flowing, card, helpBeside, wide, compactInline)
    // The flow spaces its children by their own margins, so the filler at its end adds no gap.
    columnSpacing: flowing ? 0 : card ? rowGap : Translation.values.spacingRelated
    // The title and the help are one block of text, the help right under the title's line.
    rowSpacing: Translation.values.spacingRowDescription
    // A row made before it has a place in a window knows none: the window named so far stays.
    Component.onCompleted: Ui.host = QQC2.ApplicationWindow.window ?? Ui.host

    RowLayout {
        id: leadingSlot

        visible: root.card && childrenRect.width > 0
        Layout.row: 0
        Layout.column: 0
        Layout.rowSpan: root.flowing && root.description === "" ? 1 : 2
        Layout.alignment: Qt.AlignVCenter
        Layout.rightMargin: root.flowing && childrenRect.width > 0 ? root.rowGap : 0
        // A nested layout fills by default; in the flow it takes what its picture takes.
        Layout.fillWidth: !root.flowing
    }

    // What the line leaves over: the parts of a titled row trail, they stand at its end.
    Item {
        visible: root.flowing
        Layout.row: 0
        Layout.column: 2
        Layout.fillWidth: true
        Layout.horizontalStretchFactor: 1
        Layout.preferredWidth: 0
    }

    // The flow's title, in the band before the parts of the row: `MinTextWidth`, the gap to the
    // parts included.
    QQC2.Label {
        textFormat: Text.PlainText
        objectName: root.flowing ? root.name + "-label" : ""
        readonly property string nodeId: root.flowing ? root.titleNodeId : ""
        visible: root.flowing && root.hasLabel
        Layout.row: 0
        Layout.column: 1
        Layout.minimumWidth: Translation.values.measureMinTextWidth - root.rowGap
        Layout.preferredWidth: Math.max(implicitWidth, Layout.minimumWidth)
        Layout.maximumWidth: Number.POSITIVE_INFINITY
        // With a help line under it, the title sits at the foot of its row: any height the
        // picture adds is shared by the two rows, so the block of text stays centred.
        Layout.alignment: root.description !== "" ? Qt.AlignBottom : Qt.AlignVCenter
        Layout.rightMargin: root.rowGap
        text: root.label
        font.weight: root.titleWeight
        wrapMode: Text.Wrap
        verticalAlignment: Text.AlignVCenter
        color: root.enabled ? Kirigami.Theme.textColor : Translation.colorDisabledText
        Accessible.ignored: true
    }

    // The flow's help, under the title at the start of the row, as wide as the room the parts
    // leave (the core's text column); the node it draws is read by the peer-frame test.
    QQC2.Label {
        textFormat: Text.PlainText
        objectName: root.flowing ? root.name + "-description" : ""
        readonly property string nodeId: root.descriptionNodeId
        readonly property string geometryProbeNodeId: root.flowing ? root.descriptionProbeNodeId : ""
        visible: root.flowing && root.description !== ""
        Layout.row: 1
        Layout.column: 1
        Layout.columnSpan: 2
        Layout.alignment: Qt.AlignTop
        Layout.fillWidth: true
        Layout.rightMargin: root.rowGap
        text: root.description
        font: root.card ? Kirigami.Theme.defaultFont : Kirigami.Theme.smallFont
        wrapMode: Text.Wrap
        color: Ui.mutedText
        Accessible.ignored: true
    }

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: root.flowing ? "" : root.name + "-label"
        visible: root.hasLabel && !root.flowing
        Layout.row: 0
        Layout.column: root.card ? 1 : 0
        Layout.fillWidth: !root.wide
        Layout.preferredWidth: root.wide ? root.labelWidth : -1
        Layout.maximumWidth: root.wide ? root.labelWidth : Number.POSITIVE_INFINITY
        Layout.alignment: root.card && root.description !== "" ? Qt.AlignBottom : Qt.AlignVCenter
        horizontalAlignment: root.wide ? Text.AlignRight : Text.AlignLeft
        // The title of a card has the lines of the font, by which the core measures the row.
        // Qt keeps the font's own height for one line whatever `lineHeight` says.
        Layout.preferredHeight: root.card ? -1 : lineCount * lineHeight
        lineHeight: root.card ? 1 : Translation.textLineHeight(font.pointSize)
        lineHeightMode: root.card ? Text.ProportionalHeight : Text.FixedHeight
        // `Bus.revision` is read so a language switch re-evaluates the catalog text.
        verticalAlignment: Text.AlignVCenter
        font.pointSize: Translation.fontPointSizeBody
        text: (Bus.revision, TextCatalog.formLabel(root.label, root.stacked || root.card))
        font.weight: root.titleWeight
        wrapMode: Text.Wrap
        color: root.enabled ? Kirigami.Theme.textColor : Translation.colorDisabledText
        Accessible.ignored: true
    }

    RowLayout {
        id: controls

        objectName: root.name + "-controls"
        spacing: root.flowing ? Translation.values.spacingRelated : Translation.values.spacingTight
        Layout.row: root.flowing || root.card || root.wide || root.compactInline || !root.hasLabel ? 0 : root.description !== "" ? 2 : 1
        Layout.column: root.flowing ? 3 : root.card ? 2 : (root.wide || root.compactInline) ? 1 : 0
        // Under the text, the controls stand one help gap below it.
        Layout.topMargin: Layout.row > 0 ? Translation.values.spacingHelp - root.rowSpacing : 0
        Layout.rowSpan: root.card || ((root.flowing || root.compactInline) && root.description !== "") ? 2 : 1
        Layout.fillWidth: !root.card && !root.flowing && !root.compactInline && !root.helpBeside
        // Whole cell: a layout takes the sum of its children's maximums, and a cell wider than that
        // sets the controls in its middle, not at the column's start.
        Layout.maximumWidth: Layout.fillWidth ? Number.POSITIVE_INFINITY : implicitWidth
        Layout.alignment: (root.card || root.compactInline) && !root.flowing ? Qt.AlignRight | Qt.AlignVCenter : Qt.AlignLeft | Qt.AlignVCenter
    }

    QQC2.Label {
        textFormat: Text.PlainText
        objectName: root.flowing ? "" : root.name + "-description"
        // Read back by the geometry probe: the live height of the text the font gives it.
        readonly property string nodeId: root.descriptionNodeId
        readonly property string geometryProbeNodeId: root.flowing ? "" : root.descriptionProbeNodeId
        visible: root.description !== "" && !root.flowing
        Layout.row: root.helpBeside ? 0 : 1
        Layout.column: root.helpBeside ? 2 : root.card || root.wide ? 1 : 0
        Layout.fillWidth: true
        Layout.alignment: root.card ? Qt.AlignTop : Qt.AlignVCenter
        text: root.description
        Layout.preferredHeight: lineCount * lineHeight
        lineHeight: Translation.textLineHeight(font.pointSize)
        lineHeightMode: Text.FixedHeight
        verticalAlignment: Text.AlignVCenter
        font.pointSize: root.card ? Kirigami.Theme.defaultFont.pointSize : Translation.fontPointSizeCaption
        wrapMode: Text.Wrap
        color: Ui.mutedText
        Accessible.ignored: true
    }

    // Made only for a row that has something to say: an inline message builds its action bar
    // and its menu with it, a large part of a row's construction, and a page has many rows.
    // `active` stands before `visible`: the message is made while the Loader is still hidden and
    // then turns visible, which is what Kirigami animates. One born visible appears at once.
    Loader {
        active: root.statusMessage !== ""
        visible: active
        Layout.row: root.flowing ? 1 : 3
        Layout.column: root.card || root.wide || root.flowing ? 1 : 0
        Layout.columnSpan: root.flowing ? 3 : (root.card || root.compactInline) ? 2 : 1
        Layout.fillWidth: true
        sourceComponent: Kirigami.InlineMessage {
            objectName: root.name + "-message"
            visible: true
            text: root.statusMessage
            type: root.status
        }
    }
}
