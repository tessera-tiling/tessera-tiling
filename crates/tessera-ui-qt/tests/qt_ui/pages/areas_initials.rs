// SPDX-License-Identifier: GPL-3.0-or-later
//! The letters on the picture of an area, measured in the pixels the canvas paints.

use super::areas_common::{data, find, model, open_at, windows};
use crate::support;
use crate::support::fixtures::QmlProbe;
use tessera_core::layout::LayoutId;
use tessera_ui::preview::PreviewRect;
use tessera_ui::toolkit::component::{Miniature, MiniaturePiece};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::platform::shim::Root;
use tessera_ui_qt::preferences::pictures::diagram::miniature_ops;

/// The page in a window, with a picture of the core's painter and, in the face of the cards, one
/// letter on its baseline and one that Qt places by the ascent and descent of that face.
fn probe() -> QmlProbe {
    QmlProbe::write_file(
        "AreasInitials.qml",
        r#"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    width: 900
    height: 900
    visible: true

    AreasPanel {
        anchors.fill: parent
    }
    PaintedPicture {
        objectName: "painted"
        property string payload: "{}"
        readonly property var picture: JSON.parse(payload)
        width: (picture.width ?? 1) * zoom
        height: (picture.height ?? 1) * zoom
        zoom: 4
        ops: picture.light ?? []
    }
    FontMetrics {
        id: metrics
        font.family: "sans-serif"
        font.weight: Font.DemiBold
        font.pixelSize: Math.round(Translation.measureAreaGlyphSize)
    }
    Canvas {
        objectName: "face"
        readonly property int ascent: Math.round(metrics.ascent)
        readonly property real drop: ascent - (ascent >> 1) - Math.round(metrics.descent)
        width: 96
        height: 48
        onPaint: {
            const ctx = getContext("2d");
            ctx.fillStyle = "white";
            ctx.fillRect(0, 0, width, height);
            ctx.fillStyle = "black";
            ctx.font = "600 " + metrics.font.pixelSize + "px sans-serif";
            ctx.textAlign = "center";
            ctx.textBaseline = "alphabetic";
            ctx.fillText("F", 24, 24);
            ctx.textBaseline = "middle";
            ctx.fillText("F", 72, 24);
        }
    }
}
"#,
    )
}

/// The middle of what `contrast` covers. A pixel at an end counts by its share of the strongest
/// one. `None` when nothing is covered or the ink reaches an edge.
fn middle(contrast: &[f64]) -> Option<f64> {
    let full = contrast.iter().copied().fold(0.0, f64::max);
    let inked = |part: &f64| *part > 0.1 * full;
    let first = contrast.iter().position(inked)?;
    let last = contrast.iter().rposition(inked)?;
    (first > 0 && last + 1 < contrast.len()).then(|| {
        let (start, end) = (contrast[first] / full, contrast[last] / full);
        (first as f64 + 1.0 - start + last as f64 + end) / 2.0
    })
}

/// How far the ink in the box `[x, y, width, height]` of the item `object` lies to the right of
/// the middle of that box and below it, in pixels. `None` when the box holds no whole letter.
fn off_centre(root: Root, object: &str, [x, y, width, height]: [f64; 4]) -> Option<[f64; 2]> {
    let [_, _, wide, tall] = root.item_rect(object)?;
    let (wide, tall) = (wide.round() as usize, tall.round() as usize);
    let rgba = root
        .item_rgba(object, wide as u32, tall as u32)
        .expect("the picture paints");
    let (left, top) = (x.ceil() as usize, y.ceil() as usize);
    let (right, bottom) = ((x + width) as usize, (y + height) as usize);
    let pixel = |x: usize, y: usize| &rgba[4 * (y * wide + x)..][..3];
    let paper = pixel(left, top);
    let contrast = |x, y| -> f64 {
        let channels = pixel(x, y).iter().zip(paper);
        channels.map(|(a, b)| f64::from(a.abs_diff(*b))).sum()
    };
    let columns: Vec<f64> = (left..right)
        .map(|x| (top..bottom).map(|y| contrast(x, y)).fold(0.0, f64::max))
        .collect();
    let rows: Vec<f64> = (top..bottom)
        .map(|y| (left..right).map(|x| contrast(x, y)).fold(0.0, f64::max))
        .collect();
    Some([
        left as f64 + middle(&columns)? - (x + width / 2.0),
        top as f64 + middle(&rows)? - (y + height / 2.0),
    ])
}

