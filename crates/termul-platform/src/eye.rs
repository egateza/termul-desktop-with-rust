//! Ikon mata untuk dialog native, digambar sebagai vektor lewat GDI+. Bentuk dan warnanya disalin dari ikon `show` dan
//! `hide` di `apps/desktop/src/icons/packs`; kalau ikon di sana berubah, sesuaikan juga di sini.

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::Graphics::GdiPlus::{
    DashCapRound, FillModeAlternate, GdipAddPathBeziers, GdipClosePathFigure, GdipCreateFromHDC,
    GdipCreatePath, GdipCreatePen1, GdipCreateSolidFill, GdipDeleteBrush, GdipDeleteGraphics,
    GdipDeletePath, GdipDeletePen, GdipDrawEllipse, GdipDrawLine, GdipDrawPath, GdipFillEllipse,
    GdipFillPath, GdipScaleWorldTransform, GdipSetPenLineCap197819, GdipSetPenLineJoin,
    GdipSetPixelOffsetMode, GdipSetSmoothingMode, GdipTranslateWorldTransform, GdiplusShutdown,
    GdiplusStartup, GdiplusStartupInput, GpGraphics, GpPath, GpPen, LineCapRound, LineJoinRound,
    MatrixOrderPrepend, PixelOffsetModeHalf, PointF, SmoothingModeAntiAlias, UnitWorld,
};

use crate::dialog::Rgb;

/// Ikon digambar di kotak 24 x 24, sama dengan `viewBox` SVG-nya.
const GRID: f32 = 24.0;
/// Tebal garis gaya Line pada ukuran 16 px: 1.25 px, sama dengan komponen `Icon`.
const LINE_WIDTH: f32 = 1.25 * GRID / 16.0;

/// Garis luar mata: titik awal, lalu tiga titik per kurva Bezier.
type Outline = [(f32, f32); 13];

#[rustfmt::skip]
const LINE_EYE: Outline = [
    (2.5, 12.0),
    (4.5, 8.0), (7.8, 5.5), (12.0, 5.5),
    (16.2, 5.5), (19.5, 8.0), (21.5, 12.0),
    (19.5, 16.0), (16.2, 18.5), (12.0, 18.5),
    (7.8, 18.5), (4.5, 16.0), (2.5, 12.0),
];
#[rustfmt::skip]
const FLAT_EYE: Outline = [
    (1.5, 12.0),
    (3.8, 7.3), (7.4, 4.75), (12.0, 4.75),
    (16.6, 4.75), (20.2, 7.3), (22.5, 12.0),
    (20.2, 16.7), (16.6, 19.25), (12.0, 19.25),
    (7.4, 19.25), (3.8, 16.7), (1.5, 12.0),
];

const MIST: Rgb = Rgb(0x9f, 0xb0, 0xde);
const NAVY: Rgb = Rgb(0x2b, 0x35, 0x60);
const WHITE: Rgb = Rgb(0xff, 0xff, 0xff);
const RED: Rgb = Rgb(0xe0, 0x4f, 0x5f);

/// Tampilan ikon.
pub struct Look {
    /// Gaya Flat; kalau tidak, Line.
    pub flat: bool,
    /// Mata dicoret.
    pub crossed: bool,
    /// Warna garis dan aksen gaya Line. Gaya Flat punya warnanya sendiri.
    pub line: Rgb,
    pub accent: Rgb,
}

/// GDI+ menyala selama nilai ini hidup.
pub struct GdiPlus(Option<usize>);

impl GdiPlus {
    /// Kegagalan tidak mengganggu dialog: ikonnya saja yang tidak tampil.
    pub fn start() -> Self {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0;
        // SAFETY: input dan token hidup selama panggilan. output boleh kosong karena thread latarnya tidak dimatikan.
        let status =
            unsafe { GdiplusStartup(&raw mut token, &raw const input, std::ptr::null_mut()) };
        Self((status.0 == 0).then_some(token))
    }

    /// Menggambar ikon berukuran `size` px di tengah `area`.
    pub fn draw(&self, hdc: HDC, area: RECT, size: i32, look: &Look) {
        if self.0.is_none() {
            return;
        }
        let left = area.left + (area.right - area.left - size) / 2;
        let top = area.top + (area.bottom - area.top - size) / 2;
        let zoom = size as f32 / GRID;
        let mut graphics = std::ptr::null_mut();
        // SAFETY: GDI+ menyala selama self hidup, dan pemanggil menjamin hdc berlaku. Pointer kosong akibat kegagalan
        // ditolak GDI+ dengan status, tanpa diakses. graphics dihapus di akhir, sebelum hdc dilepas.
        unsafe {
            if GdipCreateFromHDC(hdc, &raw mut graphics).0 != 0 {
                return;
            }
            GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
            GdipSetPixelOffsetMode(graphics, PixelOffsetModeHalf);
            GdipTranslateWorldTransform(graphics, left as f32, top as f32, MatrixOrderPrepend);
            GdipScaleWorldTransform(graphics, zoom, zoom, MatrixOrderPrepend);
        }
        let canvas = Canvas(graphics);
        if look.flat {
            canvas.fill_outline(&FLAT_EYE, MIST);
            canvas.fill_circle(12.0, 12.0, 4.25, NAVY);
            canvas.fill_circle(13.4, 10.6, 1.25, WHITE);
            if look.crossed {
                canvas.line((4.0, 3.5), (20.0, 20.5), RED, 2.5);
            }
        } else {
            canvas.outline(&LINE_EYE, look.line, LINE_WIDTH);
            let pupil = if look.crossed { look.line } else { look.accent };
            canvas.circle(12.0, 12.0, 3.0, pupil, LINE_WIDTH);
            if look.crossed {
                canvas.line((4.0, 4.0), (20.0, 20.0), look.accent, LINE_WIDTH);
            }
        }
    }
}

