//! The single list of supported formats. Dialogs, the CLI, folder browsing and
//! the Windows registration all read from here.

use std::path::Path;

use image::ImageFormat;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    Png,
    Jpeg,
    Webp,
    Svg,
    Gif,
    Bmp,
    Tiff,
    Ico,
    Avif,
    Tga,
    Qoi,
    Pnm,
    Dds,
    Hdr,
    Exr,
    Farbfeld,
}

impl Format {
    pub const ALL: [Format; 16] = [
        Format::Png,
        Format::Jpeg,
        Format::Webp,
        Format::Svg,
        Format::Gif,
        Format::Bmp,
        Format::Tiff,
        Format::Ico,
        Format::Avif,
        Format::Tga,
        Format::Qoi,
        Format::Pnm,
        Format::Dds,
        Format::Hdr,
        Format::Exr,
        Format::Farbfeld,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Format::Png => "PNG",
            Format::Jpeg => "JPEG",
            Format::Webp => "WebP",
            Format::Svg => "SVG",
            Format::Gif => "GIF",
            Format::Bmp => "BMP",
            Format::Tiff => "TIFF",
            Format::Ico => "ICO",
            Format::Avif => "AVIF",
            Format::Tga => "TGA",
            Format::Qoi => "QOI",
            Format::Pnm => "PNM",
            Format::Dds => "DDS",
            Format::Hdr => "HDR",
            Format::Exr => "EXR",
            Format::Farbfeld => "Farbfeld",
        }
    }

    /// Lowercase extensions; the first one is used for new files.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Format::Png => &["png"],
            Format::Jpeg => &["jpg", "jpeg", "jfif", "jpe"],
            Format::Webp => &["webp"],
            Format::Svg => &["svg", "svgz"],
            Format::Gif => &["gif"],
            Format::Bmp => &["bmp", "dib"],
            Format::Tiff => &["tif", "tiff"],
            Format::Ico => &["ico"],
            Format::Avif => &["avif"],
            Format::Tga => &["tga"],
            Format::Qoi => &["qoi"],
            Format::Pnm => &["ppm", "pgm", "pbm", "pam", "pnm"],
            Format::Dds => &["dds"],
            Format::Hdr => &["hdr"],
            Format::Exr => &["exr"],
            Format::Farbfeld => &["ff"],
        }
    }

    pub fn extension(self) -> &'static str {
        self.extensions()[0]
    }

    /// AVIF decoding needs a native C library, so it is write-only here.
    pub fn can_open(self) -> bool {
        self != Format::Avif
    }

    pub fn can_save(self) -> bool {
        self != Format::Dds
    }

    /// The `image` crate's id for raster formats; SVG is handled separately.
    pub fn raster(self) -> Option<ImageFormat> {
        Some(match self {
            Format::Png => ImageFormat::Png,
            Format::Jpeg => ImageFormat::Jpeg,
            Format::Webp => ImageFormat::WebP,
            Format::Svg => return None,
            Format::Gif => ImageFormat::Gif,
            Format::Bmp => ImageFormat::Bmp,
            Format::Tiff => ImageFormat::Tiff,
            Format::Ico => ImageFormat::Ico,
            Format::Avif => ImageFormat::Avif,
            Format::Tga => ImageFormat::Tga,
            Format::Qoi => ImageFormat::Qoi,
            Format::Pnm => ImageFormat::Pnm,
            Format::Dds => ImageFormat::Dds,
            Format::Hdr => ImageFormat::Hdr,
            Format::Exr => ImageFormat::OpenExr,
            Format::Farbfeld => ImageFormat::Farbfeld,
        })
    }

    pub fn from_extension(ext: &str) -> Option<Format> {
        let ext = ext.to_ascii_lowercase();
        Format::ALL
            .into_iter()
            .find(|f| f.extensions().contains(&ext.as_str()))
    }

    pub fn from_path(path: &Path) -> Option<Format> {
        Format::from_extension(path.extension()?.to_str()?)
    }

    /// Accepts a format name or any of its extensions.
    pub fn parse(text: &str) -> Option<Format> {
        Format::from_extension(text).or_else(|| {
            Format::ALL
                .into_iter()
                .find(|f| f.name().eq_ignore_ascii_case(text))
        })
    }
}

pub fn openable_extensions() -> Vec<&'static str> {
    Format::ALL
        .into_iter()
        .filter(|f| f.can_open())
        .flat_map(|f| f.extensions().iter().copied())
        .collect()
}

pub fn can_open_path(path: &Path) -> bool {
    Format::from_path(path).is_some_and(Format::can_open)
}
