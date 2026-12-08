//! Daftar font yang terpasang. Di Windows sumbernya DirectWrite, sama dengan WebView2, jadi namanya dikenali di CSS.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFamily {
    pub name: String,
    pub monospace: bool,
}

#[derive(Debug, thiserror::Error)]
#[error("Daftar font tidak bisa dibaca: {0}")]
pub struct FontError(String);

/// Family yang bisa menampilkan teks Latin, urut abjad. Membuka setiap font, jadi jangan dipanggil dari thread UI.
pub fn installed() -> Result<Vec<FontFamily>, FontError> {
    let mut families = families()?;
    families.sort_by_cached_key(|family| family.name.to_lowercase());
    families.dedup_by(|a, b| a.name == b.name);
    Ok(families)
}

#[cfg(not(windows))]
fn families() -> Result<Vec<FontFamily>, FontError> {
    Err(FontError("belum didukung di OS ini".to_owned()))
}

#[cfg(windows)]
fn families() -> Result<Vec<FontFamily>, FontError> {
    windows_impl::families().map_err(|error| FontError(error.message()))
}

#[cfg(windows)]
mod windows_impl {
    use windows::Win32::Graphics::DirectWrite::{
        DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
        DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWriteCreateFactory,
        IDWriteFactory, IDWriteFont1, IDWriteFontFamily, IDWriteLocalizedStrings,
    };
    use windows::core::{BOOL, Interface, Result, w};

    use super::FontFamily;

    const SAMPLE: [char; 4] = ['A', 'g', 'z', '0'];

    pub fn families() -> Result<Vec<FontFamily>> {
        let mut collection = None;
        // SAFETY: factory diperiksa hasilnya, dan `collection` hidup selama pemanggilan.
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            factory.GetSystemFontCollection(&raw mut collection, true)?;
        }
        let Some(collection) = collection else {
            return Ok(Vec::new());
        };
        // SAFETY: `collection` adalah COM object yang valid.
        let count = unsafe { collection.GetFontFamilyCount() };
        let families = (0..count).filter_map(|index| {
            // SAFETY: index di bawah jumlah family.
            let family = unsafe { collection.GetFontFamily(index) };
            // Satu font yang rusak tidak menghilangkan font lainnya.
            family.and_then(|family| describe(&family)).ok().flatten()
        });
        Ok(families.collect())
    }

    /// `None` untuk font simbol, font tanpa huruf Latin, dan family yang hanya punya huruf sangat tebal.
    fn describe(family: &IDWriteFontFamily) -> Result<Option<FontFamily>> {
        // SAFETY: `family` dan font dari family itu adalah COM object yang valid.
        unsafe {
            let font = family.GetFirstMatchingFont(
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
            )?;
            // Misalnya "Gill Sans" yang hanya punya Ultra Bold: WebView2 tidak memakainya untuk teks biasa.
            let too_bold = font.GetWeight().0 > DWRITE_FONT_WEIGHT_SEMI_BOLD.0;
            if too_bold || font.IsSymbolFont().as_bool() {
                return Ok(None);
            }
            for c in SAMPLE {
                if !font.HasCharacter(c.into())?.as_bool() {
                    return Ok(None);
                }
            }
            Ok(Some(FontFamily {
                name: english(&family.GetFamilyNames()?)?,
                monospace: font.cast::<IDWriteFont1>()?.IsMonospacedFont().as_bool(),
            }))
        }
    }

    /// Nama Inggris kalau ada, kalau tidak nama pertama.
    fn english(names: &IDWriteLocalizedStrings) -> Result<String> {
        let (mut index, mut exists) = (0, BOOL::default());
        // SAFETY: semua pointer menunjuk variabel lokal, dan buffer-nya memuat teks beserta nol penutupnya.
        unsafe {
            names.FindLocaleName(w!("en-us"), &raw mut index, &raw mut exists)?;
            if !exists.as_bool() {
                index = 0;
            }
            let length = names.GetStringLength(index)? as usize;
            let mut buffer = vec![0; length + 1];
            names.GetString(index, &mut buffer)?;
            Ok(String::from_utf16_lossy(&buffer[..length]))
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn font_bawaan_windows_dikenali() {
        let fonts = installed().unwrap();
        let monospace = |name: &str| {
            let font = fonts.iter().find(|font| font.name == name);
            font.map(|font| font.monospace)
        };

        assert_eq!(monospace("Consolas"), Some(true));
        assert_eq!(monospace("Segoe UI"), Some(false));
        // Font simbol: teksnya tidak akan terbaca.
        assert_eq!(monospace("Webdings"), None);
        assert!(fonts.is_sorted_by_key(|font| font.name.to_lowercase()));
    }
}
