//! Window utama: tombol title bar, Snap Layouts, dan efek latar.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::window::{Effect, EffectsBuilder};
use tauri::{App, DragDropEvent, Manager, State, Theme, WebviewWindow, WindowEvent};
use termul_core::config::Backdrop;
#[cfg(windows)]
use termul_platform::blur;
#[cfg(windows)]
use termul_platform::snap::MaxButtonEvent;
use termul_platform::snap::{ButtonBounds, SnapButton};

use crate::instance::Instance;
use crate::prompts::window_handle;
use crate::sftp::Dropped;

/// Kalau UI gagal dimuat, window tetap ditampilkan supaya aplikasi tidak berjalan tanpa terlihat.
const SHOW_FALLBACK: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum WindowUiEvent {
    Maximized(bool),
    /// Hanya dikirim Snap Layouts di Windows.
    #[cfg_attr(not(windows), allow(dead_code))]
    MaxButton(MaxButtonLook),
    FileDrag(FileDrag),
    /// Tombol tutup, Alt+F4, atau taskbar. UI menanyakannya dulu, lalu menutup lewat [`WindowAction::Quit`].
    CloseRequested,
}

/// File dari aplikasi lain yang ditarik ke atas window. Posisinya dalam piksel fisik. Path-nya tetap di Rust.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FileDrag {
    Over { x: f64, y: f64 },
    Dropped { x: f64, y: f64, token: u32 },
    Left,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum MaxButtonLook {
    Normal,
    Hover,
    Pressed,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowAction {
    Minimize,
    ToggleMaximize,
    /// Sama dengan tombol tutup: UI menanyakannya dulu.
    Close,
    /// Sudah dikonfirmasi user.
    Quit,
    /// Mulai menyeret window dari title bar. Di Windows ini ditangani CSS `app-region`, yang tidak dikenal WebKit.
    StartDrag,
}

type UiChannel = Arc<Mutex<Option<Channel<WindowUiEvent>>>>;

pub struct WindowUi {
    started: Instant,
    channel: UiChannel,
    snap: Option<SnapButton>,
}

fn has_ui(channel: &UiChannel) -> bool {
    channel
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_some()
}

fn send(channel: &UiChannel, event: WindowUiEvent) {
    let channel = channel
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some(channel) = channel {
        // Gagal hanya kalau webview sudah ditutup.
        let _ = channel.send(event);
    }
}

pub fn setup(
    app: &App,
    started: Instant,
    instance: &Instance,
) -> Result<(), Box<dyn std::error::Error>> {
    let window = app
        .get_webview_window("main")
        .ok_or("Window utama tidak ditemukan")?;
    let channel = UiChannel::default();
    instance.mark(window_handle(&window));

    let events = Arc::clone(&channel);
    let main = window.clone();
    window.on_window_event(move |event| {
        let event = match event {
            WindowEvent::Resized(_) => {
                WindowUiEvent::Maximized(main.is_maximized().unwrap_or(false))
            }
            WindowEvent::DragDrop(event) => match file_drag(event, &main.state::<Dropped>()) {
                Some(drag) => WindowUiEvent::FileDrag(drag),
                None => return,
            },
            // Tanpa UI yang siap menjawab, window boleh langsung ditutup supaya aplikasi tidak tertahan.
            WindowEvent::CloseRequested { api, .. } => {
                if !has_ui(&events) {
                    return;
                }
                api.prevent_close();
                WindowUiEvent::CloseRequested
            }
            _ => return,
        };
        send(&events, event);
    });

    let snap = attach_snap(&window, Arc::clone(&channel));
    app.manage(WindowUi {
        started,
        channel,
        snap,
    });

    std::thread::spawn(move || {
        std::thread::sleep(SHOW_FALLBACK);
        if !window.is_visible().unwrap_or(true) {
            let _ = window.show();
        }
    });
    Ok(())
}

fn file_drag(event: &DragDropEvent, dropped: &Dropped) -> Option<FileDrag> {
    Some(match event {
        DragDropEvent::Enter { position, .. } | DragDropEvent::Over { position } => {
            FileDrag::Over {
                x: position.x,
                y: position.y,
            }
        }
        DragDropEvent::Drop { paths, position } => FileDrag::Dropped {
            x: position.x,
            y: position.y,
            token: dropped.keep(paths.clone()),
        },
        DragDropEvent::Leave => FileDrag::Left,
        _ => return None,
    })
}

#[cfg(windows)]
fn attach_snap(window: &WebviewWindow, channel: UiChannel) -> Option<SnapButton> {
    let hwnd = window.hwnd().ok()?.0 as isize;
    let target = window.clone();
    let attached = SnapButton::attach(hwnd, move |event| {
        let look = match event {
            MaxButtonEvent::Normal => MaxButtonLook::Normal,
            MaxButtonEvent::Hover => MaxButtonLook::Hover,
            MaxButtonEvent::Pressed => MaxButtonLook::Pressed,
            MaxButtonEvent::Click => {
                let _ = toggle_maximize(&target);
                return;
            }
        };
        send(&channel, WindowUiEvent::MaxButton(look));
    });
    // Tanpa Snap, tombol maximize tetap berfungsi sebagai tombol biasa di webview.
    attached
        .inspect_err(|error| log::warn!("Snap Layouts tidak terpasang: {error}"))
        .ok()
}

#[cfg(not(windows))]
fn attach_snap(_window: &WebviewWindow, _channel: UiChannel) -> Option<SnapButton> {
    None
}

fn toggle_maximize(window: &WebviewWindow) -> tauri::Result<()> {
    if window.is_maximized()? {
        window.unmaximize()
    } else {
        window.maximize()
    }
}

/// Dipanggil setelah UI pertama kali tergambar. Mengembalikan milidetik sejak proses mulai.
#[tauri::command]
pub fn window_ready(
    window: WebviewWindow,
    ui: State<'_, WindowUi>,
    on_event: Channel<WindowUiEvent>,
) -> Result<u64, String> {
    *ui.channel.lock().unwrap_or_else(PoisonError::into_inner) = Some(on_event);
    window
        .show()
        .map_err(|_| "Window gagal ditampilkan".to_owned())?;
    send(
        &ui.channel,
        WindowUiEvent::Maximized(window.is_maximized().unwrap_or(false)),
    );
    Ok(u64::try_from(ui.started.elapsed().as_millis()).unwrap_or(u64::MAX))
}

#[tauri::command]
pub fn window_action(window: WebviewWindow, action: WindowAction) -> Result<(), String> {
    match action {
        WindowAction::Minimize => window.minimize(),
        WindowAction::ToggleMaximize => toggle_maximize(&window),
        WindowAction::Close => window.close(),
        WindowAction::Quit => window.destroy(),
        WindowAction::StartDrag => window.start_dragging(),
    }
    .map_err(|_| "Aksi window gagal".to_owned())
}

/// Posisi tombol maximize dalam piksel fisik. Dikirim ulang setiap kali layout atau skala berubah.
#[tauri::command]
pub fn window_max_button_bounds(ui: State<'_, WindowUi>, x: i32, y: i32, width: i32, height: i32) {
    if let Some(snap) = &ui.snap {
        let bounds = ButtonBounds {
            x,
            y,
            width,
            height,
        };
        if let Err(error) = snap.set_bounds(bounds) {
            log::warn!("Area Snap Layouts gagal dipindah: {error}");
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColorScheme {
    Dark,
    Light,
}

/// Bagian yang digambar Windows (bingkai, mica, acrylic) mengikuti tema terang atau gelap.
#[tauri::command]
pub fn window_color_scheme(window: WebviewWindow, scheme: ColorScheme) -> Result<(), String> {
    let theme = match scheme {
        ColorScheme::Dark => Theme::Dark,
        ColorScheme::Light => Theme::Light,
    };
    window
        .set_theme(Some(theme))
        .map_err(|_| "Tema window gagal diganti".to_owned())
}

#[tauri::command]
pub fn window_backdrop(window: WebviewWindow, backdrop: Backdrop) -> Result<(), String> {
    // Efek lama dilepas dulu: accent dan backdrop DWM adalah dua mekanisme yang bisa menyala bersamaan.
    window
        .set_effects(None)
        .and_then(|()| match backdrop {
            Backdrop::None => Ok(()),
            Backdrop::Blur => enable_blur(&window),
            Backdrop::Acrylic => apply_effect(&window, Effect::Acrylic),
            Backdrop::Mica => apply_effect(&window, Effect::Mica),
        })
        .map_err(|_| "Efek latar gagal diganti".to_owned())
}

fn apply_effect(window: &WebviewWindow, effect: Effect) -> tauri::Result<()> {
    window.set_effects(EffectsBuilder::new().effect(effect).build())
}

#[cfg(windows)]
fn enable_blur(window: &WebviewWindow) -> tauri::Result<()> {
    let hwnd = window.hwnd()?.0 as isize;
    // Lewat antrean yang sama dengan set_effects, supaya pelepasan efek lama tidak menimpa blur ini.
    window.run_on_main_thread(move || {
        if let Err(error) = blur::set_blur(hwnd, true) {
            log::warn!("Blur tidak menyala: {error}");
        }
    })
}

#[cfg(not(windows))]
fn enable_blur(window: &WebviewWindow) -> tauri::Result<()> {
    apply_effect(window, Effect::Blur)
}
