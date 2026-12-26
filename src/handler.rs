use std::cell::RefCell;

use windows::core::{implement, Result};
use windows::Win32::Foundation::{BOOL, E_FAIL, E_INVALIDARG, E_POINTER, HWND, RECT};
use windows::Win32::System::Com::IStream;
use windows::Win32::System::Ole::{IOleWindow, IOleWindow_Impl};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Shell::PropertiesSystem::{
    IInitializeWithStream, IInitializeWithStream_Impl,
};
use windows::Win32::UI::Shell::{IPreviewHandler, IPreviewHandler_Impl};
use windows::Win32::UI::WindowsAndMessaging::MSG;

use crate::markdown::render_markdown_to_html;
use crate::webview::PreviewWebView;

const MAX_MARKDOWN_BYTES: usize = 5 * 1024 * 1024; // 5 MiB limit

#[derive(Default)]
struct HandlerState {
    markdown_source: Option<String>,
    parent_hwnd: Option<HWND>,
    bounds: RECT,
    webview: Option<PreviewWebView>,
}

#[implement(
    IPreviewHandler,
    IInitializeWithStream,
    IOleWindow
)]
#[derive(Default)]
pub struct MarkdownPreviewHandler {
    state: RefCell<HandlerState>,
}

impl MarkdownPreviewHandler {
    pub fn new() -> Self {
        Self::default()
    }
}

impl IInitializeWithStream_Impl for MarkdownPreviewHandler_Impl {
    fn Initialize(&self, pstream: Option<&IStream>, _grfmode: u32) -> Result<()> {
        let Some(stream) = pstream else {
            return Err(E_INVALIDARG.into());
        };

        let mut buffer = Vec::new();
        let mut chunk = [0u8; 8192];

        loop {
            let mut bytes_read = 0u32;
            let hr = unsafe {
                stream.Read(
                    chunk.as_mut_ptr() as *mut _,
                    chunk.len() as u32,
                    Some(&mut bytes_read),
                )
            };
            hr.ok()?;

            if bytes_read == 0 {
                break;
            }

            let remaining = MAX_MARKDOWN_BYTES.saturating_sub(buffer.len());
            let to_take = (bytes_read as usize).min(remaining);
            buffer.extend_from_slice(&chunk[..to_take]);

            if buffer.len() >= MAX_MARKDOWN_BYTES {
                buffer.extend_from_slice(b"\n\n---\n\n*[Preview truncated at 5 MB]*");
                break;
            }
        }

        // Strip UTF-8 BOM if present
        let slice = if buffer.starts_with(&[0xEF, 0xBB, 0xBF]) {
            &buffer[3..]
        } else {
            &buffer[..]
        };

        let text = String::from_utf8_lossy(slice).into_owned();
        self.state.borrow_mut().markdown_source = Some(text);
        Ok(())
    }
}

impl IPreviewHandler_Impl for MarkdownPreviewHandler_Impl {
    fn SetWindow(&self, hwnd: HWND, prc: *const RECT) -> Result<()> {
        if prc.is_null() {
            return Err(E_POINTER.into());
        }
        let rect = unsafe { *prc };
        let mut state = self.state.borrow_mut();
        state.parent_hwnd = Some(hwnd);
        state.bounds = rect;

        if let Some(webview) = state.webview.as_ref() {
            webview.resize(rect);
        }
        Ok(())
    }

    fn SetRect(&self, prc: *const RECT) -> Result<()> {
        if prc.is_null() {
            return Err(E_POINTER.into());
        }
        let rect = unsafe { *prc };
        let mut state = self.state.borrow_mut();
        state.bounds = rect;

        if let Some(webview) = state.webview.as_ref() {
            webview.resize(rect);
        }
        Ok(())
    }

    fn DoPreview(&self) -> Result<()> {
        let mut state = self.state.borrow_mut();

        if let Some(mut old_view) = state.webview.take() {
            old_view.destroy();
        }

        let Some(parent_hwnd) = state.parent_hwnd else {
            return Err(E_FAIL.into());
        };
        let Some(md) = state.markdown_source.as_ref() else {
            return Err(E_FAIL.into());
        };

        let html = render_markdown_to_html(md);
        let view = PreviewWebView::create(parent_hwnd, state.bounds, html)?;
        state.webview = Some(view);
        Ok(())
    }

    fn Unload(&self) -> Result<()> {
        let mut state = self.state.borrow_mut();
        if let Some(mut view) = state.webview.take() {
            view.destroy();
        }
        state.markdown_source = None;
        Ok(())
    }

    fn SetFocus(&self) -> Result<()> {
        let state = self.state.borrow();
        if let Some(view) = state.webview.as_ref() {
            unsafe {
                let _ = SetFocus(view.hwnd());
            }
        }
        Ok(())
    }

    fn QueryFocus(&self) -> Result<HWND> {
        let state = self.state.borrow();
        if let Some(view) = state.webview.as_ref() {
            Ok(view.hwnd())
        } else {
            Ok(HWND::default())
        }
    }

    fn TranslateAccelerator(&self, _pmsg: *const MSG) -> Result<()> {
        Err(E_FAIL.into())
    }
}

impl IOleWindow_Impl for MarkdownPreviewHandler_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        let state = self.state.borrow();
        if let Some(view) = state.webview.as_ref() {
            Ok(view.hwnd())
        } else {
            state.parent_hwnd.ok_or_else(|| E_FAIL.into())
        }
    }

    fn ContextSensitiveHelp(&self, _fentermode: BOOL) -> Result<()> {
        Ok(())
    }
}
