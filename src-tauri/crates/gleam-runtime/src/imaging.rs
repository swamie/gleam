//! Image sniffing / validation and atomic writes into the art directory.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Largest image Gleam accepts from disk or the network.
pub(crate) const MAX_IMAGE_BYTES: u64 = 15 * 1024 * 1024;
/// Largest width or height accepted.
const MAX_DIMENSION: u32 = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImageKind {
    Png,
    Jpeg,
    Webp,
    Gif,
    Bmp,
    Avif,
    Ico,
}

impl ImageKind {
    pub(crate) fn ext(self) -> &'static str {
        match self {
            ImageKind::Png => "png",
            ImageKind::Jpeg => "jpg",
            ImageKind::Webp => "webp",
            ImageKind::Gif => "gif",
            ImageKind::Bmp => "bmp",
            ImageKind::Avif => "avif",
            ImageKind::Ico => "ico",
        }
    }

    fn format(self) -> Option<image::ImageFormat> {
        Some(match self {
            ImageKind::Png => image::ImageFormat::Png,
            ImageKind::Jpeg => image::ImageFormat::Jpeg,
            ImageKind::Webp => image::ImageFormat::WebP,
            ImageKind::Gif => image::ImageFormat::Gif,
            ImageKind::Bmp => image::ImageFormat::Bmp,
            ImageKind::Ico => image::ImageFormat::Ico,
            // No AVIF decoder is bundled (it would need a C library); AVIF
            // is recognised by its container header only.
            ImageKind::Avif => return None,
        })
    }
}

/// File extensions Gleam itself writes for art slots.
pub(crate) const STORED_EXTS: &[&str] = &["png", "jpg", "webp", "gif", "bmp", "avif"];

/// Recognises an image by its magic bytes.
pub(crate) fn sniff(b: &[u8]) -> Option<ImageKind> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(ImageKind::Png)
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(ImageKind::Jpeg)
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some(ImageKind::Gif)
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(ImageKind::Webp)
    } else if b.len() >= 26 && b.starts_with(b"BM") {
        Some(ImageKind::Bmp)
    } else if b.len() >= 6 && b[0..4] == [0, 0, 1, 0] && b[4..6] != [0, 0] {
        Some(ImageKind::Ico)
    } else if is_avif(b) {
        Some(ImageKind::Avif)
    } else {
        None
    }
}

/// ISO-BMFF `ftyp` box whose major or compatible brands include AVIF.
fn is_avif(b: &[u8]) -> bool {
    if b.len() < 16 || &b[4..8] != b"ftyp" {
        return false;
    }
    let size = u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let end = size.clamp(16, 256).min(b.len());
    let brand = |i: usize| &b[i..i + 4] == b"avif" || &b[i..i + 4] == b"avis";
    if brand(8) {
        return true;
    }
    (16..end.saturating_sub(3)).step_by(4).any(brand)
}

/// Checks that `bytes` really are a complete, sane image and returns its kind.
pub(crate) fn validate(bytes: &[u8]) -> Result<ImageKind, String> {
    validate_with_cap(bytes, MAX_IMAGE_BYTES)
}

/// [`validate`] with a different size cap.
pub(crate) fn validate_with_cap(bytes: &[u8], cap: u64) -> Result<ImageKind, String> {
    if bytes.len() as u64 > cap {
        return Err(format!("the image is larger than {} MB", cap / (1024 * 1024)));
    }
    let kind = sniff(bytes).ok_or("the file is not a supported image (PNG, JPEG, WebP, GIF, BMP or AVIF)")?;
    let Some(format) = kind.format() else { return Ok(kind) };
    decode(bytes, format).map(|_| kind)
}

fn decode(bytes: &[u8], format: image::ImageFormat) -> Result<image::DynamicImage, String> {
    let mut reader = image::ImageReader::with_format(io::Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(1024 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|e| format!("the image could not be read: {e}"))?;
    if img.width() == 0 || img.height() == 0 {
        return Err("the image is empty".into());
    }
    Ok(img)
}

/// Decodes any supported (non-AVIF) image and re-encodes it as PNG,
/// keeping transparency.
pub(crate) fn to_png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let kind = sniff(bytes).ok_or("not an image")?;
    if kind == ImageKind::Png {
        validate(bytes)?;
        return Ok(bytes.to_vec());
    }
    let format = kind.format().ok_or("this image type cannot be converted")?;
    let img = decode(bytes, format)?;
    encode_png(&img.into_rgba8())
}

/// The shell renders an exe that only embeds small icons (32 or 48 px) as a
/// tiny picture in the middle of a mostly transparent 256 px canvas, which
/// is unreadable when shown at 24-32 px. Such an image is cropped to a
/// square around its visible pixels and scaled up by a whole factor
/// (nearest neighbour, so it stays crisp) to at least `min_side` pixels.
/// Images whose content already fills at least half the canvas are kept.
pub(crate) fn tighten_icon(img: image::RgbaImage, min_side: u32) -> image::RgbaImage {
    let (w, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    // The shell also draws a faint frame (alpha <= ~80) around the canvas
    // edge, so only clearly visible pixels count as content.
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] >= 128 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    if x0 > x1 {
        return img; // fully transparent
    }
    let side = (x1 - x0 + 1).max(y1 - y0 + 1);
    if side * 2 > w.min(h) {
        return img;
    }
    // Square around the content, centred, clamped to the canvas.
    let cx = (x0 + x1).div_ceil(2);
    let cy = (y0 + y1).div_ceil(2);
    let left = cx.saturating_sub(side / 2).min(w - side);
    let top = cy.saturating_sub(side / 2).min(h - side);
    let cropped = image::imageops::crop_imm(&img, left, top, side, side).to_image();
    let factor = min_side.div_ceil(side).max(1);
    if factor == 1 {
        return cropped;
    }
    image::imageops::resize(&cropped, side * factor, side * factor, image::imageops::FilterType::Nearest)
}

