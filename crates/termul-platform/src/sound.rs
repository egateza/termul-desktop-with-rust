//! Bunyi sistem, misalnya untuk bell terminal.

/// Bunyi "Default Beep" Windows, sama dengan `Toolkit.beep()` di versi Java. Mengikuti skema suara dan volume Windows,
/// dan diputar di latar belakang tanpa menunggu bunyinya selesai.
#[cfg(windows)]
pub fn beep() {
    use windows::Win32::System::Diagnostics::Debug::MessageBeep;
    use windows::Win32::UI::WindowsAndMessaging::MB_OK;

    // SAFETY: tanpa argumen pointer; hanya meminta Windows memutar bunyi sistem.
    // Kalau gagal (misalnya tanpa perangkat suara), bell cukup tidak berbunyi.
    let _ = unsafe { MessageBeep(MB_OK) };
}

/// Belum didukung: diam.
#[cfg(not(windows))]
pub fn beep() {}
