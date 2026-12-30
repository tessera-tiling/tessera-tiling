// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the shared picture cases back from the GTK diagram peer.

use std::rc::Rc;

use gtk4::gio;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preview::artwork::{PictureContext, PictureSource, Playback};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::factory::ToolkitFactory;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui_gtk_toolkit::peers::{GtkDiagram, GtkFactory};
use tessera_ui_test_support::conformance::{
    ArtworkCase, RealizedStillArtwork, assert_still_artwork_at_scale,
};

struct GtkPicture {
    factory: GtkFactory,
    peer: Option<GtkDiagram>,
    area: Option<gtk4::Widget>,
    window: gtk4::Window,
    case: Option<ArtworkCase>,
}

impl GtkPicture {
    fn pixels(&self, scale: u32) -> Option<Thumbnail> {
        let case = self.case.as_ref()?;
        let area = self.area.as_ref()?;
        let snapshot = gtk4::Snapshot::new();
        gtk4::WidgetPaintable::new(Some(area)).snapshot(
            &snapshot,
            f64::from(case.size.0),
            f64::from(case.size.1),
        );
        let render = snapshot.to_node()?;
        let width = case.size.0 * scale;
        let height = case.size.1 * scale;
        let surface = gtk4::cairo::ImageSurface::create(
            gtk4::cairo::Format::ARgb32,
            width as i32,
            height as i32,
        )
        .ok()?;
        let cr = gtk4::cairo::Context::new(&surface).ok()?;
        cr.scale(f64::from(scale), f64::from(scale));
        render.draw(&cr);
        drop(cr);
        let stride = surface.stride() as usize;
        let data = surface.take_data().ok()?;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height as usize {
            for x in 0..width as usize {
                let offset = y * stride + x * 4;
                let pixel = u32::from_ne_bytes(data[offset..offset + 4].try_into().ok()?);
                let alpha = (pixel >> 24) as u8;
                for shift in [16, 8, 0] {
                    let component = ((pixel >> shift) & 255) as u8;
                    rgba.push(if alpha == 0 {
                        0
                    } else {
                        ((u16::from(component) * 255 + u16::from(alpha) / 2) / u16::from(alpha))
                            .min(255) as u8
                    });
                }
                rgba.push(alpha);
            }
        }
        Some(Thumbnail {
            width: width as usize,
            height: height as usize,
            rgba,
        })
    }
    fn screen_pixels(&self) -> Vec<u8> {
        use gdk4_x11::prelude::*;
        let area = self.area.as_ref().expect("diagram widget");
        let bounds = area.compute_bounds(&self.window).expect("picture bounds");
        let surface = self
            .window
            .surface()
            .and_downcast::<gdk4_x11::X11Surface>()
            .expect("X11 window");
        let (x, y) = crate::support::origin(surface.xid());
        let (dx, dy) = self.window.surface_transform();
        crate::support::capture(
            x + (dx + f64::from(bounds.x())).round() as u32,
            y + (dy + f64::from(bounds.y())).round() as u32,
            bounds.width().round() as u32,
            bounds.height().round() as u32,
        )
    }
    fn assert_still(&self, case: &ArtworkCase) {
        let expected = PictureSource::of(&case.node)
            .artwork(PictureContext {
                dark: case.dark,
                high_contrast: false,
                size: (f64::from(case.size.0), f64::from(case.size.1)),
                playback: Playback::Still,
            })
            .unwrap()
            .raster(case.size.0 * case.scale, case.size.1 * case.scale)
            .unwrap();
        tessera_ui_test_support::conformance::assert_artwork_pixels(
            &self.pixels(case.scale).expect("held picture pixels"),
            &expected,
        );
    }
}

