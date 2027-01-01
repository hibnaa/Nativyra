//! Picture files. Decoding takes a while, so do it on another thread.
use crate::{Image, Rgba};
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader, Limits};
use std::io::Cursor;

/// Pixels of a file before it is scaled down.
const PIXELS: u64 = 100_000_000;
/// Memory for decoding.
const BYTES: u64 = 512 << 20;

/// Why the bytes of a picture could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PictureError {
    /// Not a PNG, JPEG, GIF or WebP file.
    Unknown,
    /// More than 100 million pixels, or too much memory would be needed.
    TooLarge,
    Damaged(String),
}
impl std::fmt::Display for PictureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown => f.write_str("unknown picture format"),
            Self::TooLarge => f.write_str("picture too large"),
            Self::Damaged(reason) => write!(f, "damaged picture: {reason}"),
        }
    }
}
impl std::error::Error for PictureError {}
impl From<ImageError> for PictureError {
    fn from(error: ImageError) -> Self {
        match error {
            ImageError::Unsupported(_) => Self::Unknown,
            ImageError::Limits(_) => Self::TooLarge,
            error => Self::Damaged(error.to_string()),
        }
    }
}

impl Image {
    /// Read a PNG, JPEG, GIF or WebP file, whatever its name says. Larger
    /// pictures are scaled down until no side is longer than `side` pixels,
    /// which keeps photos from filling the graphics memory. Photos are turned
    /// the right way up, and of an animation only the first picture is used.
    ///
    /// Safe for files from strangers, whose size is checked before memory is
    /// used for it. Large ones take some hundred milliseconds.
    pub fn decode(bytes: &[u8], side: u32) -> Result<Self, PictureError> {
        let reader = ImageReader::new(Cursor::new(bytes));
        let mut reader = reader
            .with_guessed_format()
            .map_err(|e| PictureError::Damaged(e.to_string()))?;
        let mut limits = Limits::default();
        limits.max_alloc = Some(BYTES);
        reader.limits(limits);
        let mut decoder = reader.into_decoder()?;
        let (w, h) = decoder.dimensions();
        if u64::from(w) * u64::from(h) > PIXELS || decoder.total_bytes() > BYTES {
            return Err(PictureError::TooLarge);
        }
        let orientation = decoder.orientation();
        let mut picture = DynamicImage::from_decoder(decoder)?;
        if let Ok(orientation) = orientation {
            picture.apply_orientation(orientation);
        }
        let side = side.max(1);
        if picture.width().max(picture.height()) > side {
            picture = picture.thumbnail(side, side);
        }
        let picture = picture.into_rgba8();
        let pixels: Vec<Rgba> = picture.pixels().map(|p| p.0).collect();
        let (w, h) = picture.dimensions();
        Self::new(w, h, pixels).ok_or_else(|| PictureError::Damaged("no pixels".into()))
    }
    /// The picture as a PNG file, for example to store one that was pasted.
    pub fn to_png(&self) -> Result<Vec<u8>, PictureError> {
        let (w, h) = self.size();
        let pixels: Vec<u8> = self.rgba().into_iter().flatten().collect();
        let picture = image::RgbaImage::from_raw(w, h, pixels);
        let picture = picture.ok_or(PictureError::TooLarge)?;
        let mut out = Cursor::new(Vec::new());
        picture.write_to(&mut out, image::ImageFormat::Png)?;
        Ok(out.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, RgbaImage};

    fn file(w: u32, h: u32, format: ImageFormat) -> Vec<u8> {
        let picture = RgbaImage::from_fn(w, h, |x, _| {
            image::Rgba(if x < w / 2 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            })
        });
        let mut picture = DynamicImage::from(picture);
        if format == ImageFormat::Jpeg {
            picture = picture.into_rgb8().into();
        }
        let mut out = Cursor::new(Vec::new());
        picture.write_to(&mut out, format).unwrap();
        out.into_inner()
    }

    #[test]
    fn every_format_is_read_and_scaled_down() {
        use ImageFormat::*;
        for format in [Png, Jpeg, Gif, WebP] {
            let bytes = file(64, 32, format);
            let image = Image::decode(&bytes, 4096).unwrap();
            assert_eq!(image.size(), (64, 32), "{format:?}");
            let pixels = image.rgba();
            let near = |a: Rgba, b: Rgba| a.iter().zip(b).all(|(&a, b)| a.abs_diff(b) < 9);
            assert!(near(pixels[3], [255, 0, 0, 255]), "{format:?}");
            assert!(near(pixels[60], [0, 0, 255, 255]), "{format:?}");
            assert_eq!(Image::decode(&bytes, 16).unwrap().size(), (16, 8));
        }
    }
    #[test]
    fn png_keeps_every_pixel() {
        let pixels = vec![[1, 2, 3, 4], [250, 9, 0, 255], [0; 4], [7, 7, 7, 128]];
        let image = Image::new(2, 2, pixels.clone()).unwrap();
        let back = Image::decode(&image.to_png().unwrap(), 9).unwrap();
        assert_eq!(back.rgba(), pixels);
    }
    #[test]
    fn harmful_files_are_refused() {
        for bytes in [
            &b""[..],
            b"hello",
            b"<svg/>",
            b"BM123456789012345678901234567890",
        ] {
            assert_eq!(Image::decode(bytes, 99).unwrap_err(), PictureError::Unknown);
        }
        let good = file(64, 64, ImageFormat::Png);
        let half = Image::decode(&good[..good.len() / 2], 99);
        assert!(matches!(half, Err(PictureError::Damaged(_))));
        // A few bytes that claim to be 60000 pixels wide and high.
        let mut bomb = good;
        bomb[16..20].copy_from_slice(&60000u32.to_be_bytes());
        bomb[20..24].copy_from_slice(&60000u32.to_be_bytes());
        let crc = crc(&bomb[12..29]).to_be_bytes();
        bomb[29..33].copy_from_slice(&crc);
        assert_eq!(
            Image::decode(&bomb, 99).unwrap_err(),
            PictureError::TooLarge
        );
    }
    fn crc(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!0u32, |crc, &b| {
            (0..8).fold(crc ^ u32::from(b), |c, _| {
                (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg())
            })
        })
    }
}
