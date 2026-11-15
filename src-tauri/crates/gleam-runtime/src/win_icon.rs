//! Extracting an executable's icon with the Windows shell
//! (`IShellItemImageFactory`), as a 32-bit RGBA image with transparency.
//! Only reads the file.

use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::Mutex;
use windows::core::PCWSTR;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY};

/// Returns the icon of `path` rendered at `size`×`size` pixels (the shell
/// picks the best embedded size and scales it), or `None`.
pub(crate) fn extract(path: &Path, size: u32) -> Option<image::RgbaImage> {
    // Concurrent requests for the same file make the shell's image factory
    // fail intermittently, so extractions are serialised (they take a few
    // milliseconds each) and retried once.
    static SERIAL: Mutex<()> = Mutex::new(());
    let _guard = SERIAL.lock().unwrap_or_else(|p| p.into_inner());
    extract_once(path, size).or_else(|| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        extract_once(path, size)
    })
}

fn extract_once(path: &Path, size: u32) -> Option<image::RgbaImage> {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // A fresh STA thread: the shell needs COM, and the caller's thread may
    // already be initialised with a different apartment model.
    std::thread::Builder::new()
        .name("gleam-icon".into())
        .spawn(move || {
            // SAFETY: COM is initialised for this thread for the duration of
            // the call; all handles are released below.
            unsafe {
                let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
                let image = render(&wide, size);
                if com.is_ok() {
                    CoUninitialize();
                }
                image
            }
        })
        .ok()?
        .join()
        .ok()
        .flatten()
}

unsafe fn render(wide: &[u16], size: u32) -> Option<image::RgbaImage> {
    let factory: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).ok()?;
    let side = size as i32;
    let bitmap = factory.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY).ok()?;
    let pixels = read_bitmap(bitmap);
    let _ = DeleteObject(HGDIOBJ::from(bitmap));
    pixels
}

unsafe fn read_bitmap(bitmap: HBITMAP) -> Option<image::RgbaImage> {
    let mut info = BITMAP::default();
    let got = GetObjectW(
        HGDIOBJ::from(bitmap),
        std::mem::size_of::<BITMAP>() as i32,
        Some(&mut info as *mut BITMAP as *mut _),
    );
    if got == 0 || info.bmWidth <= 0 || info.bmHeight == 0 {
        return None;
    }
    let (w, h) = (info.bmWidth as u32, info.bmHeight.unsigned_abs());
    let mut bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32), // top-down rows
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bgra = vec![0u8; (w * h * 4) as usize];
    let dc = GetDC(None);
    let lines = GetDIBits(dc, bitmap, 0, h, Some(bgra.as_mut_ptr().cast()), &mut bmi, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    if lines == 0 {
        return None;
    }
    image::RgbaImage::from_raw(w, h, bgra_to_rgba(bgra))
}

/// Converts the shell's BGRA pixels to straight-alpha RGBA.
///
/// The shell usually hands out premultiplied alpha; that is detected (no
/// colour channel exceeds its alpha) and undone. Bitmaps without any alpha
/// are treated as opaque.
pub(crate) fn bgra_to_rgba(mut px: Vec<u8>) -> Vec<u8> {
    let has_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    let premultiplied = has_alpha && px.as_chunks::<4>().0.iter().all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]);
    for p in px.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        if !has_alpha {
            p[3] = 255;
        } else if premultiplied && p[3] != 0 && p[3] != 255 {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    px
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_premultiplied_bgra() {
        // Half-transparent pure red, premultiplied: B=0 G=0 R=128 A=128.
        let out = bgra_to_rgba(vec![0, 0, 128, 128, 0, 0, 0, 0]);
        assert_eq!(&out[..4], &[255, 0, 0, 128]);
        assert_eq!(&out[4..], &[0, 0, 0, 0]);
    }

    #[test]
    fn alpha_less_bitmaps_become_opaque() {
        let out = bgra_to_rgba(vec![10, 20, 30, 0]);
        assert_eq!(out, vec![30, 20, 10, 255]);
    }

    #[test]
    fn notepad_icon() {
        let exe = Path::new(r"C:\Windows\System32\notepad.exe");
        if !exe.exists() {
            return;
        }
        let img = extract(exe, 256).expect("icon");
        assert_eq!(img.dimensions(), (256, 256));
        assert!(img.pixels().any(|p| p[3] == 0), "expected transparent pixels");
        assert!(img.pixels().any(|p| p[3] == 255), "expected opaque pixels");
    }
}
