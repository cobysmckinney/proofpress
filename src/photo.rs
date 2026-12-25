use std::{
    fmt::Write as _,
    fs::File,
    io::{BufWriter, Cursor, Write},
    path::Path,
};

use anyhow::{Result, ensure};
use image::{
    DynamicImage, ImageDecoder, ImageReader, Limits, Rgb, RgbImage, codecs::jpeg::JpegEncoder,
    imageops::FilterType,
};
use sha2::{Digest, Sha256};

use crate::storage::read_limited;

pub fn supported(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|s| {
        matches!(
            s.to_ascii_lowercase().as_str(),
            "jpeg" | "jpg" | "png" | "webp"
        )
    })
}

pub fn read_original(path: &Path) -> Result<(Vec<u8>, String)> {
    let bytes = read_limited(path, 128 << 20)?;
    let mut digest = String::with_capacity(64);
    for byte in Sha256::digest(&bytes) {
        write!(&mut digest, "{byte:02x}")?;
    }
    Ok((bytes, digest))
}

fn decode(bytes: &[u8]) -> Result<DynamicImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(20_000);
    limits.max_image_height = Some(20_000);
    limits.max_alloc = Some(384 << 20);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    ensure!(
        width > 0 && height > 0 && u64::from(width) * u64::from(height) <= 55_000_000,
        "expected an image of at most 55 megapixels"
    );
    let orientation = decoder.orientation()?;
    let mut pixels = DynamicImage::from_decoder(decoder)?;
    pixels.apply_orientation(orientation);
    Ok(pixels)
}

/// Composite before downsampling. Transparent RGB values should never bleed
/// through a proof that has been flattened to an opaque JPEG.
fn flatten(image: DynamicImage) -> DynamicImage {
    if !image.color().has_alpha() {
        return DynamicImage::ImageRgb8(image.into_rgb8());
    }
    let rgba = image.into_rgba8();
    let rgb = RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        Rgb([r, g, b].map(|v| 255 - (((255 - u16::from(v)) * u16::from(a) + 127) / 255) as u8))
    });
    DynamicImage::ImageRgb8(rgb)
}

fn fit(image: DynamicImage, edge: u32) -> DynamicImage {
    if image.width().max(image.height()) > edge {
        image.resize(edge, edge, FilterType::CatmullRom)
    } else {
        image
    }
}

fn jpeg(path: &Path, image: &DynamicImage, quality: u8) -> Result<()> {
    let mut file = BufWriter::new(File::create_new(path)?);
    // Fresh encoder, pixels only. Never pass source EXIF, XMP, comments or ICC.
    JpegEncoder::new_with_quality(&mut file, quality).encode_image(image)?;
    file.flush()?;
    Ok(())
}

pub fn render(source: &Path, gallery: &Path, id: usize) -> Result<String> {
    let (bytes, digest) = read_original(source)?;
    let decoded = decode(&bytes)?;
    drop(bytes);
    let preview = fit(flatten(decoded), 1800);
    let name = format!("{id:03}.jpg");
    jpeg(&gallery.join("proofs").join(&name), &preview, 88)?;
    let thumbnail = fit(preview, 640);
    jpeg(&gallery.join("thumbs").join(&name), &thumbnail, 82)?;
    Ok(digest)
}
