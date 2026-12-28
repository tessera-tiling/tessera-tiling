// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

ApplicationWindow {
    id: welcome
    objectName: "welcome"
    property string payload: "{}"
    property string answer: ""
    property string loginEdit: ""
    function focusAction() {
        if (dataModel.defaultAction === "main" && main.enabled) main.forceActiveFocus()
        else later.forceActiveFocus()
    }
    property string prompt: "[]"
    readonly property var dataModel: JSON.parse(payload)
    readonly property var words: JSON.parse(prompt)
    // The margin around the content and the answers, and the space between the parts.
    readonly property real inset: Ui.space(dataModel.margin)
    readonly property real gap: Ui.space(dataModel.gap)

    // Whether the window draws the live dark theme.
    readonly property bool dark: Kirigami.Theme.backgroundColor.hslLightness < 0.5
    readonly property var head: dataModel.head || ({})
    readonly property var rowBox: dataModel.row || ({})

    component Line: Label {
        textFormat: Text.PlainText
        Accessible.name: text
        Layout.fillWidth: true
        wrapMode: Text.Wrap
    }

    // A picture over its words. Two of them share the width in equal parts.
    component Figure: ColumnLayout {
        id: figureItem
        property var figure: null
        property bool dark: false
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        spacing: Translation.values.spacingTight
        Item {
            id: picture
            readonly property var drawing: figureItem.figure?.picture ?? null
            readonly property var artwork: drawing?.artwork ?? null
            readonly property var track: artwork ? artwork[figureItem.dark ? "dark" : "light"] : null
            property int frameIndex: 0
            onDrawingChanged: frameIndex = 0
            onTrackChanged: frameIndex = 0
            Layout.fillWidth: true
            Layout.preferredHeight: drawing ? width * drawing.height / drawing.width : 0
            Accessible.ignored: true
            Image {
                objectName: figureItem.objectName + "-artwork"
                property alias frameIndex: picture.frameIndex
                anchors.fill: parent
                visible: picture.artwork !== null
                retainWhileLoading: true
                fillMode: Image.PreserveAspectFit
                sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                sourceSize.height: Math.ceil(height * Screen.devicePixelRatio)
                source: !picture.track ? "" : Translation.lessMotion || picture.frameIndex >= picture.track.frames.length
                    ? picture.track.still : picture.track.frames[picture.frameIndex]
                Accessible.ignored: true
            }
            PaintedPicture {
                anchors.fill: parent
                visible: picture.artwork === null
                zoom: picture.drawing ? width / picture.drawing.width : 1
                ops: picture.drawing ? (figureItem.dark ? picture.drawing.dark : picture.drawing.light) : []
                Accessible.ignored: true
            }
            Timer {
                interval: picture.artwork ? Math.max(1, picture.artwork.frameMs) : 1
                repeat: true
                running: picture.visible && !Translation.lessMotion && picture.track && picture.frameIndex < picture.track.frames.length
                onTriggered: picture.frameIndex = picture.artwork.loopMs > 0
                    ? (picture.frameIndex + 1) % Math.min(picture.track.frames.length, Math.ceil(picture.artwork.loopMs / Math.max(1, picture.artwork.frameMs))) : picture.frameIndex + 1
            }
        }
        Label {
            objectName: figureItem.objectName + "-caption"
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignHCenter
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            text: figureItem.figure?.caption ?? ""
            font: Kirigami.Theme.smallFont
            color: Ui.mutedText
        }
    }

    title: dataModel.title || ""
    width: Math.min(dataModel.width || 0, screen.width - inset * 2)
    height: Math.min(screen.height - inset * 4, scroll.contentHeight + footer.height)
    function present() { show(); requestActivate(); focusAction() }
    function dismiss() { hide() }
    function ask() { consent.open(); cancel.forceActiveFocus() }
    onClosing: event => { event.accepted = false; if (consent.visible) consent.reject(); else answer = "closed" }
    Shortcut { sequence: "Escape"; enabled: !consent.visible; onActivated: welcome.answer = "closed" }
    Shortcut {
        sequences: ["Return", "Enter"]
        enabled: !consent.visible && welcome.answer === ""
        autoRepeat: false
        onActivated: welcome.answer = later.activeFocus ? "later" : welcome.dataModel.defaultAction
    }
    ScrollView {
        id: scroll
        anchors.fill: parent
        contentWidth: availableWidth
        contentHeight: welcome.inset + body.implicitHeight + welcome.gap
        clip: true
        ColumnLayout {
            id: body
            x: welcome.inset
            y: welcome.inset
            width: scroll.availableWidth - 2 * welcome.inset
            spacing: welcome.gap
            RowLayout {
                Layout.fillWidth: true
                spacing: Translation.values.spacingRow
                Kirigami.Icon {
                    objectName: "welcome-mark"
                    source: Ui.symbol(welcome.head.symbol ?? "")
                    implicitWidth: Ui.measure(welcome.head.size)
                    implicitHeight: implicitWidth
                    Accessible.ignored: true
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 0
                    Kirigami.Heading { objectName: "welcome-title"; text: welcome.head.title ?? ""; Layout.fillWidth: true; wrapMode: Text.Wrap; font.pixelSize: Translation.values.textTitle; font.weight: Font.Bold }
                    Label { objectName: "welcome-intro"; text: welcome.head.intro ?? ""; Layout.fillWidth: true; wrapMode: Text.Wrap; color: Ui.mutedText }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: welcome.gap
                Figure { figure: welcome.dataModel.pictures?.[0] ?? null; dark: welcome.dark; objectName: "welcome-before" }
                Label {
                    text: welcome.dataModel.arrow || ""
                    font.pixelSize: Translation.values.textTitle
                    color: Ui.mutedText
                    Accessible.ignored: true
                }
                Figure { figure: welcome.dataModel.pictures?.[1] ?? null; dark: welcome.dark; objectName: "welcome-after" }
            }
            GroupHeading {
                objectName: "welcome-shortcuts-heading"
                visible: title !== ""
                title: welcome.dataModel.five || ""
                Layout.fillWidth: true
            }
            ColumnLayout {
                objectName: "welcome-shortcuts"
                visible: shortcuts.count > 0
                Layout.fillWidth: true
                spacing: 0
                Repeater {
                    id: shortcuts
                    model: welcome.dataModel.rows || []
                    Item {
                        id: shortcut
                        required property int index
                        required property var modelData
                        readonly property bool first: index === 0
                        readonly property bool last: index === shortcuts.count - 1
                        objectName: "welcome-shortcut-" + index
                        Layout.fillWidth: true
                        implicitHeight: Math.max(welcome.rowBox.least ?? 0, shortcutLine.implicitHeight + 2 * (welcome.rowBox.block ?? 0))
                        Accessible.role: Accessible.StaticText
                        Accessible.name: modelData.spoken || ""
                        CardSegment {
                            card: welcome.dataModel.card || null
                            position: shortcut.first ? (shortcut.last ? "only" : "first") : shortcut.last ? "last" : "middle"
                        }
                        RowLayout {
                            id: shortcutLine
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: welcome.rowBox.inline ?? 0
                            anchors.rightMargin: welcome.rowBox.inline ?? 0
                            spacing: welcome.gap
                            Line { text: shortcut.modelData.label.text; Accessible.ignored: shortcut.modelData.label.decorative }
                            KeycapRow { parts: shortcut.modelData.parts; cap: welcome.dataModel.cap; namePrefix: shortcut.objectName + "-key-" }
                        }
                    }
                }
            }
            Flow {
                objectName: "welcome-all"
                visible: !!welcome.dataModel.all
                Layout.fillWidth: true
                spacing: Translation.values.spacingTight
                Accessible.role: Accessible.StaticText
                Accessible.name: welcome.dataModel.all?.spoken ?? ""
                Label { textFormat: Text.PlainText; text: welcome.dataModel.all?.label.text ?? ""; height: allKeys.implicitHeight; verticalAlignment: Text.AlignVCenter; color: Qt.alpha(Ui.textColor, Translation.opacityDescription); Accessible.ignored: welcome.dataModel.all?.label.decorative ?? false }
                KeycapRow { id: allKeys; parts: welcome.dataModel.all?.parts ?? []; cap: welcome.dataModel.cap ?? null; namePrefix: "welcome-all-key-" }
            }
            Item {
                id: notice
                readonly property var lines: welcome.dataModel.notice ?? null
                readonly property bool boxed: !!lines?.boxed
                readonly property real inline: boxed ? welcome.dataModel.card?.paddingInline ?? 0 : 0
                readonly property real block: boxed ? welcome.dataModel.card?.paddingBlock ?? 0 : 0
                visible: lines !== null
                Layout.fillWidth: true
                implicitHeight: band.implicitHeight + 2 * block
                CardSegment { visible: notice.boxed; card: welcome.dataModel.card || null; position: "only" }
                StatusBand {
                    id: band
                    objectName: "welcome-notice"
                    x: notice.inline
                    y: notice.block
                    width: parent.width - 2 * notice.inline
                    text: notice.lines?.title ?? ""
                    detail: notice.lines?.detail ?? ""
                    symbol: notice.lines?.symbol ?? ""
                }
            }
        }
    }
    footer: Control {
        leftPadding: welcome.inset
        rightPadding: welcome.inset
        bottomPadding: welcome.inset
        contentItem: ColumnLayout {
            spacing: welcome.gap
            CheckBox {
                objectName: "welcome-login"
                text: welcome.dataModel.login || ""
                checked: !!welcome.dataModel.checked
                enabled: !!welcome.dataModel.available
                Accessible.name: text
                Accessible.description: welcome.dataModel.reason || ""
                Layout.fillWidth: true
                onClicked: welcome.loginEdit = checked ? "on" : "off"
            }
            Label { visible: text !== ""; text: welcome.dataModel.reason || ""; Layout.fillWidth: true; wrapMode: Text.Wrap }
            Flow {
                Layout.alignment: Qt.AlignRight
                // A Flow reports the width it last wrapped at, so it is given the one of its line.
                Layout.preferredWidth: later.implicitWidth + spacing + main.implicitWidth
                Layout.maximumWidth: parent.width
                spacing: Ui.space(welcome.dataModel.buttonGap)
                Button { objectName: "welcome-later"; id: later; Accessible.name: text; text: welcome.dataModel.later || ""; onClicked: welcome.answer = "later" }
                ActionButton { objectName: "welcome-main"; id: main; Accessible.name: text; Accessible.description: welcome.dataModel.waiting || ""; text: welcome.dataModel.main || ""; primary: true; enabled: !!welcome.dataModel.enabled; onClicked: welcome.answer = "main" }
            }
        }
    }
    Dialog {
        id: consent
        anchors.centerIn: parent
        width: parent.width - 2 * welcome.inset
        modal: true
        title: welcome.words[0] || ""
        contentItem: Label { text: welcome.words[1] || ""; wrapMode: Text.Wrap; textFormat: Text.PlainText }
        onClosed: welcome.focusAction()
        onAccepted: welcome.answer = "yes"
        onRejected: welcome.answer = "no"
        footer: DialogButtonBox {
            Button { id: cancel; text: welcome.words[2] || ""; onClicked: consent.reject() }
            Button { text: welcome.words[3] || ""; onClicked: consent.accept() }
        }
    }
}
