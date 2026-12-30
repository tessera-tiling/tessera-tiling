// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the shared picture cases from the libadwaita diagram peer.

use gtk4::gio;
use gtk4::prelude::*;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::factory::ToolkitFactory;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui_adwaita::peers::AdwFactory;
use tessera_ui_gtk_toolkit::peers::GtkDiagram;
use tessera_ui_test_support::conformance::{
    ArtworkCase, RealizedStillArtwork, assert_still_artwork_at_scale,
};

struct AdwPicture {
    factory: AdwFactory,
    peer: Option<GtkDiagram>,
    area: Option<gtk4::Widget>,
    window: gtk4::Window,
    case: Option<ArtworkCase>,
}

impl AdwPicture {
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
}

impl RealizedStillArtwork for AdwPicture {
    fn show(&mut self, case: &ArtworkCase) {
        use tessera_ui::preview::artwork::{PictureContext, PictureSource, Playback};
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
            // A preview's picture sits in a holder that keeps its place: the window takes that.
            let area = self.area.as_ref().expect("diagram widget");
            let holder = area.parent().unwrap_or_else(|| area.clone());
            if holder != *area {
                // A window opens taller than a menu picture: the holder keeps its own height.
                holder.set_valign(gtk4::Align::Start);
            }
            self.window.set_child(Some(&holder));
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
        crate::support::settle_until("Adwaita artwork is painted", || {
            self.pixels(case.scale).is_some_and(|actual| {
                tessera_ui_test_support::conformance::compare_artwork_pixels(&actual, &expected)
                    .is_ok()
            })
        });
        assert_eq!(
            self.area.as_ref().unwrap().scale_factor() as u32,
            case.scale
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

impl tessera_ui_test_support::conformance::RealizedArtwork for AdwPicture {
    fn show(&mut self, case: &ArtworkCase) {
        RealizedStillArtwork::show(self, case);
    }
    fn advance(&mut self, elapsed_ms: u32) {
        use tessera_ui::preview::artwork::{PictureContext, PictureSource, Playback};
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
        crate::support::settle_until("Adwaita animation frame", || {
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

fn adwaita_full_artwork_matrix(scale: u32) {
    crate::support::synced(move || {
        gtk4::init().expect("GTK display");
        let look =
            tessera_ui_linux_test_support::adwaita::widget_suite_look().expect("libadwaita look");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.AdwArtworkConformance")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let factory = AdwFactory::new(
            look.adw(),
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        )
        .expect("libadwaita factory");
        let mut surface = AdwPicture {
            factory,
            peer: None,
            area: None,
            window: gtk4::Window::builder().decorated(false).build(),
            case: None,
        };
        if surface.window.scale_factor() as u32 != scale {
            tessera_ui_test_support::test_support::test_env::unrun(
                "adwaita_full_artwork_matrix",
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
fn adwaita_artwork_full_conformance_1x() {
    adwaita_full_artwork_matrix(1);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn adwaita_artwork_full_conformance_2x() {
    adwaita_full_artwork_matrix(2);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn adwaita_artwork_still_conforms() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display");
        let look =
            tessera_ui_linux_test_support::adwaita::widget_suite_look().expect("libadwaita look");
        let settings = gtk4::Settings::default().expect("GTK settings");
        let old_motion = settings.is_gtk_enable_animations();
        settings.set_gtk_enable_animations(false);
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.AdwArtworkConformance")
            .flags(gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let factory = AdwFactory::new(
            look.adw(),
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        )
        .expect("libadwaita factory");
        let mut surface = AdwPicture {
            factory,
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
