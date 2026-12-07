//! Snap Layouts Windows 11 untuk tombol maximize yang digambar webview.
//!
//! Windows menampilkan Snap Layouts kalau window di bawah kursor menjawab `WM_NCHITTEST` dengan `HTMAXBUTTON`. Webview
//! menutupi window utama, jadi pertanyaan itu tidak pernah sampai ke sana. Karena itu sebuah child window tanpa gambar
//! ditaruh tepat di atas tombolnya, seperti yang dilakukan Windows Terminal. Akibatnya webview tidak menerima mouse di
//! area tombol, dan hover serta klik dilaporkan lewat callback.

/// Yang terjadi pada tombol maximize.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaxButtonEvent {
    Normal,
    Hover,
    Pressed,
    /// Tombol dilepas di atas tombol. Pemanggil yang melakukan maximize atau restore.
    Click,
}

#[derive(Debug, thiserror::Error)]
pub enum SnapError {
    #[error("Snap Layouts tidak didukung di OS ini")]
    Unsupported,
    #[error("Snap Layouts harus dipasang dari thread pemilik window")]
    WrongThread,
    #[error("Windows menolak memasang Snap Layouts")]
    Failed,
}

/// Area tombol dalam piksel fisik, relatif ke pojok kiri atas client area window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[cfg(windows)]
pub use windows_impl::SnapButton;

#[cfg(not(windows))]
pub use fallback::SnapButton;

#[cfg(not(windows))]
mod fallback {
    use super::{ButtonBounds, MaxButtonEvent, SnapError};

    /// Di OS lain tombol maximize ditangani webview seperti tombol biasa.
    #[derive(Debug)]
    pub struct SnapButton(());

    impl SnapButton {
        pub fn attach(
            _parent: isize,
            _on_event: impl Fn(MaxButtonEvent) + 'static,
        ) -> Result<Self, SnapError> {
            Err(SnapError::Unsupported)
        }

        pub fn set_bounds(&self, _bounds: ButtonBounds) -> Result<(), SnapError> {
            Err(SnapError::Unsupported)
        }
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::cell::Cell;
    use std::ffi::c_void;

    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::Controls::WM_MOUSELEAVE;
    use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CREATESTRUCTW, CreateWindowExW, DefWindowProcW, GWLP_USERDATA, GetParent,
        GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HTMAXBUTTON, HTTRANSPARENT,
        HWND_TOP, IsZoomed, RegisterClassExW, SM_CYFRAME, SWP_NOACTIVATE, SWP_SHOWWINDOW,
        SetWindowLongPtrW, SetWindowPos, WINDOW_EX_STYLE, WM_ERASEBKGND, WM_NCCREATE, WM_NCDESTROY,
        WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE,
        WM_NCMOUSEMOVE, WNDCLASSEXW, WS_CHILD, WS_CLIPSIBLINGS,
    };
    use windows::core::{PCWSTR, w};

    use super::{ButtonBounds, MaxButtonEvent, SnapError};

    const CLASS_NAME: PCWSTR = w!("TERMUL_SNAP_BUTTON");

    /// Child window di atas tombol maximize. Umurnya mengikuti window induk: Windows menghancurkannya bersama induknya.
    #[derive(Debug)]
    pub struct SnapButton {
        // Disimpan sebagai angka supaya bisa dipindah antar-thread; dipakai hanya untuk SetWindowPos.
        hwnd: isize,
    }

    struct State {
        on_event: Box<dyn Fn(MaxButtonEvent)>,
        last: Cell<MaxButtonEvent>,
    }

    impl State {
        /// Mengirim keadaan tombol hanya kalau berubah.
        fn set(&self, event: MaxButtonEvent) {
            if self.last.replace(event) != event {
                (self.on_event)(event);
            }
        }
    }

    impl SnapButton {
        /// Memasang tombol di window `parent` (HWND). Belum terlihat oleh mouse sampai [`SnapButton::set_bounds`].
        ///
        /// Harus dipanggil dari thread pemilik window. `on_event` dipanggil di thread yang sama.
        pub fn attach(
            parent: isize,
            on_event: impl Fn(MaxButtonEvent) + 'static,
        ) -> Result<Self, SnapError> {
            let parent = HWND(parent as *mut c_void);
            // SAFETY: kedua fungsi hanya membaca; HWND yang tidak valid menghasilkan 0.
            let same_thread =
                unsafe { GetWindowThreadProcessId(parent, None) == GetCurrentThreadId() };
            if !same_thread {
                return Err(SnapError::WrongThread);
            }

            // SAFETY: None berarti modul proses ini, yang selalu dimuat.
            let module = unsafe { GetModuleHandleW(None) }.map_err(|_| SnapError::Failed)?;
            let instance = HINSTANCE(module.0);
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: CLASS_NAME,
                ..Default::default()
            };
            // SAFETY: class dan string namanya valid selama panggilan. Pendaftaran ulang gagal tanpa efek, dan kegagalan
            // yang sebenarnya terlihat di CreateWindowExW.
            unsafe { RegisterClassExW(&class) };

