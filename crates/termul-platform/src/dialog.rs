//! Dialog native untuk secret dan keputusan keamanan. Secret yang diketik di sini tidak pernah masuk webview.
//!
//! Kedua fungsi memblokir thread pemanggil sampai dialog ditutup. Panggil dari thread tersendiri, bukan thread UI:
//! window pemilik harus tetap memproses pesannya.
//!
//! Warnanya mengikuti tema aplikasi lewat [`Palette`], tetapi palet yang teksnya sulit dibaca ditolak: dialog ini
//! menampilkan peringatan keamanan, jadi isinya harus selalu terbaca apa pun yang dikirim webview.

use zeroize::Zeroizing;

/// Batas panjang secret dalam satuan UTF-16.
#[cfg(windows)]
const MAX_LENGTH: usize = 1024;

/// Kontras minimum teks terhadap latarnya, seperti WCAG AA untuk teks biasa.
const MIN_TEXT_CONTRAST: f64 = 4.5;
/// Teks di tombol utama boleh sedikit lebih rendah, seperti WCAG untuk komponen UI.
const MIN_BUTTON_CONTRAST: f64 = 3.0;
const MAX_RADIUS: u8 = 12;

#[derive(Debug, thiserror::Error)]
pub enum DialogError {
    #[error("Dialog native belum didukung di OS ini")]
    Unsupported,
    #[error("Dialog gagal ditampilkan")]
    Failed,
}

/// Warna sRGB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// Hanya bentuk `#RRGGBB`.
    pub fn parse(hex: &str) -> Option<Self> {
        let digits = hex.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let channel = |start: usize| u8::from_str_radix(&digits[start..start + 2], 16).ok();
        Some(Self(channel(0)?, channel(2)?, channel(4)?))
    }

    fn luminance(self) -> f64 {
        let linear = |channel: u8| {
            let value = f64::from(channel) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.0) + 0.7152 * linear(self.1) + 0.0722 * linear(self.2)
    }

    /// Rasio kontras WCAG, dari 1 sampai 21.
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Campuran linear: `amount` 0 berarti `self`, 1 berarti `other`.
    #[cfg_attr(not(windows), allow(dead_code))]
    fn mix(self, other: Self, amount: f64) -> Self {
        let blend =
            |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * amount).round() as u8;
        Self(
            blend(self.0, other.0),
            blend(self.1, other.1),
            blend(self.2, other.2),
        )
    }
}

/// Warna dialog, diambil dari tema yang sedang dipakai.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Bingkai dan judul window memakai mode gelap Windows.
    pub dark: bool,
    pub background: Rgb,
    pub foreground: Rgb,
    /// Latar kolom isian.
    pub field: Rgb,
    pub border: Rgb,
    /// Tombol utama dan kolom yang sedang difokus.
    pub accent: Rgb,
    pub on_accent: Rgb,
    /// Garis tombol "Ya" di pertanyaan berisiko.
    pub danger: Rgb,
    /// Radius sudut tombol dan kolom, dalam px pada 96 DPI.
    pub radius: u8,
}

impl Palette {
    /// Sama dengan tema TermUL Gelap.
    pub const DARK: Self = Self {
        dark: true,
        background: Rgb(0x16, 0x18, 0x1d),
        foreground: Rgb(0xe6, 0xe6, 0xe6),
        field: Rgb(0x16, 0x18, 0x1d),
        border: Rgb(0x30, 0x34, 0x3d),
        accent: Rgb(0x4b, 0x9e, 0xff),
        on_accent: Rgb(0, 0, 0),
        danger: Rgb(0xf1, 0x4c, 0x4c),
        radius: 3,
    };

    /// Sama dengan tema TermUL Terang.
    pub const LIGHT: Self = Self {
        dark: false,
        background: Rgb(0xf3, 0xf4, 0xf6),
        foreground: Rgb(0x1f, 0x23, 0x28),
        field: Rgb(0xf3, 0xf4, 0xf6),
        border: Rgb(0xd0, 0xd4, 0xda),
        accent: Rgb(0x26, 0x75, 0xbf),
        on_accent: Rgb(0xff, 0xff, 0xff),
        danger: Rgb(0xcd, 0x31, 0x31),
        radius: 3,
    };

    /// Palet ini kalau teksnya terbaca, kalau tidak palet bawaan untuk mode yang sama.
    pub fn readable(self) -> Result<Self, Self> {
        let fallback = if self.dark { Self::DARK } else { Self::LIGHT };
        let readable = self.foreground.contrast(self.background) >= MIN_TEXT_CONTRAST
            && self.foreground.contrast(self.field) >= MIN_TEXT_CONTRAST
            && self.on_accent.contrast(self.accent) >= MIN_BUTTON_CONTRAST;
        if readable {
            Ok(Self {
                radius: self.radius.min(MAX_RADIUS),
                ..self
            })
        } else {
            Err(fallback)
        }
    }
}

impl Default for Palette {
    fn default() -> Self {
        Self::DARK
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Prompt<'a> {
    pub title: &'a str,
    /// Untuk secret: menyebut secret apa dan untuk server mana.
    pub message: &'a str,
    /// Label tombol setuju dan batal, dalam bahasa UI. Untuk pertanyaan, misalnya "Ya" dan "Tidak".
    pub accept: &'a str,
    pub reject: &'a str,
    pub palette: Palette,
}

/// Nama tombol mata di kolom secret, saat isiannya tersembunyi dan saat terlihat. Untuk pembaca layar; yang tampil hanya
/// ikonnya.
#[derive(Debug, Clone, Copy)]
pub struct Reveal<'a> {
    pub show: &'a str,
    pub hide: &'a str,
    /// Ikonnya bergaya Flat, mengikuti paket ikon UI; kalau tidak, Line.
    pub flat: bool,
}

/// Meminta secret. Hasilnya UTF-8, atau `None` kalau dibatalkan. `owner` adalah HWND, atau 0 tanpa pemilik. Isiannya
/// selalu tersembunyi di awal, dan hanya terlihat kalau user menekan tombol `reveal`.
#[cfg(windows)]
pub fn ask_secret(
    owner: isize,
    prompt: Prompt<'_>,
    reveal: Reveal<'_>,
) -> Result<Option<Zeroizing<Vec<u8>>>, DialogError> {
    windows_impl::ask_secret(owner, prompt, reveal)
}

/// Pertanyaan ya/tidak dengan jawaban default "tidak". Escape dan tombol tutup juga berarti "tidak".
#[cfg(windows)]
pub fn confirm_risky(owner: isize, prompt: Prompt<'_>) -> Result<bool, DialogError> {
    windows_impl::confirm_risky(owner, prompt)
}

/// Meminta secret. Hasilnya UTF-8, atau `None` kalau dibatalkan. `owner` tidak dipakai: dialognya app-modal. `reveal`
/// belum didukung: `NSSecureTextField` tidak bisa memperlihatkan isinya.
#[cfg(target_os = "macos")]
pub fn ask_secret(
    _owner: isize,
    prompt: Prompt<'_>,
    _reveal: Reveal<'_>,
) -> Result<Option<Zeroizing<Vec<u8>>>, DialogError> {
    macos_impl::ask_secret(prompt)
}

