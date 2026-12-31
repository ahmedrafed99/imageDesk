//! Pixels to vector shapes.
//!
//! Line art and coloured pictures need different treatment: the soft grey edges
//! of a drawing turn into blotches and broken strokes if traced as colours.

use anyhow::{Context, Result, anyhow};
use image::{DynamicImage, RgbaImage, imageops, imageops::FilterType};
use vtracer::{ColorImage, Config, Preset};

/// Line art is enlarged before tracing so that hairlines survive, up to this
/// many times and this many pixels on the longest side.
const MAX_UPSCALE: u32 = 4;
const MAX_TRACE_SIDE: u32 = 4096;
/// Gray level separating ink from paper.
const INK_THRESHOLD: u8 = 170;

/// Traced shapes, ready to be placed in a document of the image's size.
pub struct Traced {
    /// SVG elements in the coordinates of the traced (possibly enlarged) image.
    pub shapes: String,
    /// Traced size divided by the image size.
    pub scale: u32,
}

/// Black ink on white or transparent: almost no colour, few middle grays.
pub fn is_line_art(img: &RgbaImage) -> bool {
    let (mut ink, mut paper, mut other, mut clear) = (0u64, 0u64, 0u64, 0u64);
    for pixel in img.pixels() {
        let [r, g, b, a] = pixel.0;
        if a < 32 {
            clear += 1;
            continue;
        }
        let colorful = r.max(g).max(b) - r.min(g).min(b) > 40;
        match luma(r, g, b) {
            _ if colorful => other += 1,
            0..=95 => ink += 1,
            200.. => paper += 1,
            _ => other += 1,
        }
    }
    let total = ink + paper + other + clear;
    // Ink must be the minority, and drawings on transparency must be dark.
    ink > 0 && other * 100 < total * 15 && ink * 2 < total && (clear == 0 || ink > paper)
}

fn luma(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000) as u8
}

/// Black outlines of everything darker than the paper.
pub fn line_art(img: &RgbaImage) -> Result<Traced> {
    let longest = img.width().max(img.height()).max(1);
    let scale = (MAX_TRACE_SIDE / longest).clamp(1, MAX_UPSCALE);

    // Transparent areas are paper.
    let mut flat = RgbaImage::from_pixel(img.width(), img.height(), image::Rgba([255; 4]));
    imageops::overlay(&mut flat, img, 0, 0);
    let enlarged = imageops::resize(
        &flat,
        img.width() * scale,
        img.height() * scale,
        FilterType::CatmullRom,
    );

    let config = Config {
        binary_threshold: INK_THRESHOLD,
        // Specks smaller than about one original pixel are noise.
        filter_speckle: scale as usize,
        // Whole units are already a fraction of an original pixel here.
        path_precision: Some(if scale > 1 { 0 } else { 2 }),
        ..Config::from_preset(Preset::Bw)
    };
    run(config, enlarged, scale)
}

/// Stacked flat-colour shapes.
pub fn color(img: &DynamicImage) -> Result<Traced> {
    let config = Config {
        filter_speckle: 2,
        ..Config::from_preset(Preset::Poster)
    };
    run(config, img.to_rgba8(), 1)
}

fn run(config: Config, rgba: RgbaImage, scale: u32) -> Result<Traced> {
    let image = ColorImage {
        width: rgba.width() as usize,
        height: rgba.height() as usize,
        pixels: rgba.into_raw(),
    };
    let svg = config
        .build()
        .and_then(|pipeline| pipeline.to_svg(&image))
        .map_err(|e| anyhow!("tracing failed: {e}"))?;
    Ok(Traced {
        shapes: elements(&svg)
            .context("tracer returned no SVG")?
            .to_owned(),
        scale,
    })
}

/// What is between the root `<svg …>` tag and `</svg>`.
fn elements(svg: &str) -> Option<&str> {
    let root = &svg[svg.find("<svg")?..];
    let body = &root[root.find('>')? + 1..];
    Some(body[..body.rfind("</svg>")?].trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn canvas(paint: impl Fn(u32) -> [u8; 4]) -> RgbaImage {
        RgbaImage::from_fn(100, 100, |x, _| Rgba(paint(x)))
    }

    #[test]
    fn tells_line_art_from_other_pictures() {
        let black = [0, 0, 0, 255];
        let white = [255, 255, 255, 255];
        let clear = [0, 0, 0, 0];
        assert!(is_line_art(&canvas(|x| if x < 10 { black } else { white })));
        assert!(is_line_art(&canvas(|x| if x < 10 { black } else { clear })));
        assert!(!is_line_art(&canvas(|x| [(x * 2) as u8, 80, 200, 255])));
        assert!(!is_line_art(&canvas(|x| {
            let v = (x * 255 / 99) as u8;
            [v, v, v, 255]
        })));
        // A white drawing on transparency would vanish if traced as ink.
        assert!(!is_line_art(&canvas(|x| if x < 10 { white } else { clear })));
    }
}
