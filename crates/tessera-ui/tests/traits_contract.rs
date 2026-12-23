// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavioral contract tests for neutral UI traits in `tessera-ui`.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_i18n::Localizer;
use tessera_ui::hud::{HUD_CARD, HudColor};
use tessera_ui::notification::{NotificationAccess, NotificationError, NotificationStrategy};
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::preview::{
    PreviewColor, PreviewPalette, WindowColors, build_scene, scene_plan_settled,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::names::{Color, ColorMix, ColorSpec};
use tessera_ui::wcag::role_contrast;
use tessera_ui::{
    ActionBus, AppLifecycle, ApplicationCatalog, ApplicationHandle, ColorScheme,
    DefaultThemePalette, DesktopServiceManager, HeadlessRuntime, HudHost, HudMessage, PointF,
    RectF, Rgba, ServiceStatusReport, ServiceUnitAction, ServiceUnitError, ServiceUnitStatus,
    SingleInstanceGuard, ThemePalette, TrayHost, UnsupportedApplicationCatalog, VectorPainter,
    paint_hud_card, paint_layout_preview, paint_mouse_diagram,
};

struct CustomPalette;

impl ThemePalette for CustomPalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        match (role, scheme) {
            (Color::Accent, ColorScheme::Dark) => HudColor {
                red: 10,
                green: 200,
                blue: 180,
                alpha_percent: 100,
            },
            _ => DefaultThemePalette.color(role, scheme),
        }
    }
}

#[test]
fn theme_palette_resolves_colors_and_wcag_contrast() {
    let custom = CustomPalette;
    let spec = ColorSpec {
        role: Color::Accent,
        alpha: 100,
        mix: Some(ColorMix {
            with: Color::WindowBackground,
            percent: 50,
        }),
    };
    let resolved = spec.resolve_with(&custom, ColorScheme::Dark);
    let accent = custom.color(Color::Accent, ColorScheme::Dark);
    assert_ne!(resolved, accent);

    let contrast = role_contrast(
        &DefaultThemePalette,
        ColorScheme::Dark,
        Color::Text,
        Color::WindowBackground,
    );
    assert!(
        contrast >= 4.5,
        "expected readable contrast, got {contrast}"
    );
}

#[test]
fn core_roles_are_available_across_schemes_and_palettes() {
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for role in Color::ALL {
            let color = DefaultThemePalette.color(*role, scheme);
            assert_eq!(
                color.alpha_percent, 100,
                "missing core role {role:?} in {scheme:?}"
            );
        }
    }

    assert_eq!(Color::Outline.emphasis_percent(), Some(12));

    let spec = ColorSpec::role(Color::Accent);
    let light = spec.resolve_with(&DefaultThemePalette, ColorScheme::Light);
    let dark = spec.resolve_with(&DefaultThemePalette, ColorScheme::Dark);
    assert_ne!(
        light, dark,
        "same role spec must recolor when scheme changes"
    );

    let custom = spec.resolve_with(&CustomPalette, ColorScheme::Dark);
    assert_ne!(
        dark, custom,
        "same role spec must recolor with active theme"
    );
}

#[derive(Default)]
struct CountingPainter {
    fills: usize,
    strokes: usize,
    polylines: usize,
    polygons: usize,
}

impl VectorPainter for CountingPainter {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _dx: f64, _dy: f64) {}
    fn scale(&mut self, _sx: f64, _sy: f64) {}
    fn fill_rounded_rect(&mut self, _rect: RectF, _radius: f64, _color: Rgba) {
        self.fills += 1;
    }
    fn stroke_rounded_rect(
        &mut self,
        _rect: RectF,
        _radius: f64,
        _color: Rgba,
        _width: f64,
        _dash: Option<(f64, f64)>,
    ) {
        self.strokes += 1;
    }
    fn stroke_polyline(&mut self, _points: &[PointF], _color: Rgba, _width: f64, _round: bool) {
        self.polylines += 1;
    }
    fn fill_polygon(&mut self, _points: &[PointF], _color: Rgba) {
        self.polygons += 1;
    }
    fn draw_centered_text(
        &mut self,
        _rect: RectF,
        _text: &str,
        _size: f64,
        _weight: Weight,
        _color: Rgba,
    ) {
    }
}

#[test]
fn vector_painter_contract_drives_preview_diagram_and_hud() {
    let drawn = DrawnValues::DEFAULT;
    let scene = build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("scene");
    let plan = scene_plan_settled(&scene, &drawn, 100.0, 60.0).expect("plan");
    let palette = PreviewPalette {
        canvas: PreviewColor(24, 24, 28),
        canvas_stroke: PreviewColor(60, 60, 70),
        ink: PreviewColor(255, 255, 255),
        window: WindowColors {
            fill: PreviewColor(50, 50, 60),
            stroke: PreviewColor(120, 120, 140),
            dots: PreviewColor(180, 180, 200),
        },
        accent: WindowColors {
            fill: PreviewColor(20, 130, 120),
            stroke: PreviewColor(60, 200, 190),
            dots: PreviewColor(220, 250, 245),
        },
    };
    let mut painter = CountingPainter::default();
    paint_layout_preview(&mut painter, &plan, &palette);
    paint_mouse_diagram(
        &mut painter,
        &RowDiagram::PointerFollowsFocus.geometry(),
        72.0,
        48.0,
        PreviewColor(20, 130, 120),
    );
    paint_hud_card(
        &mut painter,
        &HUD_CARD,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 64.0,
        },
        &DefaultThemePalette,
        ColorScheme::Light,
    );
    assert!(painter.fills > 0);
    assert!(painter.strokes > 0);
    assert!(painter.polylines > 0);
}

