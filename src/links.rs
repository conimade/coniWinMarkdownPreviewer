use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::HSTRING;

/// Open an http/https URL in the default browser. Returns true on success.
pub fn open_url(url: &str) -> bool {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return false;
    }
    let op = HSTRING::from("open");
    let file = HSTRING::from(url);
    unsafe {
        let res = ShellExecuteW(None, &op, &file, None, None, SW_SHOWNORMAL);
        (res.0 as isize) > 32
    }
}
