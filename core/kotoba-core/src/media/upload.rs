//! Image preprocessing before `POST /analyze/image` (OCR import).
//!
//! Port of `prepare` / `reencode` in the Expo client's `app/import/image.tsx`:
//!
//! - An image is uploaded unchanged when its longest side is at most [`OCR_MAX_SIDE`] px, it is
//!   at most [`ANALYZE_IMAGE_MAX_BYTES`] and it is JPEG, PNG or WebP.
//! - Otherwise it is re-encoded: scaled down (aspect preserved, sides rounded) so the longest
//!   side is [`OCR_MAX_SIDE`], saved as JPEG with quality 0.9 ([`OCR_JPEG_QUALITY`]) and named
//!   `photo.jpg`.
//! - The rotate button re-encodes with a clockwise rotation of 90° ([`rotate_for_upload`]).
//!
//! Native differences: the Expo picker returned images whose EXIF orientation was already
//! applied (its crop editor re-encodes). Platform pickers here hand over the original bytes, so
//! an image whose EXIF orientation is not "normal" is always re-encoded with the orientation
//! baked in; the server's OCR coordinates and the displayed image then agree. Transparent pixels
//! are composited over white before JPEG encoding (JPEG has no alpha; white keeps OCR readable).
//! HEIC/HEIF and other formats the `image` crate cannot decode are rejected with
//! [`CoreError::InvalidInput`]; the platform must convert them to JPEG first.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbImage};

use crate::CoreError;
use crate::model::limits::ANALYZE_IMAGE_MAX_BYTES;

/// Longest side of an uploaded image in pixels (`MAX_SIDE` in the Expo app).
pub const OCR_MAX_SIDE: u32 = 3000;
/// JPEG quality of re-encoded uploads (`compress: 0.9`).
pub const OCR_JPEG_QUALITY: u8 = 90;
/// MIME types the server accepts unchanged.
pub const ACCEPTED_UPLOAD_MIME_TYPES: [&str; 3] = ["image/jpeg", "image/png", "image/webp"];
/// File name of re-encoded uploads.
pub const REENCODED_FILE_NAME: &str = "photo.jpg";

/// An image ready for the multipart upload (`file` part).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PreparedImage {
    pub bytes: Vec<u8>,
    /// Pixel size as displayed (orientation applied).
    pub width: u32,
    pub height: u32,
    /// `image/jpeg`, `image/png` or `image/webp`.
    pub mime_type: String,
    /// File name for the multipart part.
    pub file_name: String,
}

/// The Expo app's `prepare` rule: re-encode when the image is larger than [`OCR_MAX_SIDE`], its
/// byte size is unknown or above [`ANALYZE_IMAGE_MAX_BYTES`], or its type is not accepted.
pub fn needs_reencode(width: u32, height: u32, mime_type: &str, file_size: Option<u64>) -> bool {
    let too_big = width.max(height) > OCR_MAX_SIDE;
    let size_ok = file_size.is_some_and(|s| s <= ANALYZE_IMAGE_MAX_BYTES as u64);
    too_big || !size_ok || !ACCEPTED_UPLOAD_MIME_TYPES.contains(&mime_type)
}

/// Prepares picked image bytes for upload: passes acceptable images through unchanged,
/// otherwise applies the EXIF orientation, downscales and re-encodes as JPEG q 0.9.
/// `file_name` is the picked file's name, kept for unchanged uploads.
///
/// CPU heavy for large photos: call it from a blocking thread (see [`prepare_for_upload_async`]).
pub fn prepare_for_upload(bytes: &[u8], file_name: Option<&str>) -> Result<PreparedImage, CoreError> {
    prepare_with_max_side(bytes, file_name, OCR_MAX_SIDE)
}

/// Re-encodes an image rotated clockwise by `degrees` (a multiple of 90, may be negative), with
/// the same orientation / downscale / JPEG rules as [`prepare_for_upload`]. This is the import
/// screen's rotate button (the Expo app always re-encodes there, also for 0°).
pub fn rotate_for_upload(bytes: &[u8], degrees: i32) -> Result<PreparedImage, CoreError> {
    rotate_with_max_side(bytes, degrees, OCR_MAX_SIDE)
}