struct FakeServiceManager {
    active: Cell<bool>,
}

impl DesktopServiceManager for FakeServiceManager {
    fn unit_name(&self) -> &str {
        "tessera.service"
    }

    fn status(&self) -> Result<ServiceStatusReport, ServiceUnitError> {
        let active = self.active.get();
        Ok(ServiceStatusReport::new(
            self.unit_name(),
            if active {
                ServiceUnitStatus::Active
            } else {
                ServiceUnitStatus::Inactive
            },
            active,
        ))
    }

    fn apply(&self, action: ServiceUnitAction) -> Result<(), ServiceUnitError> {
        match action {
            ServiceUnitAction::EnableNow | ServiceUnitAction::Restart => self.active.set(true),
            ServiceUnitAction::DisableNow | ServiceUnitAction::Uninstall => self.active.set(false),
            ServiceUnitAction::Install => {}
        }
        Ok(())
    }
}

struct FakeInstanceGuard(bool);

impl SingleInstanceGuard for FakeInstanceGuard {
    fn is_primary(&self) -> bool {
        self.0
    }
}

struct DummyNotificationStrategy;

impl NotificationStrategy for DummyNotificationStrategy {
    fn try_deliver(
        &self,
        _title: &str,
        _notice: &tessera_ui::hud::HudNotice,
    ) -> Result<(), NotificationError> {
        Ok(())
    }
}

#[test]
fn headless_runtime_catalog_service_and_defaults_work_together() {
    let catalog = UnsupportedApplicationCatalog;
    assert!(catalog.load_icon("org.example.App", 32).is_none());

    let svc = FakeServiceManager {
        active: Cell::new(false),
    };
    assert_eq!(svc.unit_name(), "tessera.service");
    assert_eq!(svc.status().unwrap().status, ServiceUnitStatus::Inactive);
    svc.apply(ServiceUnitAction::EnableNow).unwrap();
    let report = svc.status().unwrap();
    assert_eq!(report.status, ServiceUnitStatus::Active);
    assert!(report.autostart_enabled);

    assert!(FakeInstanceGuard(true).is_primary());
    assert!(!FakeInstanceGuard(false).is_primary());

    let notifier = DummyNotificationStrategy;
    assert_eq!(notifier.access(), NotificationAccess::NotApplicable);
    assert!(!notifier.open_settings());

    let runtime = HeadlessRuntime::new();
    let activated = Rc::new(Cell::new(false));
    let activated_flag = Rc::clone(&activated);
    runtime.connect_activate(Rc::new(move || activated_flag.set(true)));
    runtime.activate();
    assert!(activated.get());

    let fired = Rc::new(Cell::new(false));
    let fired_flag = Rc::clone(&fired);
    runtime.add_action("quit", Rc::new(move || fired_flag.set(true)));
    assert!(runtime.has_action("quit"));
    runtime.activate_action("quit");
    assert!(fired.get());

    let localizer = Arc::new(Localizer::with_locale("en"));
    let hud = runtime.create_hud(Duration::from_secs(2), localizer, DrawnValues::DEFAULT);
    hud.place_within(Rect::new(0, 0, 1920, 1080).expect("rect"));
    let headless_notifier =
        runtime.create_notifier(DrawnValues::DEFAULT, std::sync::Arc::new(|_| {}));
    assert_eq!(
        headless_notifier.access(),
        NotificationAccess::NotApplicable
    );

    let handle = ApplicationHandle::from_runtime(runtime);
    assert_eq!(handle.lifecycle().run(&[]), 0);
    let _ = HudMessage::LayoutChanged(LayoutId::Tall);
}

/// A high-contrast theme: black window, white text, bright accent with dark ink on it.
struct HighContrastPalette;

impl ThemePalette for HighContrastPalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        match role {
            Color::WindowBackground | Color::Overlay => HudColor {
                red: 0,
                green: 0,
                blue: 0,
                alpha_percent: 100,
            },
            Color::Text | Color::OnOverlay => HudColor {
                red: 255,
                green: 255,
                blue: 255,
                alpha_percent: 100,
            },
            Color::Accent | Color::Selection => HudColor {
                red: 0x66,
                green: 0xaa,
                blue: 0xff,
                alpha_percent: 100,
            },
            Color::OnAccent | Color::OnSelection => HudColor {
                red: 0,
                green: 0,
                blue: 0,
                alpha_percent: 100,
            },
            _ => DefaultThemePalette.color(role, scheme),
        }
    }
}

#[test]
fn resolved_roles_meet_wcag_in_light_dark_and_high_contrast() {
    let pairs = [
        (Color::Text, Color::WindowBackground),
        (Color::OnAccent, Color::Accent),
        (Color::OnSelection, Color::Selection),
        (Color::OnOverlay, Color::Overlay),
    ];
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for (foreground, background) in pairs {
            let ratio = role_contrast(&DefaultThemePalette, scheme, foreground, background);
            assert!(
                ratio >= 4.5,
                "{foreground:?} on {background:?} in {scheme:?}: {ratio:.2}"
            );
        }
    }
    // High contrast is a palette, not a scheme: the same four pairs read through it.
    let high = HighContrastPalette;
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for (foreground, background) in pairs {
            let ratio = role_contrast(&high, scheme, foreground, background);
            assert!(
                ratio >= 4.5,
                "{foreground:?} on {background:?} in high contrast: {ratio:.2}"
            );
        }
    }
}
