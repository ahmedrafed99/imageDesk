//! Reading files into a `Document`.

use std::io::Cursor;
use std::path::Path;
use std::sync::LazyLock;

use anyhow::{Context, Result};
use image::codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder};
use image::{AnimationDecoder, DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use resvg::usvg;

use crate::document::{Document, Source};
use crate::formats::Format;

pub fn load(path: &Path) -> Result<Document> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    decode(bytes, Format::from_path(path), path.parent())
        .with_context(|| format!("cannot open {}", path.display()))
}

/// Reads a file's contents; `format` is what its name suggests.
pub fn decode(bytes: Vec<u8>, format: Option<Format>, folder: Option<&Path>) -> Result<Document> {
    if format == Some(Format::Svg) || looks_like_svg(&bytes) {
        load_svg(bytes, folder)
    } else {
        load_raster(&bytes, format)
    }
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]);
    let head = head.trim_start_matches('\u{feff}').trim_start();
    head.starts_with("<svg") || (head.starts_with("<?xml") && head.contains("<svg"))
}

/// Parses SVG markup; linked files are looked up in `folder`.
pub fn load_svg(bytes: Vec<u8>, folder: Option<&Path>) -> Result<Document> {
    // Shared by all files: scanning system fonts is slow, and it only happens
    // once an SVG actually contains text.
    static FONTS: LazyLock<usvg::FontdbResolver> = LazyLock::new(usvg::FontdbResolver::system);
    let options = usvg::Options {
        resources_dir: folder.map(Path::to_path_buf),
        ..Default::default()
    };
    let resolvers = usvg::Resolvers {
        font: &*FONTS,
        ..Default::default()
    };
    let tree = Box::new(usvg::Tree::from_data(&bytes, &options, &resolvers)?);
    // Compressed .svgz is not valid UTF-8, so no original text is kept for it.
    let text = String::from_utf8(bytes).ok();
    Ok(Document::new(Source::Vector { tree, text }))
}

fn load_raster(bytes: &[u8], format: Option<Format>) -> Result<Document> {
    let mut reader = ImageReader::new(Cursor::new(bytes));
    // TGA has no signature, so the extension is the starting point and the
    // content, when recognised, wins over a wrong extension.
    if let Some(by_name) = format.and_then(Format::raster) {
        reader.set_format(by_name);
    }
    let reader = reader.with_guessed_format()?;
    let actual = reader.format();

    let mut decoder = reader.into_decoder()?;
    let exif_orientation = decoder.orientation().ok();
    let mut img = DynamicImage::from_decoder(decoder)?;
    if let Some(orientation) = exif_orientation {
        img.apply_orientation(orientation);
    }

    let mut document = Document::new(Source::Raster(img));
    document.animated = actual.is_some_and(|f| is_animated(bytes, f));
    Ok(document)
}

fn is_animated(bytes: &[u8], format: ImageFormat) -> bool {
    let data = || Cursor::new(bytes);
    match format {
        ImageFormat::Gif => {
            GifDecoder::new(data()).is_ok_and(|d| d.into_frames().take(2).count() > 1)
        }
        ImageFormat::Png => PngDecoder::new(data()).is_ok_and(|d| d.is_apng().unwrap_or(false)),
        ImageFormat::WebP => WebPDecoder::new(data()).is_ok_and(|d| d.has_animation()),
        _ => false,
    }
}
