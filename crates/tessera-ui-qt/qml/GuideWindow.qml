// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls
import app.tesseratiling.tessera

Window {
    id: guide
    objectName: "guide"
    flags: Qt.Tool | Qt.FramelessWindowHint | (scene.aboveWindows ? Qt.WindowStaysOnTopHint : 0)
    color: "transparent"
    property string payload: "{}"
    readonly property var scene: JSON.parse(payload)
    property string answer: ""
    property string held: "0"
    // Whether the desktop asks for more contrast: `panel.rs` reads it for each scene. Qt before 6.10
    // has no such hint and says no.
    property bool moreContrast: Qt.styleHints.accessibility?.contrastPreference === 1 // Qt.HighContrast
    function modifiers(flags) {
        held = String((flags & Qt.ControlModifier ? 1 : 0) + (flags & Qt.AltModifier ? 2 : 0)
                    + (flags & Qt.ShiftModifier ? 4 : 0) + (flags & Qt.MetaModifier ? 8 : 0))
    }
    title: scene.title || ""
    // The screen that holds the frame of the core; a scaled X11 desktop can have none.
    readonly property var home: {
        const f = scene.frame;
        return f ? Array.from(Qt.application.screens).find(s =>
            f.x >= s.virtualX && f.y >= s.virtualY
            && f.x + f.w <= s.virtualX + s.width && f.y + f.h <= s.virtualY + s.height) : undefined;
    }
    screen: home || Qt.application.screens[0]
    // The clear room around the panel for its badge, the same on every side: a compositor that
    // centres the window keeps the panel in the middle.
    readonly property real room: scene.room || 0
    readonly property real panelWidth: home ? scene.frame.w : Math.min(scene.w || 1, screen.width - (scene.horizontalMargin || 0))
    readonly property real panelHeight: home ? scene.frame.h : Math.min(scene.h || 1, screen.height - (scene.verticalMargin || 0))
    width: panelWidth + 2 * room
    height: panelHeight + 2 * room
    x: home ? scene.frame.x - room : screen.virtualX + (screen.width - width) / 2
    y: home ? scene.frame.y - room : screen.virtualY + (screen.height - height) / 2
    // Every new scene presents the guide; only the first one may move the focus.
    function present() {
        if (visible) return;
        show(); requestActivate(); canvas.forceActiveFocus();
    }
    function dismiss() { hide() }
    function finish(result) { answer = result; hide() }
    onActiveChanged: if (ShellActions.guideDeactivated(visible && answer === "", active)) finish("close")
    onClosing: if (answer === "") answer = "close"
    // Read only instantiated items. Run on demand so the probe never participates in layout.
    property string observation: ""
    function observeItems() {
        function rgb(c) {
            return c.a === 0 ? null : [c.r, c.g, c.b].map(v => Math.round(v * 255))
        }
        const cells = []
        for (let i = 0; i < tiles.count; ++i) {
            const tile = tiles.itemAt(i)
            const label = tile.children[0]
            const drawing = tile.children[1].item !== null
            const cell = {
                text: label.text, name: tile.Accessible.name, edit: tile.Accessible.role === Accessible.Button,
                x: tile.x, y: tile.y, width: tile.width, height: tile.height,
                size: label.font.pixelSize, ink: rgb(label.color), fill: rgb(tile.color),
                radius: tile.radius, line: tile.border.width ? [tile.border.width, rgb(tile.border.color)] : null, drawing
            }
            if (drawing) { delete cell.size; delete cell.ink }
            cells.push(cell)
        }
        observation = JSON.stringify({
            title: canvas.Accessible.name, role: canvas.Accessible.role === Accessible.Dialog ? "dialog" : "other",
            width: canvas.contentWidth, height: canvas.contentHeight, cells
        })
    }
    Flickable {
        id: canvas
        objectName: "guide-canvas"
        anchors.fill: parent
        anchors.margins: guide.room
        contentWidth: guide.scene.w || 1
        contentHeight: guide.scene.h || 1
        clip: true
        Accessible.role: Accessible.Dialog
        Accessible.name: guide.title
        function move(dx, dy) {
            contentX = Math.max(0, Math.min(contentX + dx, contentWidth - width));
            contentY = Math.max(0, Math.min(contentY + dy, contentHeight - height));
        }
        Keys.onPressed: event => {
            guide.modifiers(event.modifiers);
            if (event.key === Qt.Key_PageUp || event.key === Qt.Key_PageDown) {
                const page = ShellActions.guidePageTravel(height);
                move(0, event.key === Qt.Key_PageUp ? -page : page);
                event.accepted = true;
                return;
            }
            const line = guide.scene.line, by = {
                [Qt.Key_Up]: [0, -line], [Qt.Key_Down]: [0, line],
                [Qt.Key_Left]: [-line, 0], [Qt.Key_Right]: [line, 0],
                [Qt.Key_Home]: [0, -contentHeight], [Qt.Key_End]: [0, contentHeight]
            }[event.key];
            if (by) { move(...by); event.accepted = true; }
        }
        Keys.onReleased: event => guide.modifiers(event.modifiers)
        Keys.onEscapePressed: guide.finish("close")
        ScrollBar.vertical: ScrollBar {}
        ScrollBar.horizontal: ScrollBar {}
        Repeater {
            id: tiles
            // By number: a new scene paints the cells that stand, so the focus and the scroll stay.
            model: (guide.scene.cells || []).length
            delegate: Rectangle {
                id: cell
                objectName: modelData.edit ? "guide-change" : ""
                required property int index
                readonly property var modelData: (guide.scene.cells || [])[index] || ({})
                activeFocusOnTab: modelData.edit || false
                onActiveFocusChanged: if (activeFocus) canvas.move(0, canvas.contentHeight)
                Keys.onReturnPressed: guide.finish("change")
                Keys.onEnterPressed: guide.finish("change")
                Keys.onSpacePressed: guide.finish("change")
                border.width: activeFocus ? guide.scene.outline : modelData.line?.w ?? 0
                border.color: (activeFocus ? modelData.ink : modelData.line?.color) || "transparent"
                x: modelData.x || 0
                y: modelData.y || 0
                width: modelData.w || 0
                height: modelData.h || 0
                radius: modelData.radius || 0
                color: modelData.fill || "transparent"
                Accessible.name: modelData.name || ""
                Accessible.ignored: !!modelData.picture
                Accessible.focusable: activeFocusOnTab
                Accessible.role: modelData.edit ? Accessible.Button : Accessible.StaticText
                Accessible.onPressAction: if (modelData.edit) guide.finish("change")
                Text {
                    anchors.fill: parent
                    text: cell.modelData.text || ""
                    textFormat: Text.PlainText
                    color: cell.modelData.ink || "transparent"
                    font.pixelSize: cell.modelData.size || 1
                    horizontalAlignment: cell.modelData.centers ? Text.AlignHCenter : Text.AlignLeft
                    verticalAlignment: Text.AlignVCenter
                    wrapMode: Text.Wrap
                    elide: Text.ElideRight
                }
                Loader {
                    anchors.fill: parent
                    active: !!cell.modelData.picture
                    sourceComponent: PaintedPicture { ops: cell.modelData.picture || [] }
                }
                TapHandler {
                    enabled: cell.modelData.edit || false
                    onTapped: guide.finish("change")
                }
            }
        }
    }
    // Beside the part that scrolls, so it stays on the top edge.
    CardBadge {
        objectName: "guide-badge"
    }
}