impl RealizedStillArtwork for GtkPicture {
    fn show(&mut self, case: &ArtworkCase) {
        tessera_ui_gtk_toolkit::preferences::style::set_provider_dark(&self.window, case.dark);
        if self
            .case
            .as_ref()
            .is_some_and(|old| old.node.id != case.node.id)
        {
            self.window.set_child(None::<&gtk4::Widget>);
            if let Some(mut peer) = self.peer.take() {
                peer.remove();
            }
            self.area = None;
        }
        if self.peer.is_none() {
            self.peer = Some(
                if case.node.kind == tessera_ui::toolkit::component::NodeKind::Preview {
                    self.factory.preview(&case.node)
                } else {
                    self.factory.diagram(&case.node)
                },
            );
            self.area = self.factory.native(&case.node.id);
            let area = self.area.as_ref().expect("diagram widget");
            self.window.set_child(Some(area));
            self.window.present();
        }
        self.peer.as_ref().unwrap().set_picture_time_for_test(0);
        gtk4::Settings::default()
            .unwrap()
            .set_gtk_enable_animations(
                case.motion == tessera_ui_test_support::conformance::ArtworkMotion::Normal,
            );
        self.peer.as_mut().unwrap().update(&case.node);
        self.case = Some(case.clone());
        self.window
            .set_default_size(case.size.0 as i32, case.size.1 as i32);
        let expected = PictureSource::of(&case.node)
            .artwork(PictureContext {
                dark: case.dark,
                high_contrast: false,
                size: (f64::from(case.size.0), f64::from(case.size.1)),
                playback: if case.motion
                    == tessera_ui_test_support::conformance::ArtworkMotion::Normal
                {
                    Playback::At(0)
                } else {
                    Playback::Still
                },
            })
            .unwrap()
            .raster(case.size.0 * case.scale, case.size.1 * case.scale)
            .unwrap();
        crate::support::settle_until("GTK artwork is painted", || {
            self.pixels(case.scale).is_some_and(|actual| {
                tessera_ui_test_support::conformance::compare_artwork_pixels(&actual, &expected)
                    .is_ok()
            })
        });
        assert_eq!(
            self.area.as_ref().unwrap().scale_factor() as u32,
            case.scale,
            "display scale changed"
        );
    }

    fn capture(&mut self) -> Thumbnail {
        self.pixels(self.case.as_ref().unwrap().scale)
            .expect("native picture pixels")
    }

    fn decoration_exposed(&self) -> bool {
        let area = self.area.as_ref().unwrap();
        area.accessible_role() != gtk4::AccessibleRole::Presentation || area.is_focusable()
    }

    fn close(&mut self) {
        self.window.close();
    }
}

impl tessera_ui_test_support::conformance::RealizedArtwork for GtkPicture {
    fn show(&mut self, case: &ArtworkCase) {
        RealizedStillArtwork::show(self, case);
    }
    fn advance(&mut self, elapsed_ms: u32) {
        let case = self.case.as_ref().unwrap();
        let source = PictureSource::of(&case.node);
        let context = PictureContext {
            dark: case.dark,
            high_contrast: false,
            size: (f64::from(case.size.0), f64::from(case.size.1)),
            playback: Playback::At(0),
        };
        let duration = source.artwork(context).unwrap().duration_ms;
        let playback = if case.motion != tessera_ui_test_support::conformance::ArtworkMotion::Normal
            || elapsed_ms >= duration
        {
            Playback::Still
        } else {
            Playback::At(elapsed_ms)
        };
        let expected = source
            .artwork(PictureContext {
                playback,
                ..context
            })
            .unwrap()
            .raster(case.size.0 * case.scale, case.size.1 * case.scale)
            .unwrap();
        self.peer
            .as_ref()
            .unwrap()
            .set_picture_time_for_test(u64::from(elapsed_ms));
        crate::support::settle_until("GTK animation frame", || {
            self.pixels(case.scale).is_some_and(|actual| {
                tessera_ui_test_support::conformance::compare_artwork_pixels(&actual, &expected)
                    .is_ok()
            })
        });
    }
    fn capture(&mut self) -> Thumbnail {
        RealizedStillArtwork::capture(self)
    }
    fn decoration_exposed(&self) -> bool {
        RealizedStillArtwork::decoration_exposed(self)
    }
    fn close(&mut self) {
        RealizedStillArtwork::close(self);
    }
}

