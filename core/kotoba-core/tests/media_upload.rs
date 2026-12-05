//! OCR upload preprocessing with generated JPEGs carrying an EXIF orientation tag.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use kotoba_core::media::upload::{prepare_for_upload_async, rotate_for_upload_async};
use kotoba_core::media::{needs_reencode, prepare_for_upload, rotate_for_upload};

/// 64x32 JPEG: left half red, right half blue.
fn split_jpeg() -> Vec<u8> {
    let img = RgbImage::from_fn(64, 32, |x, _| if x < 32 { Rgb([255, 0, 0]) } else { Rgb([0, 0, 255]) });
    let mut out = Vec::new();
    img.write_with_encoder(JpegEncoder::new_with_quality(&mut out, 95)).expect("encode");
    out
}

/// Inserts an APP1 Exif segment (big-endian TIFF, one IFD0 entry: Orientation) after SOI.
fn with_exif_orientation(jpeg: &[u8], orientation: u16) -> Vec<u8> {
    assert_eq!(&jpeg[..2], &[0xFF, 0xD8], "not a JPEG");
    let mut payload = b"Exif\0\0".to_vec();
    payload.extend_from_slice(b"MM\0\x2A\0\0\0\x08"); // TIFF header, IFD0 at offset 8
    payload.extend_from_slice(&1u16.to_be_bytes()); // 1 entry
    payload.extend_from_slice(&0x0112u16.to_be_bytes()); // Orientation
    payload.extend_from_slice(&3u16.to_be_bytes()); // SHORT
    payload.extend_from_slice(&1u32.to_be_bytes()); // count
    payload.extend_from_slice(&orientation.to_be_bytes());
    payload.extend_from_slice(&[0, 0]); // value padding
    payload.extend_from_slice(&0u32.to_be_bytes()); // no next IFD
    let mut out = jpeg[..2].to_vec();
    out.extend_from_slice(&[0xFF, 0xE1]);
    out.extend_from_slice(&((payload.len() + 2) as u16).to_be_bytes());
    out.extend_from_slice(&payload);
    out.extend_from_slice(&jpeg[2..]);
    out
}

fn is_red(p: Rgb<u8>) -> bool {
    p.0[0] > 200 && p.0[2] < 60
}
fn is_blue(p: Rgb<u8>) -> bool {
    p.0[2] > 200 && p.0[0] < 60
}

#[test]
fn plain_jpeg_is_uploaded_unchanged() {
    let jpeg = split_jpeg();
    let p = prepare_for_upload(&jpeg, Some("IMG_0001.JPG")).expect("prepare");
    assert_eq!(p.bytes, jpeg);
    assert_eq!((p.width, p.height), (64, 32));
    assert_eq!(p.mime_type, "image/jpeg");
    assert_eq!(p.file_name, "IMG_0001.JPG");
    assert!(!needs_reencode(p.width, p.height, &p.mime_type, Some(p.bytes.len() as u64)));
}

#[test]
fn exif_orientation_1_is_uploaded_unchanged() {
    let jpeg = with_exif_orientation(&split_jpeg(), 1);
    let p = prepare_for_upload(&jpeg, None).expect("prepare");
    assert_eq!(p.bytes, jpeg);
    assert_eq!(p.file_name, "photo.jpg");
}

#[test]
fn exif_orientation_6_is_baked_in() {
    // Orientation 6 = display rotated 90° clockwise: the left (red) half ends up on top.
    let jpeg = with_exif_orientation(&split_jpeg(), 6);
    let p = prepare_for_upload(&jpeg, Some("x.jpg")).expect("prepare");
    assert_ne!(p.bytes, jpeg);
    assert_eq!((p.width, p.height), (32, 64));
    assert_eq!(p.mime_type, "image/jpeg");
    assert_eq!(p.file_name, "photo.jpg");
    let out = image::load_from_memory(&p.bytes).expect("decode").into_rgb8();
    assert_eq!(out.dimensions(), (32, 64));
    assert!(is_red(*out.get_pixel(16, 8)), "{:?}", out.get_pixel(16, 8));
    assert!(is_blue(*out.get_pixel(16, 56)), "{:?}", out.get_pixel(16, 56));
    // The re-encoded file carries no orientation any more: a second pass keeps it unchanged.
    let again = prepare_for_upload(&p.bytes, None).expect("prepare again");
    assert_eq!(again.bytes, p.bytes);
}

#[test]
fn exif_orientation_8_and_3() {
    // 8 = rotate 90° counter-clockwise: the right (blue) half ends up on top.
    let p = prepare_for_upload(&with_exif_orientation(&split_jpeg(), 8), None).expect("prepare");
    let out = image::load_from_memory(&p.bytes).expect("decode").into_rgb8();
    assert_eq!(out.dimensions(), (32, 64));
    assert!(is_blue(*out.get_pixel(16, 8)));
    assert!(is_red(*out.get_pixel(16, 56)));
    // 3 = rotate 180°: blue on the left.
    let p = prepare_for_upload(&with_exif_orientation(&split_jpeg(), 3), None).expect("prepare");
    let out = image::load_from_memory(&p.bytes).expect("decode").into_rgb8();
    assert_eq!(out.dimensions(), (64, 32));
    assert!(is_blue(*out.get_pixel(8, 16)));
    assert!(is_red(*out.get_pixel(56, 16)));
}

#[test]
fn rotate_button_applies_exif_first() {
    // EXIF 6 (red on top) + one more clockwise turn: red on the right.
    let jpeg = with_exif_orientation(&split_jpeg(), 6);
    let p = rotate_for_upload(&jpeg, 90).expect("rotate");
    let out = image::load_from_memory(&p.bytes).expect("decode").into_rgb8();
    assert_eq!(out.dimensions(), (64, 32));
    assert!(is_red(*out.get_pixel(56, 16)));
    assert!(is_blue(*out.get_pixel(8, 16)));
}

#[test]
fn webp_passes_through() {
    let img = DynamicImage::ImageRgb8(RgbImage::from_pixel(20, 10, Rgb([9, 9, 9])));
    let mut webp = Vec::new();
    img.write_to(&mut Cursor::new(&mut webp), ImageFormat::WebP).expect("webp");
    let p = prepare_for_upload(&webp, None).expect("prepare");
    assert_eq!(p.mime_type, "image/webp");
    assert_eq!(p.file_name, "photo.webp");
    assert_eq!(p.bytes, webp);
}

#[tokio::test]
async fn async_wrappers() {
    let jpeg = with_exif_orientation(&split_jpeg(), 6);
    let p = prepare_for_upload_async(jpeg.clone(), None).await.expect("prepare");
    assert_eq!((p.width, p.height), (32, 64));
    let r = rotate_for_upload_async(jpeg, 270).await.expect("rotate");
    assert_eq!((r.width, r.height), (64, 32));
}
