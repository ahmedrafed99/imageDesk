//! A conversion held in memory, so it can be looked at before it is saved.

use std::path::Path;

use anyhow::Result;
use imagedesk::document::Document;
use imagedesk::export::{self, ExportOptions};
use imagedesk::formats::Format;
use imagedesk::load;

pub struct Preview {
    pub format: Format,
    pub options: ExportOptions,
    /// Exactly what saving will write.
    pub bytes: Vec<u8>,
    /// The bytes read back; `None` for formats that cannot be opened.
    pub result: Option<Document>,
}

impl Preview {
    pub fn convert(
        document: &Document,
        format: Format,
        options: ExportOptions,
        folder: Option<&Path>,
    ) -> Result<Self> {
        let bytes = export::encode(document, format, &options)?;
        let result = format
            .can_open()
            .then(|| load::decode(bytes.clone(), Some(format), folder))
            .transpose()?;
        Ok(Self {
            format,
            options,
            bytes,
            result,
        })
    }

    /// The file size, for people.
    pub fn size_text(&self) -> String {
        let bytes = self.bytes.len() as f64;
        match bytes {
            b if b < 1024.0 => format!("{b} B"),
            b if b < 1024.0 * 1024.0 => format!("{:.0} KB", b / 1024.0),
            b => format!("{:.1} MB", b / (1024.0 * 1024.0)),
        }
    }
}
