//! Pure resize logic, kept free of Spin so it can be tested on the host.

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageError, ImageReader, Limits};
use std::io::Cursor;

/// Largest width or height accepted, for both the input image and the requested size.
pub const MAX_DIMENSION: u32 = 4000;
const JPEG_QUALITY: u8 = 75;

#[derive(Debug, PartialEq)]
pub enum ResizeError {
    /// The input image is wider or taller than [`MAX_DIMENSION`].
    TooLarge,
    /// The input isn't a supported image (JPEG, PNG, WebP, GIF).
    Decode(String),
}

/// Reads `width` and `height` from a query string.
///
/// Both or neither must be given; each must be an integer in `1..=MAX_DIMENSION`.
pub fn parse_dimensions(query: Option<&str>) -> Result<Option<(u32, u32)>, String> {
    let pairs: Vec<_> = url::form_urlencoded::parse(query.unwrap_or_default().as_bytes()).collect();
    let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.to_string());
    let parse = |key: &str, raw: String| -> Result<u32, String> {
        match raw.parse::<u32>() {
            Ok(v) if (1..=MAX_DIMENSION).contains(&v) => Ok(v),
            _ => Err(format!("`{key}` must be a whole number from 1 to {MAX_DIMENSION}, got `{raw}`")),
        }
    };
    match (get("width"), get("height")) {
        (None, None) => Ok(None),
        (Some(w), Some(h)) => Ok(Some((parse("width", w)?, parse("height", h)?))),
        _ => Err("give both `width` and `height`, or neither".to_owned()),
    }
}

/// Decodes `input`, resizes it to exactly `dims` (if given) and encodes it as JPEG.
pub fn resize_to_jpeg(input: &[u8], dims: Option<(u32, u32)>) -> Result<Vec<u8>, ResizeError> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);

    let mut reader = ImageReader::new(Cursor::new(input))
        .with_guessed_format()
        .map_err(|e| ResizeError::Decode(e.to_string()))?;
    reader.limits(limits);
    let img = reader.decode().map_err(|e| match e {
        ImageError::Limits(_) => ResizeError::TooLarge,
        other => ResizeError::Decode(other.to_string()),
    })?;

    let img = match dims {
        Some((w, h)) => img.resize_exact(w, h, FilterType::Lanczos3),
        None => img,
    };

    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
        .encode_image(&DynamicImage::ImageRgb8(img.to_rgb8()))
        .map_err(|e| ResizeError::Decode(e.to_string()))?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, RgbImage};
    use std::io::Cursor;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        RgbImage::new(w, h)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    fn jpeg_dims(bytes: &[u8]) -> (u32, u32) {
        let img = image::load_from_memory_with_format(bytes, ImageFormat::Jpeg).unwrap();
        (img.width(), img.height())
    }

    #[test]
    fn parses_dimensions() {
        assert_eq!(parse_dimensions(Some("width=480&height=380")), Ok(Some((480, 380))));
        assert_eq!(parse_dimensions(None), Ok(None));
        assert_eq!(parse_dimensions(Some("")), Ok(None));
        assert_eq!(parse_dimensions(Some("width=4000&height=4000")), Ok(Some((4000, 4000))));
    }

    #[test]
    fn rejects_bad_dimensions() {
        for q in ["width=0&height=10", "width=4001&height=10", "width=10&height=abc", "width=10"] {
            assert!(parse_dimensions(Some(q)).is_err(), "{q} should be rejected");
        }
    }

    #[test]
    fn resizes_to_exact_jpeg() {
        let out = resize_to_jpeg(&png(960, 720), Some((480, 380))).unwrap();
        assert_eq!(jpeg_dims(&out), (480, 380));
    }

    #[test]
    fn no_dims_reencodes_as_jpeg() {
        let out = resize_to_jpeg(&png(64, 32), None).unwrap();
        assert_eq!(jpeg_dims(&out), (64, 32));
    }

    #[test]
    fn rejects_oversized_input() {
        assert_eq!(resize_to_jpeg(&png(4001, 10), Some((10, 10))), Err(ResizeError::TooLarge));
    }

    #[test]
    fn rejects_non_image() {
        assert!(matches!(resize_to_jpeg(b"nope", None), Err(ResizeError::Decode(_))));
    }
}