/// Re-encodes the part of an image inside the rectangle (`x`, `y`, `width`, `height`), in pixels
/// of the image as displayed (EXIF orientation applied), with the same downscale / JPEG rules as
/// [`prepare_for_upload`]. This is the crop step after picking or taking a photo (the Expo app's
/// `allowsEditing` crop editor). The rectangle is clamped to the image; an empty one is rejected.
pub fn crop_for_upload(bytes: &[u8], x: u32, y: u32, width: u32, height: u32) -> Result<PreparedImage, CoreError> {
    let img = decode_oriented(bytes)?;
    let (iw, ih) = (img.width(), img.height());
    let x = x.min(iw);
    let y = y.min(ih);
    let w = width.min(iw - x);
    let h = height.min(ih - y);
    if w == 0 || h == 0 {
        return Err(CoreError::InvalidInput { reason: format!("empty crop {width}x{height} at {x},{y} of {iw}x{ih}") });
    }
    reencode(img.crop_imm(x, y, w, h), 0, OCR_MAX_SIDE)
}

/// [`crop_for_upload`] on tokio's blocking thread pool.
pub async fn crop_for_upload_async(bytes: Vec<u8>, x: u32, y: u32, width: u32, height: u32) -> Result<PreparedImage, CoreError> {
    tokio::task::spawn_blocking(move || crop_for_upload(&bytes, x, y, width, height))
        .await
        .map_err(|e| CoreError::Internal { reason: format!("image task failed: {e}") })?
}

/// [`prepare_for_upload`] on tokio's blocking thread pool.
pub async fn prepare_for_upload_async(bytes: Vec<u8>, file_name: Option<String>) -> Result<PreparedImage, CoreError> {
    tokio::task::spawn_blocking(move || prepare_for_upload(&bytes, file_name.as_deref()))
        .await
        .map_err(|e| CoreError::Internal { reason: format!("image task failed: {e}") })?
}

/// [`rotate_for_upload`] on tokio's blocking thread pool.
pub async fn rotate_for_upload_async(bytes: Vec<u8>, degrees: i32) -> Result<PreparedImage, CoreError> {
    tokio::task::spawn_blocking(move || rotate_for_upload(&bytes, degrees))
        .await
        .map_err(|e| CoreError::Internal { reason: format!("image task failed: {e}") })?
}

/// MIME type of a format the server accepts.
fn accepted_mime(format: ImageFormat) -> Option<&'static str> {
    match format {
        ImageFormat::Jpeg => Some("image/jpeg"),
        ImageFormat::Png => Some("image/png"),
        ImageFormat::WebP => Some("image/webp"),
        _ => None,
    }
}

fn invalid(e: impl std::fmt::Display) -> CoreError {
    CoreError::InvalidInput { reason: format!("unsupported or corrupt image: {e}") }
}

fn reader(bytes: &[u8]) -> Result<ImageReader<Cursor<&[u8]>>, CoreError> {
    ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(invalid)
}

/// Header-only probe: format, stored pixel size and EXIF orientation.
fn probe(bytes: &[u8]) -> Result<(Option<ImageFormat>, u32, u32, Orientation), CoreError> {
    let r = reader(bytes)?;
    let format = r.format();
    let mut dec = r.into_decoder().map_err(invalid)?;
    let (w, h) = dec.dimensions();
    let orientation = dec.orientation().unwrap_or(Orientation::NoTransforms);
    Ok((format, w, h, orientation))
}

