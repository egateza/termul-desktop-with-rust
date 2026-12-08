//! Menemukan window aplikasi yang sudah berjalan, lewat nama yang ditempelkan ke window itu.

#[derive(Debug, thiserror::Error)]
#[error("Window gagal ditandai")]
pub struct MarkError;

/// `window` adalah HWND milik proses ini.
#[cfg(windows)]
pub fn mark(window: isize, name: &str) -> Result<(), MarkError> {
    windows_impl::mark(window, name)
}

/// Membawa window bertanda `name` ke depan. `false` kalau window itu belum ada atau belum tampil.
#[cfg(windows)]
pub fn activate(name: &str) -> bool {
    windows_impl::activate(name)
}

#[cfg(not(windows))]
pub fn mark(_window: isize, _name: &str) -> Result<(), MarkError> {
    Ok(())
}

/// Belum ada padanannya di OS ini. `true` supaya pemanggil tidak menunggu.
#[cfg(not(windows))]
pub fn activate(_name: &str) -> bool {
    true
}

#[cfg(windows)]
mod windows_impl {
    use std::ffi::c_void;

    use windows::Win32::Foundation::{HANDLE, HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetPropW, IsIconic, IsWindowVisible, SW_RESTORE, SetForegroundWindow,
        SetPropW, ShowWindow,
    };
    use windows::core::{BOOL, HSTRING};

    use super::MarkError;

    pub fn mark(window: isize, name: &str) -> Result<(), MarkError> {
        // Nilainya hanya penanda; Windows tidak menganggapnya handle sungguhan.
        let value = HANDLE(std::ptr::without_provenance_mut(1));
        // SAFETY: nama hidup selama panggilan. Window yang tidak valid menghasilkan error.
        unsafe {
            SetPropW(
                HWND(window as *mut c_void),
                &HSTRING::from(name),
                Some(value),
            )
        }
        .map_err(|_| MarkError)
    }

    struct Search {
        name: HSTRING,
        found: Option<HWND>,
    }

    pub fn find(name: &str) -> Option<HWND> {
        let mut search = Search {
            name: HSTRING::from(name),
            found: None,
        };
        // SAFETY: search hidup selama EnumWindows, yang memanggil visit di thread ini. Errornya juga berarti pencarian
        // dihentikan karena sudah ketemu.
        let _ = unsafe { EnumWindows(Some(visit), LPARAM(&raw mut search as isize)) };
        search.found
    }

    unsafe extern "system" fn visit(window: HWND, search: LPARAM) -> BOOL {
        // SAFETY: lparam adalah pointer Search dari find, dan tidak ada referensi lain selama enumerasi.
        let search = unsafe { &mut *(search.0 as *mut Search) };
        // SAFETY: nama hidup selama panggilan.
        if unsafe { GetPropW(window, &search.name) }.is_invalid() {
            return BOOL(1);
        }
        search.found = Some(window);
        BOOL(0)
    }

    pub fn activate(name: &str) -> bool {
        let Some(window) = find(name) else {
            return false;
        };
        // SAFETY: window milik proses lain yang bisa ditutup kapan saja; semua panggilan ini aman untuk handle basi.
        unsafe {
            if !IsWindowVisible(window).as_bool() {
                return false;
            }
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
        }
        true
    }
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_POPUP,
    };
    use windows::core::w;

    use super::*;

    #[test]
    fn hanya_window_dengan_nama_yang_sama_yang_ditemukan() {
        let name = format!("TermUL-uji-{}", std::process::id());
        // SAFETY: class bawaan Windows; window tidak pernah ditampilkan dan dihancurkan di thread ini.
        let window = unsafe {
            let style = WINDOW_EX_STYLE::default();
            CreateWindowExW(
                style,
                w!("STATIC"),
                None,
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();

        assert!(windows_impl::find(&name).is_none());
        mark(window.0 as isize, &name).unwrap();
        assert_eq!(windows_impl::find(&name), Some(window));
        assert!(windows_impl::find(&format!("{name}-lain")).is_none());
        assert!(!activate(&name), "window yang belum tampil belum siap");

        // SAFETY: window dibuat di thread ini.
        unsafe { DestroyWindow(window) }.unwrap();
        assert!(mark(0, &name).is_err());
    }
}