fn gtk_full_artwork_matrix(scale: u32) {
    gtk4::test_synced(move || {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        let mut surface = picture_surface();
        if surface.window.scale_factor() as u32 != scale {
            tessera_ui_test_support::test_support::test_env::unrun(
                "gtk_full_artwork_matrix",
                "GDK_SCALE",
                "display scale differs from the requested matrix scale",
            );
        }
        tessera_ui_test_support::conformance::assert_artwork_conforms_at_scale(&mut surface, scale);
        settings.set_gtk_enable_animations(old_motion);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_full_conformance_1x() {
    gtk_full_artwork_matrix(1);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_full_conformance_2x() {
    gtk_full_artwork_matrix(2);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_still_conforms() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.ArtworkConformance")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let mut surface = GtkPicture {
            factory: GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {})),
            peer: None,
            area: None,
            window: gtk4::Window::builder().decorated(false).build(),
            case: None,
        };
        let scale = surface.window.scale_factor() as u32;
        assert!(
            (1..=2).contains(&scale),
            "unexpected GTK display scale {scale}"
        );
        assert_still_artwork_at_scale(&mut surface, scale);
        settings.set_gtk_enable_animations(old_motion);
    });
}
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_stops_a_running_animation_when_motion_is_reduced() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect;
    use tessera_ui_test_support::conformance::ArtworkMotion;

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(true);
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.ArtworkMotion")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let window = gtk4::Window::builder().decorated(false).build();
        let scale = window.scale_factor() as u32;
        let node = TreeNode::new(
            NodeId::root(Surface::Preferences).child("artwork-motion"),
            NodeKind::Diagram,
        )
        .with_diagram(RowDiagram::SwapOnDrag.geometry())
        .with_decorative(true);
        let node = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 72,
                height: 48,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        let case = ArtworkCase {
            node,
            dark: false,
            size: (72, 48),
            scale,
            motion: ArtworkMotion::Normal,
            fallback: false,
        };
        let mut surface = GtkPicture {
            factory: GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {})),
            peer: None,
            area: None,
            window,
            case: Some(case.clone()),
        };
        tessera_ui_gtk_toolkit::preferences::style::set_provider_dark(&surface.window, false);
        surface.peer = Some(surface.factory.diagram(&case.node));
        surface.area = surface.factory.native(&case.node.id);
        surface.window.set_child(surface.area.as_ref());
        surface.window.set_default_size(72, 48);
        surface.window.present();
        crate::support::settle_until("first animation frame", || {
            surface
                .pixels(scale)
                .is_some_and(|pixels| pixels.rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 0))
        });
        let first = surface.pixels(scale).unwrap().rgba;
        crate::support::settle_until("animation advances", || {
            surface
                .pixels(scale)
                .is_some_and(|pixels| pixels.rgba != first)
        });
        settings.set_gtk_enable_animations(false);
        let expected = PictureSource::of(&case.node)
            .artwork(PictureContext {
                dark: false,
                high_contrast: false,
                size: (72.0, 48.0),
                playback: Playback::Still,
            })
            .unwrap()
            .raster(72 * scale, 48 * scale)
            .unwrap();
        let offset = ((10 * scale * 72 * scale + 50 * scale) * 4) as usize;
        crate::support::settle_until("settled picture after reduced motion", || {
            surface.pixels(scale).is_some_and(|pixels| {
                pixels.rgba[offset..offset + 4]
                    .iter()
                    .zip(&expected.rgba[offset..offset + 4])
                    .all(|(a, b)| a.abs_diff(*b) <= 12)
            })
        });
        tessera_ui_test_support::conformance::assert_artwork_pixels(&surface.capture(), &expected);
        surface.window.destroy();
        settings.set_gtk_enable_animations(old_motion);
    });
}
fn diagram_case(diagram: tessera_ui::preferences::diagram::RowDiagram, scale: u32) -> ArtworkCase {
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect;
    use tessera_ui_test_support::conformance::ArtworkMotion;

    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("artwork-replacement"),
        NodeKind::Diagram,
    )
    .with_diagram(diagram.geometry())
    .with_decorative(true);
    ArtworkCase {
        node: ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 72,
                height: 48,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        ),
        dark: false,
        size: (72, 48),
        scale,
        motion: ArtworkMotion::Reduced,
        fallback: false,
    }
}

