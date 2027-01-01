// SPDX-License-Identifier: GPL-3.0-or-later
//! UI-thread inspection of the last realized canvas in a single-window test, and of every text of the windows and dialogs.
use super::*;
use windows_reference::IReference;

thread_local! {
    static CANVAS: RefCell<Option<native::UIElement>> = const { RefCell::new(None) };
    static SURFACES: RefCell<Vec<native::DependencyObject>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn remember(canvas: native::UIElement) {
    CANVAS.with_borrow_mut(|slot| *slot = Some(canvas));
}

/// Keeps the root of a window or a dialog, whose texts [`texts`] reads.
pub(super) fn show(surface: native::DependencyObject) {
    SURFACES.with_borrow_mut(|all| all.push(surface));
}

pub struct Element(native::DependencyObject);

/// A text block on screen.
pub struct ShownText {
    pub text: String,
    pub width: f64,
    /// The width of its words, or of their widest line when they wrap.
    pub need: f64,
    /// Its words need more room than it has.
    pub cut: bool,
}

fn blocks() -> Vec<Element> {
    fn walk(element: Element, found: &mut Vec<Element>) {
        if element.is_text() {
            found.push(element);
        } else {
            for child in element.children() {
                walk(child, found);
            }
        }
    }
    let mut found = Vec::new();
    for surface in SURFACES.with_borrow(Clone::clone) {
        walk(Element(surface), &mut found);
    }
    found.retain(|block| block.room().is_some_and(|(width, _)| width > 0.0));
    found
}

/// Every text block that has a place in a window or a dialog.
pub fn texts() -> Vec<ShownText> {
    blocks()
        .iter()
        .filter_map(|block| {
            let (need, cut) = block.need().ok()?;
            Some(ShownText {
                text: block.words()?,
                width: block.room()?.0,
                need,
                cut,
            })
        })
        .collect()
}

/// Gives matching text blocks half their width and says whether any were found.
/// This does not guarantee clipping: the words can still fit or wrap. Read `texts` after layout to prove it.
pub fn halve(text: &str) -> bool {
    let named: Vec<_> = blocks()
        .into_iter()
        .filter(|block| block.words().as_deref() == Some(text))
        .collect();
    for block in &named {
        let (width, _) = block.room().unwrap();
        let half: IInspectable = IReference::from(width / 2.0).into();
        block
            .0
            .cast::<native::IDependencyObject>()
            .unwrap()
            .SetValue(&native::FrameworkElement::WidthProperty().unwrap(), &half)
            .unwrap();
    }
    !named.is_empty()
}

fn desired(block: &native::TextBlock, width: f32) -> windows_core::Result<native::Size> {
    let element = block.cast::<native::IUIElement>()?;
    element.Measure(native::Size {
        width,
        height: f32::INFINITY,
    })?;
    element.DesiredSize()
}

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

    /// The width and the height that the layout gave the element.
    fn room(&self) -> Option<(f64, f64)> {
        let element = self.0.cast::<native::IFrameworkElement>().ok()?;
        Some((element.ActualWidth().ok()?, element.ActualHeight().ok()?))
    }

    /// The words of a text block, if it has any.
    fn words(&self) -> Option<String> {
        let text = self.value(native::TextBlock::TextProperty().ok()?)?;
        let text = text.cast::<IReference<HSTRING>>().ok()?.Value().ok()?;
        Some(text.to_string_lossy())
    }

    /// The width that the words of the text block need, and whether that is more than it has. A second
    /// block with the same words and font tells it, because measuring the one on screen would lay it
    /// out again.
    fn need(&self) -> windows_core::Result<(f64, bool)> {
        let element = self.0.cast::<native::IFrameworkElement>()?;
        let (width, height) = (element.ActualWidth()?, element.ActualHeight()?);
        let same = native::TextBlock::new()?;
        let target = same.cast::<native::IDependencyObject>()?;
        for property in [
            native::TextBlock::TextProperty()?,
            native::TextBlock::FontSizeProperty()?,
            native::TextBlock::FontFamilyProperty()?,
            native::TextBlock::FontWeightProperty()?,
            native::TextBlock::CharacterSpacingProperty()?,
            native::TextBlock::TextWrappingProperty()?,
        ] {
            if let Some(value) = self.value(property.clone()) {
                target.SetValue(&property, &value)?;
            }
        }
        let line = desired(&same, f32::INFINITY)?;
        if f64::from(line.width) <= width + 0.5 {
            return Ok((f64::from(line.width), false));
        }
        // Words that wrap are whole when there is room for all their lines.
        let lines = desired(&same, width as f32)?;
        let cut = lines.height <= line.height || f64::from(lines.height) > height + 0.5;
        let widest = if cut { line.width } else { lines.width };
        Ok((f64::from(widest), cut))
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
