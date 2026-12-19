// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(not(windows), allow(dead_code))]
#[cfg(windows)]
use std::ptr;

#[cfg(windows)]
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
#[cfg(windows)]
use windows::core::PCWSTR;

#[cfg(windows)]
/// Reads FileDescription, then ProductName, from the executable's version resource.
pub(crate) fn name(path: &str) -> Option<String> {
    let executable_name = tessera_backend::facets::executable_name(path);
    let path_wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    // SAFETY: `path` is nul-terminated and valid for the duration of the call.
    let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(path_wide.as_ptr()), None) };
    if size == 0 {
        return None;
    }

    let mut info = vec![0u8; size as usize];
    // SAFETY: `info` is writable for its full declared size.
    unsafe {
        GetFileVersionInfoW(
            PCWSTR(path_wide.as_ptr()),
            Some(0),
            size,
            info.as_mut_ptr().cast(),
        )
    }
    .ok()?;

    let translations = translations(&info);
    let file_description = find_string(&info, &translations, "FileDescription");
    let product_name = find_string(&info, &translations, "ProductName");
    display_name(
        file_description.as_deref(),
        product_name.as_deref(),
        executable_name.as_deref(),
    )
}

#[cfg(windows)]
fn translations(info: &[u8]) -> Vec<(u16, u16)> {
    query(info, "\\VarFileInfo\\Translation", |value, length| {
        if value.is_null() {
            return Vec::new();
        }
        let words = length as usize / std::mem::size_of::<u16>();
        // SAFETY: VerQueryValueW returns a pointer into `info` with `length` bytes available.
        let words = unsafe { std::slice::from_raw_parts(value.cast::<u16>(), words) };
        words
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| (pair[0], pair[1]))
            .collect::<Vec<_>>()
    })
    .filter(|translations| !translations.is_empty())
    .unwrap_or_else(|| vec![(0x0409, 0x04B0)])
}

#[cfg(windows)]
fn find_string(info: &[u8], translations: &[(u16, u16)], key: &str) -> Option<String> {
    translations.iter().find_map(|&(language, code_page)| {
        let sub_block = format!("\\StringFileInfo\\{language:04X}{code_page:04X}\\{key}");
        query(info, &sub_block, |value, length| {
            if value.is_null() || length == 0 {
                return None;
            }
            // SAFETY: VerQueryValueW returns a UTF-16 string with `length` code units in `info`.
            let units = unsafe { std::slice::from_raw_parts(value.cast::<u16>(), length as usize) };
            let value = String::from_utf16_lossy(units);
            let value = value.trim_matches('\0').trim();
            (!value.is_empty()).then(|| value.to_owned())
        })?
    })
}

#[cfg(windows)]
fn query<T>(
    info: &[u8],
    sub_block: &str,
    read: impl FnOnce(*mut std::ffi::c_void, u32) -> T,
) -> Option<T> {
    let sub_block: Vec<u16> = sub_block.encode_utf16().chain([0]).collect();
    let mut value = ptr::null_mut();
    let mut length = 0;
    // SAFETY: `info` is the version block and `sub_block` is nul-terminated; output pointers are writable.
    unsafe {
        VerQueryValueW(
            info.as_ptr().cast(),
            PCWSTR(sub_block.as_ptr()),
            &mut value,
            &mut length,
        )
    }
    .as_bool()
    .then(|| read(value, length))
}

fn display_name(
    file_description: Option<&str>,
    product_name: Option<&str>,
    executable_name: Option<&str>,
) -> Option<String> {
    file_description
        .filter(|value| !value.trim().is_empty())
        .or_else(|| product_name.filter(|value| !value.trim().is_empty()))
        .or_else(|| executable_name.filter(|value| !value.trim().is_empty()))
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::display_name;

    #[test]
    fn prefers_file_description_over_product_and_executable_names() {
        assert_eq!(
            display_name(Some("Notepad"), Some("Windows Editor"), Some("notepad.exe")),
            Some("Notepad".into())
        );
    }

    #[test]
    fn uses_product_name_before_executable_name() {
        assert_eq!(
            display_name(None, Some("Windows Editor"), Some("notepad.exe")),
            Some("Windows Editor".into())
        );
        assert_eq!(
            display_name(Some("  \t"), Some("Windows Editor"), Some("notepad.exe")),
            Some("Windows Editor".into())
        );
    }

    #[test]
    fn falls_back_to_executable_only_when_resource_names_are_absent_or_blank() {
        assert_eq!(
            display_name(None, None, Some("notepad.exe")),
            Some("notepad.exe".into())
        );
        assert_eq!(
            display_name(Some(" "), Some("\t"), Some("notepad.exe")),
            Some("notepad.exe".into())
        );
        assert_eq!(display_name(None, None, None), None);
    }
}
