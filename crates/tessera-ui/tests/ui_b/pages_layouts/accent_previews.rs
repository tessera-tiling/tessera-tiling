// SPDX-License-Identifier: GPL-3.0-or-later
//! The mark and the preview of the detail card under a synthetic non-teal accent: both draw
//! the accent of the active theme and never the prototype teal.

use super::*;

use tessera_ui::hud::HudColor;
use tessera_ui::preferences::pages::previews;
use tessera_ui::preview::{PaletteRole, PreviewColor};
use tessera_ui::toolkit::component::TagTone;
use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};

/// A synthetic theme with a non-teal accent: the accent parts of the card must follow it.
struct OrangeAccent;

impl ThemePalette for OrangeAccent {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        if role == Color::Accent {
            return HudColor {
                red: 0xc2,
                green: 0x41,
                blue: 0x0f,
                alpha_percent: 100,
            };
        }
        DefaultThemePalette.color(role, scheme)
    }
}

/// The prototype teal: the brand soft pair in both schemes and the preview teal family.
const TEALS: [PreviewColor; 5] = [
    PreviewColor(0x0f, 0x76, 0x6e),
    PreviewColor(0x5f, 0xd6, 0xc8),
    PreviewColor(0xd5, 0xf0, 0xec),
    PreviewColor(0x16, 0x40, 0x3c),
    PreviewColor(0x06, 0x30, 0x2c),
];

/// Under a synthetic non-teal accent the mark beside the name and the picture below it draw
/// the live accent: the mark fills with the accent-soft fill that follows the accent of the
/// scheme, and the picture's selected window, its strokes and the ink of the hidden badge all
/// take the outline, with no teal in either.
#[test]
fn the_mark_and_the_preview_draw_the_live_accent_not_teal() {
    // Maximized puts every window in the same frame: the picture hides all but the last
    // behind its "+N" badge.
    let mut model = model();
    model.selected_layout = LayoutId::Maximized;
    let state = state(&model);
    let page = page(&content(), &state, &model);
    let tree = tree_of(page);
    let in_detail = |node: &TreeNode| node.id.to_string().contains("/detail");
    // The mark: the badge beside the name is the accent-family tag and its accent-soft fill
    // follows the accent of the scheme, never the brand teal.
    let mark = tree
        .nodes()
        .find(|node| in_detail(node) && node.id.to_string().ends_with("/heading/badge"))
        .expect("the card shows its mark");
    assert!(
        matches!(mark.look, Look::Tag(TagTone::Brand)),
        "the mark is the accent tag"
    );
    for scheme in [ColorScheme::Dark, ColorScheme::Light] {
        let soft = DrawnValues::DEFAULT.dark.accent_soft;
        let (live, plain) = (
            soft.resolve_with(&OrangeAccent, scheme),
            soft.resolve_with(&DefaultThemePalette, scheme),
        );
        assert_ne!(
            live, plain,
            "the mark's fill follows the live accent in {scheme:?}"
        );
        assert!(
            !TEALS.contains(&PreviewColor(live.red, live.green, live.blue)),
            "no teal in the mark: {live:?}"
        );
    }
    // The picture: the layout shown, under the same synthetic accent.
    let picture = tree
        .nodes()
        .find(|node| in_detail(node) && node.preview.is_some())
        .expect("the card shows its preview");
    let frame = picture
        .preview
        .as_ref()
        .expect("the preview declares a frame");
    let accent = PreviewColor(0xc2, 0x41, 0x0f);
    let drawn = DrawnValues::DEFAULT.with_accent(accent);
    let plan = previews::picture_plan_settled(frame, &drawn, 320.0, 200.0).expect("a plan");
    assert!(
        plan.windows
            .iter()
            .any(|window| window.fill == PaletteRole::AccentFill),
        "the picture has its selected window, filled with the accent"
    );
    let badge = plan
        .badge
        .as_ref()
        .expect("the picture hides windows behind its badge");
    // On the dark canvas the outline is lifted until it holds 3:1; on the light one it is the accent.
    let lifted = PreviewColor(203, 94, 51);
    for (palette, outline) in [
        (&drawn.dark.preview, lifted),
        (&drawn.light.preview, accent),
    ] {
        assert_eq!(
            palette.color(PaletteRole::AccentFill),
            accent,
            "the palette draws the accent"
        );
        for window in &plan.windows {
            assert_eq!(
                palette.color(window.stroke),
                outline,
                "every stroke draws the accent"
            );
        }
        assert_eq!(
            palette.color(badge.ink),
            outline,
            "the badge draws the accent"
        );
        let roles = plan
            .windows
            .iter()
            .flat_map(|window| [window.fill, window.stroke])
            .chain([badge.fill, badge.ink]);
        for role in roles {
            let color = palette.color(role);
            assert!(!TEALS.contains(&color), "no teal {color:?} for {role:?}");
        }
    }
}

