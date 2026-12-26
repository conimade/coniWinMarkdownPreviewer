use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Once;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2Controller,
    ICoreWebView2EnvironmentOptions,
};
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler,
};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetStockObject, HBRUSH, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{FOLDERID_LocalAppDataLow, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, MoveWindow, RegisterClassExW,
    WINDOW_EX_STYLE, WNDCLASSEXW, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_VISIBLE,
};

static REGISTER_CLASS: Once = Once::new();
const HOST_CLASS_NAME: PCWSTR = w!("ConiMarkdownPreviewHostWnd");

pub struct PreviewWebView {
    host_hwnd: HWND,
    controller: Rc<RefCell<Option<ICoreWebView2Controller>>>,
}

impl PreviewWebView {
    pub fn create(parent: HWND, rect: RECT, html: String) -> windows::core::Result<Self> {
        ensure_window_class();

        let hinstance: HINSTANCE = unsafe { GetModuleHandleW(None)?.into() };
        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);

        let host_hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                HOST_CLASS_NAME,
                w!("ConiMarkdownPreviewHost"),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                rect.left,
                rect.top,
                width,
                height,
                parent,
                None,
                hinstance,
                None,
            )?
        };

        let controller_slot: Rc<RefCell<Option<ICoreWebView2Controller>>> =
            Rc::new(RefCell::new(None));
        let controller_slot_clone = controller_slot.clone();

        let user_data_dir = get_low_integrity_user_data_dir();
        let _ = std::fs::create_dir_all(&user_data_dir);
        let user_data_hstring = HSTRING::from(user_data_dir.to_string_lossy().as_ref());

        // Pass --no-sandbox / --disable-gpu-sandbox for Low-Integrity prevhost.exe host
        let env_options_impl = CoreWebView2EnvironmentOptions::default();
        unsafe {
            env_options_impl.set_additional_browser_arguments(
                "--no-sandbox --disable-gpu-sandbox --disable-features=RendererCodeIntegrity"
                    .to_string(),
            );
        }
        let env_options: ICoreWebView2EnvironmentOptions = env_options_impl.into();

        let env_handler = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(
            move |result, env| {
                result?;
                let Some(env) = env else {
                    return Ok(());
                };

                let slot_for_ctrl = controller_slot_clone.clone();
                let html_for_nav = html.clone();

                let ctrl_handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(
                    move |ctrl_res, ctrl| {
                        ctrl_res?;
                        let Some(ctrl) = ctrl else {
                            return Ok(());
                        };

                        let mut client_rect = RECT::default();
                        unsafe {
                            let _ = GetClientRect(host_hwnd, &mut client_rect);
                            let _ = ctrl.SetBounds(client_rect);
                            let _ = ctrl.SetIsVisible(true);
                        }

                        if let Ok(webview) = unsafe { ctrl.CoreWebView2() } {
                            if let Ok(settings) = unsafe { webview.Settings() } {
                                unsafe {
                                    let _ = settings.SetAreDevToolsEnabled(false);
                                    let _ = settings.SetIsScriptEnabled(false);
                                    let _ = settings.SetAreDefaultContextMenusEnabled(true);
                                }
                            }
                            let html_hstring = HSTRING::from(html_for_nav.as_str());
                            unsafe {
                                let _ = webview.NavigateToString(&html_hstring);
                            }
                        }

                        *slot_for_ctrl.borrow_mut() = Some(ctrl);
                        Ok(())
                    },
                ));

                unsafe {
                    env.CreateCoreWebView2Controller(host_hwnd, &ctrl_handler)?;
                }
                Ok(())
            },
        ));

        unsafe {
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &user_data_hstring,
                Some(&env_options),
                &env_handler,
            )?;
        }

        Ok(Self {
            host_hwnd,
            controller: controller_slot,
        })
    }

    pub fn resize(&self, rect: RECT) {
        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);

        unsafe {
            let _ = MoveWindow(self.host_hwnd, rect.left, rect.top, width, height, true);
        }

        if let Some(ctrl) = self.controller.borrow().as_ref() {
            let bounds = RECT {
                left: 0,
                top: 0,
                right: width,
                bottom: height,
            };
            unsafe {
                let _ = ctrl.SetBounds(bounds);
            }
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.host_hwnd
    }

    pub fn destroy(&mut self) {
        if let Some(ctrl) = self.controller.borrow_mut().take() {
            unsafe {
                let _ = ctrl.Close();
            }
        }
        if !self.host_hwnd.is_invalid() {
            unsafe {
                let _ = DestroyWindow(self.host_hwnd);
            }
            self.host_hwnd = HWND::default();
        }
    }
}

impl Drop for PreviewWebView {
    fn drop(&mut self) {
        self.destroy();
    }
}

fn get_low_integrity_user_data_dir() -> PathBuf {
    if let Ok(pwstr) = unsafe { SHGetKnownFolderPath(&FOLDERID_LocalAppDataLow, KF_FLAG_DEFAULT, None) } {
        if let Ok(path_str) = unsafe { pwstr.to_string() } {
            unsafe {
                windows::Win32::System::Com::CoTaskMemFree(Some(pwstr.as_ptr() as *const _));
            }
            let mut p = PathBuf::from(path_str);
            p.push("coniWinMarkdownPreviewer");
            return p;
        }
    }

    let mut base = std::env::temp_dir();
    base.push("Low");
    base.push("coniWinMarkdownPreviewer");
    base
}

fn ensure_window_class() {
    REGISTER_CLASS.call_once(|| unsafe {
        let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(host_wnd_proc),
            hInstance: hinstance,
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            lpszClassName: HOST_CLASS_NAME,
            ..Default::default()
        };
        RegisterClassExW(&wc);
    });
}

unsafe extern "system" fn host_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}
