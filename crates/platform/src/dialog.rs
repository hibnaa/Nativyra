//! System dialogs. They block their thread, so call them away from the event
//! loop. The owner takes no input meanwhile but keeps repainting.
#![allow(unsafe_code)]
use crate::{Answer, Buttons, FileDialog, Level, MessageBox, Pick, ServiceError};
use std::{
    ffi::{OsStr, OsString, c_void},
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::PathBuf,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_CANCELLED, HWND},
        System::Com::{
            CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize,
        },
        UI::{
            Shell::{
                Common::COMDLG_FILTERSPEC, FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM,
                FOS_NOCHANGEDIR, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog,
                SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
            },
            WindowsAndMessaging::{
                IDCANCEL, IDNO, IDOK, IDRETRY, IDYES, MB_ICONERROR, MB_ICONINFORMATION,
                MB_ICONWARNING, MB_OK, MB_OKCANCEL, MB_RETRYCANCEL, MB_SETFOREGROUND, MB_YESNO,
                MB_YESNOCANCEL, MessageBoxW,
            },
        },
    },
    core::{GUID, HRESULT, PCWSTR, PWSTR},
};

pub const DIALOGS: bool = true;
type Result<T> = std::result::Result<T, ServiceError>;

pub(crate) fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    // A zero would hide the rest of the text.
    let units = text.as_ref().encode_wide().filter(|&u| u != 0);
    units.chain([0]).collect()
}

/// Ask the user. Blocks until the message is answered.
pub fn message(owner: Option<isize>, message: &MessageBox) -> Result<Answer> {
    let (title, text) = (wide(&message.title), wide(&message.text));
    let buttons = match message.buttons {
        Buttons::Ok => MB_OK,
        Buttons::OkCancel => MB_OKCANCEL,
        Buttons::YesNo => MB_YESNO,
        Buttons::YesNoCancel => MB_YESNOCANCEL,
        Buttons::RetryCancel => MB_RETRYCANCEL,
    };
    let icon = match message.level {
        Level::Info => MB_ICONINFORMATION,
        Level::Warning => MB_ICONWARNING,
        Level::Error => MB_ICONERROR,
    };
    // SAFETY: both strings end with zero and outlive the call. A stale owner
    // makes the call fail.
    let answer = unsafe {
        MessageBoxW(
            owner.unwrap_or(0) as HWND,
            text.as_ptr(),
            title.as_ptr(),
            buttons | icon | MB_SETFOREGROUND,
        )
    };
    match answer {
        IDOK => Ok(Answer::Ok),
        IDCANCEL => Ok(Answer::Cancel),
        IDYES => Ok(Answer::Yes),
        IDNO => Ok(Answer::No),
        IDRETRY => Ok(Answer::Retry),
        _ => Err(ServiceError::Failed(
            std::io::Error::last_os_error().to_string(),
        )),
    }
}

// windows-sys has no COM interfaces. These tables name the methods used here
// and keep the others as untyped slots in the order of shobjidl_core.h.
#[repr(C)]
pub(crate) struct Unknown {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
}
#[repr(C)]
struct FileDialogTable {
    unknown: Unknown,
    show: unsafe extern "system" fn(*mut c_void, HWND) -> HRESULT,
    set_file_types:
        unsafe extern "system" fn(*mut c_void, u32, *const COMDLG_FILTERSPEC) -> HRESULT,
    set_file_type_index: usize,
    get_file_type_index: usize,
    advise: usize,
    unadvise: usize,
    set_options: unsafe extern "system" fn(*mut c_void, u32) -> HRESULT,
    get_options: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    set_default_folder: usize,
    set_folder: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
    get_folder: usize,
    get_current_selection: usize,
    set_file_name: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT,
    get_file_name: usize,
    set_title: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT,
    set_ok_button_label: usize,
    set_file_name_label: usize,
    get_result: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    add_place: usize,
    set_default_extension: unsafe extern "system" fn(*mut c_void, PCWSTR) -> HRESULT,
    close: usize,
    set_client_guid: usize,
    clear_client_data: usize,
    set_filter: usize,
}
#[repr(C)]
struct FileOpenDialogTable {
    dialog: FileDialogTable,
    get_results: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    get_selected_items: usize,
}
#[repr(C)]
struct ShellItemTable {
    unknown: Unknown,
    bind_to_handler: usize,
    get_parent: usize,
    get_display_name: unsafe extern "system" fn(*mut c_void, i32, *mut PWSTR) -> HRESULT,
    get_attributes: usize,
    compare: usize,
}
#[repr(C)]
struct ShellItemArrayTable {
    unknown: Unknown,
    bind_to_handler: usize,
    get_property_store: usize,
    get_property_description_list: usize,
    get_attributes: usize,
    get_count: unsafe extern "system" fn(*mut c_void, *mut u32) -> HRESULT,
    get_item_at: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT,
    enum_items: usize,
}
const IID_FILE_OPEN_DIALOG: GUID = GUID::from_u128(0xd57c7288_d4ad_4768_be02_9d969532d960);
const IID_FILE_SAVE_DIALOG: GUID = GUID::from_u128(0x84bccd23_5fde_4cdb_aea4_af64b83d78ab);
const IID_SHELL_ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);

