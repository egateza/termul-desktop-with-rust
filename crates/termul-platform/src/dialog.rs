//! Dialog native untuk secret dan keputusan keamanan. Secret yang diketik di sini tidak pernah masuk webview.
//!
//! Kedua fungsi memblokir thread pemanggil sampai dialog ditutup. Panggil dari thread tersendiri, bukan thread UI:
//! window pemilik harus tetap memproses pesannya.

use zeroize::Zeroizing;

/// Batas panjang secret dalam satuan UTF-16.
#[cfg(windows)]
const MAX_LENGTH: usize = 1024;

#[derive(Debug, thiserror::Error)]
pub enum DialogError {
    #[error("Dialog native belum didukung di OS ini")]
    Unsupported,
    #[error("Dialog gagal ditampilkan")]
    Failed,
}

#[derive(Debug, Clone, Copy)]
pub struct SecretPrompt<'a> {
    pub title: &'a str,
    /// Menyebut secret apa dan untuk server mana. Cukup untuk tiga baris.
    pub message: &'a str,
    pub dark: bool,
}

/// Meminta secret. Hasilnya UTF-8, atau `None` kalau dibatalkan. `owner` adalah HWND, atau 0 tanpa pemilik.
#[cfg(windows)]
pub fn ask_secret(
    owner: isize,
    prompt: SecretPrompt<'_>,
) -> Result<Option<Zeroizing<Vec<u8>>>, DialogError> {
    windows_impl::ask_secret(owner, prompt)
}

/// Pertanyaan ya/tidak dengan jawaban default "tidak".
#[cfg(windows)]
pub fn confirm_risky(owner: isize, title: &str, message: &str) -> Result<bool, DialogError> {
    windows_impl::confirm_risky(owner, title, message)
}

#[cfg(not(windows))]
pub fn ask_secret(
    _owner: isize,
    _prompt: SecretPrompt<'_>,
) -> Result<Option<Zeroizing<Vec<u8>>>, DialogError> {
    Err(DialogError::Unsupported)
}

#[cfg(not(windows))]
pub fn confirm_risky(_owner: isize, _title: &str, _message: &str) -> Result<bool, DialogError> {
    Err(DialogError::Unsupported)
}

