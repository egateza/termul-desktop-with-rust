//! Blur di belakang window lewat accent Windows, sama seperti versi Java (ADR 0008 di repo Java).
//!
//! Tidak memakai `Effect::Blur` dari Tauri: `window-vibrancy` mengisi `AccentFlags` dengan 2, dan di Windows 11 itu
//! membuat blur hilang-timbul hampir setiap frame selama window digeser.

#[derive(Debug, thiserror::Error)]
pub enum BlurError {
    #[error("Blur tidak didukung di OS ini")]
    Unsupported,
    #[error("Windows menolak mengubah blur")]
    Failed,
}

/// Menyalakan atau mematikan blur di window `hwnd`. Hanya terlihat di bagian window yang tembus.
#[cfg(windows)]
pub fn set_blur(hwnd: isize, on: bool) -> Result<(), BlurError> {
    windows_impl::set_blur(hwnd, on)
}

#[cfg(not(windows))]
pub fn set_blur(_hwnd: isize, _on: bool) -> Result<(), BlurError> {
    Err(BlurError::Unsupported)
}

#[cfg(windows)]
mod windows_impl {
    use std::ffi::c_void;

    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::core::{BOOL, s, w};

    use super::BlurError;

    const WCA_ACCENT_POLICY: u32 = 19;
    const ACCENT_DISABLED: u32 = 0;
    const ACCENT_ENABLE_BLURBEHIND: u32 = 3;

    /// `ACCENT_POLICY`, struct Windows yang tidak terdokumentasi.
    #[repr(C)]
    #[derive(Debug, PartialEq, Eq)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        gradient_color: u32,
        animation_id: u32,
    }

    /// `WINDOWCOMPOSITIONATTRIBDATA`.
    #[repr(C)]
    struct CompositionAttribute {
        attribute: u32,
        data: *mut c_void,
        size: usize,
    }

    type SetWindowCompositionAttribute =
        unsafe extern "system" fn(HWND, *mut CompositionAttribute) -> BOOL;

    impl AccentPolicy {
        const fn new(on: bool) -> Self {
            Self {
                state: if on {
                    ACCENT_ENABLE_BLURBEHIND
                } else {
                    ACCENT_DISABLED
                },
                // Harus 0. Nilai 2 membuat blur berkedip saat window digeser.
                flags: 0,
                gradient_color: 0,
                animation_id: 0,
            }
        }
    }

    pub fn set_blur(hwnd: isize, on: bool) -> Result<(), BlurError> {
        // SAFETY: user32.dll selalu dimuat di proses yang punya window, dan nama fungsinya string statis.
        let function = unsafe {
            let user32 = GetModuleHandleW(w!("user32.dll")).map_err(|_| BlurError::Unsupported)?;
            GetProcAddress(user32, s!("SetWindowCompositionAttribute"))
        }
        .ok_or(BlurError::Unsupported)?;
        // SAFETY: tanda tangan ini yang dipakai luas untuk fungsi tersebut sejak Windows 10.
        let set_attribute: SetWindowCompositionAttribute = unsafe { std::mem::transmute(function) };

        let mut policy = AccentPolicy::new(on);
        let mut attribute = CompositionAttribute {
            attribute: WCA_ACCENT_POLICY,
            data: (&raw mut policy).cast(),
            size: size_of::<AccentPolicy>(),
        };
        // SAFETY: attribute dan policy hidup selama panggilan; HWND yang tidak valid menghasilkan FALSE.
        let accepted = unsafe { set_attribute(HWND(hwnd as *mut c_void), &raw mut attribute) };
        if accepted.as_bool() {
            Ok(())
        } else {
            Err(BlurError::Failed)
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn flag_accent_nol_supaya_tidak_berkedip_saat_digeser() {
            assert_eq!(
                AccentPolicy::new(true),
                AccentPolicy {
                    state: ACCENT_ENABLE_BLURBEHIND,
                    flags: 0,
                    gradient_color: 0,
                    animation_id: 0
                }
            );
            assert_eq!(AccentPolicy::new(false).state, ACCENT_DISABLED);
        }

        #[test]
        fn window_tidak_valid_menghasilkan_error() {
            assert!(matches!(set_blur(0, true), Err(BlurError::Failed)));
        }
    }
}
