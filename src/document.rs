//! An opened image and the edits made to it. The source is never modified;
//! edits are applied when rendering, so vectors stay sharp at any size.

use anyhow::{Context, Result};
use image::{DynamicImage, RgbaImage, imageops::FilterType};
use resvg::{tiny_skia, usvg};

use crate::orientation::Orientation;

#[derive(Clone)]
pub enum Source {
    Raster(DynamicImage),
    Vector {
        tree: Box<usvg::Tree>,
        /// The original markup, kept for lossless SVG to SVG saves.
        text: Option<String>,
    },
}

#[derive(Clone)]
pub struct Document {
    pub source: Source,
    pub orientation: Orientation,
    /// The file has several frames but only the first one is used.
    pub animated: bool,
}

impl Document {
    pub fn new(source: Source) -> Self {
        Self {
            source,
            orientation: Orientation::default(),
            animated: false,
        }
    }

    pub fn is_vector(&self) -> bool {
        matches!(self.source, Source::Vector { .. })
    }

    /// Size of the source before any rotation.
    pub fn source_size(&self) -> (u32, u32) {
        match &self.source {
            Source::Raster(img) => (img.width(), img.height()),
            Source::Vector { tree, .. } => {
                let size = tree.size().to_int_size();
                (size.width(), size.height())
            }
        }
    }

    /// Size as shown on screen.
    pub fn size(&self) -> (u32, u32) {
        self.orientation.size(self.source_size())
    }

    /// Pixels at `size` (in on-screen orientation).
    pub fn render(&self, size: (u32, u32)) -> Result<DynamicImage> {
        let (w, h) = self.orientation.size(size);
        let img = match &self.source {
            Source::Raster(img) if (w, h) == (img.width(), img.height()) => img.clone(),
            Source::Raster(img) => img.resize_exact(w, h, FilterType::Lanczos3),
            Source::Vector { tree, .. } => rasterize(tree, (w, h))?,
        };
        Ok(self.orientation.apply(img))
    }
}

fn rasterize(tree: &usvg::Tree, (w, h): (u32, u32)) -> Result<DynamicImage> {
    let mut pixmap = tiny_skia::Pixmap::new(w, h).context("SVG is too large to render")?;
    let transform = tiny_skia::Transform::from_scale(
        w as f32 / tree.size().width(),
        h as f32 / tree.size().height(),
    );
    resvg::render(tree, transform, &mut pixmap.as_mut());
    let rgba = RgbaImage::from_raw(w, h, pixmap.take_demultiplied())
        .context("unexpected render buffer size")?;
    Ok(DynamicImage::ImageRgba8(rgba))
}