fn picture_surface() -> GtkPicture {
    let app = gtk4::Application::builder()
        .application_id("app.tesseratiling.Tessera.ArtworkReplacement")
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    GtkPicture {
        factory: GtkFactory::new(&app, Rc::new(Localizer::with_locale("en")), Rc::new(|_| {})),
        peer: None,
        area: None,
        window: gtk4::Window::builder().decorated(false).build(),
        case: None,
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_keeps_the_last_frame_while_its_replacement_is_prepared() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preview::artwork::{PictureCancellation, PictureQueue};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let first = diagram_case(RowDiagram::SwapOnDrag, scale);
        surface.show(&first);
        crate::support::spin(std::time::Duration::from_millis(100));
        let original = surface.screen_pixels();

        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        assert!(
            PictureQueue::shared()
                .submit(
                    PictureCancellation::default(),
                    move || {
                        started_tx.send(()).unwrap();
                        let _ = release_rx.recv();
                    },
                    |_| {},
                )
                .is_ok()
        );
        started_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("worker starts");
        let replacement = diagram_case(RowDiagram::ResizeOnDrag, scale);
        surface.peer.as_mut().unwrap().update(&replacement.node);
        surface.case = Some(replacement.clone());
        crate::support::spin(std::time::Duration::from_millis(100));
        assert!(
            surface.screen_pixels() == original,
            "the displayed picture disappeared during preparation"
        );
        surface.assert_still(&first);
        release_tx.send(()).unwrap();
        surface.show(&replacement);
        surface.close();
        settings.set_gtk_enable_animations(old_motion);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_clears_a_picture_when_its_source_disappears() {
    use tessera_ui::preferences::diagram::RowDiagram;

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let case = diagram_case(RowDiagram::SwapOnDrag, scale);
        surface.show(&case);
        let mut empty = case.node.clone();
        empty.diagram = None;
        surface.peer.as_mut().unwrap().update(&empty);
        crate::support::settle_until("picture clears", || {
            surface
                .pixels(scale)
                .is_none_or(|pixels| pixels.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0))
        });
        surface.close();
        settings.set_gtk_enable_animations(old_motion);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_discards_an_old_theme_preparation() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preview::artwork::{PictureCancellation, PictureQueue};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let first = diagram_case(RowDiagram::SwapOnDrag, scale);
        surface.show(&first);

        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        assert!(
            PictureQueue::shared()
                .submit(
                    PictureCancellation::default(),
                    move || {
                        started_tx.send(()).unwrap();
                        let _ = release_rx.recv();
                    },
                    |_| {},
                )
                .is_ok()
        );
        started_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("worker starts");
        let mut replacement = diagram_case(RowDiagram::ResizeOnDrag, scale);
        surface.peer.as_mut().unwrap().update(&replacement.node);
        while gtk4::glib::MainContext::default().iteration(false) {}
        replacement.dark = true;
        tessera_ui_gtk_toolkit::preferences::style::set_provider_dark(&surface.window, true);
        release_tx.send(()).unwrap();
        surface.show(&replacement);
        let expected = PictureSource::of(&replacement.node)
            .artwork(PictureContext {
                dark: true,
                high_contrast: false,
                size: (72.0, 48.0),
                playback: Playback::Still,
            })
            .unwrap()
            .raster(72 * scale, 48 * scale)
            .unwrap();
        tessera_ui_test_support::conformance::assert_artwork_pixels(&surface.capture(), &expected);
        surface.close();
        settings.set_gtk_enable_animations(old_motion);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_clears_the_old_frame_when_preparation_fails() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::toolkit::component::PreviewFrame;

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let case = diagram_case(RowDiagram::SwapOnDrag, scale);
        surface.show(&case);
        let mut invalid = case.node.clone();
        invalid.diagram = None;
        invalid.preview = Some(PreviewFrame::monitor_topology(1.0));
        let source = PictureSource::of(&invalid);
        assert!(
            source
                .artwork(PictureContext {
                    dark: false,
                    high_contrast: false,
                    size: (72.0, 48.0),
                    playback: Playback::Still,
                })
                .is_none()
        );
        surface.peer.as_mut().unwrap().update(&invalid);
        crate::support::settle_until("failed picture clears", || {
            surface
                .pixels(scale)
                .is_none_or(|pixels| pixels.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0))
        });
        surface.close();
        settings.set_gtk_enable_animations(old_motion);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_keeps_its_frame_until_shared_budget_is_released() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preview::artwork::PictureBudget;

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let first = diagram_case(RowDiagram::SwapOnDrag, scale);
        surface.show(&first);
        crate::support::spin(std::time::Duration::from_millis(100));
        let original = surface.screen_pixels();
        let frame_bytes = (72 * 48 * 8 * scale * scale) as usize;
        let mut reservations = Vec::new();
        while let Some(reservation) = PictureBudget::shared().reserve(frame_bytes) {
            reservations.push(reservation);
        }
        let replacement = diagram_case(RowDiagram::ResizeOnDrag, scale);
        surface.peer.as_mut().unwrap().update(&replacement.node);
        surface.case = Some(replacement.clone());
        crate::support::spin(std::time::Duration::from_millis(100));
        assert!(
            surface.screen_pixels() == original,
            "the displayed picture disappeared while waiting for budget"
        );
        surface.assert_still(&first);
        drop(reservations);
        surface.show(&replacement);
        surface.close();
        settings.set_gtk_enable_animations(old_motion);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_does_not_publish_a_preparation_after_close() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preview::artwork::{PictureCancellation, PictureQueue};

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let first = diagram_case(RowDiagram::SwapOnDrag, scale);
        surface.show(&first);
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        assert!(
            PictureQueue::shared()
                .submit(
                    PictureCancellation::default(),
                    move || {
                        started_tx.send(()).unwrap();
                        let _ = release_rx.recv();
                    },
                    |_| {},
                )
                .is_ok()
        );
        started_rx
            .recv_timeout(std::time::Duration::from_secs(10))
            .expect("worker starts");
        let pending = diagram_case(RowDiagram::ResizeOnDrag, scale);
        surface.peer.as_mut().unwrap().update(&pending.node);
        while gtk4::glib::MainContext::default().iteration(false) {}
        surface.close();
        release_tx.send(()).unwrap();
        surface.window = gtk4::Window::builder().decorated(false).build();
        surface.window.set_child(surface.area.as_ref());
        surface.window.present();
        surface.show(&first);
        let expected = PictureSource::of(&first.node)
            .artwork(PictureContext {
                dark: false,
                high_contrast: false,
                size: (72.0, 48.0),
                playback: Playback::Still,
            })
            .unwrap()
            .raster(72 * scale, 48 * scale)
            .unwrap();
        tessera_ui_test_support::conformance::assert_artwork_pixels(&surface.capture(), &expected);
        surface.close();
        settings.set_gtk_enable_animations(old_motion);
    });
}

