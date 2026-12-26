// SPDX-License-Identifier: GPL-3.0-or-later
//! UI-thread inspection of the last realized canvas in a single-window test.
use super::*;
use windows_reference::IReference;

thread_local! {
    static CANVAS: RefCell<Option<native::UIElement>> = const { RefCell::new(None) };
}

pub(super) fn remember(canvas: native::UIElement) {
    CANVAS.with_borrow_mut(|slot| *slot = Some(canvas));
}

pub struct Element(native::DependencyObject);

pub fn canvas() -> Option<Element> {
    CANVAS.with_borrow(|slot| slot.as_ref()?.cast().ok().map(Element))
}

impl Element {
    pub fn children(&self) -> Vec<Self> {
        let count = native::VisualTreeHelper::GetChildrenCount(&self.0).unwrap();
        (0..count)
            .map(|i| Self(native::VisualTreeHelper::GetChild(&self.0, i).unwrap()))
            .collect()
    }

    pub fn is_button(&self) -> bool {
        self.0.cast::<native::Button>().is_ok()
    }

    pub fn is_picture(&self) -> bool {
        self.0.cast::<native::Image>().is_ok()
    }

    pub fn is_text(&self) -> bool {
        self.0.cast::<native::TextBlock>().is_ok()
    }

    fn value(&self, property: native::DependencyProperty) -> Option<IInspectable> {
        let element = self.0.cast::<native::IDependencyObject>().unwrap();
        let mut result = std::ptr::null_mut();
        // SAFETY: GetValue returns an owned, nullable IInspectable. Both input
        // interfaces stay on their UI thread and live through the call.
        unsafe {
            (element.vtable().GetValue)(element.as_raw(), property.as_raw(), &mut result)
                .ok()
                .unwrap();
            (!result.is_null()).then(|| IInspectable::from_raw(result))
        }
    }

    fn read<T: windows_core::RuntimeType + 'static>(
        &self,
        property: native::DependencyProperty,
    ) -> T {
        self.value(property)
            .unwrap()
            .cast::<IReference<T>>()
            .unwrap()
            .Value()
            .unwrap()
    }

    fn brush(&self, property: native::DependencyProperty) -> Option<[u8; 3]> {
        let brush = self
            .value(property)?
            .cast::<native::SolidColorBrush>()
            .unwrap();
        let mut color = native::Color::default();
        // SAFETY: the brush implements ISolidColorBrush and Color writes one WinRT Color.
        unsafe {
            (brush.vtable().Color)(brush.as_raw(), &mut color)
                .ok()
                .unwrap()
        };
        assert_eq!(color.a, 255);
        Some([color.r, color.g, color.b])
    }

    pub fn size(&self) -> (f64, f64) {
        (
            self.read(native::FrameworkElement::WidthProperty().unwrap()),
            self.read(native::FrameworkElement::HeightProperty().unwrap()),
        )
    }
    pub fn position(&self) -> (f64, f64) {
        (
            self.read(native::Canvas::LeftProperty().unwrap()),
            self.read(native::Canvas::TopProperty().unwrap()),
        )
    }
    pub fn name(&self) -> String {
        self.read::<HSTRING>(native::AutomationProperties::NameProperty().unwrap())
            .to_string_lossy()
    }
    pub fn text(&self) -> String {
        self.read::<HSTRING>(native::TextBlock::TextProperty().unwrap())
            .to_string_lossy()
    }
    pub fn font_size(&self) -> f64 {
        self.read(native::TextBlock::FontSizeProperty().unwrap())
    }
    pub fn ink(&self) -> [u8; 3] {
        self.brush(native::TextBlock::ForegroundProperty().unwrap())
            .unwrap()
    }
    pub fn fill(&self) -> Option<[u8; 3]> {
        self.brush(native::Border::BackgroundProperty().unwrap())
    }
    pub fn radius(&self) -> f64 {
        self.read::<native::CornerRadius>(native::Border::CornerRadiusProperty().unwrap())
            .top_left
    }
    pub fn outline(&self) -> Option<(f64, [u8; 3])> {
        let width = self
            .read::<native::Thickness>(native::Border::BorderThicknessProperty().unwrap())
            .left;
        (width > 0.).then(|| {
            (
                width,
                self.brush(native::Border::BorderBrushProperty().unwrap())
                    .unwrap(),
            )
        })
    }
}
