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
type Activate<'a> = Box<dyn Fn(&str) -> Result<(), LaunchError> + 'a>;

pub struct Catalog<'a> {
    entries: Vec<Installed>,
    activate: Activate<'a>,
}

pub trait Applications {
    fn catalog(&self) -> Catalog<'_> {
        Catalog {
            entries: self.entries(),
            activate: Box::new(|id| self.activate(id)),
        }
    }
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
    fn batch(&self) -> Option<Box<dyn Launcher + '_>> {
        Some(Box::new(self.0.catalog()))
    }
    fn resolve(&self, app: &AppKey) -> Resolution {
        resolve(&self.0.entries(), app)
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

impl Launcher for Catalog<'_> {
    fn resolve(&self, app: &AppKey) -> Resolution {
        resolve(&self.entries, app)
    }
    fn launch(&self, handle: &LaunchHandle) -> Result<(), LaunchError> {
        let LaunchHandle::Activate(id) = handle else {
            return Err(LaunchError::Unsupported);
        };
        if id.is_empty() || own(id) {
            return Err(LaunchError::NotFound);
        }
        (self.activate)(id)
    }
}

fn resolve(entries: &[Installed], app: &AppKey) -> Resolution {
    if app.field != IdentityField::AppUserModelId || app.value.trim().is_empty() || own(&app.value)
    {
        return Resolution::NotFound;
    }
    let mut ids = entries
        .iter()
        .filter(|e| {
            !e.id.is_empty()
                && !own(&e.id)
                && !own(&e.program)
                && (e.id.eq_ignore_ascii_case(&app.value)
                    || e.program.eq_ignore_ascii_case(&app.value))
        })
        .map(|e| &e.id);
    let Some(id) = ids.next() else {
        return Resolution::NotFound;
    };
    if ids.any(|other| other != id) {
        return Resolution::NotFound;
    }
    Resolution::Launchable(LaunchHandle::Activate(id.clone()))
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
struct ItemId(*mut ::windows::Win32::UI::Shell::Common::ITEMIDLIST);
impl Drop for ItemId {
    fn drop(&mut self) {
        // SAFETY: this snapshot owns the allocation from SHGetIDListFromObject.
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}

impl Applications for System {
    fn catalog(&self) -> Catalog<'_> {
        let mut entries = Vec::new();
        let mut targets = std::collections::HashMap::new();
        if visit(|entry, item| {
            if !own(&entry.program) && !own(&entry.id) {
                // SAFETY: item is live in the enumeration apartment. Only its owned ID leaves.
                if let Ok(pidl) = unsafe { SHGetIDListFromObject(item) } {
                    targets.entry(entry.id.clone()).or_insert(ItemId(pidl));
                }
            }
            entries.push(entry);
            false
        })
        .is_err()
        {
            entries.clear();
            targets.clear();
        }
        Catalog {
            entries,
            activate: Box::new(move |id| {
                let pidl = targets.get(id).ok_or(LaunchError::NotFound)?;
                // SAFETY: the snapshot keeps the enumerated ID alive through the shell request.
                unsafe {
                    let _guard = Apartment(CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok());
                    let mut request = SHELLEXECUTEINFOW {
                        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
                        fMask: SEE_MASK_IDLIST | SEE_MASK_FLAG_NO_UI,
                        lpIDList: pidl.0.cast(),
                        nShow: 1,
                        ..Default::default()
                    };
                    ShellExecuteExW(&mut request)
                        .map_err(|_| LaunchError::Failed(std::io::ErrorKind::Other))
                }
            }),
        }
    }

    fn entries(&self) -> Vec<Installed> {
        self.catalog().entries
    }
    fn activate(&self, id: &str) -> Result<(), LaunchError> {
        (self.catalog().activate)(id)
    }
}