impl Drop for GdiPlus {
    fn drop(&mut self) {
        if let Some(token) = self.0 {
            // SAFETY: token berasal dari GdiplusStartup, dan semua objek GDI+ sudah dihapus di akhir draw.
            unsafe { GdiplusShutdown(token) };
        }
    }
}

/// Pemilik satu `GpGraphics` yang berlaku; satuannya kotak 24 x 24.
struct Canvas(*mut GpGraphics);

impl Canvas {
    fn outline(&self, outline: &Outline, color: Rgb, width: f32) {
        with_path(outline, |path| {
            // SAFETY: graphics milik self; pen dan path berlaku selama closure berjalan.
            with_pen(color, width, |pen| unsafe {
                GdipDrawPath(self.0, pen, path);
            });
        });
    }

    fn circle(&self, x: f32, y: f32, radius: f32, color: Rgb, width: f32) {
        let side = radius * 2.0;
        // SAFETY: graphics milik self; pen berlaku selama closure berjalan.
        with_pen(color, width, |pen| unsafe {
            GdipDrawEllipse(self.0, pen, x - radius, y - radius, side, side);
        });
    }

    fn line(&self, from: (f32, f32), to: (f32, f32), color: Rgb, width: f32) {
        // SAFETY: graphics milik self; pen berlaku selama closure berjalan.
        with_pen(color, width, |pen| unsafe {
            GdipDrawLine(self.0, pen, from.0, from.1, to.0, to.1);
        });
    }

    fn fill_outline(&self, outline: &Outline, color: Rgb) {
        with_path(outline, |path| {
            let mut brush = std::ptr::null_mut();
            // SAFETY: graphics milik self, path berlaku selama closure berjalan, dan brush dihapus setelah dipakai.
            unsafe {
                GdipCreateSolidFill(argb(color), &raw mut brush);
                GdipFillPath(self.0, brush.cast(), path);
                GdipDeleteBrush(brush.cast());
            }
        });
    }

    fn fill_circle(&self, x: f32, y: f32, radius: f32, color: Rgb) {
        let side = radius * 2.0;
        let mut brush = std::ptr::null_mut();
        // SAFETY: graphics milik self, dan brush dihapus setelah dipakai.
        unsafe {
            GdipCreateSolidFill(argb(color), &raw mut brush);
            GdipFillEllipse(self.0, brush.cast(), x - radius, y - radius, side, side);
            GdipDeleteBrush(brush.cast());
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        // SAFETY: graphics milik self dan tidak dipakai lagi.
        unsafe { GdipDeleteGraphics(self.0) };
    }
}

/// Pen berujung dan bersudut bulat.
fn with_pen(color: Rgb, width: f32, draw: impl FnOnce(*mut GpPen)) {
    let mut pen = std::ptr::null_mut();
    // SAFETY: pen dibuat di sini dan dihapus setelah draw selesai.
    unsafe {
        GdipCreatePen1(argb(color), width, UnitWorld, &raw mut pen);
        GdipSetPenLineCap197819(pen, LineCapRound, LineCapRound, DashCapRound);
        GdipSetPenLineJoin(pen, LineJoinRound);
    }
    draw(pen);
    // SAFETY: lihat di atas.
    unsafe { GdipDeletePen(pen) };
}

fn with_path(outline: &Outline, draw: impl FnOnce(*mut GpPath)) {
    let points = outline.map(|(x, y)| PointF { X: x, Y: y });
    let mut path = std::ptr::null_mut();
    // SAFETY: points hidup selama panggilan dan panjangnya sesuai; path dibuat di sini dan dihapus setelah draw selesai.
    unsafe {
        GdipCreatePath(FillModeAlternate, &raw mut path);
        GdipAddPathBeziers(path, points.as_ptr(), points.len() as i32);
        GdipClosePathFigure(path);
    }
    draw(path);
    // SAFETY: lihat di atas.
    unsafe { GdipDeletePath(path) };
}

fn argb(color: Rgb) -> u32 {
    u32::from_be_bytes([0xff, color.0, color.1, color.2])
}
