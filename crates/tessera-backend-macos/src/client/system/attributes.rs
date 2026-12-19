// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed reads and writes of Accessibility attributes, and the enumeration lock.

use super::*;

pub(super) type TrackedLock = Mutex<TrackedWindows<Element>>;

pub(super) fn begin_enumeration<'a>(
    tracked: &'a TrackedLock,
) -> DropGuard<&'a TrackedLock, impl FnOnce(&'a TrackedLock)> {
    lock(tracked).begin_enumeration();
    DropGuard::new(tracked, |tracked: &'a TrackedLock| {
        lock(tracked).abort_enumeration();
    })
}

pub(super) fn check(code: AXError) -> Result<(), AxError> {
    AxError::from_code(code.0)
}

pub(super) fn settable(el: &AXUIElement, name: &CFString) -> Result<bool, AxError> {
    let mut out: u8 = 0;
    // SAFETY: `out` outlives the call; Boolean is an unsigned char.
    check(unsafe { el.is_attribute_settable(name, NonNull::from(&mut out)) })?;
    Ok(out != 0)
}

pub(super) fn zoom_button_enabled(el: &AXUIElement) -> bool {
    copy(el, AxAttribute::Custom("AXZoomButton"))
        .ok()
        .and_then(|button| button.downcast::<AXUIElement>().ok())
        .is_some_and(|button| read_bool(&button, AxAttribute::Custom("AXEnabled")))
}

pub(super) fn is_resizable(size_settable: bool, zoom_button_enabled: bool) -> bool {
    size_settable || zoom_button_enabled
}

pub(super) fn copy(el: &AXUIElement, attr: AxAttribute) -> Result<CFRetained<CFType>, AxError> {
    let name = CFString::from_str(attr.as_str());
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: `out` outlives the call.
    check(unsafe { el.copy_attribute_value(&name, NonNull::from(&mut out)) })?;
    let ptr = NonNull::new(out.cast_mut()).ok_or(AxError::NoValue)?;
    // SAFETY: "Copy" rule: the callee returns +1 retain count.
    Ok(unsafe { CFRetained::from_raw(ptr) })
}

pub(super) fn read_bool(el: &AXUIElement, attr: AxAttribute) -> bool {
    copy(el, attr)
        .ok()
        .and_then(|v| v.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
        .unwrap_or(false)
}

pub(super) fn read_string(el: &AXUIElement, attr: AxAttribute) -> Option<String> {
    let v = copy(el, attr).ok()?;
    v.downcast_ref::<CFString>().map(ToString::to_string)
}

/// Reads an `AXValue` attribute from `el` into a value of type `T`.
///
/// # Safety
///
/// `T` must match the CoreGraphics memory layout and size expected for `kind`
/// (e.g. `CGPoint` for `AXValueType::CGPoint`, `CGSize` for `AXValueType::CGSize`).
pub(super) unsafe fn read_ax_value<T: Default>(
    el: &AXUIElement,
    attr: AxAttribute,
    kind: AXValueType,
) -> Result<T, AxError> {
    let v = copy(el, attr)?;
    let ax = v.downcast_ref::<AXValue>().ok_or(AxError::Failure)?;
    let mut out = T::default();
    // SAFETY: caller guarantees `T` matches `kind`.
    let ok = unsafe { ax.value(kind, NonNull::from(&mut out).cast::<c_void>()) };
    if ok { Ok(out) } else { Err(AxError::Failure) }
}

/// Creates a new `AXValue` from a value of type `T`.
///
/// # Safety
///
/// `T` must match the CoreGraphics memory layout and size expected for `kind`
/// (e.g. `CGPoint` for `AXValueType::CGPoint`, `CGSize` for `AXValueType::CGSize`).
pub(super) unsafe fn make_ax_value<T>(
    kind: AXValueType,
    mut value: T,
) -> Result<CFRetained<AXValue>, AxError> {
    // SAFETY: caller guarantees `T` matches `kind`.
    unsafe { AXValue::new(kind, NonNull::from(&mut value).cast::<c_void>()) }
        .ok_or(AxError::IllegalArgument)
}