crate::support::qt_tests! {
    /// Across, Qt rounds the width of a letter to whole pixels. Down, half a pixel tells a centred
    /// capital from one that hangs on the ascent and descent of its face.
    fn the_letters_of_a_card_stand_in_the_middle_of_their_windows() {
        let probe = probe();
        let (root, _) = open_at(&probe.url, model, windows(), &[]);
        let drawn = &data(root)["drawn"];
        let number = |value: &serde_json::Value| value.as_f64().expect("a number");
        let pad = number(&drawn["canvasPadding"]);
        for (card, group, count) in [("0", "tiled", 2), ("1", "floating", 1)] {
            let picture = format!("areas-card-preview-{card}");
            let left = root.number(&picture, "pictureLeft");
            let kx = root.number(&picture, "pictureWidth") / (number(&drawn["area"][0]) + 2.0 * pad);
            let ky = root.number(&picture, "height") / (number(&drawn["area"][1]) + 2.0 * pad);
            let thumbnail = find(root, &format!("/board/card:{card}/thumbnail")).expect("the picture");
            let pieces = thumbnail["miniature"][group].as_array().expect("the windows");
            assert_eq!(pieces.len(), count);
            for piece in pieces {
                let [x, y, width, height] = [0_usize, 1, 2, 3].map(|side| number(&piece["rect"][side]));
                // The middle half of the window holds the letter and no border.
                let inside = [
                    left + (pad + x + width / 4.0) * kx,
                    (pad + y + height / 4.0) * ky,
                    width / 2.0 * kx,
                    height / 2.0 * ky,
                ];
                let off = off_centre(root, &picture, inside);
                assert!(
                    off.is_some_and(|[across, down]| across.abs() <= 1.0 && down.abs() <= 0.5),
                    "{group} {}: {off:?}", piece["letter"]
                );
            }
        }
    }

    /// The painter of the core asks for a text in the middle of a rectangle.
    fn a_letter_of_a_painted_picture_stands_in_the_middle_of_its_window() {
        let probe = probe();
        let (root, _) = open_at(&probe.url, model, windows(), &[]);
        let miniature = Miniature {
            layout: LayoutId::Tall,
            tiled: vec![MiniaturePiece {
                window: None,
                rect: PreviewRect { x: 20.0, y: 20.0, width: 60.0, height: 60.0 },
                letter: "F".into(),
                main: true,
            }],
            floating: Vec::new(),
            hidden: 0,
            picture_aspect: None,
        };
        let picture = miniature_ops(&miniature, &DrawnValues::DEFAULT);
        assert!(root.set_text("painted", "payload", &picture.to_string()));
        support::settle();
        let calls = picture["light"].as_array().expect("the calls");
        let last = |kind: &str| calls.iter().rfind(|call| call["o"] == kind).expect("the call");
        let zoom = root.number("painted", "zoom");
        let pixels = |call: &serde_json::Value, side: &str| call[side].as_f64().expect("a number") * zoom;
        let window = last("fill");
        let [x, y, width, height] = ["x", "y", "w", "h"].map(|side| pixels(window, side));
        let inside = [x + width / 4.0, y + height / 4.0, width / 2.0, height / 2.0];
        let off = off_centre(root, "painted", inside);
        // A share of the letter size: this letter is smaller than the ones of the card, then enlarged.
        let limit = 0.03 * pixels(last("text"), "size");
        assert!(off.is_some_and(|[_, down]| down.abs() <= limit), "{off:?}, limit {limit}");
    }

    /// Holds in every face: the metrics of the installed one say how far down Qt moves the second
    /// letter.
    fn the_measure_finds_a_letter_that_is_not_in_the_middle() {
        let probe = probe();
        let (root, _) = open_at(&probe.url, model, windows(), &[]);
        let down = |left| off_centre(root, "face", [left, 0.0, 48.0, 48.0]).expect("the letter")[1];
        let (found, drop) = (down(48.0) - down(0.0), root.number("face", "drop"));
        assert!((found - drop).abs() <= 0.1, "{found} px down, not {drop}");
        assert_eq!(off_centre(root, "face", [0.0, 0.0, 12.0, 12.0]), None, "a letter where none is");
    }
}