pub(crate) fn encode_png(img: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    img.write_to(&mut io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Reads at most `cap` bytes of a regular file; larger files are an error.
pub(crate) fn read_capped(path: &Path, cap: u64) -> io::Result<Vec<u8>> {
    let meta = fs::metadata(path)?;
    if !meta.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("{} is not a file", path.display())));
    }
    if meta.len() > cap {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} is larger than {} MB", path.display(), cap / (1024 * 1024)),
        ));
    }
    let mut buf = Vec::with_capacity(meta.len() as usize);
    fs::File::open(path)?.take(cap + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > cap {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "the file grew while it was being read"));
    }
    Ok(buf)
}

/// Writes `bytes` to `dir/name` via a temporary file in the same directory
/// and a rename, so readers never see a half-written file.
pub(crate) fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    fs::create_dir_all(dir)?;
    let target = dir.join(name);
    let tmp = dir.join(format!(
        ".tmp-{}-{}-{}",
        std::process::id(),
        crate::art::unix_millis(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let result = (|| {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, &target)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(target)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A real 2x2 PNG with an alpha channel.
    pub(crate) fn tiny_png() -> Vec<u8> {
        let img = image::RgbaImage::from_fn(2, 2, |x, y| image::Rgba([x as u8 * 255, y as u8 * 255, 0, 128]));
        encode_png(&img).unwrap()
    }

    pub(crate) fn tiny_jpeg() -> Vec<u8> {
        let img = image::RgbImage::from_fn(8, 8, |x, _| image::Rgb([x as u8 * 30, 0, 0]));
        let mut out = Vec::new();
        img.write_to(&mut io::Cursor::new(&mut out), image::ImageFormat::Jpeg).unwrap();
        out
    }

    #[test]
    fn sniffs_and_validates_real_images() {
        assert_eq!(validate(&tiny_png()), Ok(ImageKind::Png));
        assert_eq!(validate(&tiny_jpeg()), Ok(ImageKind::Jpeg));
        let img = image::RgbaImage::from_pixel(3, 3, image::Rgba([1, 2, 3, 4]));
        for (fmt, kind) in [
            (image::ImageFormat::Gif, ImageKind::Gif),
            (image::ImageFormat::Bmp, ImageKind::Bmp),
            (image::ImageFormat::WebP, ImageKind::Webp),
            (image::ImageFormat::Ico, ImageKind::Ico),
        ] {
            let mut out = Vec::new();
            img.write_to(&mut io::Cursor::new(&mut out), fmt).unwrap();
            assert_eq!(validate(&out), Ok(kind), "{fmt:?}");
        }
    }

    #[test]
    fn small_icons_on_big_canvases_are_tightened() {
        // A 32x32 opaque square in the middle of a transparent 256 canvas.
        let mut img = image::RgbaImage::new(256, 256);
        for y in 112..144 {
            for x in 112..144 {
                img.put_pixel(x, y, image::Rgba([255, 0, 0, 255]));
            }
        }
        // Plus the faint frame the shell draws along the edges.
        for i in 0..256 {
            img.put_pixel(i, 0, image::Rgba([0, 0, 0, 77]));
            img.put_pixel(255, i, image::Rgba([0, 0, 0, 38]));
        }
        let out = tighten_icon(img, 64);
        assert_eq!(out.dimensions(), (64, 64));
        assert!(out.pixels().all(|p| p[3] == 255));

        // A full-size icon with normal margins is left alone.
        let mut big = image::RgbaImage::new(256, 256);
        for y in 20..236 {
            for x in 20..236 {
                big.put_pixel(x, y, image::Rgba([0, 0, 255, 255]));
            }
        }
        assert_eq!(tighten_icon(big.clone(), 64), big);
        // Fully transparent stays as is.
        assert_eq!(tighten_icon(image::RgbaImage::new(8, 8), 64).dimensions(), (8, 8));
    }

    #[test]
    fn rejects_non_images_and_truncated_images() {
        assert!(validate(b"").is_err());
        assert!(validate(b"<html>not found</html>").is_err());
        assert!(validate(b"MZ\x90\x00 this is an exe").is_err());
        let png = tiny_png();
        assert!(validate(&png[..png.len() / 2]).is_err());
        // Magic bytes alone are not enough.
        assert!(validate(b"\x89PNG\r\n\x1a\ngarbage garbage garbage").is_err());
    }

    #[test]
    fn recognises_avif_headers() {
        let mut avif = vec![0, 0, 0, 0x1c];
        avif.extend_from_slice(b"ftypavif\0\0\0\0avifmif1miaf");
        avif.extend_from_slice(&[0; 32]);
        assert_eq!(validate(&avif), Ok(ImageKind::Avif));
        let mut mp4 = vec![0, 0, 0, 0x18];
        mp4.extend_from_slice(b"ftypisom\0\0\0\0isomiso2");
        mp4.extend_from_slice(&[0; 32]);
        assert!(validate(&mp4).is_err());
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = write_atomic(dir.path(), "a.png", b"one").unwrap();
        write_atomic(dir.path(), "a.png", b"two").unwrap();
        assert_eq!(fs::read(&p).unwrap(), b"two");
        let names: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from("a.png")]);
    }

    #[test]
    fn read_capped_refuses_large_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("big.bin");
        fs::write(&p, vec![0u8; 100]).unwrap();
        assert!(read_capped(&p, 99).is_err());
        assert_eq!(read_capped(&p, 100).unwrap().len(), 100);
        assert!(read_capped(dir.path(), 100).is_err());
    }
}