/// Pertanyaan ya/tidak dengan jawaban default "tidak". Return dan Escape berarti "tidak".
#[cfg(target_os = "macos")]
pub fn confirm_risky(_owner: isize, prompt: Prompt<'_>) -> Result<bool, DialogError> {
    macos_impl::confirm_risky(prompt)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn ask_secret(
    _owner: isize,
    _prompt: Prompt<'_>,
    _reveal: Reveal<'_>,
) -> Result<Option<Zeroizing<Vec<u8>>>, DialogError> {
    Err(DialogError::Unsupported)
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn confirm_risky(_owner: isize, _prompt: Prompt<'_>) -> Result<bool, DialogError> {
    Err(DialogError::Unsupported)
}

/// `NSAlert` di main thread. Pemanggil berada di thread lain, jadi dialog dijalankan lewat antrean main thread dan
/// thread pemanggil menunggu sampai dialog ditutup, sama seperti di Windows.
#[cfg(target_os = "macos")]
mod macos_impl {
    use dispatch2::run_on_main;
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{
        NSAlert, NSAlertFirstButtonReturn, NSAlertStyle, NSAppearance, NSAppearanceCustomization,
        NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSSecureTextField,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use zeroize::Zeroizing;

    use super::{DialogError, Palette, Prompt, to_utf8};

    /// Lebar kolom secret dalam pt, sama dengan lebar teks bawaan `NSAlert`.
    const FIELD_WIDTH: f64 = 260.0;
    const FIELD_HEIGHT: f64 = 24.0;
    const RETURN: &str = "\r";
    const ESCAPE: &str = "\u{1b}";

    pub fn ask_secret(prompt: Prompt<'_>) -> Result<Option<Zeroizing<Vec<u8>>>, DialogError> {
        Ok(run_on_main(|mtm| {
            let alert = alert(mtm, &prompt, NSAlertStyle::Informational);
            // Tombol pertama menerima Return; tombol batal diberi Escape karena label terjemahan tidak dikenali AppKit.
            alert.addButtonWithTitle(&NSString::from_str(prompt.accept));
            let cancel = alert.addButtonWithTitle(&NSString::from_str(prompt.reject));
            cancel.setKeyEquivalent(&NSString::from_str(ESCAPE));

            let frame = NSRect::new(
                NSPoint::new(0.0, 0.0),
                NSSize::new(FIELD_WIDTH, FIELD_HEIGHT),
            );
            let field = NSSecureTextField::initWithFrame(NSSecureTextField::alloc(mtm), frame);
            alert.setAccessoryView(Some(&field));
            alert.layout();
            alert.window().setInitialFirstResponder(Some(&field));

            let accepted = alert.runModal() == NSAlertFirstButtonReturn;
            let secret = accepted.then(|| utf8(&field.stringValue()));
            // Isi kolom dikosongkan supaya tidak tertinggal di kontrol yang mungkin masih hidup sebentar.
            field.setStringValue(&NSString::new());
            secret
        }))
    }

    pub fn confirm_risky(prompt: Prompt<'_>) -> Result<bool, DialogError> {
        Ok(run_on_main(|mtm| {
            let alert = alert(mtm, &prompt, NSAlertStyle::Warning);
            // "Tidak" ditambahkan lebih dulu supaya menjadi tombol default. Escape juga menekan "Tidak", jadi tidak
            // ada tombol keyboard yang menjawab "Ya" tanpa sengaja.
            let no = alert.addButtonWithTitle(&NSString::from_str(prompt.reject));
            let yes = alert.addButtonWithTitle(&NSString::from_str(prompt.accept));
            no.setKeyEquivalent(&NSString::from_str(RETURN));
            yes.setKeyEquivalent(&NSString::new());
            alert.layout();
            alert.window().setInitialFirstResponder(Some(&no));
            // Tombol kedua adalah "Ya".
            alert.runModal() == NSAlertFirstButtonReturn + 1
        }))
    }

    fn alert(mtm: MainThreadMarker, prompt: &Prompt<'_>, style: NSAlertStyle) -> Retained<NSAlert> {
        let alert = NSAlert::new(mtm);
        alert.setAlertStyle(style);
        alert.setMessageText(&NSString::from_str(prompt.title));
        alert.setInformativeText(&NSString::from_str(prompt.message));
        let palette = prompt
            .palette
            .readable()
            .unwrap_or_else(|fallback| fallback);
        set_appearance(&alert, &palette);
        alert
    }

    /// Terang atau gelap mengikuti tema aplikasi. Warna lain tetap milik macOS supaya dialognya terasa native.
    fn set_appearance(alert: &NSAlert, palette: &Palette) {
        // SAFETY: konstanta nama appearance dari AppKit, yang selalu ada sejak macOS 10.14.
        let name = unsafe {
            if palette.dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        if let Some(appearance) = NSAppearance::appearanceNamed(name) {
            alert.window().setAppearance(Some(&appearance));
        }
    }

    /// Salinan UTF-8 di buffer yang di-zero saat di-drop. Isi `NSString` sendiri tidak bisa ditimpa dari sini.
    pub fn utf8(text: &NSString) -> Zeroizing<Vec<u8>> {
        let units = Zeroizing::new(
            (0..text.length())
                .map(|index| text.characterAtIndex(index))
                .collect::<Vec<u16>>(),
        );
        to_utf8(&units)
    }
}

/// Teks UTF-16 dari kontrol native menjadi UTF-8 di buffer yang di-zero saat di-drop.
#[cfg(any(windows, target_os = "macos"))]
fn to_utf8(text: &[u16]) -> Zeroizing<Vec<u8>> {
    // Satu satuan UTF-16 paling banyak 3 byte UTF-8. Kapasitas pas mencegah realokasi yang meninggalkan salinan.
    let mut bytes = Zeroizing::new(Vec::with_capacity(text.len() * 3));
    for unit in char::decode_utf16(text.iter().copied()) {
        let mut buffer = Zeroizing::new([0; 4]);
        let character = unit.unwrap_or(char::REPLACEMENT_CHARACTER);
        bytes.extend_from_slice(character.encode_utf8(&mut *buffer).as_bytes());
    }
    bytes
}

/// Posisi isi dialog dalam px window, dihitung setelah tinggi teks pesannya diketahui.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
struct Layout {
    width: i32,
    height: i32,
    label: Area,
    /// Kotak kolom yang digambar dialog, dan kontrol edit di dalamnya.
    field: Option<(Area, Area)>,
    /// Tombol mata di ujung kanan kolom.
    reveal: Option<Area>,
    /// Kiri lalu kanan.
    buttons: [Area; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// Ukuran dalam px pada 96 DPI. Dekat dengan form di aplikasi: kolom 34 px dan tombol 30 px.
const WIDTH: i32 = 400;
const PADDING: i32 = 20;
const FIELD_HEIGHT: i32 = 34;
const BUTTON_WIDTH: i32 = 88;
/// Tombol mata di dalam kolom, dan jaraknya ke garis kolom.
const REVEAL_WIDTH: i32 = 32;
const REVEAL_INSET: i32 = 3;
const BUTTON_HEIGHT: i32 = 30;

#[cfg_attr(not(windows), allow(dead_code))]
fn label_width(dpi: u32) -> i32 {
    scale(WIDTH - 2 * PADDING, dpi)
}

fn scale(value: i32, dpi: u32) -> i32 {
    (i64::from(value) * i64::from(dpi) / 96) as i32
}

/// `label_height` dan `line_height` sudah dalam px layar.
#[cfg_attr(not(windows), allow(dead_code))]
fn layout(dpi: u32, label_height: i32, line_height: i32, with_field: bool) -> Layout {
    let px = |value| scale(value, dpi);
    let width = px(WIDTH);
    let padding = px(PADDING);
    let label = Area {
        x: padding,
        y: padding,
        width: width - 2 * padding,
        height: label_height,
    };
    let mut y = label.y + label.height;
    let field = with_field.then(|| {
        y += px(14);
        let field_height = px(FIELD_HEIGHT).max(line_height + px(8));
        let field = Area {
            x: padding,
            y,
            width: width - 2 * padding,
            height: field_height,
        };
        y += field_height;
        let inset = px(10);
        let edit = Area {
            x: field.x + inset,
            y: field.y + (field_height - line_height) / 2,
            width: field.width - 2 * inset - px(REVEAL_WIDTH),
            height: line_height,
        };
        (field, edit)
    });
    y += px(20);
    let right = Area {
        x: width - padding - px(BUTTON_WIDTH),
        y,
        width: px(BUTTON_WIDTH),
        height: px(BUTTON_HEIGHT),
    };
    let left = Area {
        x: right.x - px(8) - right.width,
        ..right
    };
    let reveal = field.map(|(field, _)| {
        let inset = px(REVEAL_INSET);
        Area {
            x: field.x + field.width - inset - px(REVEAL_WIDTH),
            y: field.y + inset,
            width: px(REVEAL_WIDTH),
            height: field.height - 2 * inset,
        }
    });
    Layout {
        width,
        height: y + right.height + px(18),
        label,
        field,
        reveal,
        buttons: [left, right],
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::cell::Cell;
    use std::ffi::c_void;

    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_TEXT_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreatePen, CreateSolidBrush, DT_CALCRECT, DT_CENTER, DT_EDITCONTROL,
        DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DT_WORDBREAK, DeleteObject, DrawTextW, EndPaint,
        FillRect, GetDC, HBRUSH, HDC, HFONT, HGDIOBJ, InvalidateRect, PAINTSTRUCT, PS_INSIDEFRAME,
        ReleaseDC, RoundRect, SelectObject, SetBkColor, SetBkMode, SetTextColor, TRANSPARENT,
    };
    use windows::Win32::System::Diagnostics::Debug::MessageBeep;
    use windows::Win32::UI::Controls::{
        DRAWITEMSTRUCT, EM_GETPASSWORDCHAR, EM_SETLIMITTEXT, EM_SETPASSWORDCHAR, ODS_FOCUS,
        ODS_NOFOCUSRECT, ODS_SELECTED,
    };
    use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, SetFocus};
    use windows::Win32::UI::WindowsAndMessaging::{
        BN_CLICKED, BN_DOUBLECLICKED, BN_SETFOCUS, BS_NOTIFY, BS_OWNERDRAW, DLGTEMPLATE,
        DM_SETDEFID, DS_CENTER, DS_MODALFRAME, DS_SETFONT, DialogBoxIndirectParamW, EN_KILLFOCUS,
        EN_SETFOCUS, ES_AUTOHSCROLL, ES_PASSWORD, EndDialog, GWL_EXSTYLE, GWL_STYLE, GWLP_USERDATA,
        GetDlgItem, GetWindowLongPtrW, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
        GetWindowTextW, IDCANCEL, IDNO, IDOK, IDYES, MB_ICONWARNING, MoveWindow, SWP_NOZORDER,
        SendMessageW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
        WINDOW_EX_STYLE, WINDOW_STYLE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORDLG, WM_CTLCOLOREDIT,
        WM_CTLCOLORSTATIC, WM_DRAWITEM, WM_GETFONT, WM_INITDIALOG, WM_PAINT, WS_CAPTION, WS_CHILD,
        WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
    };
    use windows::core::{HSTRING, PCWSTR, w};
    use zeroize::{Zeroize, Zeroizing};

    use crate::eye::{GdiPlus, Look};

    use super::{
        Area, DialogError, Layout, MAX_LENGTH, Palette, Prompt, Reveal, Rgb, label_width, layout,
        scale, to_utf8,
    };

    pub const EDIT_ID: i32 = 100;
    const LABEL_ID: i32 = 101;
    pub const REVEAL_ID: i32 = 102;

    /// Sama dengan `--icon-accent` di theme.ts.
    const ICON_ACCENT_DARK: Rgb = Rgb(0xf0, 0xb3, 0x4a);
    const ICON_ACCENT_LIGHT: Rgb = Rgb(0xb0, 0x74, 0x10);

    const CLASS_BUTTON: u16 = 0x80;
    const CLASS_EDIT: u16 = 0x81;
    const CLASS_STATIC: u16 = 0x82;
    /// `SS_NOPREFIX | SS_EDITCONTROL`: tanda & tampil apa adanya, dan kata yang panjang seperti fingerprint dipotong
    /// ke baris berikutnya.
    const LABEL_STYLE: u32 = 0x80 | 0x2000;
    /// Tinggi satu baris kalau pengukuran gagal, dalam px pada 96 DPI.
    const MIN_LINE_HEIGHT: i32 = 16;
    const TEXT_FORMAT: u32 = DT_WORDBREAK.0 | DT_EDITCONTROL.0 | DT_NOPREFIX.0;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Kind {
        Secret,
        Confirm,
    }

    struct State {
        owner: HWND,
        kind: Kind,
        colors: Brushes,
        /// Kotak kolom secret dalam px, diisi saat dialog disusun.
        field: Option<RECT>,
        dpi: u32,
        /// Nama tombol mata: tampilkan, lalu sembunyikan.
        reveal: [HSTRING; 2],
        /// Ikon mata bergaya Flat.
        flat: bool,
        gdi_plus: GdiPlus,
        /// Karakter penyamar kolom selama isinya terlihat; 0 = sedang tersembunyi.
        mask: Cell<usize>,
        secret: Zeroizing<Vec<u8>>,
    }

    struct Brushes {
        palette: Palette,
        background: HBRUSH,
        field: HBRUSH,
    }

    impl Brushes {
        fn new(palette: Palette) -> Self {
            // SAFETY: tanpa syarat; brush dibebaskan di Drop.
            unsafe {
                Self {
                    palette,
                    background: CreateSolidBrush(color(palette.background)),
                    field: CreateSolidBrush(color(palette.field)),
                }
            }
        }
    }

    impl Drop for Brushes {
        fn drop(&mut self) {
            // SAFETY: kedua brush milik nilai ini, dan dialog yang memakainya sudah ditutup.
            unsafe {
                let _ = DeleteObject(self.background.into());
                let _ = DeleteObject(self.field.into());
            }
        }
    }

    fn color(rgb: Rgb) -> COLORREF {
        // COLORREF berurutan BGR.
        COLORREF(u32::from(rgb.0) | u32::from(rgb.1) << 8 | u32::from(rgb.2) << 16)
    }

    pub fn ask_secret(
        owner: isize,
        prompt: Prompt<'_>,
        reveal: Reveal<'_>,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, DialogError> {
        let buttons = [
            (REVEAL_ID, reveal.show),
            (IDOK.0, prompt.accept),
            (IDCANCEL.0, prompt.reject),
        ];
        let mut state = State::new(owner, Kind::Secret, prompt.palette);
        state.reveal = [reveal.show.into(), reveal.hide.into()];
        state.flat = reveal.flat;
        let template = template(prompt.title, prompt.message, Kind::Secret, &buttons);
        match show(&template, &mut state)? {
            id if id == IDOK.0 => Ok(Some(std::mem::take(&mut state.secret))),
            _ => Ok(None),
        }
    }

    pub fn confirm_risky(owner: isize, prompt: Prompt<'_>) -> Result<bool, DialogError> {
        // "Tidak" lebih dulu, supaya menjadi kontrol pertama yang difokus. Di layar "Ya" tetap di kiri.
        let buttons = [(IDNO.0, prompt.reject), (IDYES.0, prompt.accept)];
        let mut state = State::new(owner, Kind::Confirm, prompt.palette);
        let template = template(prompt.title, prompt.message, Kind::Confirm, &buttons);
        // SAFETY: tanpa syarat. Bunyi hanya pelengkap, jadi kegagalannya diabaikan.
        let _ = unsafe { MessageBeep(MB_ICONWARNING) };
        Ok(show(&template, &mut state)? == IDYES.0)
    }

    impl State {
        fn new(owner: isize, kind: Kind, palette: Palette) -> Self {
            Self {
                owner: HWND(owner as *mut c_void),
                kind,
                colors: Brushes::new(palette.readable().unwrap_or_else(|fallback| fallback)),
                field: None,
                dpi: 96,
                reveal: Default::default(),
                flat: false,
                gdi_plus: GdiPlus::start(),
                mask: Cell::new(0),
                secret: Zeroizing::default(),
            }
        }
    }

    fn show(template: &[u32], state: &mut State) -> Result<i32, DialogError> {
        let owner = state.owner;
        // SAFETY: template sejajar 4 byte dan berformat DLGTEMPLATE. state hidup sampai dialog modal ini selesai, dan
        // hanya disentuh dialog_proc di thread ini.
        let result = unsafe {
            DialogBoxIndirectParamW(
                None,
                template.as_ptr().cast::<DLGTEMPLATE>(),
                (!owner.is_invalid()).then_some(owner),
                Some(dialog_proc),
                LPARAM(std::ptr::from_mut(state) as isize),
            )
        };
        match i32::try_from(result) {
            Ok(id) if [IDOK.0, IDCANCEL.0, IDYES.0, IDNO.0].contains(&id) => Ok(id),
            _ => Err(DialogError::Failed),
        }
    }

    unsafe extern "system" fn dialog_proc(
        dialog: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> isize {
        if message == WM_INITDIALOG {
            // SAFETY: lparam adalah pointer State dari show, yang hidup selama dialog ada.
            unsafe {
                SetWindowLongPtrW(dialog, GWLP_USERDATA, lparam.0);
                let focus_set = init(dialog, &mut *(lparam.0 as *mut State));
                // 1: Windows memfokuskan kontrol pertama, yaitu kolom secret.
                return isize::from(!focus_set);
            }
        }
        // SAFETY: membaca data milik window ini sendiri.
        let state = unsafe { GetWindowLongPtrW(dialog, GWLP_USERDATA) } as *mut State;
        if state.is_null() {
            return 0; // Pesan sebelum WM_INITDIALOG.
        }
        // SAFETY: state hidup selama dialog ada dan hanya dipakai di thread dialog ini. Referensi bersama ini tidak
        // dipakai lagi setelah take_secret di bawah, yang mengubah state lewat pointer.
        let current = unsafe { &*state };
        let palette = &current.colors.palette;
        match message {
            WM_COMMAND => {
                let id = (wparam.0 & 0xffff) as i32;
                let notification = ((wparam.0 >> 16) & 0xffff) as u32;
                if id == EDIT_ID && (notification == EN_SETFOCUS || notification == EN_KILLFOCUS) {
                    // Garis kolom berganti warna saat fokus berpindah.
                    if let Some(field) = current.field {
                        let area = grow(field, scale(2, current.dpi));
                        // SAFETY: dialog masih hidup, dan area hidup selama panggilan.
                        let _ =
                            unsafe { InvalidateRect(Some(dialog), Some(&raw const area), true) };
                    }
                    if notification == EN_SETFOCUS {
                        set_default(dialog, IDOK.0);
                    }
                    return 0;
                }
                if notification == BN_SETFOCUS {
                    // Windows tidak memindahkan tombol default ke tombol BS_OWNERDRAW yang difokus, sehingga Enter
                    // tetap menekan tombol default awal walaupun user sudah memilih tombol lain dengan Tab.
                    set_default(dialog, id);
                    return 0;
                }
                // Klik kedua yang cepat dikirim sebagai klik ganda, dan tetap berarti satu tekanan.
                if id == REVEAL_ID && [BN_CLICKED, BN_DOUBLECLICKED].contains(&notification) {
                    toggle_reveal(dialog, current);
                    return 1;
                }
                // BS_NOTIFY juga mengirim notifikasi lain, misalnya kehilangan fokus. Enter dan Escape bernilai sama
                // dengan BN_CLICKED.
                if notification != BN_CLICKED {
                    return 0;
                }
                if [IDOK.0, IDCANCEL.0, IDYES.0, IDNO.0].contains(&id) {
                    if current.kind == Kind::Secret {
                        let secret = take_secret(dialog);
                        if id == IDOK.0 {
                            // SAFETY: lihat di atas. take_secret, yang memanggil procedure ini lagi lewat pesan
                            // kontrol, sudah selesai.
                            unsafe { (*state).secret = secret };
                        }
                    }
                    // SAFETY: dialog adalah window modal yang sedang memanggil procedure ini.
                    let _ = unsafe { EndDialog(dialog, id as isize) };
                    return 1;
                }
                0
            }
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT => {
                let (brush, background) = if message == WM_CTLCOLOREDIT {
                    (current.colors.field, palette.field)
                } else {
                    (current.colors.background, palette.background)
                };
                let hdc = HDC(wparam.0 as *mut c_void);
                // SAFETY: untuk pesan ini wparam adalah HDC milik kontrol yang akan digambar.
                unsafe {
                    SetTextColor(hdc, color(palette.foreground));
                    SetBkColor(hdc, color(background));
                }
                brush.0 as isize
            }
            WM_DRAWITEM => {
                // SAFETY: untuk WM_DRAWITEM, lparam menunjuk DRAWITEMSTRUCT yang hidup selama pesan diproses.
                let item = unsafe { &*(lparam.0 as *const DRAWITEMSTRUCT) };
                draw_button(item, current);
                1
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                // SAFETY: dialog sedang memproses WM_PAINT-nya sendiri; BeginPaint dipasangkan dengan EndPaint.
                unsafe {
                    let hdc = BeginPaint(dialog, &raw mut paint);
                    if let Some(field) = current.field {
                        let focused =
                            GetDlgItem(Some(dialog), EDIT_ID).is_ok_and(|edit| GetFocus() == edit);
                        let (line, width) = if focused {
                            (palette.accent, scale(2, current.dpi))
                        } else {
                            (palette.border, scale(1, current.dpi).max(1))
                        };
                        round_rect(hdc, field, palette.field, line, width, current);
                    }
                    let _ = EndPaint(dialog, &raw const paint);
                }
                1
            }
            _ => 0,
        }
    }

    /// Memperlihatkan isi kolom secret, atau menyembunyikannya lagi. Fokus kembali ke kolom supaya user bisa langsung
    /// memperbaiki isinya, dan Enter kembali berarti kirim.
    fn toggle_reveal(dialog: HWND, state: &State) {
        // SAFETY: dialog dan kontrolnya masih hidup di thread ini, dan teks label hidup selama panggilan.
        unsafe {
            let (Ok(edit), Ok(button)) = (
                GetDlgItem(Some(dialog), EDIT_ID),
                GetDlgItem(Some(dialog), REVEAL_ID),
            ) else {
                return;
            };
            let hidden = state.mask.get() == 0;
            let mask = if hidden {
                state
                    .mask
                    .set(SendMessageW(edit, EM_GETPASSWORDCHAR, None, None).0 as usize);
                0
            } else {
                state.mask.take()
            };
            SendMessageW(edit, EM_SETPASSWORDCHAR, Some(WPARAM(mask)), None);
            let _ = InvalidateRect(Some(edit), None, true);
            let _ = SetWindowTextW(button, &state.reveal[usize::from(hidden)]);
            let _ = InvalidateRect(Some(button), None, true);
            let _ = SetFocus(Some(edit));
        }
    }

    /// Tombol yang ditekan Enter.
    fn set_default(dialog: HWND, id: i32) {
        // SAFETY: dialog masih hidup dan milik thread ini; pesannya tidak membawa pointer.
        unsafe { SendMessageW(dialog, DM_SETDEFID, Some(WPARAM(id as usize)), None) };
    }

    /// Menyusun ukuran dan posisi isi dialog. `true` kalau fokus sudah dipindah sendiri.
    fn init(dialog: HWND, state: &mut State) -> bool {
        // SAFETY: dialog dan kontrolnya baru dibuat di thread ini. Kegagalan di sini hanya memengaruhi tampilan.
        unsafe {
            state.dpi = GetDpiForWindow(dialog).max(96);
            let dpi = state.dpi;
            let font = HFONT(SendMessageW(dialog, WM_GETFONT, None, None).0 as *mut c_void);
            let label = GetDlgItem(Some(dialog), LABEL_ID).ok();
            let (label_height, line_height) = measure(dialog, label, font, label_width(dpi), dpi);
            let layout = layout(dpi, label_height, line_height, state.kind == Kind::Secret);

            place(label, layout.label);
            let edit = GetDlgItem(Some(dialog), EDIT_ID).ok();
            if let (Some(edit), Some((field, area))) = (edit, layout.field) {
                place(Some(edit), area);
                SendMessageW(edit, EM_SETLIMITTEXT, Some(WPARAM(MAX_LENGTH)), None);
                state.field = Some(rect(field));
            }
            if let Some(area) = layout.reveal {
                place(GetDlgItem(Some(dialog), REVEAL_ID).ok(), area);
            }
            let order = match state.kind {
                Kind::Secret => [IDOK.0, IDCANCEL.0],
                Kind::Confirm => [IDYES.0, IDNO.0],
            };
            for (id, area) in order.into_iter().zip(layout.buttons) {
                place(GetDlgItem(Some(dialog), id).ok(), area);
            }
            resize(dialog, state.owner, &layout, dpi);
            caption(dialog, &state.colors.palette);
            let _ = SetForegroundWindow(dialog);

            if state.kind == Kind::Confirm {
                set_default(dialog, IDNO.0);
                if let Ok(no) = GetDlgItem(Some(dialog), IDNO.0) {
                    let _ = SetFocus(Some(no));
                    return true;
                }
            }
            false
        }
    }

    /// Tinggi teks pesan saat dibungkus selebar `width`, dan tinggi satu baris.
    ///
    /// # Safety
    /// `dialog` adalah window yang hidup di thread ini.
    unsafe fn measure(
        dialog: HWND,
        label: Option<HWND>,
        font: HFONT,
        width: i32,
        dpi: u32,
    ) -> (i32, i32) {
        // SAFETY: dipanggil dengan syarat di atas; DC dilepas lagi di akhir.
        unsafe {
            let mut text = label.map(window_text).unwrap_or_default();
            let hdc = GetDC(Some(dialog));
            let old = SelectObject(hdc, font.into());
            let mut area = RECT {
                right: width,
                ..RECT::default()
            };
            DrawTextW(hdc, &mut text, &raw mut area, TEXT_FORMAT_CALC);
            let mut line = RECT::default();
            let mut sample: Vec<u16> = "Ag".encode_utf16().collect();
            // Satu baris tanpa pembungkusan: dengan DT_WORDBREAK dan lebar 0 tingginya bisa 0, dan kolom edit setinggi 0
            // tidak menampilkan apa pun.
            DrawTextW(
                hdc,
                &mut sample,
                &raw mut line,
                DT_SINGLELINE | DT_NOPREFIX | DT_CALCRECT,
            );
            SelectObject(hdc, old);
            ReleaseDC(Some(dialog), hdc);
            let line_height = line.bottom.max(scale(MIN_LINE_HEIGHT, dpi));
            (area.bottom.max(line_height), line_height)
        }
    }

    const TEXT_FORMAT_CALC: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT =
        windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT(TEXT_FORMAT | DT_CALCRECT.0);

    fn window_text(window: HWND) -> Vec<u16> {
        // SAFETY: buffer hidup selama panggilan dan panjangnya diberikan ke GetWindowTextW.
        unsafe {
            let length = usize::try_from(GetWindowTextLengthW(window)).unwrap_or(0);
            let mut text = vec![0u16; length + 1];
            let copied = usize::try_from(GetWindowTextW(window, &mut text)).unwrap_or(0);
            text.truncate(copied);
            text
        }
    }

    fn place(control: Option<HWND>, area: Area) {
        let Some(control) = control else { return };
        // SAFETY: control adalah anak dialog di thread ini.
        let _ = unsafe { MoveWindow(control, area.x, area.y, area.width, area.height, false) };
    }

    /// Mengubah ukuran dialog sesuai isinya, lalu menaruhnya di tengah window pemilik.
    ///
    /// # Safety
    /// `dialog` adalah window yang hidup di thread ini.
    unsafe fn resize(dialog: HWND, owner: HWND, layout: &Layout, dpi: u32) {
        // SAFETY: dipanggil dengan syarat di atas; semua RECT hidup selama panggilan.
        unsafe {
            let style = WINDOW_STYLE(GetWindowLongW(dialog, GWL_STYLE) as u32);
            let ex_style = WINDOW_EX_STYLE(GetWindowLongW(dialog, GWL_EXSTYLE) as u32);
            let mut frame = RECT {
                right: layout.width,
                bottom: layout.height,
                ..RECT::default()
            };
            let _ = AdjustWindowRectExForDpi(&raw mut frame, style, false, ex_style, dpi);
            let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);

            let mut around = RECT::default();
            if owner.is_invalid() || GetWindowRect(owner, &raw mut around).is_err() {
                let _ = GetWindowRect(dialog, &raw mut around);
            }
            let x = around.left + (around.right - around.left - width) / 2;
            let y = around.top + (around.bottom - around.top - height) / 3;
            let _ = SetWindowPos(dialog, None, x, y, width, height, SWP_NOZORDER);
        }
    }

    /// Judul window berwarna tema. Atribut warna hanya ada di Windows 11; di Windows 10 cukup mode gelapnya.
    ///
    /// # Safety
    /// `dialog` adalah window yang hidup di thread ini.
    unsafe fn caption(dialog: HWND, palette: &Palette) {
        let set = |attribute: DWMWINDOWATTRIBUTE, value: u32| {
            // SAFETY: value hidup selama panggilan, dan ukurannya sesuai atribut yang berisi BOOL atau COLORREF.
            let _ = unsafe {
                DwmSetWindowAttribute(
                    dialog,
                    attribute,
                    (&raw const value).cast(),
                    size_of::<u32>() as u32,
                )
            };
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, u32::from(palette.dark));
        set(DWMWA_CAPTION_COLOR, color(palette.background).0);
        set(DWMWA_TEXT_COLOR, color(palette.foreground).0);
        set(DWMWA_BORDER_COLOR, color(palette.border).0);
    }

    /// Ikon mata, atau mata dicoret selama isinya terlihat.
    fn draw_reveal(item: &DRAWITEMSTRUCT, state: &State, pressed: bool, focused: bool) {
        let palette = &state.colors.palette;
        let fill = if pressed {
            palette.field.mix(palette.foreground, 0.15)
        } else {
            palette.field
        };
        let (line, width) = if focused {
            (palette.accent, scale(2, state.dpi))
        } else {
            (fill, scale(1, state.dpi).max(1))
        };
        let look = Look {
            flat: state.flat,
            crossed: state.mask.get() != 0,
            line: palette.foreground,
            accent: if palette.dark {
                ICON_ACCENT_DARK
            } else {
                ICON_ACCENT_LIGHT
            },
        };
        let (hdc, area) = (item.hDC, item.rcItem);
        // SAFETY: hDC berlaku selama WM_DRAWITEM diproses.
        unsafe {
            let _ = FillRect(hdc, &raw const area, state.colors.field);
            round_rect(hdc, area, fill, line, width, state);
        }
        state.gdi_plus.draw(hdc, area, scale(16, state.dpi), &look);
    }

    fn draw_button(item: &DRAWITEMSTRUCT, state: &State) {
        let palette = &state.colors.palette;
        let id = item.CtlID as i32;
        let primary = id == IDOK.0 || id == IDNO.0;
        let pressed = item.itemState.0 & ODS_SELECTED.0 != 0;
        let focused =
            item.itemState.0 & ODS_FOCUS.0 != 0 && !item.itemState.0 & ODS_NOFOCUSRECT.0 != 0;
        if id == REVEAL_ID {
            draw_reveal(item, state, pressed, focused);
            return;
        }

        let (fill, text) = if primary {
            (palette.accent, palette.on_accent)
        } else {
            (palette.background, palette.foreground)
        };
        let fill = if pressed { fill.mix(text, 0.15) } else { fill };
        let mut line = if primary {
            palette.accent
        } else if id == IDYES.0 {
            palette.danger
        } else {
            palette.border
        };
        let mut width = scale(1, state.dpi).max(1);
        if focused {
            line = if primary {
                palette.foreground
            } else {
                palette.accent
            };
            width = scale(2, state.dpi);
        }

        let hdc = item.hDC;
        let area = item.rcItem;
        // SAFETY: hDC dan hwndItem berlaku selama WM_DRAWITEM diproses; objek GDI yang dipilih dikembalikan.
        unsafe {
            let _ = FillRect(hdc, &raw const area, state.colors.background);
            round_rect(hdc, area, fill, line, width, state);
            let font = HFONT(SendMessageW(item.hwndItem, WM_GETFONT, None, None).0 as *mut c_void);
            let old = SelectObject(hdc, font.into());
            SetBkMode(hdc, TRANSPARENT);
            SetTextColor(hdc, color(text));
            let mut label = window_text(item.hwndItem);
            let mut area = area;
            DrawTextW(
                hdc,
                &mut label,
                &raw mut area,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(hdc, old);
        }
    }

    /// Kotak bersudut bulat dengan garis di sisi dalamnya.
    ///
    /// # Safety
    /// `hdc` berlaku selama panggilan.
    unsafe fn round_rect(hdc: HDC, area: RECT, fill: Rgb, line: Rgb, width: i32, state: &State) {
        let diameter = scale(i32::from(state.colors.palette.radius) * 2, state.dpi);
        // SAFETY: dipanggil dengan syarat di atas; brush dan pen dibuat di sini lalu dibebaskan setelah dilepas.
        unsafe {
            let brush = CreateSolidBrush(color(fill));
            let pen = CreatePen(PS_INSIDEFRAME, width, color(line));
            let old_brush = SelectObject(hdc, HGDIOBJ::from(brush));
            let old_pen = SelectObject(hdc, HGDIOBJ::from(pen));
            let _ = RoundRect(
                hdc,
                area.left,
                area.top,
                area.right,
                area.bottom,
                diameter,
                diameter,
            );
            SelectObject(hdc, old_brush);
            SelectObject(hdc, old_pen);
            let _ = DeleteObject(brush.into());
            let _ = DeleteObject(pen.into());
        }
    }

    fn rect(area: Area) -> RECT {
        RECT {
            left: area.x,
            top: area.y,
            right: area.x + area.width,
            bottom: area.y + area.height,
        }
    }

    fn grow(area: RECT, by: i32) -> RECT {
        RECT {
            left: area.left - by,
            top: area.top - by,
            right: area.right + by,
            bottom: area.bottom + by,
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

    /// `DLGTEMPLATE` di memori. Ukuran dan posisi kontrol diatur ulang dalam px di [`init`], setelah tinggi teks
    /// pesannya diketahui.
    fn template(title: &str, message: &str, kind: Kind, buttons: &[(i32, &str)]) -> Vec<u32> {
        let mut t = Template::default();
        let style = (DS_MODALFRAME | DS_SETFONT | DS_CENTER) as u32
            | (WS_POPUP | WS_CAPTION | WS_SYSMENU).0;
        let with_field = kind == Kind::Secret;
        t.u32(style);
        t.u32(0);
        // Teks pesan, kolom, lalu tombol.
        t.u16(1 + u16::from(with_field) + buttons.len() as u16);
        t.rect(0, 0, 240, 90);
        t.u16(0); // Tanpa menu.
        t.u16(0); // Class dialog bawaan.
        t.text(title);
        t.u16(9);
        t.text("Segoe UI");

        let visible = WS_CHILD | WS_VISIBLE;
        let label = visible | WINDOW_STYLE(LABEL_STYLE);
        t.control(CLASS_STATIC, label, LABEL_ID, message);
        if with_field {
            let edit = visible | WS_TABSTOP | WINDOW_STYLE((ES_PASSWORD | ES_AUTOHSCROLL) as u32);
            t.control(CLASS_EDIT, edit, EDIT_ID, "");
        }
        let button = visible | WS_TABSTOP | WINDOW_STYLE((BS_OWNERDRAW | BS_NOTIFY) as u32);
        for (id, text) in buttons {
            t.control(CLASS_BUTTON, button, *id, text);
        }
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

        /// Ukurannya 0 di sini; diatur di [`init`].
        fn control(&mut self, class: u16, style: WINDOW_STYLE, id: i32, text: &str) {
            self.align();
            self.u32(style.0);
            self.u32(0);
            self.rect(0, 0, 0, 0);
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

#[cfg(test)]
mod palette_tests {
    use super::*;

    #[test]
    fn hanya_hex_enam_digit_yang_diterima() {
        assert_eq!(Rgb::parse("#4B9eff"), Some(Rgb(0x4b, 0x9e, 0xff)));
        for bukan in [
            "4b9eff", "#4b9ef", "#4b9effa", "#+f+f+f", "#gggggg", "#ééé", "",
        ] {
            assert_eq!(Rgb::parse(bukan), None, "{bukan}");
        }
    }

    #[test]
    fn kontras_hitam_putih_dua_puluh_satu() {
        let kontras = Rgb(0, 0, 0).contrast(Rgb(255, 255, 255));
        assert!((kontras - 21.0).abs() < 0.01);
    }

    #[test]
    fn palet_bawaan_terbaca() {
        assert_eq!(Palette::DARK.readable(), Ok(Palette::DARK));
        assert_eq!(Palette::LIGHT.readable(), Ok(Palette::LIGHT));
    }

    #[test]
    fn teks_yang_menyatu_dengan_latar_ditolak() {
        let samar = Palette {
            foreground: Rgb(0x20, 0x22, 0x26),
            ..Palette::DARK
        };
        assert_eq!(samar.readable(), Err(Palette::DARK));
        let kolom_samar = Palette {
            field: Rgb(0x1f, 0x23, 0x28),
            ..Palette::LIGHT
        };
        assert_eq!(kolom_samar.readable(), Err(Palette::LIGHT));
        let tombol_samar = Palette {
            on_accent: Palette::DARK.accent,
            ..Palette::DARK
        };
        assert_eq!(tombol_samar.readable(), Err(Palette::DARK));
    }

    #[test]
    fn radius_dibatasi() {
        let bulat = Palette {
            radius: 200,
            ..Palette::DARK
        };
        assert_eq!(
            bulat.readable().map(|palette| palette.radius),
            Ok(MAX_RADIUS)
        );
    }

    #[test]
    fn susunan_mengikuti_tinggi_pesan_dan_dpi() {
        let pendek = layout(96, 16, 16, true);
        let panjang = layout(96, 64, 16, true);
        assert_eq!(panjang.height - pendek.height, 48);
        assert_eq!(pendek.width, WIDTH);

        let (kotak, edit) = pendek.field.unwrap_or_else(|| panic!("kolom tidak ada"));
        assert!(kotak.y >= pendek.label.y + pendek.label.height);
        assert!(edit.y > kotak.y && edit.y + edit.height < kotak.y + kotak.height);
        let [kiri, kanan] = pendek.buttons;
        assert!(kiri.x + kiri.width < kanan.x);
        assert!(kanan.y >= kotak.y + kotak.height);
        assert_eq!(kanan.x + kanan.width, WIDTH - PADDING);
        let mata = pendek.reveal.unwrap_or_else(|| panic!("tombol tidak ada"));
        assert!(edit.x + edit.width <= mata.x);
        assert!(mata.x + mata.width < kotak.x + kotak.width);
        assert!(mata.y > kotak.y && mata.y + mata.height < kotak.y + kotak.height);

        let besar = layout(192, 32, 32, false);
        assert_eq!(besar.width, WIDTH * 2);
        assert!(besar.field.is_none() && besar.reveal.is_none());
    }
}

#[cfg(target_os = "macos")]
#[cfg(test)]
mod macos_tests {
    use objc2_foundation::NSString;

    use super::macos_impl::utf8;
    use super::to_utf8;

    #[test]
    fn isi_kolom_kembali_sebagai_utf8() {
        let text = NSString::from_str("pässwörd palsu 日本 😀");
        assert_eq!(*utf8(&text), *"pässwörd palsu 日本 😀".as_bytes());
        assert!(utf8(&NSString::new()).is_empty());
    }

    #[test]
    fn konversi_utf8_tidak_merealokasi_buffer() {
        let text: Vec<u16> = "日".repeat(200).encode_utf16().collect();
        let bytes = to_utf8(&text);
        assert_eq!(bytes.len(), 600);
        assert_eq!(bytes.capacity(), 600);
    }
}

#[cfg(windows)]
#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::{HWND, RECT, WPARAM};
    use windows::Win32::UI::Controls::EM_GETPASSWORDCHAR;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_RETURN, VK_TAB};
    use windows::Win32::UI::WindowsAndMessaging::{
        DM_GETDEFID, FindWindowW, GUITHREADINFO, GetDlgCtrlID, GetDlgItem, GetGUIThreadInfo,
        GetWindowRect, GetWindowThreadProcessId, IDCANCEL, IDNO, IDOK, IDYES, IsWindowVisible,
        PostMessageW, SendMessageW, SetWindowTextW, WM_COMMAND, WM_KEYDOWN,
    };
    use windows::core::{HSTRING, PCWSTR};

    use super::windows_impl::{EDIT_ID, REVEAL_ID};
    use super::*;

    /// Membuka dialog sungguhan, mengisi kolomnya, lalu menekan tombol `button`.
    fn answer(name: &str, text: &str, button: i32) -> Option<Zeroizing<Vec<u8>>> {
        // SAFETY: dialog masih terbuka saat dipanggil.
        answer_with(name, text, |window| unsafe { press(window, button) })
    }

    fn answer_with(name: &str, text: &str, act: impl FnOnce(HWND)) -> Option<Zeroizing<Vec<u8>>> {
        let title = format!("Uji TermUL {name} {}", std::process::id());
        let dialog_title = title.clone();
        let dialog = thread::spawn(move || {
            let prompt = Prompt {
                title: &dialog_title,
                message: "Dialog ini dibuat oleh test.",
                accept: "Lanjut",
                reject: "Batal",
                palette: Palette::DARK,
            };
            let reveal = Reveal {
                show: "Tampilkan",
                hide: "Sembunyikan",
                flat: false,
            };
            ask_secret(0, prompt, reveal)
        });

        let window = find(&HSTRING::from(title));
        // SAFETY: window ditemukan dan tetap ada sampai tombolnya ditekan di bawah.
        unsafe {
            let edit = GetDlgItem(Some(window), EDIT_ID).unwrap();
            // Kolom setinggi 0 tetap menerima ketikan, tetapi isinya tidak terlihat.
            let mut area = RECT::default();
            GetWindowRect(edit, &raw mut area).unwrap();
            assert!(
                area.bottom - area.top >= 10,
                "kolom terlalu pendek: {area:?}"
            );
            SetWindowTextW(edit, &HSTRING::from(text)).unwrap();
        }
        act(window);
        dialog.join().unwrap().unwrap()
    }

    /// Membuka pertanyaan ya/tidak, mengembalikan tombol default-nya, lalu menekan `button`.
    fn confirm(name: &str, button: i32) -> (i32, bool) {
        // SAFETY: dialog masih terbuka saat dipanggil.
        confirm_with(name, |window| unsafe { press(window, button) })
    }

    fn confirm_with(name: &str, act: impl FnOnce(HWND)) -> (i32, bool) {
        let title = format!("Uji TermUL tanya {name} {}", std::process::id());
        let dialog_title = title.clone();
        let dialog = thread::spawn(move || {
            let prompt = Prompt {
                title: &dialog_title,
                message: "Pertanyaan dari test.",
                accept: "Ya",
                reject: "Tidak",
                palette: Palette::LIGHT,
            };
            confirm_risky(0, prompt)
        });

        let window = find(&HSTRING::from(title));
        // SAFETY: window ditemukan dan tetap ada sampai tombolnya ditekan di bawah.
        let default = unsafe { (SendMessageW(window, DM_GETDEFID, None, None).0 & 0xffff) as i32 };
        act(window);
        (default, dialog.join().unwrap().unwrap())
    }

    /// # Safety
    /// `window` adalah dialog yang masih terbuka.
    unsafe fn press(window: HWND, button: i32) {
        let id = WPARAM(usize::try_from(button).unwrap());
        // SAFETY: sesuai syarat fungsi ini.
        unsafe { PostMessageW(Some(window), WM_COMMAND, id, Default::default()).unwrap() };
    }

    /// Menunggu fokus sampai di kontrol `id`, lalu menekan `key` di sana.
    fn key(window: HWND, id: i32, key: VIRTUAL_KEY) {
        let started = Instant::now();
        loop {
            let mut info = GUITHREADINFO {
                cbSize: size_of::<GUITHREADINFO>() as u32,
                ..Default::default()
            };
            // SAFETY: window adalah dialog yang masih terbuka, dan info hidup selama panggilan.
            unsafe {
                let thread = GetWindowThreadProcessId(window, None);
                GetGUIThreadInfo(thread, &raw mut info).unwrap();
                if !info.hwndFocus.is_invalid() && GetDlgCtrlID(info.hwndFocus) == id {
                    let code = WPARAM(usize::from(key.0));
                    PostMessageW(Some(info.hwndFocus), WM_KEYDOWN, code, Default::default())
                        .unwrap();
                    return;
                }
            }
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "fokus tidak sampai di kontrol {id}"
            );
            thread::sleep(Duration::from_millis(10));
        }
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
    fn enter_menekan_tombol_yang_dipilih_dengan_tab() {
        let tanya = |name: &str, keys: &[(i32, VIRTUAL_KEY)]| {
            confirm_with(name, |window| {
                for (id, code) in keys {
                    key(window, *id, *code);
                }
            })
            .1
        };
        assert!(!tanya("enter", &[(IDNO.0, VK_RETURN)]));
        assert!(tanya("tab", &[(IDNO.0, VK_TAB), (IDYES.0, VK_RETURN)]));
        let kembali = [(IDNO.0, VK_TAB), (IDYES.0, VK_TAB), (IDNO.0, VK_RETURN)];
        assert!(!tanya("tab dua kali", &kembali));
    }

    #[test]
    fn isian_terlihat_hanya_selama_diminta() {
        let secret = answer_with("lihat", "palsu", |window| {
            // SAFETY: dialog masih terbuka, dan SendMessageW menunggu sampai pesannya selesai diproses.
            let (mask, toggle) = unsafe {
                let edit = GetDlgItem(Some(window), EDIT_ID).unwrap();
                let click = WPARAM(REVEAL_ID as usize);
                (
                    move || SendMessageW(edit, EM_GETPASSWORDCHAR, None, None).0,
                    move || SendMessageW(window, WM_COMMAND, Some(click), None),
                )
            };
            let hidden = mask();
            assert_ne!(hidden, 0, "tersembunyi di awal");
            toggle();
            assert_eq!(mask(), 0);
            toggle();
            assert_eq!(mask(), hidden);
            // Enter di tombolnya memperlihatkan isi, tidak mengirimnya. Sesudahnya fokus kembali ke kolom.
            key(window, EDIT_ID, VK_TAB);
            key(window, REVEAL_ID, VK_RETURN);
            key(window, EDIT_ID, VK_RETURN);
        });
        assert_eq!(**secret.as_ref().unwrap(), *b"palsu");
    }

    #[test]
    fn enter_di_tombol_batal_tidak_mengirim_secret() {
        let isi = |name: &str, keys: &[(i32, VIRTUAL_KEY)]| {
            answer_with(name, "palsu", |window| {
                for (id, code) in keys {
                    key(window, *id, *code);
                }
            })
        };
        let batal = [
            (EDIT_ID, VK_TAB),
            (REVEAL_ID, VK_TAB),
            (IDOK.0, VK_TAB),
            (IDCANCEL.0, VK_RETURN),
        ];
        assert!(isi("tab batal", &batal).is_none());
        // Kembali ke kolom: Enter mengirim lagi, bukan membatalkan.
        let kolom = [
            (EDIT_ID, VK_TAB),
            (REVEAL_ID, VK_TAB),
            (IDOK.0, VK_TAB),
            (IDCANCEL.0, VK_TAB),
            (EDIT_ID, VK_RETURN),
        ];
        assert_eq!(**isi("tab kolom", &kolom).as_ref().unwrap(), *b"palsu");
    }

    #[test]
    fn pertanyaan_berisiko_bawaannya_tidak() {
        assert_eq!(confirm("ya", IDYES.0), (IDNO.0, true));
        assert_eq!(confirm("tidak", IDNO.0), (IDNO.0, false));
        // Escape dan tombol tutup mengirim IDCANCEL.
        assert_eq!(confirm("tutup", IDCANCEL.0), (IDNO.0, false));
    }

    #[test]
    fn konversi_utf8_tidak_merealokasi_buffer() {
        let text: Vec<u16> = "日".repeat(200).encode_utf16().collect();

        let bytes = to_utf8(&text);

        assert_eq!(bytes.len(), 600);
        assert_eq!(bytes.capacity(), 600);
    }
}
