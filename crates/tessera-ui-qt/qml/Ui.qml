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
        ctx.textBaseline = "middle";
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

    // KDE palette: every colour below is the live Plasma theme's own role, read through
    // `Translation` — no pinned light/dark literal anywhere. The two names only say which
    // role a surface follows, so both resolve to the same theme value.
    readonly property color surfaceDark: Translation.colorCard
    readonly property color surfaceLight: Translation.colorCard
    readonly property color textDark: Translation.colorText
    // Text on a window of the live theme.
    readonly property color windowTextDark: Translation.colorText
    readonly property color mutedDark: Translation.colorSecondaryText
    readonly property color controlHoverDark: Translation.colorHover
    readonly property color controlHoverLight: Translation.colorHover
    readonly property color controlPressedDark: Translation.colorFocus
    readonly property color controlPressedLight: Translation.colorFocus
    readonly property color windowBackgroundDark: Translation.colorWindowBackground
    readonly property color windowBackgroundLight: Translation.colorWindowBackground
    readonly property color windowBackground: Translation.colorWindowBackground
    readonly property color buttonBackgroundDark: Translation.colorWindowBackground
    readonly property color sidebarBackground: Translation.colorSidebar
    readonly property color surfaceBackground: Translation.colorCard
    readonly property color groupHeadingColor: Translation.colorText
    readonly property color textColor: Translation.colorText
    readonly property color accentColor: Translation.colorAccent
    // A hairline outline: the theme's own tint, on either scheme.
    function outline(onDark, alpha) {
        return Translation.colorOutline;
    }
    // A button face while hovered / pressed: the theme's own hover and focus roles.
    readonly property color controlHoverBackground: Translation.colorHover
    readonly property color controlPressedBackground: Translation.colorFocus
    // For text. An icon takes `textColor` and this alpha as its opacity: newer versions of Kirigami
    // draw a translucent icon colour darker and opaque.
    readonly property color mutedText: Translation.colorSecondaryText
    // The selected and hovered fills: the live highlight at the prototype alphas, never a hex.
    readonly property color selectionColor: Qt.alpha(accentColor, Translation.opacitySelection)
    readonly property color hoverColor: Qt.alpha(accentColor, Translation.opacityNavHover)
    // A hairline border: the theme's outline role.
    readonly property color borderColor: outline(dark, Translation.opacityOutline)
    // Measures.
    readonly property real scaleBarHeight: 16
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

    // The native value of a spacing name `tessera-ui` gave a node (`Spacing`).
    function space(name) {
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

    // The glyph of a symbol the core names beside a node's text (`Symbol`), as the look draws
    // it; empty for a symbol the look has no glyph for.
    function symbol(name) {
        switch (name) {
        case "brandmark":
        case "ownapplication":
            return "app.tesseratiling.Tessera";
        // The state of a listener or a permission, `⊘` and `✓`.
        case "level(info)": return "dialog-information-symbolic";
        case "level(warning)": return "dialog-warning-symbolic";
        case "level(failure)": return "dialog-error-symbolic";
        case "level(success)": return "emblem-ok-symbolic";
        case "statusdenied": return "action-unavailable-symbolic";
        case "statusgranted": return "object-select-symbolic";
        case "copy": return "edit-copy-symbolic";
        // The rule controls: the bridge names a `Symbol` by its lowercased variant name.
        case "target": return "find-location-symbolic";
        case "grip": return "handle-sort-symbolic";
        // The handle where the icon theme has no Breeze `handle-sort` (Adwaita, Yaru).
        case "gripfallback": return "list-drag-handle-symbolic";
        case "remove": return "edit-delete-symbolic";
        case "edit": return "document-edit-symbolic";
        case "moveearlier": return "go-up-symbolic";
        case "movelater": return "go-down-symbolic";
        // The chevron of a fold, as it points while the fold is closed.
        case "disclosure": return "go-down-symbolic";
        case "search": return "edit-find-symbolic";
        case "clear": return "edit-clear-symbolic";
        // The kinds of `AppGlyph` (the bridge names one `application(<kind>)`): the line glyphs of
        // `assets/icons`, which every look shares.
        case "application(browser)": return "tessera-app-browser-symbolic";
        case "application(terminal)": return "tessera-app-terminal-symbolic";
        case "application(editor)": return "tessera-app-editor-symbolic";
        case "application(calculator)": return "tessera-app-calculator-symbolic";
        case "application(folder)": return "tessera-app-folder-symbolic";
        case "application(music)": return "tessera-app-music-symbolic";
        case "application(window)": return "tessera-app-window-symbolic";
        // The `</>` of a regular expression is the editor's line glyph.
        case "regex": return "tessera-app-editor-symbolic";
        // A failed listener, `McpListenerState::Failed`: Breeze's warning glyph.
        case "warning": return "dialog-warning-symbolic";
        // A state the session has not read yet (`StatusUnknown`): Breeze information glyph.
        case "statusunknown": return "dialog-information-symbolic";
        // A sidebar section (`Symbol::Section`): the same symbolic name the Qt sidebar paints
        // (`SectionId::icon_name`), from the bundled `assets/icons` set; a contributed section
        // arrives as `icon:<name>`, an icon its extension registered.
        case "section(application)": return "app.tesseratiling.Tessera-application-symbolic";
        case "section(session)": return "app.tesseratiling.Tessera-areas-symbolic";
        case "section(layouts)": return "app.tesseratiling.Tessera-layouts-symbolic";
        case "section(rules)": return "app.tesseratiling.Tessera-rules-symbolic";
        case "section(spacing)": return "app.tesseratiling.Tessera-spacing-symbolic";
        case "section(shortcuts)": return "app.tesseratiling.Tessera-shortcuts-symbolic";
        case "section(mouse)": return "app.tesseratiling.Tessera-mouse-symbolic";
        case "section(about)": return "app.tesseratiling.Tessera-about-symbolic";
        default: return name?.startsWith("icon:") ? name.slice(5) : "";
        }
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
    function ink(node) {
        return Translation["color" + (node?.ink ?? "Text")];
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