/// Full decode with the EXIF orientation applied.
fn decode_oriented(bytes: &[u8]) -> Result<DynamicImage, CoreError> {
    let mut dec = reader(bytes)?.into_decoder().map_err(invalid)?;
    let orientation = dec.orientation().unwrap_or(Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(dec).map_err(invalid)?;
    img.apply_orientation(orientation);
    Ok(img)
}

pub(crate) fn prepare_with_max_side(
    bytes: &[u8],
    file_name: Option<&str>,
    max_side: u32,
) -> Result<PreparedImage, CoreError> {
    let (format, w, h, orientation) = probe(bytes)?;
    if let Some(mime) = format.and_then(accepted_mime) {
        let fits = w.max(h) <= max_side && bytes.len() <= ANALYZE_IMAGE_MAX_BYTES;
        if fits && orientation == Orientation::NoTransforms {
            let ext = format.and_then(|f| f.extensions_str().first().copied()).unwrap_or("jpg");
            let name = match file_name {
                Some(n) if !n.trim().is_empty() => n.to_string(),
                _ => format!("photo.{ext}"),
            };
            return Ok(PreparedImage {
                bytes: bytes.to_vec(),
                width: w,
                height: h,
                mime_type: mime.to_string(),
                file_name: name,
            });
        }
    }
    reencode(decode_oriented(bytes)?, 0, max_side)
}

pub(crate) fn rotate_with_max_side(bytes: &[u8], degrees: i32, max_side: u32) -> Result<PreparedImage, CoreError> {
    let deg = degrees.rem_euclid(360);
    if deg % 90 != 0 {
        return Err(CoreError::InvalidInput { reason: format!("rotation must be a multiple of 90°, got {degrees}") });
    }
    reencode(decode_oriented(bytes)?, deg as u32, max_side)
}

/// Rotates clockwise, downscales so the longest side is at most `max_side` and encodes as JPEG.
fn reencode(img: DynamicImage, rotate_degrees: u32, max_side: u32) -> Result<PreparedImage, CoreError> {
    let img = match rotate_degrees {
        90 => img.rotate90(),
        180 => img.rotate180(),
        270 => img.rotate270(),
        _ => img,
    };
    let (w, h) = (img.width(), img.height());
    let longest = w.max(h).max(1);
    let scale = (f64::from(max_side) / f64::from(longest)).min(1.0);
    let img = if scale < 1.0 {
        // Math.round of the Expo app (half up; sides are positive).
        let nw = ((f64::from(w) * scale).round() as u32).max(1);
        let nh = ((f64::from(h) * scale).round() as u32).max(1);
        img.resize_exact(nw, nh, FilterType::CatmullRom)
    } else {
        img
    };
    let rgb = flatten_on_white(img);
    let (width, height) = rgb.dimensions();
    let mut out = Vec::new();
    rgb.write_with_encoder(JpegEncoder::new_with_quality(&mut out, OCR_JPEG_QUALITY))
        .map_err(|e| CoreError::Internal { reason: format!("jpeg encode failed: {e}") })?;
    Ok(PreparedImage {
        bytes: out,
        width,
        height,
        mime_type: "image/jpeg".to_string(),
        file_name: REENCODED_FILE_NAME.to_string(),
    })
}

/// 8-bit RGB with transparent pixels composited over white.
fn flatten_on_white(img: DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.into_rgb8();
    }
    let rgba = img.into_rgba8();
    let (w, h) = rgba.dimensions();
    RgbImage::from_fn(w, h, |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let a = u32::from(a);
        let blend = |c: u8| ((u32::from(c) * a + 255 * (255 - a) + 127) / 255) as u8;
        image::Rgb([blend(r), blend(g), blend(b)])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn png(w: u32, h: u32, px: Rgba<u8>) -> Vec<u8> {
        let img = RgbaImage::from_pixel(w, h, px);
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut out), ImageFormat::Png).expect("png");
        out
    }

    #[test]
    fn expo_prepare_rule() {
        assert!(!needs_reencode(3000, 2000, "image/jpeg", Some(1000)));
        assert!(needs_reencode(3001, 2000, "image/jpeg", Some(1000)));
        assert!(needs_reencode(2000, 3001, "image/png", Some(1000)));
        assert!(needs_reencode(100, 100, "image/heic", Some(1000)));
        assert!(needs_reencode(100, 100, "image/webp", None));
        assert!(!needs_reencode(100, 100, "image/webp", Some(ANALYZE_IMAGE_MAX_BYTES as u64)));
        assert!(needs_reencode(100, 100, "image/webp", Some(ANALYZE_IMAGE_MAX_BYTES as u64 + 1)));
    }

    #[test]
    fn crop_keeps_the_rectangle() {
        // Left half black, right half white: cropping the right half gives a white JPEG.
        let mut img = RgbaImage::from_pixel(100, 50, Rgba([0, 0, 0, 255]));
        for x in 50..100 {
            for y in 0..50 {
                img.put_pixel(x, y, Rgba([255, 255, 255, 255]));
            }
        }
        let mut bytes = Vec::new();
        DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png).expect("png");
        let p = crop_for_upload(&bytes, 60, 10, 30, 20).expect("crop");
        assert_eq!((p.width, p.height), (30, 20));
        assert_eq!(p.mime_type, "image/jpeg");
        assert_eq!(p.file_name, "photo.jpg");
        let out = image::load_from_memory(&p.bytes).expect("decode").into_rgb8();
        assert!(out.get_pixel(15, 10).0.iter().all(|&c| c > 240), "white part kept");
        // Clamped to the image; empty is rejected.
        let p = crop_for_upload(&bytes, 80, 40, 500, 500).expect("clamped");
        assert_eq!((p.width, p.height), (20, 10));
        assert!(matches!(crop_for_upload(&bytes, 100, 0, 10, 10), Err(CoreError::InvalidInput { .. })));
    }

    #[test]
    fn small_png_passes_through() {
        let bytes = png(40, 20, Rgba([10, 20, 30, 255]));
        let p = prepare_for_upload(&bytes, Some("scan.png")).expect("prepare");
        assert_eq!(p.bytes, bytes);
        assert_eq!((p.width, p.height), (40, 20));
        assert_eq!(p.mime_type, "image/png");
        assert_eq!(p.file_name, "scan.png");
        let p = prepare_for_upload(&bytes, None).expect("prepare");
        assert_eq!(p.file_name, "photo.png");
    }

    #[test]
    fn large_image_is_downscaled_to_max_side() {
        let bytes = png(301, 100, Rgba([0, 0, 0, 255]));
        let p = prepare_with_max_side(&bytes, None, 100).expect("prepare");
        assert_eq!(p.mime_type, "image/jpeg");
        assert_eq!(p.file_name, "photo.jpg");
        // 301x100 * (100/301) = 100 x 33.22 -> 100x33
        assert_eq!((p.width, p.height), (100, 33));
        let decoded = image::load_from_memory(&p.bytes).expect("decode");
        assert_eq!((decoded.width(), decoded.height()), (100, 33));
        assert_eq!(image::guess_format(&p.bytes).ok(), Some(ImageFormat::Jpeg));
    }

    #[test]
    fn real_max_side() {
        let bytes = png(3200, 40, Rgba([255, 255, 255, 255]));
        let p = prepare_for_upload(&bytes, None).expect("prepare");
        assert_eq!((p.width, p.height), (3000, 38)); // 37.5 rounds half up
    }

    #[test]
    fn transparent_pixels_become_white() {
        let bytes = png(400, 10, Rgba([0, 0, 0, 0]));
        let p = prepare_with_max_side(&bytes, None, 200).expect("prepare");
        let img = image::load_from_memory(&p.bytes).expect("decode").into_rgb8();
        let px = img.get_pixel(100, 2).0;
        assert!(px.iter().all(|&c| c > 245), "{px:?}");
    }

    #[test]
    fn rotation() {
        // Left half red, right half blue; rotate 90° clockwise -> top red, bottom blue.
        let img = RgbaImage::from_fn(64, 32, |x, _| {
            if x < 32 { Rgba([255, 0, 0, 255]) } else { Rgba([0, 0, 255, 255]) }
        });
        let mut bytes = Vec::new();
        DynamicImage::ImageRgba8(img).write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png).expect("png");
        let p = rotate_for_upload(&bytes, 90).expect("rotate");
        assert_eq!((p.width, p.height), (32, 64));
        let out = image::load_from_memory(&p.bytes).expect("decode").into_rgb8();
        assert!(out.get_pixel(16, 8).0[0] > 200 && out.get_pixel(16, 8).0[2] < 60);
        assert!(out.get_pixel(16, 56).0[2] > 200 && out.get_pixel(16, 56).0[0] < 60);
        let p = rotate_for_upload(&bytes, -90).expect("rotate");
        let out = image::load_from_memory(&p.bytes).expect("decode").into_rgb8();
        assert!(out.get_pixel(16, 8).0[2] > 200); // counter-clockwise: blue on top
        let p = rotate_for_upload(&bytes, 0).expect("rotate");
        assert_eq!((p.width, p.height, p.mime_type.as_str()), (64, 32, "image/jpeg"));
        assert!(matches!(rotate_for_upload(&bytes, 45), Err(CoreError::InvalidInput { .. })));
    }

    #[test]
    fn garbage_is_invalid_input() {
        assert!(matches!(prepare_for_upload(b"not an image", None), Err(CoreError::InvalidInput { .. })));
        assert!(matches!(prepare_for_upload(&[], None), Err(CoreError::InvalidInput { .. })));
        // Truncated PNG: header parses, pixel data does not.
        let bytes = png(4000, 10, Rgba([1, 2, 3, 255]));
        let truncated = &bytes[..bytes.len() / 2];
        assert!(prepare_for_upload(truncated, None).is_err());
    }
}
