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
    let found = descriptor_dacl(actual);
    // SAFETY: GetNamedSecurityInfoW allocated the descriptor.
    unsafe {
        let _ = LocalFree(Some(HLOCAL(actual.0)));
    }
    if !matches_dacl(&found?, &expected)? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "notification picture directory is not private",
        ));
    }
    Ok(())
}
fn descriptor_dacl(descriptor: PSECURITY_DESCRIPTOR) -> io::Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: the descriptor is live and text is a writable output pointer.
    unsafe {
        ConvertSecurityDescriptorToStringSecurityDescriptorW(
            descriptor,
            SDDL_REVISION_1,
            DACL_SECURITY_INFORMATION,
            &mut text,
            None,
        )?;
        let result = text.to_string().map_err(io::Error::other);
        let _ = LocalFree(Some(HLOCAL(text.0.cast())));
        result
    }
}
fn matches_dacl(found: &str, expected: &str) -> io::Result<bool> {
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: the SDDL and descriptor output pointer remain valid for the conversion.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &HSTRING::from(expected),
            SDDL_REVISION_1,
            &mut descriptor,
            None,
        )?;
        let normalized = descriptor_dacl(descriptor);
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
        Ok(found == normalized?)
    }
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
mod security_descriptor_tests {
    use super::*;
    #[test]
    fn local_administrator_sid_has_the_same_dacl_as_its_alias() {
        use windows::Win32::Security::{
            ACCESS_ALLOWED_ACE, ACL, GetAce, GetSecurityDescriptorDacl, PSID,
        };

        let mut alias = PSECURITY_DESCRIPTOR::default();
        let mut numeric = PSECURITY_DESCRIPTOR::default();
        // SAFETY: Windows owns both descriptors until they are freed below. The ACE and SID
        // are borrowed from the live alias descriptor and all output pointers are valid.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from("D:P(A;;FA;;;LA)(A;;FA;;;SY)"),
                SDDL_REVISION_1,
                &mut alias,
                None,
            )
            .unwrap();
            let mut present = windows::core::BOOL::default();
            let mut defaulted = windows::core::BOOL::default();
            let mut acl: *mut ACL = std::ptr::null_mut();
            GetSecurityDescriptorDacl(alias, &mut present, &mut acl, &mut defaulted).unwrap();
            assert!(present.as_bool());
            let mut entry = std::ptr::null_mut();
            GetAce(acl, 0, &mut entry).unwrap();
            let ace = entry.cast::<ACCESS_ALLOWED_ACE>();
            assert_eq!((*ace).Header.AceType, 0);
            let sid = PSID(std::ptr::addr_of_mut!((*ace).SidStart).cast());
            let mut text = PWSTR::null();
            ConvertSidToStringSidW(sid, &mut text).unwrap();
            let sid_text = text.to_string().unwrap();
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            assert!(sid_text.ends_with("-500"));
            let input = format!("D:P(A;;FA;;;{sid_text})(A;;FA;;;SY)");
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &HSTRING::from(&input),
                SDDL_REVISION_1,
                &mut numeric,
                None,
            )
            .unwrap();
            let actual = descriptor_dacl(alias).unwrap();
            assert_ne!(actual, input);
            assert_eq!(descriptor_dacl(numeric).unwrap(), actual);
            assert!(matches_dacl(&actual, &input).unwrap());
            assert!(!matches_dacl("D:P(A;;FA;;;LA)(A;;FA;;;SY)(A;;FA;;;WD)", &input).unwrap());
            assert!(!matches_dacl("D:P(A;;FA;;;WD)(A;;FA;;;SY)", &input).unwrap());
            assert!(!matches_dacl("D:(A;;FA;;;LA)(A;;FA;;;SY)", &input).unwrap());
            let _ = LocalFree(Some(HLOCAL(numeric.0)));
            let _ = LocalFree(Some(HLOCAL(alias.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Security::Authorization::GetSecurityInfo;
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
        let expected_text =
            HSTRING::from(format!("D:P(A;;FA;;;{})(A;;FA;;;SY)", user_sid().unwrap()));
        let mut expected = PSECURITY_DESCRIPTOR::default();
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
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                &expected_text,
                SDDL_REVISION_1,
                &mut expected,
                None,
            )
            .unwrap();
            let sddl = descriptor_dacl(descriptor).unwrap();
            let expected_sddl = descriptor_dacl(expected).unwrap();
            let _ = LocalFree(Some(HLOCAL(descriptor.0)));
            let _ = LocalFree(Some(HLOCAL(expected.0)));
            assert_eq!(sddl, expected_sddl);
        }
        drop(file);
        std::fs::remove_file(path).unwrap();
    }
}