struct EventCounter {
    count: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    target: &'static str,
}

impl tracing::Subscriber for EventCounter {
    fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
        true
    }
    fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(1)
    }
    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        if event.metadata().target() == self.target {
            self.count
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
    fn max_level_hint(&self) -> Option<tracing::level_filters::LevelFilter> {
        Some(tracing::level_filters::LevelFilter::TRACE)
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_artwork_ticks_only_while_the_picture_moves() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tessera_ui::preferences::diagram::RowDiagram;

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let ticks = Arc::new(AtomicUsize::new(0));
        let _subscriber = tracing::subscriber::set_default(EventCounter {
            count: Arc::clone(&ticks),
            target: "tessera_ui::artwork_playback",
        });
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(true);
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let case = diagram_case(RowDiagram::SwapOnDrag, scale);
        surface.peer = Some(surface.factory.diagram(&case.node));
        surface.area = surface.factory.native(&case.node.id);
        surface.case = Some(case.clone());
        surface.window.set_child(surface.area.as_ref());
        surface.window.set_default_size(72, 48);
        surface.window.present();
        crate::support::settle_until("playback ticks", || ticks.load(Ordering::Relaxed) >= 2);
        settings.set_gtk_enable_animations(false);
        surface.show(&case);
        let settled = ticks.load(Ordering::Relaxed);
        tessera_ui_linux_test_support::gtk::pump_for(std::time::Duration::from_millis(300));
        assert_eq!(
            ticks.load(Ordering::Relaxed),
            settled,
            "a still picture must not tick"
        );
        surface.close();
        settings.set_gtk_enable_animations(old_motion);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_empty_artwork_stops_drawing_after_its_first_draw() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tessera_ui::preferences::diagram::RowDiagram;

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let draws = Arc::new(AtomicUsize::new(0));
        let _subscriber = tracing::subscriber::set_default(EventCounter {
            count: Arc::clone(&draws),
            target: "tessera_ui_gtk_toolkit::picture_draw",
        });
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let mut case = diagram_case(RowDiagram::SwapOnDrag, scale);
        case.node.diagram = None;
        surface.peer = Some(surface.factory.diagram(&case.node));
        surface.area = surface.factory.native(&case.node.id);
        surface.case = Some(case);
        let area = surface.area.as_ref().expect("diagram widget");
        surface.window.set_child(Some(area));
        surface.window.set_default_size(72, 48);
        surface.window.present();
        crate::support::settle_until("empty picture's first draw", || {
            draws.load(Ordering::Relaxed) > 0
        });
        tessera_ui_linux_test_support::gtk::pump_for(std::time::Duration::from_millis(300));
        let first = draws.load(Ordering::Relaxed);
        tessera_ui_linux_test_support::gtk::pump_for(std::time::Duration::from_secs(1));
        assert_eq!(
            draws.load(Ordering::Relaxed),
            first,
            "empty artwork must stop redrawing"
        );
        surface.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_large_artwork_plays_when_one_frame_fits_the_limit() {
    use tessera_ui::preferences::diagram::RowDiagram;

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(true);
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let mut case = diagram_case(RowDiagram::SwapOnDrag, scale);
        case.size = (1280, 960);
        case.motion = tessera_ui_test_support::conformance::ArtworkMotion::Normal;
        let frame = PictureSource::of(&case.node)
            .artwork(PictureContext {
                dark: false,
                high_contrast: false,
                size: (1280.0, 960.0),
                playback: Playback::At(0),
            })
            .expect("animated picture");
        let span = frame.duration_ms.max(frame.loop_ms);
        let count = 1
            + span.saturating_sub(1) / frame.frame_ms.max(1)
            + u32::from(frame.loop_ms == 0 && frame.duration_ms > 0);
        let bytes = tessera_ui::preview::artwork::picture_preparation_bytes(
            1280 * scale,
            960 * scale,
            false,
        )
        .unwrap();
        assert!(
            bytes * count as usize > tessera_ui::preview::artwork::PREPARED_BYTES_LIMIT,
            "all frames together must exceed the limit"
        );
        assert!(
            bytes <= tessera_ui::preview::artwork::PREPARED_BYTES_LIMIT,
            "one frame must fit the limit"
        );
        surface.peer = Some(surface.factory.diagram(&case.node));
        // The player takes its start time from the first frame, so freeze the clock before it.
        surface.peer.as_ref().unwrap().set_picture_time_for_test(0);
        surface.area = surface.factory.native(&case.node.id);
        surface.case = Some(case.clone());
        let area = surface.area.as_ref().expect("diagram widget");
        area.set_size_request(1280, 960);
        surface.window.set_child(Some(area));
        surface.window.set_default_size(1280, 960);
        surface.window.present();
        crate::support::spin(std::time::Duration::from_millis(300));
        assert_eq!(
            (
                surface.window.width(),
                surface.window.height(),
                surface.area.as_ref().unwrap().width(),
                surface.area.as_ref().unwrap().height()
            ),
            (1280, 960, 1280, 960),
            "window and picture allocation"
        );
        surface.show(&case);
        let first = surface.capture();
        let middle = frame.duration_ms / 2 / frame.frame_ms.max(1) * frame.frame_ms.max(1);
        tessera_ui_test_support::conformance::RealizedArtwork::advance(&mut surface, middle);
        let moved = surface.capture();
        assert!(
            tessera_ui_test_support::conformance::compare_artwork_pixels(&moved, &first).is_err(),
            "large picture did not leave its first frame"
        );
        surface.close();
        settings.set_gtk_enable_animations(old_motion);
    });
}

