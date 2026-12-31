//! Writing SVG: vectors stay vectors; pixels are traced or embedded.

use anyhow::Result;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::ImageFormat;
use resvg::usvg;

use crate::document::{Document, Source};
use crate::export::ExportOptions;
use crate::trace::{self, Traced};

/// How pixels become SVG.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SvgMode {
    /// Line art or colour, whichever the picture looks like.
    Auto,
    LineArt,
    Color,
    /// Put the exact pixels inside an SVG file.
    Embed,
}

impl SvgMode {
    pub const ALL: [SvgMode; 4] = [Self::Auto, Self::LineArt, Self::Color, Self::Embed];

    /// Name used on the command line.
    pub fn id(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::LineArt => "line-art",
            Self::Color => "color",
            Self::Embed => "embed",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Trace (automatic)",
            Self::LineArt => "Trace as line art",
            Self::Color => "Trace in colour",
            Self::Embed => "Embed pixels",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Auto => "Real vectors, choosing line art or colour from the picture",
            Self::LineArt => "Black and white only: drawings, icons, scans",
            Self::Color => "Flat colour shapes: logos and illustrations",
            Self::Embed => "Looks identical, but does not scale like a vector",
        }
    }
}

pub(crate) fn encode(doc: &Document, size: (u32, u32), options: &ExportOptions) -> Result<Vec<u8>> {
    let svg = match &doc.source {
        Source::Vector { tree, text } => vector(doc, tree, text.as_deref(), size),
        Source::Raster(_) => raster(doc, size, options.svg_mode)?,
    };
    Ok(svg.into_bytes())
}

fn vector(doc: &Document, tree: &usvg::Tree, text: Option<&str>, size: (u32, u32)) -> String {
    let unchanged = doc.orientation.is_identity() && size == doc.size();
    if let (true, Some(text)) = (unchanged, text) {
        return text.to_owned();
    }
    let inner_size = doc.orientation.size(size);
    let turn = doc.orientation.svg_transform(inner_size);
    let scale_x = inner_size.0 as f32 / tree.size().width();
    let scale_y = inner_size.1 as f32 / tree.size().height();
    let body = tree.to_string(&usvg::WriteOptions::default());
    wrap(
        size,
        &format!("<g transform=\"{turn} scale({scale_x} {scale_y})\">{body}</g>"),
    )
}

fn raster(doc: &Document, size: (u32, u32), mode: SvgMode) -> Result<String> {
    let img = doc.render(size)?;
    let line_art = match mode {
        SvgMode::Auto => trace::is_line_art(&img.to_rgba8()),
        SvgMode::LineArt => true,
        SvgMode::Color => false,
        SvgMode::Embed => return embed(&img, size),
    };
    Ok(if line_art {
        let rgba = img.to_rgba8();
        // Keep the white paper; a drawing on transparency stays transparent.
        let paper = if rgba.pixels().all(|p| p.0[3] == 255) {
            "<rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>"
        } else {
            ""
        };
        traced(size, paper, trace::line_art(&rgba)?)
    } else {
        traced(size, "", trace::color(&img)?)
    })
}

fn traced(size: (u32, u32), background: &str, Traced { shapes, scale }: Traced) -> String {
    let shapes = match scale {
        1 => shapes,
        _ => format!(
            "<g transform=\"scale({})\">{shapes}</g>",
            1.0 / scale as f32
        ),
    };
    wrap(size, &format!("{background}{shapes}"))
}

fn embed(img: &image::DynamicImage, (w, h): (u32, u32)) -> Result<String> {
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, ImageFormat::Png)?;
    let data = STANDARD.encode(png.into_inner());
    Ok(wrap(
        (w, h),
        &format!("<image width=\"{w}\" height=\"{h}\" href=\"data:image/png;base64,{data}\"/>"),
    ))
}

fn wrap((w, h): (u32, u32), body: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" \
         viewBox=\"0 0 {w} {h}\">{body}</svg>\n"
    )
}
