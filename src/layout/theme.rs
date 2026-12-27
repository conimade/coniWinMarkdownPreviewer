use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    REG_VALUE_TYPE,
};
use windows::core::HSTRING;

/// System color scheme mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
}

impl ThemeMode {
    pub fn is_light(&self) -> bool {
        matches!(self, ThemeMode::Light)
    }
    pub fn is_dark(&self) -> bool {
        matches!(self, ThemeMode::Dark)
    }
}

/// A resolved theme with color tokens and font sizes.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub mode: ThemeMode,
    pub background: u32,
    pub foreground: u32,
    pub code_background: u32,
    pub blockquote_border: u32,
    pub divider: u32,
    pub h1_size: f32,
    pub h2_size: f32,
    pub h3_size: f32,
    pub h4_size: f32,
    pub h5_size: f32,
    pub h6_size: f32,
    pub body_size: f32,
    pub code_size: f32,
    pub heading_sizes: [f32; 6],
}

impl Theme {
    pub fn light() -> Self {
        Self {
            mode: ThemeMode::Light,
            background: 0xFFFFFF,
            foreground: 0x1F2328,
            code_background: 0xF6F8FA,
            blockquote_border: 0xD0D7DE,
            divider: 0xD0D7DE,
            h1_size: 28.0,
            h2_size: 24.0,
            h3_size: 20.0,
            h4_size: 18.0,
            h5_size: 16.0,
            h6_size: 14.0,
            body_size: 15.0,
            code_size: 13.0,
            heading_sizes: [28.0, 24.0, 20.0, 18.0, 16.0, 14.0],
        }
    }

    pub fn dark() -> Self {
        Self {
            mode: ThemeMode::Dark,
            background: 0x0D1117,
            foreground: 0xE6EDF3,
            code_background: 0x161B22,
            blockquote_border: 0x30363D,
            divider: 0x30363D,
            h1_size: 28.0,
            h2_size: 24.0,
            h3_size: 20.0,
            h4_size: 18.0,
            h5_size: 16.0,
            h6_size: 14.0,
            body_size: 15.0,
            code_size: 13.0,
            heading_sizes: [28.0, 24.0, 20.0, 18.0, 16.0, 14.0],
        }
    }

    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Light => Self::light(),
            ThemeMode::Dark => Self::dark(),
        }
    }

    pub fn system() -> Self {
        Self::from_mode(detect_system_theme())
    }
}

/// Read `AppsUseLightTheme` from the registry. Returns true (light) if missing.
pub fn read_apps_use_light_theme() -> bool {
    let subkey = HSTRING::from(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let mut hkey = HKEY::default();
    let opened = unsafe {
        RegOpenKeyExW(HKEY_CURRENT_USER, &subkey, 0, KEY_READ, &mut hkey).is_ok()
    };
    if !opened {
        return true;
    }
    let value_name = HSTRING::from("AppsUseLightTheme");
    let mut data = [0u8; 4];
    let mut len: u32 = 4;
    let mut ty = REG_VALUE_TYPE(0);
    let res = unsafe {
        RegQueryValueExW(
            hkey,
            &value_name,
            None,
            Some(&mut ty as *mut _),
            Some(data.as_mut_ptr()),
            Some(&mut len),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if res.is_err() || ty != REG_DWORD {
        return true;
    }
    let val = u32::from_ne_bytes(data);
    val != 0
}

/// Detect system theme mode from registry.
pub fn detect_system_theme() -> ThemeMode {
    if read_apps_use_light_theme() {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    }
}

// Aliases
pub fn system_theme() -> ThemeMode {
    detect_system_theme()
}
pub fn detect_theme() -> ThemeMode {
    detect_system_theme()
}
pub fn current_theme_mode() -> ThemeMode {
    detect_system_theme()
}
pub fn theme_mode() -> ThemeMode {
    detect_system_theme()
}

pub fn load_theme() -> Theme {
    Theme::system()
}
pub fn current_theme() -> Theme {
    Theme::system()
}
pub fn theme() -> Theme {
    Theme::system()
}
pub fn get_theme() -> Theme {
    Theme::system()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_colors() {
        let t = Theme::light();
        assert_eq!(t.mode, ThemeMode::Light);
        assert_eq!(t.background, 0xFFFFFF);
        assert_eq!(t.foreground, 0x1F2328);
        assert_eq!(t.code_background, 0xF6F8FA);
        assert_eq!(t.body_size, 15.0);
    }

    #[test]
    fn dark_colors() {
        let t = Theme::dark();
        assert_eq!(t.mode, ThemeMode::Dark);
        assert_eq!(t.background, 0x0D1117);
        assert_eq!(t.foreground, 0xE6EDF3);
        assert_eq!(t.code_background, 0x161B22);
    }

    #[test]
    fn from_mode() {
        assert_eq!(Theme::from_mode(ThemeMode::Light), Theme::light());
        assert_eq!(Theme::from_mode(ThemeMode::Dark), Theme::dark());
    }

    #[test]
    fn heading_sizes() {
        let t = Theme::light();
        assert_eq!(t.heading_sizes[0], 28.0);
        assert_eq!(t.heading_sizes[5], 14.0);
        assert_eq!(t.h1_size, 28.0);
        assert_eq!(t.h6_size, 14.0);
    }

    #[test]
    fn detect_returns_valid() {
        let m = detect_system_theme();
        // just ensure no panic and a valid variant
        assert!(m == ThemeMode::Light || m == ThemeMode::Dark);
    }
}