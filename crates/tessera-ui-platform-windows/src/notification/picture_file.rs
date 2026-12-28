// SPDX-License-Identifier: GPL-3.0-or-later
use std::io;
use std::os::windows::io::FromRawHandle;
use std::path::Path;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, ConvertSidToStringSidW,
    ConvertStringSecurityDescriptorToSecurityDescriptorW, GetNamedSecurityInfoW, SDDL_REVISION_1,
    SE_FILE_OBJECT,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES,
    TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateDirectoryW, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_GENERIC_WRITE, FILE_SHARE_READ,
};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::core::{HSTRING, PWSTR};

pub(crate) fn prepare(path: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "notification picture directory has no parent",
        )
    })?;
    std::fs::create_dir_all(parent)?;
    let expected = format!("D:P(A;;FA;;;{})(A;;FA;;;SY)", user_sid()?);
    let descriptor_text = HSTRING::from(&expected);
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the input string and output pointer are valid for the conversion.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &descriptor_text,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )?;
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: false.into(),
    };
    let mut name: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: the terminated path and security attributes remain valid for the call.
    let created =
        unsafe { CreateDirectoryW(windows::core::PCWSTR(name.as_ptr()), Some(&attributes)) };
    // SAFETY: the descriptor was allocated by the conversion above.
    unsafe {
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
    }
    if let Err(error) = created {
        let error = io::Error::from(error);
        if error.kind() != io::ErrorKind::AlreadyExists {
            return Err(error);
        }
    }
    let metadata = std::fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "notification picture directory is a reparse point or not a directory",
        ));
    }
    let mut actual = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the path is terminated and the descriptor output pointer is valid.
    unsafe {
        GetNamedSecurityInfoW(
            windows::core::PWSTR(name.as_mut_ptr()),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            None,
            None,
            None,
            None,
            &mut actual,
        )
        .ok()?;
    }
    let mut text = PWSTR::null();
    // SAFETY: the returned descriptor is live, and text is a writable output pointer.
    let converted = unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            actual,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut text,
            None,
        )
    };
    // SAFETY: GetNamedSecurityInfoW allocated the descriptor.
    unsafe {
        let _ = LocalFree(Some(HLOCAL(actual.0)));
    }
    converted?;
    // SAFETY: conversion returned a terminated string allocated by Windows.
    let found = unsafe { text.to_string().map_err(io::Error::other) };
    // SAFETY: conversion allocated the string with LocalAlloc.
    unsafe {
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
    }
    if found? != expected {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "notification picture directory is not private",
        ));
    }
    Ok(())
}

pub(crate) fn is_regular(entry: &std::fs::DirEntry) -> io::Result<bool> {
    use std::os::windows::fs::MetadataExt;
    Ok(entry.file_type()?.is_file()
        && entry.metadata()?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0)
}

fn user_sid() -> io::Result<String> {
    let mut token = HANDLE::default();
    let mut buffer = [0u64; 16];
    let mut used = 0;
    // SAFETY: token is closed after the query; the aligned buffer holds TOKEN_USER and its SID.
    unsafe {
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)?;
        let result = GetTokenInformation(
            token,
            TokenUser,
            Some(buffer.as_mut_ptr().cast()),
            std::mem::size_of_val(&buffer) as u32,
            &mut used,
        );
        let _ = CloseHandle(token);
        result?;
        let mut text = PWSTR::null();
        ConvertSidToStringSidW((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text)?;
        let result = text.to_string().map_err(io::Error::other);
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        result
    }
}

pub(super) fn create(path: &Path) -> io::Result<std::fs::File> {
    let descriptor_text = HSTRING::from(format!("D:P(A;;FA;;;{})(A;;FA;;;SY)", user_sid()?));
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the SDDL and writable output remain valid during conversion.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &descriptor_text,
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )?;
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: false.into(),
    };
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: path and attributes are valid through the call, which copies the descriptor.
    let result = unsafe {
        CreateFileW(
            windows::core::PCWSTR(path.as_ptr()),
            FILE_GENERIC_WRITE.0,
            FILE_SHARE_READ,
            Some(&attributes),
            CREATE_NEW,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    };
    // SAFETY: conversion allocated the descriptor with LocalAlloc.
    unsafe {
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
    }
    let handle = result?;
    // SAFETY: CreateFileW returned a new owned handle, transferred to File exactly once.
    Ok(unsafe { std::fs::File::from_raw_handle(handle.0) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SE_FILE_OBJECT,
    };
    use windows::Win32::Security::DACL_SECURITY_INFORMATION;
    #[test]
    fn startup_retires_expired_pictures_without_a_new_notification() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("pictures");
        let store = tessera_ui::notification::PictureAssets::new(directory.clone());
        let expired = store.write(b"old", 1, prepare, create).unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&expired)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH))
            .unwrap();
        let current = store.write(b"new", u64::MAX, prepare, create).unwrap();
        let _host = crate::tray::Win32TrayHost::shared().with_picture_directory(Some(directory));
        assert!(!expired.exists());
        assert!(current.exists());
    }

    #[test]
    fn picture_directory_is_private_and_cleanup_keeps_unrelated_files() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("pictures");
        prepare(&directory).unwrap();
        prepare(&directory).unwrap();
        let store = tessera_ui::notification::PictureAssets::new(directory.clone());
        let old = store.write(b"old", 100, prepare, create).unwrap();
        let current = store.write(b"new", 200, prepare, create).unwrap();
        let unrelated = directory.join("unrelated.png");
        std::fs::write(&unrelated, b"keep").unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        store.cleanup(now + 150, is_regular).unwrap();
        assert!(!old.exists());
        assert_eq!(std::fs::read(current).unwrap(), b"new");
        assert_eq!(std::fs::read(unrelated).unwrap(), b"keep");
    }

    #[test]
    fn picture_directory_rejects_an_existing_unprotected_directory() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("unprotected");
        std::fs::create_dir(&directory).unwrap();
        assert_eq!(
            prepare(&directory).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn picture_directory_rejects_a_reparse_point() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("pictures");
        prepare(&directory).unwrap();
        let link = root.path().join("link");
        assert!(
            std::process::Command::new("cmd")
                .args(["/c", "mklink", "/J"])
                .args([&link, &directory])
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(
            prepare(&link).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn picture_file_has_only_the_user_and_system_in_a_protected_dacl() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!(
            "tessera-picture-acl-test-{}.png",
            std::process::id()
        ));
        let file = create(&path).unwrap();
        assert_eq!(
            create(&path).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        let mut descriptor = PSECURITY_DESCRIPTOR::default();
        let mut text = PWSTR::null();
        // SAFETY: the file handle stays open and both API output pointers are valid.
        unsafe {
            GetSecurityInfo(
                HANDLE(file.as_raw_handle()),
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                None,
                None,
                None,
                None,
                Some(&mut descriptor),
            )
            .ok()
            .unwrap();
            ConvertSecurityDescriptorToStringSecurityDescriptorW(
                descriptor,
                SDDL_REVISION_1,
                DACL_SECURITY_INFORMATION,
                &mut text,
                None,
            )
            .unwrap();
            let sddl = text.to_string().unwrap();
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            let _ = LocalFree(Some(HLOCAL(descriptor.0)));
            assert_eq!(
                sddl,
                format!("D:P(A;;FA;;;{})(A;;FA;;;SY)", user_sid().unwrap())
            );
        }
        drop(file);
        std::fs::remove_file(path).unwrap();
    }
}
