// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import app.tesseratiling.tessera

// What every panel of the preferences window shares: the catalog text, the translation of the
// names `tessera-ui` gave a gap and the compact form of the window.
QtObject {
    // The window a panel handed over: every panel sets it to the window it is in, so the panels
    // of one window hold the same one.
    property var host: null
    // Whether that window draws its compact form. Null and a window without it are wide.
    readonly property bool compact: !!(host && host.compact)
    // Whether that window draws its dark palette.
    readonly property bool dark: !!(host && host.dark)

    // Whether `item` lays out the parts of its node itself: a form row (any but the `flow` row the
    // core declares) and what says so. The resolver then places the item and none of its parts.
    function placesItself(item) {
        return !!item.nodeId && (item.placesItself === true || item.flow === false);
    }

    // The visible item under `item` whose object name is `name`, `null` when there is none.
    function named(item, name) {
        if (item.objectName === name && item.visible)
            return item;
        for (const child of item.children) {
            const found = named(child, name);
            if (found)
                return found;
        }
        return null;
    }

    // Draws `page` again with `draw`, which can replace its controls. When the control that had the
    // focus is replaced, Qt leaves the focus on what held it: the new control of the same name takes
    // it. The page asks before it draws, so a control that the core names afterwards wins.
    function redraw(page, draw) {
        const active = page.Window.window ? page.Window.window.activeFocusItem : null;
        let had = active;
        while (had && had !== page && had.objectName === "")
            had = had.parent;
        let holder = had;
        while (holder && holder !== page)
            holder = holder.parent;
        if (holder && had !== page) {
            const name = had.objectName;
            const reason = active.focusReason ?? Qt.OtherFocusReason;
            Qt.callLater(() => {
                const control = named(page, name);
                const now = page.Window.window ? page.Window.window.activeFocusItem : null;
                for (let at = control ? control.parent : null; at; at = at.parent) {
                    if (at === now || !now)
                        return control.forceActiveFocus(reason);
                }
            });
        }
        draw();
    }

    // Draws on the canvas context `ctx` the calls the core made to its painter
    // (`src/preferences/pictures/diagram.rs`), in their order; a line has round joins.
    function replay(ctx, ops) {
        ctx.lineJoin = "round";
        ctx.textAlign = "center";
        ctx.textBaseline = "alphabetic";
        for (const op of ops) {
            if (op.o === "text") {
                ctx.font = (op.bold ? "bold " : "") + op.size + 'px "' + Qt.application.font.family + '"';
                ctx.fillStyle = op.c;
                ctx.fillText(op.text, op.x, op.y);
                continue;
            }
            ctx.beginPath();
            if (op.o === "fill" || op.o === "stroke") {
                const right = op.x + op.w, bottom = op.y + op.h;
                ctx.moveTo(op.x + op.r, op.y);
                ctx.arcTo(right, op.y, right, bottom, op.r);
                ctx.arcTo(right, bottom, op.x, bottom, op.r);
                ctx.arcTo(op.x, bottom, op.x, op.y, op.r);
                ctx.arcTo(op.x, op.y, right, op.y, op.r);
                ctx.closePath();
            } else {
                op.p.forEach((point, index) =>
                    index === 0 ? ctx.moveTo(point[0], point[1]) : ctx.lineTo(point[0], point[1]));
                if (op.o === "poly") {
                    ctx.closePath();
                }
            }
            if (op.o === "fill" || op.o === "poly") {
                ctx.fillStyle = op.c;
                ctx.fill();
            } else {
                ctx.strokeStyle = op.c;
                ctx.lineWidth = op.lw;
                ctx.lineCap = op.o === "line" && !op.round ? "butt" : "round";
                ctx.setLineDash(op.dash ? op.dash : []);
                ctx.stroke();
            }
        }
    }

    // KDE palette roles from the live Plasma theme, read through `Translation`.
    readonly property color surfaceDark: Translation.colorCard
    readonly property color textDark: Translation.colorText
    // Text on a window of the live theme.
    readonly property color windowTextDark: Translation.colorText
    readonly property color controlHoverDark: Translation.colorHover
    readonly property color controlPressedDark: Translation.colorFocus
    readonly property color windowBackgroundDark: Translation.colorWindowBackground
    readonly property color sidebarBackground: Translation.colorSidebar
    readonly property color surfaceBackground: Translation.colorCard
    readonly property color groupHeadingColor: Translation.colorText
    readonly property color textColor: Translation.colorText
    readonly property color accentColor: Translation.colorAccent
    readonly property string freeAccent: Bus.freeAccent
    readonly property color rawAccent: freeAccent || accentColor
    function accentMark(ground) {
        return freeAccent ? StyleCatalog.accentMark(freeAccent, dark, String(ground)) : accentColor;
    }
    // The outline of a chosen permission level, which stands out from the window and the card.
    readonly property color levelOutline: StyleCatalog.levelOutline(String(rawAccent), dark,
        String(Translation.colorWindowBackground), String(Translation.colorCard),
        Translation.moreContrast ? [String(accentColor), String(Translation.colorOnAccent)] : [])
    readonly property color tagInk: freeAccent ? StyleCatalog.tagInk(freeAccent, dark,
        String(Translation.colorWindowBackground), String(Translation.colorCard), String(Translation.colorSidebar)) : Translation.colorLink
    // A hairline outline: the theme's own tint, on either scheme.
    function outline(onDark, alpha) {
        return Translation.colorOutline;
    }
    // A button face while hovered / pressed: the theme's own hover and focus roles.
    readonly property color controlHoverBackground: Translation.colorHover
    readonly property color controlPressedBackground: Translation.colorFocus
    // For text. A muted icon takes `textColor` and the opacity `Translation.opacitySecondaryText`.
    readonly property color mutedText: Translation.colorSecondaryText
    // The selected and hovered fills: the live highlight at the prototype alphas, never a hex.
    readonly property color selectionColor: Qt.alpha(rawAccent, freeAccent ? StyleCatalog.preferenceTintOpacity() : Translation.opacitySelection)
    readonly property color hoverColor: Qt.alpha(rawAccent, Translation.opacityNavHover)
    // A hairline border: the theme's outline role.
    readonly property color borderColor: outline(dark, Translation.opacityOutline)
    // Measures.
    readonly property real groupTitleLine: Translation.values.measureGroupTitleLine
    // A list row pads its content by the core's block padding above and below
    // (`DesignValues::LIST_ROW_PAD_BLOCK`), a form row too.
    readonly property real formRowPadding: Translation.values.measureBandBlockInset
    // ...and by its inline padding left and right (`DesignValues::LIST_ROW_PAD_INLINE`).
    readonly property real formRowPaddingInline: Translation.values.measureBandInlineInset

    // The catalog text of `id`; reads `Bus.revision` so a language switch re-evaluates it.
    function tr(id) {
        Bus.revision;
        return TextCatalog.tr(id);
    }

    // A spacing name's native value, or the drawn gap the core already resolved.
    function space(name) {
        if (typeof name === "number")
            return name;
        if (!name)
            return Translation.spacingNone;
        const value = Translation.byName["spacing" + name];
        if (value !== undefined)
            return value;
        console.error("Ui.space: unknown name " + name);
        return 0;
    }

    // The space the child `node` of a container whose gap is `gap` takes beyond that gap: the
    // lead the node names replaces the gap before it, so the child's margin is the difference.
    // Zero for a child that names no lead.
    function lead(node, gap) {
        return node && node.lead ? space(node.lead) - space(gap) : 0;
    }

    // The native value of a measure name `tessera-ui` gave a node (`Measure`): the width of a
    // card, of a field or of a dialog the node names. Zero when the node names no measure the
    // table holds: the node takes its content's extent.
    function measure(name) {
        if (!name)
            return 0;
        const value = Translation.byName["measure" + name];
        if (value !== undefined)
            return value;
        console.error("Ui.measure: unknown name " + name);
        return 0;
    }

    // The theme colours the core tints a symbol with, by the name of its role.
    readonly property string symbolPalette: ["WindowBackground", "Text", "SecondaryText", "Outline",
        "Separator", "Accent", "Link", "Danger", "OnAccent", "Field", "Card", "Sidebar", "Inset",
        "OnSelection", "Surface", "Selection", "Hover", "Focus", "DisabledText", "Success",
        "Warning", "OnDanger", "OverlayAccent"]
        .map(role => role + "=" + String(Translation["color" + role]).slice(1)).join(",")

    // The neutral raster of a node's `symbolArt` at `scale`, empty for none.
    function symbolSource(art, dark, scale) {
        return art ? "image://tessera-symbol/" + [art.key, +dark, +Translation.moreContrast,
            +(Qt.application.layoutDirection === Qt.RightToLeft), scale, symbolPalette,
            [Translation.units.grid, Translation.units.small, Translation.units.large, Translation.units.icon,
             Translation.units.body, Translation.units.caption, Translation.units.mono].join(",")].join("/") : "";
    }

    // The theme icon of a symbol the core draws no artwork for: an extension's own icon, and
    // the line glyph of a regular expression.
    function themedSymbol(name) {
        if (name === "regex")
            return "tessera-app-editor-symbolic";
        return name?.startsWith("icon:") ? name.slice(5) : "";
    }

    // The child of `node` the tree calls `name`, `null` when it has none.
    function part(node, name) {
        return node ? (node.children.find(child => child.name === name) ?? null) : null;
    }

    // Every child of `node` the tree calls `name`, in tree order.
    function parts(node, name) {
        return node ? node.children.filter(child => child.name === name) : [];
    }

    // The text of `node`, empty for none.
    function text(node) {
        return node && node.text ? node.text : "";
    }

    // What a reader hears after the name of `node`, empty for none.
    function spoken(node) {
        return node && node.description ? node.description : "";
    }

    // The weight of the text of `node`, as the core declares it (a CSS number, which `font.weight` takes).
    function weight(node) {
        return node && node.weight ? node.weight : Font.Normal;
    }

    // The colour of the text of `node`, the role the core declares for it, else the text colour.
    // An accent text takes the accent that reads as text, not the one of a face.
    function ink(node) {
        return node?.ink === "Accent" ? tagInk : Translation["color" + (node?.ink ?? "Text")];
    }

    // The level a heading draws at on the scale of the QML headings (`Kirigami.Heading`): the
    // level the tree declares one up (the title of a group, `HeadingLevel::Two`, draws at 3; a
    // heading inside a group, `Three`, at 4), and a surface's own title, which declares no
    // level and is the one a reader hears first, at 2.
    function heading(node) {
        return node && node.headingLevel ? node.headingLevel + 1 : 2;
    }

    // The Qt alignment of the `align` the core declares for `node`, as a layout child takes it.
    // `vertical` names the axis the alignment runs along: the vertical one for the children of
    // a horizontal node (the cross axis), the horizontal one otherwise. Zero (the layout's own
    // choice) for stretch, which the layout does by filling.
    function alignment(node, vertical) {
        const flags = vertical
            ? { "start": Qt.AlignTop, "center": Qt.AlignVCenter, "end": Qt.AlignBottom }
            : { "start": Qt.AlignLeading, "center": Qt.AlignHCenter, "end": Qt.AlignTrailing };
        return node ? (flags[node.align] ?? 0) : 0;
    }
}
