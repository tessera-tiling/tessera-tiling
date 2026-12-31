// SPDX-License-Identifier: GPL-3.0-or-later
//! What another process shows in its windows, read and pressed through the Accessibility API as an
//! assistive application does. A case names only a process that it started.

use std::ptr::NonNull;

use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType};

/// One element of a window.
pub struct Element {
    element: CFRetained<AXUIElement>,
    pub role: String,
    /// Its title, description and value, without the empty ones. Equal neighbours count once.
    pub words: Vec<String>,
}

impl Element {
    pub fn press(&self) -> AXError {
        // SAFETY: a live element and an action name.
        unsafe { self.element.perform_action(&CFString::from_str("AXPress")) }
    }

    /// Selects this row in its list, and nothing else there.
    pub fn select(&self) -> AXError {
        let list = match ask(&self.element, "AXParent").map(|list| list.downcast::<AXUIElement>()) {
            Ok(Ok(list)) => list,
            Ok(Err(_)) => return AXError::NoValue,
            Err(code) => return code,
        };
        let rows = CFArray::from_objects(&[&*self.element]);
        // SAFETY: a live element, and `AXSelectedRows` takes an array of its rows.
        unsafe { list.set_attribute_value(&CFString::from_str("AXSelectedRows"), rows.as_ref()) }
    }
}

fn ask(element: &AXUIElement, name: &str) -> Result<CFRetained<CFType>, AXError> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: `out` outlives the call.
    let code =
        unsafe { element.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out)) };
    // SAFETY: "Copy" rule: a value that is there comes with one retain count.
    let value = NonNull::new(out.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) });
    match code {
        AXError::Success => value.ok_or(AXError::NoValue),
        _ => Err(code),
    }
}

fn elements(value: CFRetained<CFType>) -> Vec<CFRetained<AXUIElement>> {
    let Ok(array) = value.downcast::<CFArray>() else {
        return Vec::new();
    };
    // SAFETY: the arrays of the Accessibility API hold CF objects.
    let array = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(array) };
    array
        .iter()
        .filter_map(|member| member.downcast::<AXUIElement>().ok())
        .collect()
}

fn text(element: &AXUIElement, name: &str) -> String {
    ask(element, name)
        .ok()
        .and_then(|value| value.downcast_ref::<CFString>().map(ToString::to_string))
        .unwrap_or_default()
}

/// The element, and then everything in it.
fn collect(element: CFRetained<AXUIElement>, found: &mut Vec<Element>) {
    let mut words: Vec<String> = ["AXTitle", "AXDescription", "AXValue"]
        .map(|name| text(&element, name))
        .into_iter()
        .filter(|words| !words.is_empty())
        .collect();
    words.dedup();
    let children = ask(&element, "AXChildren")
        .map(elements)
        .unwrap_or_default();
    found.push(Element {
        role: text(&element, "AXRole"),
        words,
        element,
    });
    for child in children {
        collect(child, found);
    }
}

/// Every window that `pid` shows, each with everything in it; empty while it shows none. An
/// application that does not answer is an error, so that a case cannot take it for one without
/// windows.
pub fn windows(pid: u32) -> Result<Vec<Vec<Element>>, AXError> {
    let pid = i32::try_from(pid).expect("a process identifier");
    // SAFETY: a valid pid.
    let root = unsafe { AXUIElement::new_application(pid) };
    // SAFETY: a live element and a positive timeout.
    let _ = unsafe { root.set_messaging_timeout(2.0) };
    let windows = match ask(&root, "AXWindows") {
        Ok(windows) => elements(windows),
        Err(AXError::NoValue) => Vec::new(),
        Err(code) => return Err(code),
    };
    Ok(windows
        .into_iter()
        .map(|window| {
            let mut found = Vec::new();
            collect(window, &mut found);
            found
        })
        .collect())
}