#[test]
fn the_detail_preview_fills_its_column_while_thumbnails_keep_their_cap() {
    use tessera_ui::preview::extent;
    use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
    let model = model();
    let page = page(&content(), &state(&model), &model);
    let detail_id = layouts::detail_id(&page.id);
    let tree = tree_of(page);
    let preview_id = tree
        .nodes()
        .find(|node| node.preview.is_some() && node.id.to_string().contains("/detail"))
        .expect("a detail preview")
        .id
        .clone();
    let thumb_ids: Vec<_> = tree
        .nodes()
        .filter(|node| {
            node.preview.is_some()
                && node.preview.as_ref().unwrap().cap_width.is_some()
                && node.id.to_string().contains("/cycle")
        })
        .map(|node| (node.id.clone(), node.preview.as_ref().unwrap().cap_width))
        .collect();
    let measure = |node: &tessera_ui::toolkit::component::TreeNode, limit: u32| -> Size {
        match &node.preview {
            Some(frame) => {
                let (w, h) = extent(frame, &DrawnValues::DEFAULT);
                Size {
                    width: (w.round() as u32).min(limit),
                    height: h.round() as u32,
                }
            }
            None => Size {
                width: 120.min(limit),
                height: 20,
            },
        }
    };
    // Prototype reference (prototype.css:997, layout.rs width_cap): page max-width 760px,
    // padding 0 28px -> 704px column. The detail preview is uncapped (sample_preview sets
    // cap_width None) so it fills the card column minus the card's own inline padding.
    let mut widths: Vec<(&str, u32, u32, u32, u32)> = Vec::new();
    for (label, viewport) in [
        (
            "700",
            Viewport {
                size: Size {
                    width: 700,
                    height: 900,
                },
                compact: false,
            },
        ),
        (
            "1120",
            Viewport {
                size: Size {
                    width: 1120,
                    height: 900,
                },
                compact: false,
            },
        ),
        (
            "430",
            Viewport {
                size: Size {
                    width: 430,
                    height: 900,
                },
                compact: true,
            },
        ),
    ] {
        let frames = solve(
            &tree,
            &Table,
            viewport,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            measure,
        );
        let rect = |id: &tessera_ui::toolkit::id::NodeId| {
            frames.iter().find(|f| f.id == *id).unwrap().rect
        };
        eprintln!(
            "{label}: detail {:?} preview {:?} thumbs {:?}",
            rect(&detail_id),
            rect(&preview_id),
            thumb_ids
                .iter()
                .map(|(id, c)| (rect(id), c))
                .collect::<Vec<_>>()
        );
        let (detail, preview) = (rect(&detail_id), rect(&preview_id));
        widths.push((
            label,
            detail.width,
            preview.width,
            preview.x.saturating_sub(detail.x),
            (detail.x + detail.width).saturating_sub(preview.x + preview.width),
        ));
    }
    for (label, wide, preview, left, right) in &widths {
        assert!(
            *preview <= *wide,
            "{label}: preview {preview} fits inside detail {wide}"
        );
        assert_eq!(
            *left, *right,
            "{label}: preview sits centered with symmetric insets"
        );
        assert!(*left > 0, "{label}: preview stays inside the card padding");
    }
    // Uncapped: a wider room grows the preview with the column instead of clamping it.
    let at = |name: &str| {
        widths
            .iter()
            .find(|row| row.0 == name)
            .map(|row| row.2)
            .unwrap()
    };
    assert!(
        at("1120") > at("700"),
        "detail preview grows with the column instead of capping: {widths:?}"
    );
}
