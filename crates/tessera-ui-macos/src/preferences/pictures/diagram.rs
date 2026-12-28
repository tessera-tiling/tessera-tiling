// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! Mouse diagrams use approved artwork when the neutral model names it. VoiceOver reads
//! the catalog sentence of each diagram.

use objc2::rc::Retained;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSAccessibility, NSAppearance, NSView};
use objc2_core_foundation::CGRect as NSRect;
use objc2_foundation::NSString;
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preferences::pages::previews::{DiagramPlan, diagram_plan};
use tessera_ui::preview::PreviewRect;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::paint::paint_mouse_diagram;

use crate::preferences::widgets::{self, pin_all};
use crate::thumbnail::ns_rect;

struct Ivars {
    diagram: DiagramGeometry,
    drawn: DrawnValues,
    playback: tessera_ui::preview::artwork::Playback,
    compact: bool,
}

define_class!(
    // SAFETY: `NSView` has no subclassing requirements beyond the main thread; `DiagramView`
    // adds only an ivar and no `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraPrefsDiagramView"]
    #[ivars = Ivars]
    struct DiagramView;

    impl DiagramView {
        // The grid has its origin at the top left, as the shapes are written.
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            let bounds = self.bounds().size;
            stroke(
                &self.ivars().diagram,
                (bounds.width, bounds.height),
                &self.ivars().drawn,
                self.ivars().playback,
                self.ivars().compact,
            );
        }
    }
);

/// What the core draws for `diagram` in a rectangle of `size`, in the scheme of `appearance`.
fn plan_in(
    diagram: &DiagramGeometry,
    size: (f64, f64),
    drawn: &DrawnValues,
    appearance: &NSAppearance,
) -> DiagramPlan {
    let dark = crate::thumbnail::is_dark(appearance);
    diagram_plan(diagram, drawn, size.0, size.1, dark)
}

/// Paints every shape of `diagram` into the current graphics context, in a rectangle of `size`.
fn stroke(
    diagram: &DiagramGeometry,
    size: (f64, f64),
    drawn: &DrawnValues,
    playback: tessera_ui::preview::artwork::Playback,
    compact: bool,
) {
    use objc2::AnyThread;
    use objc2_app_kit::NSImage;
    use objc2_core_foundation::{CGPoint, CGSize};
    use objc2_foundation::NSData;
    use tessera_ui::preview::artwork::{Artwork, Diagram};

    let appearance = NSAppearance::currentDrawingAppearance();
    let dark = crate::thumbnail::is_dark(&appearance);
    if let Some(frame) = Diagram::for_geometry(diagram, compact).and_then(|diagram| {
        Artwork::Diagram(diagram).frame(dark, Some(&super::palette_of(dark, drawn)), None, playback)
    }) {
        let image = NSImage::initWithData(
            NSImage::alloc(),
            &NSData::with_bytes(frame.svg().as_bytes()),
        )
        .expect("AppKit must decode the approved artwork");
        image.drawInRect(NSRect::new(
            CGPoint::new(0.0, 0.0),
            CGSize::new(size.0, size.1),
        ));
        return;
    }
    let plan = plan_in(diagram, size, drawn, &appearance);
    let mut painter = crate::hud::AppKitVectorPainter::new();
    paint_mouse_diagram(&mut painter, &plan.geometry, size.0, size.1, plan.stroke);
}