/// The test above pins a diagram on a frozen clock. This one plays the looping sample picture of
/// the Layouts page on the real clock and sees it move after its first loop.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn gtk_large_artwork_keeps_moving_past_its_loop() {
    use tessera_core::layout::{LayoutId, LayoutOptions};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect;

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(true);
        let mut surface = picture_surface();
        let scale = surface.window.scale_factor() as u32;
        let node = tessera_ui::preferences::pages::previews::sample_preview(
            &NodeId::root(Surface::Preferences),
            "picture",
            LayoutId::Tall,
            &DrawnValues::DEFAULT,
            None,
            5,
            Some(LayoutOptions::default()),
        );
        let node = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 1280,
                height: 960,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        surface.peer = Some(surface.factory.preview(&node));
        surface.area = surface.factory.native(&node.id);
        let area = surface.area.as_ref().expect("picture widget");
        area.set_size_request(1280, 960);
        // A preview widget arrives inside its holder.
        area.unparent();
        surface.window.set_child(Some(area));
        surface.window.present();
        surface.peer.as_mut().unwrap().update(&node);
        surface.case = Some(ArtworkCase {
            node,
            dark: false,
            size: (1280, 960),
            scale,
            motion: tessera_ui_test_support::conformance::ArtworkMotion::Normal,
            fallback: false,
        });
        // The sample loop is 6150 ms.
        crate::support::spin(std::time::Duration::from_secs(7));
        let later = surface.capture();
        crate::support::settle_until("large GTK picture moves", || {
            surface.pixels(scale).is_some_and(|now| {
                tessera_ui_test_support::conformance::compare_artwork_pixels(&now, &later).is_err()
            })
        });
        surface.close();
        settings.set_gtk_enable_animations(old_motion);
    });
}
