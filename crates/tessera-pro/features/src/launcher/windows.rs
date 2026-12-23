// SPDX-License-Identifier: Elastic-2.0
//! Windows Applications folder. The only object opened is an enumerated item.
use ::windows::{
    Win32::{
        Foundation::CloseHandle,
        Storage::{
            EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_Link_TargetParsingPath},
            Packaging::Appx::GetApplicationUserModelId,
        },
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize},
            Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
        UI::Shell::{
            BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2,
            KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI, SEE_MASK_IDLIST, SHELLEXECUTEINFOW,
            SHGetIDListFromObject, SHGetKnownFolderItem, SIGDN_PARENTRELATIVEPARSING,
            ShellExecuteExW,
        },
    },
    core::{Interface, PWSTR},
};
use tessera_core::model::IdentityField;
use tessera_core::saved_session::{AppKey, LaunchError, LaunchHandle, Launcher, Resolution};
pub struct Installed {
    pub id: String,
    pub program: String,
}
pub trait Applications {
    fn entries(&self) -> Vec<Installed>;
    /// # Errors
    /// The entry disappeared or Windows refused activation.
    fn activate(&self, id: &str) -> Result<(), LaunchError>;
}
pub struct WindowsLauncher<A>(pub A);
pub struct System;
fn own(value: &str) -> bool {
    let v = value.to_ascii_lowercase();
    v == tessera_app::APPLICATION_ID.to_ascii_lowercase()
        || matches!(
            v.as_str(),
            "tessera" | "tessera.exe" | "tessera-gui.exe" | "tessera-pro.exe"
        )
}
impl<A: Applications> Launcher for WindowsLauncher<A> {
    fn application_id(&self, pid: Option<u32>, executable: &str) -> Option<String> {
        pid.and_then(packaged_id)
            .or_else(|| (!executable.is_empty()).then(|| executable.to_owned()))
    }
    fn resolve(&self, app: &AppKey) -> Resolution {
        if app.field != IdentityField::AppUserModelId
            || app.value.trim().is_empty()
            || own(&app.value)
        {
            return Resolution::NotFound;
        }
        let mut ids = self
            .0
            .entries()
            .into_iter()
            .filter(|e| {
                !e.id.is_empty()
                    && !own(&e.id)
                    && !own(&e.program)
                    && (e.id.eq_ignore_ascii_case(&app.value)
                        || e.program.eq_ignore_ascii_case(&app.value))
            })
            .map(|e| e.id);
        let Some(id) = ids.next() else {
            return Resolution::NotFound;
        };
        if ids.any(|other| other != id) {
            return Resolution::NotFound;
        }
        Resolution::Launchable(LaunchHandle::Activate(id))
    }
    fn launch(&self, handle: &LaunchHandle) -> Result<(), LaunchError> {
        let LaunchHandle::Activate(id) = handle else {
            return Err(LaunchError::Unsupported);
        };
        if id.is_empty() || own(id) {
            return Err(LaunchError::NotFound);
        }
        self.0.activate(id)
    }
}
fn packaged_id(pid: u32) -> Option<String> {
    let mut buffer = [0u16; 256];
    let mut len = buffer.len() as u32;
    // SAFETY: this call owns the process handle and lends a bounded buffer until return.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let result = GetApplicationUserModelId(process, &mut len, Some(PWSTR(buffer.as_mut_ptr())));
        let _ = CloseHandle(process);
        result.ok().ok()?;
    }
    String::from_utf16(buffer.get(..len.checked_sub(1)? as usize)?).ok()
}
fn take(value: ::windows::core::Result<PWSTR>) -> Option<String> {
    let text = value.ok()?;
    // SAFETY: the property and display name APIs return CoTaskMem strings.
    unsafe {
        let result = text.to_string().ok();
        CoTaskMemFree(Some(text.0.cast()));
        result
    }
}
struct Apartment(bool);
impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: balanced on the calling thread only for successful initialization.
            unsafe {
                CoUninitialize();
            }
        }
    }
}
fn visit(mut on_item: impl FnMut(Installed, &IShellItem) -> bool) -> ::windows::core::Result<()> {
    // SAFETY: all interfaces stay on this thread and are dropped before the apartment guard.
    unsafe {
        let _guard = Apartment(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut row = [None];
            items.Next(&mut row, None)?;
            let [Some(item)] = row else { break };
            let Ok(props) = item.cast::<IShellItem2>() else {
                continue;
            };
            let Some(id) = take(props.GetString(&PKEY_AppUserModel_ID))
                .filter(|s| !s.is_empty())
                .or_else(|| take(item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING)))
            else {
                continue;
            };
            let path = take(props.GetString(&PKEY_Link_TargetParsingPath)).unwrap_or_default();
            let program = path
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or_default()
                .to_owned();
            if on_item(Installed { id, program }, &item) {
                break;
            }
        }
        Ok(())
    }
}
impl Applications for System {
    fn entries(&self) -> Vec<Installed> {
        let mut rows = Vec::new();
        if visit(|entry, _| {
            rows.push(entry);
            false
        })
        .is_err()
        {
            rows.clear();
        }
        rows
    }
    fn activate(&self, id: &str) -> Result<(), LaunchError> {
        let mut result = Err(LaunchError::NotFound);
        let _ = visit(|entry, item| {
            if entry.id != id || own(&entry.program) || own(id) {
                return false;
            }
            // SAFETY: only the system's item list is passed, with no file, parameters or command.
            unsafe {
                let Ok(pidl) = SHGetIDListFromObject(item) else {
                    return true;
                };
                let mut request = SHELLEXECUTEINFOW {
                    cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                    fMask: SEE_MASK_IDLIST | SEE_MASK_FLAG_NO_UI,
                    lpIDList: pidl.cast(),
                    nShow: 1,
                    ..Default::default()
                };
                result = ShellExecuteExW(&mut request)
                    .map_err(|_| LaunchError::Failed(std::io::ErrorKind::Other));
                CoTaskMemFree(Some(pidl.cast()));
            }
            true
        });
        result
    }
}
