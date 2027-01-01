// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.Button {
    id: button

    property bool primary: false
    property var metrics: ({
        paddingInline: Translation.values.buttonPaddingInline,
        iconSize: Translation.values.buttonIconSize
    })
    readonly property bool desktopItem: background && typeof background.sizeFromContents === "function"
        && typeof background.textWidth === "function"
    readonly property bool sizingSupported: desktopItem || contentItem !== null
    // The font argument makes a native font notification invalidate the measurement.
    function measureDesktop(font) {
        background.sizeFromContents(0, 0);
        return ButtonGeometry.contentWidth(background.textWidth(background.text), background.properties.icon, icon.width);
    }
    readonly property real measuredContent: labelled ? faceWords.implicitWidth
        : desktopItem ? measureDesktop(background.font) : implicitContentWidth
    readonly property bool captioned: text !== "" && display !== QQC2.AbstractButton.IconOnly
    readonly property real nativeWidth: (captioned ? implicitBackgroundWidth : implicitHeight) + leftInset + rightInset
    readonly property var fitted: metrics !== null && sizingSupported
        ? JSON.parse(ButtonGeometry.resolve(nativeWidth, measuredContent, metrics.paddingInline, Translation.measureControlBorder, captioned)) : null
    Binding {
        target: button
        property: "leftPadding"
        when: button.fitted !== null
        value: button.fitted?.inlineInset ?? 0
        restoreMode: Binding.RestoreBindingOrValue
    }
    Binding {
        target: button
        property: "rightPadding"
        when: button.fitted !== null
        value: button.fitted?.inlineInset ?? 0
        restoreMode: Binding.RestoreBindingOrValue
    }
    Binding {
        target: button
        property: "implicitWidth"
        when: button.fitted !== null
        value: button.fitted?.width ?? 0
        restoreMode: Binding.RestoreBindingOrValue
    }
    Binding {
        target: button
        property: "icon.width"
        when: button.metrics !== null && button.captioned
        value: button.metrics?.iconSize ?? 0
        restoreMode: Binding.RestoreBindingOrValue
    }
    Binding {
        target: button
        property: "icon.height"
        when: button.metrics !== null && button.captioned
        value: button.metrics?.iconSize ?? 0
        restoreMode: Binding.RestoreBindingOrValue
    }
    // How much of the accent in force the core lays over the window under this button; zero
    // leaves its face to the style, or to a free colour of the reader.
    property real primaryFill: 0
    readonly property bool tinted: enabled && primaryFill > 0
    readonly property bool labelled: tinted || enabled && Ui.freeAccent !== "" && (primary || (checkable && checked))
    // Whether the button is a permission level: the chosen one has the outline of the core on its
    // edge, and the focus ring stands inside it.
    property bool level: false
    readonly property color faceInk: tinted ? Ui.textColor : palette.highlightedText

    // The KDE Quick style maps this to QStyle's DefaultButton. `highlighted` instead
    // forces HasFocus and gives an unfocused button the focus paint.
    Accessible.defaultButton: primary

    // Keep the native button and its background, input and keyboard handling. Only its paint
    // changes when the reader supplies a free colour or the core declares a share of the accent.
    Rectangle {
        objectName: button.objectName + "-fill"
        parent: button
        anchors.fill: parent
        visible: button.labelled
        radius: Translation.measureControlRadius
        color: button.tinted ? Qt.tint(Translation.colorWindowBackground, Qt.alpha(Ui.rawAccent, button.primaryFill)) : button.palette.highlight
        border.width: button.tinted || button.visualFocus && !outline.visible ? Translation.measureControlBorder : 0
        border.color: button.tinted && !button.visualFocus ? Ui.rawAccent : button.faceInk

        RowLayout {
            id: faceWords
            anchors.verticalCenter: parent.verticalCenter
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.horizontalCenterOffset: (button.leftPadding - button.rightPadding) / 2
            width: Math.min(button.availableWidth, implicitWidth)
            spacing: Translation.values.spacingRelated
            Kirigami.Icon {
                readonly property bool painted: String(button.icon.source) !== ""
                source: painted ? button.icon.source : button.icon.name
                visible: source !== ""
                isMask: !painted
                color: button.faceInk
                implicitWidth: Translation.iconSmall
                implicitHeight: implicitWidth
            }
            QQC2.Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                text: button.text
                font: button.font
                textFormat: Text.PlainText
                color: button.faceInk
                Accessible.ignored: true
            }
        }
    }

    Rectangle {
        id: outline
        objectName: button.objectName + "-outline"
        parent: button
        anchors.fill: parent
        visible: button.level && button.checked
        radius: Translation.measureControlRadius
        color: "transparent"
        border.width: Translation.values.measureLevelOutline
        border.color: Ui.levelOutline

        Rectangle {
            objectName: button.objectName + "-ring"
            anchors.fill: parent
            // Qt can paint the 1.5 px outline 2 px wide.
            anchors.margins: Math.ceil(outline.border.width)
            visible: button.visualFocus
            radius: Math.max(0, outline.radius - anchors.margins)
            color: "transparent"
            border.width: StyleCatalog.ringWidth(Translation.moreContrast)
            border.color: button.labelled ? button.faceInk : Ui.textColor
        }
    }
}
