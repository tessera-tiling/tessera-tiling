// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

Window {
    id: window
    objectName: "wrapper"
    width: 430
    height: 160
    visible: true
    property string caption: ""
    property url symbol: ""
    property real symbolSize: 0
    property bool buttonEnabled: true
    property var declared: null
    property var initialBackground: null
    readonly property bool desktopStyle: native.background?.elementType === "button"
    readonly property real textExtent: {
        if (!desktopStyle)
            return 0;
        native.background.sizeFromContents(0, 0);
        return native.background.textWidth(native.background.text);
    }
    readonly property bool keptBackground: initialBackground === sized.background
    readonly property bool nativeStates: desktopStyle && sized.background.enabled === sized.enabled
        && sized.background.hover === sized.hovered
        && sized.background.hasFocus === (sized.activeFocus || sized.highlighted)
    Component.onCompleted: initialBackground = sized.background
    function configure(json, pixels) {
        const request = JSON.parse(json);
        width = pixels;
        caption = request.caption;
        symbol = request.icon;
        symbolSize = request.metrics.iconSize;
        buttonEnabled = request.enabled;
        declared = request.metrics;
        sized.focus = false;
    }
    function focusButton() {
        requestActivate();
        sized.forceActiveFocus(Qt.TabFocusReason);
    }
    function changePadding(text, pixels) {
        declared = Object.assign({}, declared, { paddingInline: pixels });
    }
    function restoreNative() { declared = null; }
    QQC2.Button {
        id: native
        objectName: "native"
        text: window.caption
        icon.source: window.symbol
        icon.width: window.symbolSize
        icon.height: window.symbolSize
        enabled: window.buttonEnabled
        hoverEnabled: true
    }
    ActionButton {
        id: sized
        objectName: "sized"
        y: 60
        metrics: window.declared
        text: window.caption
        icon.source: window.symbol
        icon.width: window.symbolSize
        icon.height: window.symbolSize
        enabled: window.buttonEnabled
        hoverEnabled: true
    }
}
