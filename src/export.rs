//! Turning a `Document` into the bytes of a chosen format.

use std::io::Cursor;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use image::codecs::avif::AvifEncoder;
use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ExtendedColorType, RgbImage, RgbaImage, imageops};

use crate::document::Document;
use crate::formats::Format;
use crate::resize::{Resize, fit_within};
use crate::svg_export;
pub use crate::svg_export::SvgMode;

const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExportOptions {
    pub resize: Resize,
    /// 1..=100, used by JPEG and AVIF.
    pub quality: u8,
    /// Fills transparent areas in formats without transparency.
    pub background: [u8; 3],
    /// How pixels become SVG.
    pub svg_mode: SvgMode,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            resize: Resize::default(),
            quality: 90,
            background: [255, 255, 255],
            svg_mode: SvgMode::Auto,
        }
    }
}

pub fn uses_quality(format: Format) -> bool {
    matches!(format, Format::Jpeg | Format::Avif)
}

pub fn uses_background(format: Format) -> bool {
    matches!(format, Format::Jpeg | Format::Pnm | Format::Hdr)
}

pub fn encode(doc: &Document, format: Format, options: &ExportOptions) -> Result<Vec<u8>> {
    ensure!(format.can_save(), "{} cannot be written", format.name());
    let size = options.resize.resolve(doc.size())?;
    if format == Format::Svg {
        return svg_export::encode(doc, size, options);
    }

    let img = doc.render(size)?;
    let mut out = Cursor::new(Vec::new());
    match format {
        Format::Jpeg => {
            let rgb = flatten(&img, options.background);
            JpegEncoder::new_with_quality(&mut out, options.quality).encode_image(&rgb)?;
        }
        Format::Avif => {
            let encoder = AvifEncoder::new_with_speed_quality(&mut out, 6, options.quality);
            img.to_rgba8().write_with_encoder(encoder)?;
        }
        Format::Ico => write_ico(doc, size, &mut out)?,
        _ => {
            let target = format.raster().context("not a raster format")?;
            // Each encoder accepts only some pixel layouts.
            let prepared = match format {
                // PNG has no floating-point pixels, which HDR and EXR files use.
                Format::Png => match img {
                    DynamicImage::ImageRgb32F(_) => img.to_rgb16().into(),
                    DynamicImage::ImageRgba32F(_) => img.to_rgba16().into(),
                    _ => img,
                },
                Format::Tiff => img,
                Format::Pnm => DynamicImage::ImageRgb8(flatten(&img, options.background)),
                Format::Hdr => DynamicImage::ImageRgb8(flatten(&img, options.background))
                    .to_rgb32f()
                    .into(),
                Format::Exr => img.to_rgba32f().into(),
                Format::Farbfeld => img.to_rgba16().into(),
                _ => img.to_rgba8().into(),
            };
            prepared.write_to(&mut out, target)?;
        }
    }
    Ok(out.into_inner())
}

/// Encodes and writes; a failed export never leaves a partial file behind.
pub fn save(doc: &Document, path: &Path, format: Format, options: &ExportOptions) -> Result<()> {
    write(path, &encode(doc, format, options)?)
}

/// Writes already encoded bytes, all or nothing.
pub fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut temp = path.as_os_str().to_owned();
    temp.push(".part");
    let temp = Path::new(&temp);
    std::fs::write(temp, bytes)
        .and_then(|()| std::fs::rename(temp, path))
        .with_context(|| format!("cannot write {}", path.display()))
}

fn flatten(img: &DynamicImage, background: [u8; 3]) -> RgbImage {
    let rgba = img.to_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let mix = |top: u8, under: u8| {
            ((top as u32 * a as u32 + under as u32 * (255 - a as u32) + 127) / 255) as u8
        };
        image::Rgb([
            mix(r, background[0]),
            mix(g, background[1]),
            mix(b, background[2]),
        ])
    })
}

/// An icon holds several square sizes, each rendered from the source.
fn write_ico(doc: &Document, size: (u32, u32), out: &mut Cursor<Vec<u8>>) -> Result<()> {
    let longest = size.0.max(size.1);
    let limit = if doc.is_vector() { 256 } else { longest.min(256) };
    let mut sides: Vec<u32> = ICO_SIZES.into_iter().filter(|&s| s <= limit).collect();
    if !sides.contains(&limit) {
        sides.push(limit);
    }

    let mut frames = Vec::new();
    for side in sides {
        // Vectors may need enlarging to reach `side`; rasters never do.
        let scale = side as f64 / longest as f64;
        let fitted = if doc.is_vector() {
            (
                ((size.0 as f64 * scale).round() as u32).clamp(1, side),
                ((size.1 as f64 * scale).round() as u32).clamp(1, side),
            )
        } else {
            fit_within(size, side)
        };
        let img = doc.render(fitted)?.to_rgba8();
        let mut square = RgbaImage::new(side, side);
        imageops::overlay(
            &mut square,
            &img,
            ((side - img.width()) / 2) as i64,
            ((side - img.height()) / 2) as i64,
        );
        frames.push(IcoFrame::as_png(
            square.as_raw(),
            side,
            side,
            ExtendedColorType::Rgba8,
        )?);
    }
    IcoEncoder::new(out).encode_images(&frames)?;
    Ok(())
}