/// An owned interface pointer whose table is T.
pub(crate) struct Com<T> {
    pub(crate) pointer: *mut c_void,
    table: std::marker::PhantomData<*const T>,
}
impl<T> Com<T> {
    /// Take the reference that `create` stores.
    ///
    /// # Safety
    /// `create` must store an owned interface with the table T on success.
    pub(crate) unsafe fn create(create: impl FnOnce(*mut *mut c_void) -> HRESULT) -> Result<Self> {
        let mut pointer = null_mut();
        check(create(&mut pointer))?;
        if pointer.is_null() {
            return Err(ServiceError::Failed("no interface returned".into()));
        }
        Ok(Self {
            pointer,
            table: std::marker::PhantomData,
        })
    }
    pub(crate) fn table(&self) -> &T {
        // SAFETY: a live COM object starts with a pointer to its table, which
        // `create` promised to be T.
        unsafe { &**self.pointer.cast::<*const T>() }
    }
}
impl<T> Drop for Com<T> {
    fn drop(&mut self) {
        // SAFETY: every table starts with IUnknown, and this reference is
        // released once.
        unsafe {
            let table = *self.pointer.cast::<*const Unknown>();
            ((*table).release)(self.pointer);
        }
    }
}
fn check(result: HRESULT) -> Result<()> {
    if result >= 0 {
        return Ok(());
    }
    Err(ServiceError::Failed(
        std::io::Error::from_raw_os_error(result).to_string(),
    ))
}
fn path(item: &Com<ShellItemTable>) -> Result<PathBuf> {
    let mut name: PWSTR = null_mut();
    // SAFETY: the method stores a zero-terminated string that the caller
    // frees. It is copied before that.
    unsafe {
        check((item.table().get_display_name)(
            item.pointer,
            SIGDN_FILESYSPATH,
            &mut name,
        ))?;
        let length = (0..).take_while(|&i| *name.add(i) != 0).count();
        let path = OsString::from_wide(std::slice::from_raw_parts(name, length));
        CoTaskMemFree(name.cast());
        Ok(path.into())
    }
}

pub(crate) struct Apartment;
impl Apartment {
    pub(crate) fn enter() -> Result<Self> {
        let flags = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
        // SAFETY: paired with CoUninitialize in Drop, on the same thread.
        check(unsafe { CoInitializeEx(null(), flags as u32) })?;
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: closes the successful CoInitializeEx of `enter`.
        unsafe { CoUninitialize() }
    }
}

fn specs(filters: &[(String, Vec<String>)]) -> Vec<(Vec<u16>, Vec<u16>)> {
    let pattern = |extensions: &[String]| {
        if extensions.is_empty() {
            return "*.*".to_owned();
        }
        let patterns: Vec<_> = extensions.iter().map(|e| format!("*.{e}")).collect();
        patterns.join(";")
    };
    filters
        .iter()
        .map(|(label, extensions)| (wide(label), wide(pattern(extensions))))
        .collect()
}

