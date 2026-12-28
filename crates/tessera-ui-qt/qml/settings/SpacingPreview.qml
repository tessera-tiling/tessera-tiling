// SPDX-License-Identifier: GPL-3.0-or-later
// SpacingPreview.qml
// The margins on the layout in use, big, over the rows. Renders from core's settled
// `picturePlanSettled` (screen frame with gradient + ring border, inset pill bar, and
// proportionally placed/scaled windows with title lines), scaled when narrower than capWidth.
import QtQuick
import QtQuick.Shapes
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Item {
    id: header
    // The node of the preview, the drawn values of the picture and the scheme the window is in.
    required property var node
    required property var drawn
    required property bool dark

    objectName: "appearance-spacing-header"
    implicitHeight: picture.height

    Item {
        id: picture
        objectName: "appearance-spacing-preview"
        // The leaf the tree places: centered in the page, as wide as core's cap.
        readonly property string nodeId: header.node ? header.node.id : ""
        anchors.horizontalCenter: parent.horizontalCenter
        // The width the picture is capped at and the height it takes for that width are the core's.
        readonly property var frame: header.node && header.node.preview ? header.node.preview : null
        width: frame && frame.capWidth ? Math.min(parent.width, frame.capWidth) : parent.width
        height: width * (frame ? frame.aspect : 0)
        // What the peer asks of the page, read as the node's measure.
        implicitHeight: height
        // The settled plan computed by core for this spacing preview, scaled when narrower than capWidth.
        readonly property var plan: frame && frame.picturePlanSettled ? frame.picturePlanSettled : null
        readonly property var artwork: Translation.moreContrast ? frame?.artworkHighContrast ?? null : frame?.artwork ?? null
        readonly property var track: artwork ? artwork[header.dark ? "dark" : "light"] : null
        property int frameIndex: 0
        onArtworkChanged: frameIndex = 0
        onTrackChanged: frameIndex = 0
        Image {
            objectName: "appearance-spacing-artwork"
            readonly property bool schemeDark: header.dark
            readonly property bool settled: !picture.track || Translation.lessMotion || picture.frameIndex >= picture.track.frames.length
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
        Timer {
            interval: picture.artwork ? Math.max(1, picture.artwork.frameMs) : 1
            repeat: true
            running: picture.visible && !Translation.lessMotion && picture.track && picture.frameIndex < picture.track.frames.length
            onTriggered: picture.frameIndex = picture.artwork.loopMs > 0
                ? (picture.frameIndex + 1) % Math.min(picture.track.frames.length, Math.ceil(picture.artwork.loopMs / Math.max(1, picture.artwork.frameMs))) : picture.frameIndex + 1
        }
        readonly property var screen: plan && plan.screen ? plan.screen : null
        readonly property var fit: plan && plan.fit ? plan.fit : null
        readonly property real planScale: frame && frame.capWidth && frame.capWidth > 0 ? width / frame.capWidth : 1
        readonly property real winScale: (fit ? fit.scale : 1) * planScale
        readonly property real winLeft: (fit ? fit.left : 0) * planScale
        readonly property real winTop: (fit ? fit.top : 0) * planScale
        readonly property var palette: header.drawn ? (header.dark ? header.drawn.palette.dark : header.drawn.palette.light) : null

        function colorOf(role) {
            if (!palette)
                return "transparent";
            switch (role) {
            case "canvas": return palette.canvas;
            case "ink": return palette.ink;
            case "canvasstroke": return palette.canvasStroke;
            case "windowfill": return palette.window;
            case "windowstroke": return palette.windowStroke;
            case "windowdots": return palette.windowDots;
            case "accentfill": return palette.accent;
            case "accentstroke": return palette.accentStroke;
            case "accentdots": return palette.accentDots;
            default: return "transparent";
            }
        }

        Accessible.name: Ui.text(header.node)
        Accessible.ignored: true

        // The fill of the screen frame: the prototype's `linear-gradient(135deg, ...)` of `.screen`.
        // Its slope is a fixed 45 degrees and its ends reach the exact colours at the top left and
        // bottom right corners, whatever the aspect. The start is the accent the application palette
        // carries (the theme's, or the one in force painted over it), as core's `ScreenGradient`
        // declares, not a fixed colour. Native-Check: ABSENT, the gradient of a
        // `Rectangle` is horizontal or vertical only.
        Shape {
            id: fill
            objectName: "appearance-spacing-gradient"
            visible: picture.artwork === null
            x: canvas.x
            y: canvas.y
            width: canvas.width
            height: canvas.height
            // The stops, read by the tests against the pixels the fill paints.
            readonly property color startColor: Qt.alpha(palette.highlight, picture.screen ? picture.screen.gradient.startOpacity : 0)
            readonly property color endColor: Qt.alpha(picture.colorOf(picture.screen ? picture.screen.gradient.end : "accentfill"), picture.screen ? picture.screen.gradient.endOpacity : 0)

            ShapePath {
                strokeColor: "transparent"
                fillGradient: LinearGradient {
                    x1: (fill.width - fill.height) / 4
                    y1: (fill.height - fill.width) / 4
                    x2: (3 * fill.width + fill.height) / 4
                    y2: (fill.width + 3 * fill.height) / 4
                    GradientStop {
                        position: 0.0
                        color: fill.startColor
                    }
                    GradientStop {
                        position: 1.0
                        color: fill.endColor
                    }
                }

                PathRectangle {
                    width: fill.width
                    height: fill.height
                    radius: canvas.radius
                }
            }
        }

        // The rounded screen frame: the ring border over the fill.
        Rectangle {
            id: canvas
            visible: picture.artwork === null
            objectName: "appearance-spacing-canvas"
            x: picture.screen ? picture.screen.frame.x * picture.planScale : 0
            y: picture.screen ? picture.screen.frame.y * picture.planScale : 0
            width: picture.screen ? picture.screen.frame.width * picture.planScale : picture.width
            height: picture.screen ? picture.screen.frame.height * picture.planScale : picture.height
            radius: picture.screen ? picture.screen.frame.radius * picture.planScale : 0
            border.width: picture.screen ? picture.screen.ringWidth * picture.planScale : 0
            border.color: Qt.alpha(Kirigami.Theme.textColor, picture.screen ? picture.screen.ringOpacity : 0)
            color: "transparent"
        }

        // The inset pill panel bar across the top of the frame.
        Rectangle {
            objectName: "appearance-spacing-bar"
            visible: picture.artwork === null && !!(picture.screen && picture.screen.strip)
            x: picture.screen && picture.screen.strip ? picture.screen.strip.shape.x * picture.planScale : 0
            y: picture.screen && picture.screen.strip ? picture.screen.strip.shape.y * picture.planScale : 0
            width: picture.screen && picture.screen.strip ? picture.screen.strip.shape.width * picture.planScale : 0
            height: picture.screen && picture.screen.strip ? picture.screen.strip.shape.height * picture.planScale : 0
            radius: picture.screen && picture.screen.strip ? picture.screen.strip.shape.radius * picture.planScale : 0
            opacity: picture.screen && picture.screen.strip ? picture.screen.strip.opacity : 0
            color: Kirigami.Theme.textColor
        }

        // The windows of the layout: placed and scaled by core's spacing_plan.
        Repeater {
            model: picture.artwork === null && picture.plan ? picture.plan.windows : []
            delegate: Rectangle {
                required property var modelData
                required property int index
                objectName: "appearance-spacing-window-" + index
                x: picture.winLeft + modelData.body.x * picture.winScale
                y: picture.winTop + modelData.body.y * picture.winScale
                width: modelData.body.width * picture.winScale
                height: modelData.body.height * picture.winScale
                radius: modelData.body.radius * picture.winScale
                color: picture.colorOf(modelData.fill)
                opacity: modelData.opacity
                border.width: modelData.outlineWidth * picture.winScale
                border.color: picture.colorOf(modelData.stroke)

                // The line under the title bar, where core puts it.
                Rectangle {
                    objectName: "appearance-spacing-window-title-" + index
                    visible: !!modelData.titleLine
                    x: modelData.titleLine ? (modelData.titleLine.rect.x - modelData.body.x) * picture.winScale : 0
                    y: modelData.titleLine ? (modelData.titleLine.rect.y - modelData.body.y) * picture.winScale : 0
                    width: modelData.titleLine ? modelData.titleLine.rect.width * picture.winScale : 0
                    height: modelData.titleLine ? ShellActions.scaledTitleLine(modelData.titleLine.rect.height, picture.winScale) : 0
                    opacity: modelData.titleLine ? modelData.titleLine.opacity : 0
                    color: modelData.titleLine ? picture.colorOf(modelData.titleLine.role) : "transparent"
                }
            }
        }
    }
}