/// The view of `diagram`, in a plain `NSView` the page places; `name` is the sentence a
/// screen reader speaks for it.
pub fn diagram_view(
    mtm: MainThreadMarker,
    diagram: DiagramGeometry,
    name: &str,
    drawn: DrawnValues,
    playback: tessera_ui::preview::artwork::Playback,
    compact: bool,
) -> Retained<NSView> {
    let view: Retained<DiagramView> = {
        let frame = ns_rect(PreviewRect {
            x: 0.0,
            y: 0.0,
            width: f64::from(diagram.width),
            height: f64::from(diagram.height),
        });
        let this = DiagramView::alloc(mtm).set_ivars(Ivars {
            diagram,
            drawn,
            playback,
            compact,
        });
        // SAFETY: `NSView`'s `initWithFrame:` is valid for a freshly allocated subclass
        // instance.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    };
    view.setAccessibilityElement(true);
    view.setAccessibilityRole(Some(&NSString::from_str("AXImage")));
    view.setAccessibilityLabel(Some(&NSString::from_str(name)));
    let container = widgets::view(mtm);
    pin_all(&view, &container);
    container
}

#[cfg(test)]
mod tests {
    use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::toolkit::drawn::DrawnValues;

    use super::plan_in;

    fn stroke(name: &objc2_app_kit::NSAppearanceName) -> tessera_ui::preview::PreviewColor {
        let appearance = NSAppearance::appearanceNamed(name).expect("system appearance");
        let geometry = RowDiagram::PointerFollowsFocus.geometry();
        let plan = plan_in(&geometry, (72.0, 48.0), &DrawnValues::DEFAULT, &appearance);
        plan.stroke
    }

    #[test]
    fn the_stroke_follows_the_scheme_of_the_appearance() {
        // SAFETY: the appearance name statics are valid on macOS.
        let (light, dark) = unsafe {
            (
                stroke(NSAppearanceNameAqua),
                stroke(NSAppearanceNameDarkAqua),
            )
        };
        // The stroke is the brand teal of the scheme, as the prototype's `.diagram` colors it.
        assert_eq!(light, DrawnValues::DEFAULT.light.preview.accent.stroke);
        assert_eq!(dark, DrawnValues::DEFAULT.dark.preview.accent.stroke);
    }
    #[test]
    fn mouse_diagram_matches_the_approved_artwork() {
        use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
        let geometry = RowDiagram::PointerFollowsFocus.geometry();
        let dark = crate::thumbnail::is_dark(&NSAppearance::currentDrawingAppearance());
        let palette = super::super::palette_of(dark, &DrawnValues::DEFAULT);
        let expected = Artwork::Diagram(Diagram::for_geometry(&geometry, false).unwrap())
            .frame(dark, Some(&palette), None, Playback::Still)
            .unwrap()
            .raster(72, 48)
            .unwrap();
        let image = crate::thumbnail::drawn((72.0, 48.0), false, move |_| {
            super::stroke(
                &geometry,
                (72.0, 48.0),
                &DrawnValues::DEFAULT,
                Playback::Still,
                false,
            );
        });
        let actual = tessera_ui_test_support::macos::thumbnail::pixels(&image);
        let mut compared = 0;
        let mut matched = 0;
        for (pixel, expected) in actual.iter().zip(expected.rgba.as_chunks::<4>().0.iter()) {
            if expected[3] == 255 {
                compared += 1;
                if pixel
                    .iter()
                    .zip(expected)
                    .all(|(a, b)| a.abs_diff(*b) <= 12)
                {
                    matched += 1;
                }
            }
        }
        assert!(
            compared > 0 && matched * 10 >= compared * 8,
            "{matched}/{compared} matching pixels"
        );
    }
    #[test]
    fn compact_pro_uses_the_approved_compact_artwork() {
        use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
        let geometry = tessera_ui::preferences::diagram::pro_tiles();
        let dark = crate::thumbnail::is_dark(&NSAppearance::currentDrawingAppearance());
        let palette = super::super::palette_of(dark, &DrawnValues::DEFAULT);
        let expected = Artwork::Diagram(Diagram::ProApp)
            .frame(dark, Some(&palette), None, Playback::Still)
            .unwrap()
            .raster(160, 100)
            .unwrap();
        let image = crate::thumbnail::drawn((160.0, 100.0), false, move |_| {
            super::stroke(
                &geometry,
                (160.0, 100.0),
                &DrawnValues::DEFAULT,
                Playback::Still,
                true,
            );
        });
        let actual = tessera_ui_test_support::macos::thumbnail::pixels(&image);
        let mut compared = 0;
        let mut matched = 0;
        for (pixel, expected) in actual.iter().zip(expected.rgba.as_chunks::<4>().0.iter()) {
            if expected[3] == 255 {
                compared += 1;
                if pixel
                    .iter()
                    .zip(expected)
                    .all(|(a, b)| a.abs_diff(*b) <= 12)
                {
                    matched += 1;
                }
            }
        }
        assert!(
            compared > 0 && matched * 10 >= compared * 8,
            "{matched}/{compared} matching pixels"
        );
    }
}