#[cfg(windows)]
mod windows_impl {
    use std::ffi::c_void;

    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        CreateSolidBrush, DeleteObject, HBRUSH, HDC, SetBkColor, SetTextColor,
    };
    use windows::Win32::UI::Controls::{EM_SETLIMITTEXT, SetWindowTheme};
    use windows::Win32::UI::WindowsAndMessaging::{
        BS_DEFPUSHBUTTON, DLGTEMPLATE, DS_CENTER, DS_MODALFRAME, DS_SETFONT,
        DialogBoxIndirectParamW, ES_AUTOHSCROLL, ES_PASSWORD, EndDialog, GWLP_USERDATA, GetDlgItem,
        GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW, IDCANCEL, IDOK,
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO, MessageBoxW, SWP_NOSIZE,
        SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos,
        SetWindowTextW, WINDOW_STYLE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORDLG, WM_CTLCOLOREDIT,
        WM_CTLCOLORSTATIC, WM_INITDIALOG, WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU,
        WS_TABSTOP, WS_VISIBLE,
    };
    use windows::core::{BOOL, HSTRING, PCWSTR, w};
    use zeroize::{Zeroize, Zeroizing};

    use super::{DialogError, MAX_LENGTH, SecretPrompt};

    pub const EDIT_ID: i32 = 100;
    const LABEL_ID: i32 = 101;

    const CLASS_BUTTON: u16 = 0x80;
    const CLASS_EDIT: u16 = 0x81;
    const CLASS_STATIC: u16 = 0x82;
    /// `SS_NOPREFIX`: tanda & di nama host ditampilkan apa adanya.
    const LABEL_STYLE: u32 = 0x80;

    // COLORREF berurutan BGR.
    const DARK_BACKGROUND: COLORREF = COLORREF(0x002b_2b2b);
    const DARK_FIELD: COLORREF = COLORREF(0x001e_1e1e);
    const DARK_TEXT: COLORREF = COLORREF(0x00f0_f0f0);

    struct State {
        owner: HWND,
        colors: Option<DarkBrushes>,
        secret: Zeroizing<Vec<u8>>,
    }

    struct DarkBrushes {
        background: HBRUSH,
        field: HBRUSH,
    }

    impl DarkBrushes {
        fn new() -> Self {
            // SAFETY: tanpa syarat; brush dibebaskan di Drop.
            unsafe {
                Self {
                    background: CreateSolidBrush(DARK_BACKGROUND),
                    field: CreateSolidBrush(DARK_FIELD),
                }
            }
        }
    }

    impl Drop for DarkBrushes {
        fn drop(&mut self) {
            // SAFETY: kedua brush milik nilai ini, dan dialog yang memakainya sudah ditutup.
            unsafe {
                let _ = DeleteObject(self.background.into());
                let _ = DeleteObject(self.field.into());
            }
        }
    }

    pub fn ask_secret(
        owner: isize,
        prompt: SecretPrompt<'_>,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, DialogError> {
        let template = template(&prompt);
        let owner = HWND(owner as *mut c_void);
        let mut state = State {
            owner,
            colors: prompt.dark.then(DarkBrushes::new),
            secret: Zeroizing::default(),
        };
        // SAFETY: template sejajar 4 byte dan berformat DLGTEMPLATE. state hidup sampai dialog modal ini selesai, dan
        // hanya disentuh dialog_proc di thread ini.
        let result = unsafe {
            DialogBoxIndirectParamW(
                None,
                template.as_ptr().cast::<DLGTEMPLATE>(),
                (!owner.is_invalid()).then_some(owner),
                Some(dialog_proc),
                LPARAM(&raw mut state as isize),
            )
        };
        match i32::try_from(result) {
            Ok(id) if id == IDOK.0 => Ok(Some(state.secret)),
            Ok(id) if id == IDCANCEL.0 => Ok(None),
            _ => Err(DialogError::Failed),
        }
    }

    pub fn confirm_risky(owner: isize, title: &str, message: &str) -> Result<bool, DialogError> {
        let owner = HWND(owner as *mut c_void);
        // SAFETY: kedua string hidup selama panggilan.
        let result = unsafe {
            MessageBoxW(
                (!owner.is_invalid()).then_some(owner),
                &HSTRING::from(message),
                &HSTRING::from(title),
                MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_SETFOREGROUND,
            )
        };
        if result.0 == 0 {
            return Err(DialogError::Failed);
        }
        Ok(result == IDYES)
    }

    unsafe extern "system" fn dialog_proc(
        dialog: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> isize {
        if message == WM_INITDIALOG {
            // SAFETY: lparam adalah pointer State dari ask_secret, yang hidup selama dialog ada.
            unsafe {
                SetWindowLongPtrW(dialog, GWLP_USERDATA, lparam.0);
                init(dialog, &*(lparam.0 as *const State));
            }
            return 1; // Fokus ke kontrol pertama yang bisa difokuskan, yaitu kolom secret.
        }
        // SAFETY: membaca data milik window ini sendiri.
        let state = unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } as *mut State;
        if state.is_null() {
            return 0; // Pesan sebelum WM_INITDIALOG.
        }
        match message {
            WM_COMMAND => {
                let id = (wparam.0 & 0xffff) as i32;
                if id == IDOK.0 || id == IDCANCEL.0 {
                    let secret = take_secret(dialog);
                    if id == IDOK.0 {
                        // SAFETY: state hidup selama dialog ada. take_secret, yang memanggil procedure ini lagi lewat
                        // pesan kontrol, sudah selesai.
                        unsafe { (*state).secret = secret };
                    }
                    // SAFETY: dialog adalah window modal yang sedang memanggil procedure ini.
                    let _ = unsafe { EndDialog(dialog, id as isize) };
                    return 1;
                }
                0
            }
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT => {
                // SAFETY: state hidup selama dialog ada, dan colors tidak pernah diubah.
                let Some(colors) = (unsafe { &(*state).colors }) else {
                    return 0;
                };
                let (brush, background) = if message == WM_CTLCOLOREDIT {
                    (colors.field, DARK_FIELD)
                } else {
                    (colors.background, DARK_BACKGROUND)
                };
                let hdc = HDC(wparam.0 as *mut c_void);
                // SAFETY: untuk pesan ini wparam adalah HDC milik kontrol yang akan digambar.
                unsafe {
                    SetTextColor(hdc, DARK_TEXT);
                    SetBkColor(hdc, background);
                }
                brush.0 as isize
            }
            _ => 0,
        }
    }

    fn init(dialog: HWND, state: &State) {
        // SAFETY: dialog dan kontrolnya baru dibuat di thread ini. Kegagalan di sini hanya memengaruhi tampilan.
        unsafe {
            if let Ok(edit) = GetDlgItem(Some(dialog), EDIT_ID) {
                SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(MAX_LENGTH)), None);
            }
            if state.colors.is_some() {
                let on = BOOL(1);
                let _ = DwmSetWindowAttribute(
                    dialog,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    (&raw const on).cast(),
                    size_of::<BOOL>() as u32,
                );
                for id in [IDOK.0, IDCANCEL.0] {
                    if let Ok(button) = GetDlgItem(Some(dialog), id) {
                        let _ = SetWindowTheme(button, w!("DarkMode_Explorer"), PCWSTR::null());
                    }
                }
            }
            let (mut outer, mut inner) = (RECT::default(), RECT::default());
            if !state.owner.is_invalid()
                && GetWindowRect(state.owner, &raw mut outer).is_ok()
                && GetWindowRect(dialog, &raw mut inner).is_ok()
            {
                let x = outer.left + (outer.right - outer.left - (inner.right - inner.left)) / 2;
                let y = outer.top + (outer.bottom - outer.top - (inner.bottom - inner.top)) / 3;
                let _ = SetWindowPos(dialog, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
            }
            let _ = SetForegroundWindow(dialog);
        }
    }

    /// Mengambil isi kolom lalu menimpanya, supaya tidak tertinggal di buffer milik kontrol.
    fn take_secret(dialog: HWND) -> Zeroizing<Vec<u8>> {
        // SAFETY: dialog masih hidup, dan semua buffer hidup selama panggilan.
        unsafe {
            let Ok(edit) = GetDlgItem(Some(dialog), EDIT_ID) else {
                return Zeroizing::default();
            };
            let length = usize::try_from(GetWindowTextLengthW(edit)).unwrap_or(0);
            let mut text = Zeroizing::new(vec![0u16; length + 1]);
            let copied = usize::try_from(GetWindowTextW(edit, &mut text)).unwrap_or(0);
            let secret = to_utf8(&text[..copied]);

            text.zeroize();
            text.resize(length, u16::from(b' '));
            text.push(0);
            let _ = SetWindowTextW(edit, PCWSTR(text.as_ptr()));
            let _ = SetWindowTextW(edit, w!(""));
            secret
        }
    }

    pub fn to_utf8(text: &[u16]) -> Zeroizing<Vec<u8>> {
        // Satu satuan UTF-16 paling banyak 3 byte UTF-8. Kapasitas pas mencegah realokasi yang meninggalkan salinan.
        let mut bytes = Zeroizing::new(Vec::with_capacity(text.len() * 3));
        for unit in char::decode_utf16(text.iter().copied()) {
            let mut buffer = Zeroizing::new([0; 4]);
            let character = unit.unwrap_or(char::REPLACEMENT_CHARACTER);
            bytes.extend_from_slice(character.encode_utf8(&mut *buffer).as_bytes());
        }
        bytes
    }

    /// `DLGTEMPLATE` di memori. Posisi dan ukuran dalam satuan dialog, jadi mengikuti font dan DPI.
    fn template(prompt: &SecretPrompt<'_>) -> Vec<u32> {
        const BUTTON_Y: i16 = 64;
        let mut t = Template::default();
        let style = (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32
            | (WS_POPUP | WS_CAPTION | WS_SYSMENU).0;
        t.u32(style);
        t.u32(0);
        t.u16(4);
        t.rect(0, 0, 240, 86);
        t.u16(0); // Tanpa menu.
        t.u16(0); // Class dialog bawaan.
        t.text(prompt.title);
        t.u16(9);
        t.text("Segoe UI");

        let visible = WS_CHILD | WS_VISIBLE;
        let field = visible | WS_TABSTOP | WS_BORDER;
        let button = visible | WS_TABSTOP;
        let edit_style = WINDOW_STYLE((ES_PASSWORD | ES_AUTOHSCROLL) as u32);
        let default_button = WINDOW_STYLE(BS_DEFPUSHBUTTON as u32);
        let label = visible | WINDOW_STYLE(LABEL_STYLE);
        t.control(
            CLASS_STATIC,
            label,
            [10, 8, 220, 28],
            LABEL_ID,
            prompt.message,
        );
        t.control(
            CLASS_EDIT,
            field | edit_style,
            [10, 40, 220, 13],
            EDIT_ID,
            "",
        );
        t.control(
            CLASS_BUTTON,
            button | default_button,
            [126, BUTTON_Y, 50, 14],
            IDOK.0,
            "Lanjut",
        );
        t.control(
            CLASS_BUTTON,
            button,
            [180, BUTTON_Y, 50, 14],
            IDCANCEL.0,
            "Batal",
        );
        t.finish()
    }

    #[derive(Default)]
    struct Template(Vec<u16>);

    impl Template {
        fn u16(&mut self, value: u16) {
            self.0.push(value);
        }

        fn u32(&mut self, value: u32) {
            self.0.extend([value as u16, (value >> 16) as u16]);
        }

        fn rect(&mut self, x: i16, y: i16, width: i16, height: i16) {
            self.0.extend([x, y, width, height].map(i16::cast_unsigned));
        }

        fn text(&mut self, text: &str) {
            self.0.extend(text.encode_utf16().filter(|unit| *unit != 0));
            self.0.push(0);
        }

        fn align(&mut self) {
            if !self.0.len().is_multiple_of(2) {
                self.0.push(0);
            }
        }

        fn control(
            &mut self,
            class: u16,
            style: WINDOW_STYLE,
            area: [i16; 4],
            id: i32,
            text: &str,
        ) {
            let [x, y, width, height] = area;
            self.align();
            self.u32(style.0);
            self.u32(0);
            self.rect(x, y, width, height);
            self.u16(id as u16);
            self.u16(0xffff);
            self.u16(class);
            self.text(text);
            self.u16(0);
        }

        /// `u32` supaya awalnya sejajar 4 byte, syarat `DLGTEMPLATE`.
        fn finish(mut self) -> Vec<u32> {
            self.align();
            self.0
                .as_chunks()
                .0
                .iter()
                .map(|[low, high]| u32::from(*low) | u32::from(*high) << 16)
                .collect()
        }
    }
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{HWND, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetDlgItem, IDCANCEL, IDOK, IsWindowVisible, PostMessageW, SetWindowTextW,
        WM_COMMAND,
    };
    use windows::core::{HSTRING, PCWSTR};

    use super::windows_impl::{EDIT_ID, to_utf8};
    use super::*;

    /// Membuka dialog sungguhan, mengisi kolomnya, lalu menekan tombol `button`.
    fn answer(name: &str, text: &str, button: i32) -> Option<Zeroizing<Vec<u8>>> {
        let title = format!("Uji TermUL {name} {}", std::process::id());
        let dialog_title = title.clone();
        let dialog = thread::spawn(move || {
            let prompt = SecretPrompt {
                title: &dialog_title,
                message: "Dialog ini dibuat oleh test.",
                dark: true,
            };
            ask_secret(0, prompt)
        });

        let window = find(&HSTRING::from(title));
        // SAFETY: window ditemukan dan tetap ada sampai tombolnya ditekan di bawah.
        unsafe {
            let edit = GetDlgItem(Some(window), EDIT_ID).unwrap();
            SetWindowTextW(edit, &HSTRING::from(text)).unwrap();
            let id = WPARAM(usize::try_from(button).unwrap());
            PostMessageW(Some(window), WM_COMMAND, id, Default::default()).unwrap();
        }
        dialog.join().unwrap().unwrap()
    }

    fn find(title: &HSTRING) -> HWND {
        let started = Instant::now();
        loop {
            // Baru terlihat setelah semua kontrolnya dibuat.
            // SAFETY: title hidup selama panggilan.
            let window = unsafe {
                FindWindowW(PCWSTR::null(), title)
                    .ok()
                    .filter(|w| IsWindowVisible(*w).as_bool())
            };
            if let Some(window) = window {
                return window;
            }
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "dialog tidak muncul"
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn secret_yang_diketik_kembali_sebagai_utf8() {
        let secret = answer("ok", "pässwörd palsu 日本 😀", IDOK.0);

        assert_eq!(
            **secret.as_ref().unwrap(),
            *"pässwörd palsu 日本 😀".as_bytes()
        );
    }

    #[test]
    fn batal_tidak_mengembalikan_isi_kolom() {
        assert!(answer("batal", "palsu", IDCANCEL.0).is_none());
    }

    #[test]
    fn konversi_utf8_tidak_merealokasi_buffer() {
        let text: Vec<u16> = "日".repeat(200).encode_utf16().collect();

        let bytes = to_utf8(&text);

        assert_eq!(bytes.len(), 600);
        assert_eq!(bytes.capacity(), 600);
    }
}
