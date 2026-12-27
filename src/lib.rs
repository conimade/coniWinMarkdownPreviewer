mod clipboard;
mod handler;
mod links;
mod layout;
mod markdown;
mod render;

pub use clipboard::*;
pub use layout::engine::*;
pub use links::*;
pub use layout::theme::*;
pub use markdown::parser::*;

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::core::{implement, w, GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR};
use windows::Win32::Foundation::{
    BOOL, CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_POINTER, HINSTANCE, MAX_PATH,
    S_FALSE, S_OK,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW,
    HKEY, HKEY_CLASSES_ROOT, HKEY_LOCAL_MACHINE, KEY_SET_VALUE, KEY_WRITE, REG_OPTION_NON_VOLATILE,
    REG_SZ,
};
use windows::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

use crate::handler::MarkdownPreviewHandler;

/// Unique CLSID for coniWinMarkdownPreviewer: {8A7E9C41-3F2B-4D19-9E6A-7B2C5D8F1042}
pub const CLSID_CONI_MARKDOWN_PREVIEW: GUID =
    GUID::from_u128(0x8a7e9c41_3f2b_4d19_9e6a_7b2c5d8f1042);

const CLSID_STR: &str = "{8A7E9C41-3F2B-4D19-9E6A-7B2C5D8F1042}";
/// Standard 64-bit prevhost.exe AppID
const PREVHOST_APPID: &str = "{6d2b5079-2f0b-48dd-ab7f-97cec514d30b}";
/// Fixed ShellEx GUID for IPreviewHandler
const IPREVIEWHANDLER_SHELLEX_GUID: &str = "{8895b1c6-b41f-4c1c-a562-0d564250836f}";
const HANDLER_DESCRIPTION: &str = "coniWinMarkdownPreviewer";

static mut MODULE_INSTANCE: HINSTANCE = HINSTANCE(std::ptr::null_mut());
static LOCK_COUNT: AtomicU32 = AtomicU32::new(0);

#[implement(IClassFactory)]
struct MarkdownPreviewClassFactory;

impl IClassFactory_Impl for MarkdownPreviewClassFactory_Impl {
    fn CreateInstance(
        &self,
        punkouter: Option<&IUnknown>,
        riid: *const GUID,
        ppvobject: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        if ppvobject.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe {
            *ppvobject = std::ptr::null_mut();
        }
        if punkouter.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }

        let handler: IUnknown = MarkdownPreviewHandler::new().into();
        unsafe { handler.query(riid, ppvobject).ok() }
    }

    fn LockServer(&self, flock: BOOL) -> windows::core::Result<()> {
        if flock.as_bool() {
            LOCK_COUNT.fetch_add(1, Ordering::SeqCst);
        } else {
            LOCK_COUNT.fetch_sub(1, Ordering::SeqCst);
        }
        Ok(())
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllMain(
    hinst_dll: HINSTANCE,
    fdw_reason: u32,
    _lpv_reserved: *mut c_void,
) -> BOOL {
    if fdw_reason == DLL_PROCESS_ATTACH {
        MODULE_INSTANCE = hinst_dll;
    }
    BOOL(1)
}

#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(
    rclsid: *const GUID,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if rclsid.is_null() || riid.is_null() || ppv.is_null() {
        return E_POINTER;
    }
    *ppv = std::ptr::null_mut();

    if *rclsid != CLSID_CONI_MARKDOWN_PREVIEW {
        return CLASS_E_CLASSNOTAVAILABLE;
    }

    let factory: IClassFactory = MarkdownPreviewClassFactory.into();
    factory.query(riid, ppv)
}

#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LOCK_COUNT.load(Ordering::SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllRegisterServer() -> HRESULT {
    match register_server() {
        Ok(()) => S_OK,
        Err(_) => E_FAIL,
    }
}

#[no_mangle]
pub unsafe extern "system" fn DllUnregisterServer() -> HRESULT {
    match unregister_server() {
        Ok(()) => S_OK,
        Err(_) => E_FAIL,
    }
}

fn get_dll_path() -> windows::core::Result<String> {
    let mut buf = [0u16; MAX_PATH as usize];
    let len = unsafe { GetModuleFileNameW(MODULE_INSTANCE, &mut buf) } as usize;
    if len == 0 {
        return Err(E_FAIL.into());
    }
    Ok(String::from_utf16_lossy(&buf[..len]))
}

fn set_reg_sz(root: HKEY, subkey: &str, value_name: Option<&str>, data: &str) -> windows::core::Result<()> {
    let subkey_h = HSTRING::from(subkey);
    let mut hkey = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            root,
            &subkey_h,
            0,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .ok()?;
    }

    let name_h = value_name.map(HSTRING::from);
    let name_pcwstr = name_h
        .as_ref()
        .map(|h| PCWSTR(h.as_ptr()))
        .unwrap_or(PCWSTR::null());

    let mut data_utf16: Vec<u16> = data.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = (data_utf16.len() * 2) as u32;

    let res = unsafe {
        RegSetValueExW(
            hkey,
            name_pcwstr,
            0,
            REG_SZ,
            Some(std::slice::from_raw_parts(
                data_utf16.as_mut_ptr() as *const u8,
                byte_len as usize,
            )),
        )
        .ok()
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    res
}

fn register_server() -> windows::core::Result<()> {
    let dll_path = get_dll_path()?;

    // 1. Register CLSID & prevhost.exe AppID
    let clsid_key = format!(r"CLSID\{CLSID_STR}");
    set_reg_sz(HKEY_CLASSES_ROOT, &clsid_key, None, HANDLER_DESCRIPTION)?;
    set_reg_sz(HKEY_CLASSES_ROOT, &clsid_key, Some("AppID"), PREVHOST_APPID)?;

    // 2. Register InprocServer32
    let inproc_key = format!(r"CLSID\{CLSID_STR}\InprocServer32");
    set_reg_sz(HKEY_CLASSES_ROOT, &inproc_key, None, &dll_path)?;
    set_reg_sz(HKEY_CLASSES_ROOT, &inproc_key, Some("ThreadingModel"), "Apartment")?;

    // 3. Register in PreviewHandlers list
    set_reg_sz(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\PreviewHandlers",
        Some(CLSID_STR),
        HANDLER_DESCRIPTION,
    )?;

    // 4. Associate .md and .markdown extensions
    for ext in [".md", ".markdown"] {
        let shellex_key = format!(r"{ext}\ShellEx\{IPREVIEWHANDLER_SHELLEX_GUID}");
        set_reg_sz(HKEY_CLASSES_ROOT, &shellex_key, None, CLSID_STR)?;
    }

    Ok(())
}

fn unregister_server() -> windows::core::Result<()> {
    let clsid_key = HSTRING::from(format!(r"CLSID\{CLSID_STR}"));
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CLASSES_ROOT, &clsid_key);
    }

    let mut hkey = HKEY::default();
    if unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\PreviewHandlers"),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_ok()
    } {
        let val_name = HSTRING::from(CLSID_STR);
        unsafe {
            let _ = RegDeleteValueW(hkey, &val_name);
            let _ = RegCloseKey(hkey);
        }
    }

    for ext in [".md", ".markdown"] {
        let shellex_key = HSTRING::from(format!(r"{ext}\ShellEx\{IPREVIEWHANDLER_SHELLEX_GUID}"));
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CLASSES_ROOT, &shellex_key);
        }
    }

    Ok(())
}