            let state = Box::into_raw(Box::new(State {
                on_event: Box::new(on_event),
                last: Cell::new(MaxButtonEvent::Normal),
            }));
            // SAFETY: state adalah pointer Box yang valid. Kepemilikannya pindah ke window di WM_NCCREATE dan
            // dibebaskan di WM_NCDESTROY.
            let created = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    CLASS_NAME,
                    PCWSTR::null(),
                    WS_CHILD | WS_CLIPSIBLINGS,
                    0,
                    0,
                    0,
                    0,
                    Some(parent),
                    None,
                    Some(instance),
                    Some(state as *const c_void),
                )
            };
            // Kalau gagal, State sengaja tidak dibebaskan di sini: WM_NCDESTROY mungkin sudah membebaskannya, dan
            // kebocoran kecil sekali seumur proses lebih aman daripada double free.
            let hwnd = created.map_err(|_| SnapError::Failed)?;
            Ok(Self {
                hwnd: hwnd.0 as isize,
            })
        }

        /// Menaruh area Snap tepat di atas tombol. Boleh dipanggil dari thread mana pun.
        pub fn set_bounds(&self, bounds: ButtonBounds) -> Result<(), SnapError> {
            // SAFETY: HWND yang sudah dihancurkan membuat fungsi ini mengembalikan error.
            unsafe {
                SetWindowPos(
                    HWND(self.hwnd as *mut c_void),
                    Some(HWND_TOP),
                    bounds.x,
                    bounds.y,
                    bounds.width,
                    bounds.height,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
            }
            .map_err(|_| SnapError::Failed)
        }
    }

    extern "system" fn window_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            // SAFETY: untuk WM_NCCREATE, lparam menunjuk CREATESTRUCTW yang valid, dan lpCreateParams adalah pointer
            // State dari attach().
            unsafe {
                let create = &*(lparam.0 as *const CREATESTRUCTW);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, create.lpCreateParams as isize);
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
        }

        // SAFETY: GWLP_USERDATA milik class ini dan hanya diisi di WM_NCCREATE atau dikosongkan di WM_NCDESTROY.
        let state = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut State;
        if msg == WM_NCDESTROY {
            if !state.is_null() {
                // SAFETY: pointer berasal dari Box::into_raw. Dikosongkan dulu, jadi hanya dibebaskan sekali.
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                    drop(Box::from_raw(state));
                }
            }
            return default_proc(hwnd, msg, wparam, lparam);
        }
        // SAFETY: null atau State yang masih hidup; hanya diakses dari thread window dan selalu sebagai referensi bersama.
        let Some(state) = (unsafe { state.as_ref() }) else {
            return default_proc(hwnd, msg, wparam, lparam);
        };

        let on_button = wparam.0 == HTMAXBUTTON as usize;
        match msg {
            WM_NCHITTEST => {
                let y = i32::from((lparam.0 >> 16) as i16);
                if in_resize_border(hwnd, y) {
                    LRESULT(HTTRANSPARENT as isize)
                } else {
                    LRESULT(HTMAXBUTTON as isize)
                }
            }
            WM_NCMOUSEMOVE if on_button => {
                if state.last.get() != MaxButtonEvent::Pressed {
                    state.set(MaxButtonEvent::Hover);
                }
                track_leave(hwnd);
                default_proc(hwnd, msg, wparam, lparam)
            }
            WM_NCMOUSELEAVE | WM_MOUSELEAVE => {
                state.set(MaxButtonEvent::Normal);
                default_proc(hwnd, msg, wparam, lparam)
            }
            // Tidak diteruskan: DefWindowProc akan menggambar tombol gaya lama dan menahan mouse.
            WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if on_button => {
                state.set(MaxButtonEvent::Pressed);
                LRESULT(0)
            }
            WM_NCLBUTTONUP if on_button => {
                // Tombol yang ditekan di tempat lain lalu dilepas di sini bukan klik.
                if state.last.get() == MaxButtonEvent::Pressed {
                    state.set(MaxButtonEvent::Normal);
                    (state.on_event)(MaxButtonEvent::Click);
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            _ => default_proc(hwnd, msg, wparam, lparam),
        }
    }

    fn default_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        // SAFETY: argumen diteruskan apa adanya dari Windows.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// Tepi atas window tetap untuk resize, kecuali saat maximize.
    fn in_resize_border(hwnd: HWND, screen_y: i32) -> bool {
        let mut rect = RECT::default();
        // SAFETY: rect valid untuk ditulis; fungsi lain hanya membaca keadaan window milik proses ini.
        unsafe {
            let Ok(parent) = GetParent(hwnd) else {
                return false;
            };
            if IsZoomed(parent).as_bool() || GetWindowRect(hwnd, &mut rect).is_err() {
                return false;
            }
            screen_y < rect.top + GetSystemMetricsForDpi(SM_CYFRAME, GetDpiForWindow(hwnd))
        }
    }

    fn track_leave(hwnd: HWND) {
        let mut event = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
            dwFlags: TME_LEAVE | TME_NONCLIENT,
            hwndTrack: hwnd,
            dwHoverTime: 0,
        };
        // SAFETY: event valid selama panggilan. Kalau gagal, hanya efek hover yang tertinggal.
        let _ = unsafe { TrackMouseEvent(&mut event) };
    }

    #[cfg(test)]
    mod tests {
        use std::cell::RefCell;
        use std::rc::Rc;

        use windows::Win32::UI::WindowsAndMessaging::{
            DestroyWindow, SendMessageW, WS_OVERLAPPEDWINDOW,
        };

        use super::*;

        struct TestWindow(HWND);

        impl TestWindow {
            /// Window biasa yang tidak pernah ditampilkan.
            fn new() -> Self {
                // SAFETY: class "STATIC" selalu ada dan tidak ada pointer yang dikirim.
                let hwnd = unsafe {
                    CreateWindowExW(
                        WINDOW_EX_STYLE::default(),
                        w!("STATIC"),
                        PCWSTR::null(),
                        WS_OVERLAPPEDWINDOW,
                        100,
                        100,
                        600,
                        400,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                Self(hwnd.unwrap())
            }
        }

        impl Drop for TestWindow {
            fn drop(&mut self) {
                // SAFETY: window dibuat di thread ini.
                let _ = unsafe { DestroyWindow(self.0) };
            }
        }

        fn send(button: &SnapButton, msg: u32, wparam: usize, lparam: isize) -> isize {
            let hwnd = HWND(button.hwnd as *mut c_void);
            // SAFETY: pesan yang dikirim test tidak membawa pointer.
            unsafe { SendMessageW(hwnd, msg, Some(WPARAM(wparam)), Some(LPARAM(lparam))) }.0
        }

        fn hit(button: &SnapButton, offset_y: i32) -> isize {
            let mut rect = RECT::default();
            // SAFETY: rect valid untuk ditulis.
            unsafe { GetWindowRect(HWND(button.hwnd as *mut c_void), &mut rect) }.unwrap();
            let (x, y) = (rect.left + 5, rect.top + offset_y);
            send(
                button,
                WM_NCHITTEST,
                0,
                ((y as isize) << 16) | (x as isize & 0xFFFF),
            )
        }

        const BOUNDS: ButtonBounds = ButtonBounds {
            x: 400,
            y: 0,
            width: 46,
            height: 36,
        };

        #[test]
        fn melapor_sebagai_tombol_maximize_kecuali_di_tepi_resize() {
            let window = TestWindow::new();
            let button = SnapButton::attach(window.0.0 as isize, |_| {}).unwrap();
            button.set_bounds(BOUNDS).unwrap();

            assert_eq!(hit(&button, 20), HTMAXBUTTON as isize);
            assert_eq!(hit(&button, 0), HTTRANSPARENT as isize);
        }

        #[test]
        fn klik_hanya_dilaporkan_kalau_ditekan_dan_dilepas_di_tombol() {
            let window = TestWindow::new();
            let events = Rc::new(RefCell::new(Vec::new()));
            let sink = Rc::clone(&events);
            let button =
                SnapButton::attach(window.0.0 as isize, move |e| sink.borrow_mut().push(e))
                    .unwrap();
            let max = HTMAXBUTTON as usize;

            send(&button, WM_NCLBUTTONUP, max, 0);
            assert!(events.borrow().is_empty());

            send(&button, WM_NCLBUTTONDOWN, max, 0);
            send(&button, WM_NCLBUTTONUP, max, 0);
            assert_eq!(
                *events.borrow(),
                [
                    MaxButtonEvent::Pressed,
                    MaxButtonEvent::Normal,
                    MaxButtonEvent::Click
                ]
            );
        }

        #[test]
        fn callback_dibebaskan_bersama_window_induk() {
            let window = TestWindow::new();
            let alive = Rc::new(());
            let held = Rc::clone(&alive);
            let button = SnapButton::attach(window.0.0 as isize, move |_| {
                let _ = &held;
            })
            .unwrap();
            assert_eq!(Rc::strong_count(&alive), 2);

            drop(window);

            assert_eq!(Rc::strong_count(&alive), 1);
            assert!(button.set_bounds(BOUNDS).is_err());
        }

        #[test]
        fn window_milik_thread_lain_ditolak() {
            let window = TestWindow::new();
            let parent = window.0.0 as isize;

            let result = std::thread::spawn(move || SnapButton::attach(parent, |_| {}).map(|_| ()))
                .join()
                .unwrap();

            assert!(matches!(result, Err(SnapError::WrongThread)));
        }
    }
}
