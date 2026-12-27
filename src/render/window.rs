use std::collections::HashMap;
use std::sync::Mutex;

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetStockObject, HBRUSH, WHITE_BRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, MoveWindow, RegisterClassExW, WINDOW_EX_STYLE,
    WNDCLASSEXW, WM_MOUSEWHEEL, WM_SIZE, WM_VSCROLL, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
    WS_VISIBLE, WS_VSCROLL,
};

const PREVIEW_CLASS_NAME: PCWSTR = w!("ConiMarkdownNativePreviewWnd");
static REGISTER_CLASS: std::sync::Once = std::sync::Once::new();

#[derive(Default, Clone, Copy)]
struct WindowState {
    scroll_y: i32,
    total_height: i32,
    viewport_height: i32,
    viewport_width: i32,
}

static STATE: Mutex<Option<HashMap<isize, WindowState>>> = Mutex::new(None);

fn state_map() -> std::sync::MutexGuard<'static, Option<HashMap<isize, WindowState>>> {
    let mut g = STATE.lock().unwrap();
    if g.is_none() {
        *g = Some(HashMap::new());
    }
    g
}

pub struct PreviewWindow {
    hwnd: HWND,
}

impl PreviewWindow {
    pub fn create(parent: HWND, rect: RECT) -> Result<Self> {
        ensure_window_class();

        let hinstance: windows::Win32::Foundation::HINSTANCE =
            unsafe { GetModuleHandleW(None)?.into() };
        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);

        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                PREVIEW_CLASS_NAME,
                w!("ConiMarkdownPreview"),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | WS_VSCROLL,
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

        {
            let mut g = state_map();
            let map = g.as_mut().unwrap();
            map.insert(
                hwnd.0 as isize,
                WindowState {
                    viewport_width: width,
                    viewport_height: height,
                    ..Default::default()
                },
            );
        }

        Ok(Self { hwnd })
    }

    pub fn resize(&self, rect: RECT) {
        let width = (rect.right - rect.left).max(1);
        let height = (rect.bottom - rect.top).max(1);
        unsafe {
            let _ = MoveWindow(self.hwnd, rect.left, rect.top, width, height, true);
        }
        let mut g = state_map();
        if let Some(map) = g.as_mut() {
            if let Some(st) = map.get_mut(&(self.hwnd.0 as isize)) {
                st.viewport_width = width;
                st.viewport_height = height;
                st.scroll_y = st.scroll_y.clamp(0, (st.total_height - st.viewport_height).max(0));
            }
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn set_total_height(&self, total: i32) {
        let mut g = state_map();
        if let Some(map) = g.as_mut() {
            if let Some(st) = map.get_mut(&(self.hwnd.0 as isize)) {
                st.total_height = total.max(0);
                st.scroll_y = st.scroll_y.clamp(0, (st.total_height - st.viewport_height).max(0));
            }
        }
    }

    pub fn scroll_y(&self) -> i32 {
        let g = state_map();
        g.as_ref()
            .and_then(|m| m.get(&(self.hwnd.0 as isize)))
            .map(|s| s.scroll_y)
            .unwrap_or(0)
    }

    pub fn destroy(&mut self) {
        if !self.hwnd.is_invalid() {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            let mut g = state_map();
            if let Some(map) = g.as_mut() {
                map.remove(&(self.hwnd.0 as isize));
            }
            self.hwnd = HWND::default();
        }
    }
}

impl Drop for PreviewWindow {
    fn drop(&mut self) {
        self.destroy();
    }
}

fn ensure_window_class() {
    REGISTER_CLASS.call_once(|| unsafe {
        let hinstance: windows::Win32::Foundation::HINSTANCE =
            GetModuleHandleW(None).unwrap_or_default().into();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(preview_wnd_proc),
            hInstance: hinstance,
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            lpszClassName: PREVIEW_CLASS_NAME,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
    });
}

unsafe extern "system" fn preview_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SIZE => {
            let width = (lparam.0 & 0xFFFF) as i32;
            let height = ((lparam.0 >> 16) & 0xFFFF) as i32;
            let mut g = state_map();
            if let Some(map) = g.as_mut() {
                if let Some(st) = map.get_mut(&(hwnd.0 as isize)) {
                    st.viewport_width = width.max(1);
                    st.viewport_height = height.max(1);
                    st.scroll_y = st.scroll_y.clamp(0, (st.total_height - st.viewport_height).max(0));
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as i32;
            let mut g = state_map();
            if let Some(map) = g.as_mut() {
                if let Some(st) = map.get_mut(&(hwnd.0 as isize)) {
                    let step = if delta > 0 { -48 } else { 48 };
                    let max_scroll = (st.total_height - st.viewport_height).max(0);
                    st.scroll_y = (st.scroll_y + step).clamp(0, max_scroll);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_VSCROLL => {
            let code = (wparam.0 & 0xFFFF) as i32;
            let mut g = state_map();
            if let Some(map) = g.as_mut() {
                if let Some(st) = map.get_mut(&(hwnd.0 as isize)) {
                    let max_scroll = (st.total_height - st.viewport_height).max(0);
                    match code {
                        0 => st.scroll_y = (st.scroll_y - 16).max(0),   // SB_LINEUP
                        1 => st.scroll_y = (st.scroll_y + 16).min(max_scroll), // SB_LINEDOWN
                        2 => st.scroll_y = (st.scroll_y - st.viewport_height).max(0), // SB_PAGEUP
                        3 => st.scroll_y = (st.scroll_y + st.viewport_height).min(max_scroll), // SB_PAGEDOWN
                        5 => {
                            // SB_THUMBTRACK: position in high word
                            let pos = ((wparam.0 >> 16) & 0xFFFF) as i32;
                            st.scroll_y = pos.clamp(0, max_scroll);
                        }
                        _ => {}
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