/// Let the user choose. Blocks until the dialog closes. Cancelling returns no
/// paths.
pub fn pick(owner: Option<isize>, options: &FileDialog) -> Result<Vec<PathBuf>> {
    let _apartment = Apartment::enter()?;
    #[cfg(feature = "simulate")]
    let _original = crate::simulate::original_dialog();
    let owner = owner.unwrap_or(0) as HWND;
    let save = options.pick == Pick::Save;
    let (class, id) = if save {
        (&FileSaveDialog, &IID_FILE_SAVE_DIALOG)
    } else {
        (&FileOpenDialog, &IID_FILE_OPEN_DIALOG)
    };
    // SAFETY: both requested interfaces start with IFileDialog. The larger
    // open table is only used without `save`.
    let dialog = unsafe {
        Com::<FileDialogTable>::create(|out| {
            CoCreateInstance(class, null_mut(), CLSCTX_INPROC_SERVER, id, out)
        })?
    };
    let table = dialog.table();
    let this = dialog.pointer;
    let extra = match options.pick {
        Pick::Open | Pick::Save => 0,
        Pick::OpenMany => FOS_ALLOWMULTISELECT,
        Pick::Folder => FOS_PICKFOLDERS,
    };
    // SAFETY: the methods belong to `this`. Strings and arrays passed to them
    // outlive each call, and the dialog copies them.
    unsafe {
        let mut flags = 0;
        check((table.get_options)(this, &mut flags))?;
        let flags = flags | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | extra;
        check((table.set_options)(this, flags))?;
        if !options.title.is_empty() {
            check((table.set_title)(this, wide(&options.title).as_ptr()))?;
        }
        if !options.name.is_empty() {
            check((table.set_file_name)(this, wide(&options.name).as_ptr()))?;
        }
        if !options.filters.is_empty() && options.pick != Pick::Folder {
            let text = specs(&options.filters);
            let specs: Vec<_> = text
                .iter()
                .map(|(name, spec)| COMDLG_FILTERSPEC {
                    pszName: name.as_ptr(),
                    pszSpec: spec.as_ptr(),
                })
                .collect();
            check((table.set_file_types)(
                this,
                specs.len() as u32,
                specs.as_ptr(),
            ))?;
            if let Some(extension) = options.filters.iter().find_map(|(_, e)| e.first()) {
                check((table.set_default_extension)(
                    this,
                    wide(extension).as_ptr(),
                ))?;
            }
        }
        if let Some(folder) = &options.folder {
            let folder = wide(folder);
            // A missing folder is no reason to refuse the dialog.
            if let Ok(item) = Com::<ShellItemTable>::create(|out| {
                SHCreateItemFromParsingName(folder.as_ptr(), null_mut(), &IID_SHELL_ITEM, out)
            }) {
                check((table.set_folder)(this, item.pointer))?;
            }
        }
        let shown = (table.show)(this, owner);
        // HRESULT_FROM_WIN32(ERROR_CANCELLED)
        if shown as u32 == 0x8007_0000 | ERROR_CANCELLED {
            return Ok(Vec::new());
        }
        check(shown)?;
        if save {
            let item = Com::<ShellItemTable>::create(|out| (table.get_result)(this, out))?;
            return Ok(vec![path(&item)?]);
        }
        let table = &*(&raw const *table).cast::<FileOpenDialogTable>();
        let items = Com::<ShellItemArrayTable>::create(|out| (table.get_results)(this, out))?;
        let mut count = 0;
        check((items.table().get_count)(items.pointer, &mut count))?;
        (0..count)
            .map(|i| {
                let get = items.table().get_item_at;
                path(&Com::create(|out| get(items.pointer, i, out))?)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filters_become_patterns() {
        let text = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
        let filters = [
            ("Text".to_owned(), vec!["txt".to_owned(), "md".to_owned()]),
            ("All".to_owned(), vec![]),
        ];
        let specs = specs(&filters);
        assert_eq!(specs[0], (text("Text"), text("*.txt;*.md")));
        assert_eq!(specs[1].1, text("*.*"));
        assert_eq!(wide("a\0b"), text("ab"));
    }
    #[test]
    fn a_stale_owner_is_an_error() {
        let result = message(Some(0x7fff_fff0), &MessageBox::default());
        assert!(matches!(result, Err(ServiceError::Failed(_))));
    }
}
