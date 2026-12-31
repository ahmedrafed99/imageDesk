//! Window state and what each action does.

mod canvas;
mod explorer;
mod export_panel;
mod folder;
mod jobs;
mod preview;
mod toolbar;

use std::path::{Path, PathBuf};

use anyhow::Result;
use eframe::egui::{self, CentralPanel, Panel, Ui};
use imagedesk::document::Document;
use imagedesk::formats::{self, Format};
use imagedesk::{APP_NAME, batch, export, load};

use canvas::Canvas;
use export_panel::{Converted, ExportPanel, Request};
use jobs::Job;
use preview::Preview;
use toolbar::{Action, Toolbar};

#[derive(Default)]
pub struct App {
    path: Option<PathBuf>,
    document: Option<Document>,
    siblings: Vec<PathBuf>,
    canvas: Canvas,
    toolbar: Toolbar,
    panel: ExportPanel,
    status: String,
    loading: Option<Job<(PathBuf, Result<Document>)>>,
    /// The open image being converted for preview.
    previewing: Option<Job<Result<Preview>>>,
    preview: Option<Preview>,
    /// A running batch conversion.
    converting: Option<Job<Outcome>>,
    /// What the last save or conversion wrote.
    saved: Option<PathBuf>,
    /// Which picture the canvas holds, to redraw when that changes.
    showing_result: bool,
}

struct Outcome {
    message: String,
    written: Option<PathBuf>,
}

impl App {
    pub fn new(ctx: &egui::Context, initial: Option<PathBuf>) -> Self {
        let mut app = Self::default();
        if let Some(path) = initial {
            app.open(ctx, path);
        }
        app
    }

    fn open(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.saved = None;
        self.discard_preview();
        self.status = format!("Opening {}…", path.display());
        self.loading = Some(Job::spawn(ctx, move || {
            let document = load::load(&path);
            (path, document)
        }));
    }

    fn finish_jobs(&mut self, ctx: &egui::Context) {
        if let Some(result) = jobs::poll(&mut self.loading) {
            match result {
                Some((path, document)) => self.show_document(ctx, path, document),
                None => self.status = "Could not open the file".into(),
            }
        }
        if let Some(result) = jobs::poll(&mut self.previewing) {
            match result {
                Some(Ok(preview)) => {
                    self.preview = Some(preview);
                    self.panel.show_original = false;
                    self.status = "Converted. Nothing is saved yet.".into();
                }
                Some(Err(e)) => self.status = format!("{e:#}"),
                None => self.status = "The conversion crashed".into(),
            }
        }
        if let Some(result) = jobs::poll(&mut self.converting) {
            let outcome = result.unwrap_or_else(|| Outcome {
                message: "The conversion crashed".into(),
                written: None,
            });
            self.status = outcome.message;
            self.saved = outcome.written;
            self.refresh_siblings();
        }
    }

    fn show_document(&mut self, ctx: &egui::Context, path: PathBuf, document: Result<Document>) {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{name} – {APP_NAME}")));
        match document {
            Ok(document) => {
                self.panel.reset_size(document.size());
                self.status = if document.animated {
                    "Animated file: only the first frame is shown and saved".into()
                } else {
                    String::new()
                };
                self.document = Some(document);
            }
            Err(e) => {
                self.document = None;
                self.status = format!("{e:#}");
            }
        }
        self.canvas.invalidate();
        self.canvas.fit();
        self.path = Some(path);
        self.refresh_siblings();
    }

    fn refresh_siblings(&mut self) {
        if let Some(path) = &self.path {
            self.siblings = folder::siblings(path);
        }
    }

    fn browse(&mut self, ctx: &egui::Context, step: isize) {
        let Some(current) = &self.path else { return };
        let count = self.siblings.len() as isize;
        if count == 0 {
            return;
        }
        let index = self
            .siblings
            .iter()
            .position(|p| p.file_name() == current.file_name())
            .unwrap_or(0) as isize;
        let next = self.siblings[(index + step).rem_euclid(count) as usize].clone();
        self.open(ctx, next);
    }

    fn edit(&mut self, change: impl FnOnce(&mut Document)) {
        if let Some(document) = &mut self.document {
            change(document);
            self.panel.reset_size(document.size());
            self.canvas.invalidate();
            self.discard_preview();
        }
    }

    /// Drops the conversion, finished or running: it no longer matches.
    fn discard_preview(&mut self) {
        self.preview = None;
        self.previewing = None;
    }

    /// A preview made with other settings would be misleading.
    fn discard_outdated_preview(&mut self) {
        let outdated = self.preview.as_ref().is_some_and(|p| {
            p.format != self.panel.format || p.options != self.panel.options()
        });
        if outdated {
            self.discard_preview();
            self.status = "Settings changed: convert again".into();
        }
    }

    fn run(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::Open => {
                if let Some(path) = image_dialog().pick_file() {
                    self.open(ctx, path);
                }
            }
            Action::Previous => self.browse(ctx, -1),
            Action::Next => self.browse(ctx, 1),
            Action::RotateLeft => self.edit(|d| d.orientation.rotate_left()),
            Action::RotateRight => self.edit(|d| d.orientation.rotate_right()),
            Action::FlipHorizontal => self.edit(|d| d.orientation.flip_horizontal()),
            Action::FlipVertical => self.edit(|d| d.orientation.flip_vertical()),
            Action::Fit => self.canvas.fit(),
            Action::ActualSize => self.canvas.actual_size(),
            Action::Save if self.preview.is_some() => self.save_preview(),
            Action::Save => self.convert(ctx),
            Action::ShowInExplorer => {
                if let Some(path) = self.path.clone() {
                    self.reveal(&path);
                }
            }
            Action::MakeDefault => {
                self.status = match make_default() {
                    Ok(()) => "In the Settings window, choose ImageDesk for your image types".into(),
                    Err(e) => format!("{e:#}"),
                }
            }
        }
    }

    fn reveal(&mut self, path: &Path) {
        if let Err(e) = explorer::reveal(path) {
            self.status = format!("{e:#}");
        }
    }

    /// Converts the open image in memory and shows the result.
    fn convert(&mut self, ctx: &egui::Context) {
        let (Some(document), Some(path), None) = (&self.document, &self.path, &self.previewing)
        else {
            return;
        };
        let document = document.clone();
        let folder = path.parent().map(Path::to_path_buf);
        let format = self.panel.format;
        let options = self.panel.options();
        self.saved = None;
        self.status = format!("Converting to {}…", format.name());
        self.previewing = Some(Job::spawn(ctx, move || {
            Preview::convert(&document, format, options, folder.as_deref())
        }));
    }

    /// Writes the previewed bytes; the dialog confirms any overwrite.
    fn save_preview(&mut self) {
        let (Some(preview), Some(path)) = (&self.preview, &self.path) else {
            return;
        };
        let format = preview.format;
        let suggested = batch::output_path(path, format, None);
        let mut dialog = rfd::FileDialog::new().add_filter(format.name(), format.extensions());
        if let Some(folder) = suggested.parent() {
            dialog = dialog.set_directory(folder);
        }
        if let Some(name) = suggested.file_name() {
            dialog = dialog.set_file_name(name.to_string_lossy());
        }
        let Some(mut target) = dialog.save_file() else {
            return;
        };
        if Format::from_path(&target) != Some(format) {
            target.as_mut_os_string().push(format!(".{}", format.extension()));
        }
        match export::write(&target, &preview.bytes) {
            Ok(()) => {
                self.status = format!("Saved {}", target.display());
                self.saved = Some(target);
                self.refresh_siblings();
            }
            Err(e) => self.status = format!("{e:#}"),
        }
    }

    fn convert_files(&mut self, ctx: &egui::Context) {
        self.saved = None;
        let Some(inputs) = image_dialog().set_title("Files to convert").pick_files() else {
            return;
        };
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Folder for the converted files")
            .pick_folder()
        else {
            return;
        };
        let format = self.panel.format;
        let options = self.panel.batch_options();
        self.converting = Some(Job::spawn(ctx, move || {
            convert_all(&inputs, format, &folder, &options)
        }));
    }

    /// Draws the conversion result, or the source if that is what is wanted.
    fn show_picture(&mut self, ui: &mut Ui) {
        let result = self
            .preview
            .as_ref()
            .filter(|_| !self.panel.show_original)
            .and_then(|p| p.result.as_ref());
        if result.is_some() != self.showing_result {
            self.showing_result = result.is_some();
            self.canvas.invalidate();
        }
        let Some(document) = result.or(self.document.as_ref()) else {
            ui.centered_and_justified(|ui| {
                ui.label("Drop an image here, or press Ctrl+O");
            });
            return;
        };
        if let Err(e) = self.canvas.show(ui, document) {
            self.status = format!("{e:#}");
        }
    }
}

fn convert_all(
    inputs: &[PathBuf],
    format: Format,
    folder: &Path,
    options: &export::ExportOptions,
) -> Outcome {
    let mut written = None;
    let mut failures = Vec::new();
    for input in inputs {
        // Existing files are never replaced by a batch.
        match batch::convert(input, format, Some(folder), options, false) {
            Ok(output) => written = Some(output),
            Err(e) => failures.push(format!("{}: {e:#}", input.display())),
        }
    }
    let done = inputs.len() - failures.len();
    let mut message = format!("Converted {done} of {} to {}", inputs.len(), folder.display());
    if let Some(first) = failures.first() {
        message.push_str(&format!(". {} failed, first: {first}", failures.len()));
    }
    // Showing one of the new files opens the folder they are in.
    Outcome { message, written }
}

fn image_dialog() -> rfd::FileDialog {
    rfd::FileDialog::new()
        .add_filter("Images", &formats::openable_extensions())
        .add_filter("All files", &["*"])
}

#[cfg(windows)]
fn make_default() -> Result<()> {
    imagedesk::register::register(&std::env::current_exe()?)?;
    imagedesk::register::open_default_apps_settings()
}

#[cfg(not(windows))]
fn make_default() -> Result<()> {
    anyhow::bail!("only available on Windows")
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.finish_jobs(ctx);
        let dropped = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_owned()));
        if let Some(path) = dropped {
            self.open(ctx, path);
        }
        if let Some(action) = toolbar::shortcut(ctx) {
            self.run(ctx, action);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let has_image = self.document.is_some();

        let action = Panel::top("toolbar")
            .show(ui, |ui| {
                self.toolbar.show(ui, has_image, self.siblings.len() > 1)
            })
            .inner;

        let mut reveal_saved = false;
        Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.saved.is_some() {
                    reveal_saved = ui.button("Show saved file in Explorer").clicked();
                }
                if let Some(document) = &self.document {
                    let (w, h) = document.size();
                    ui.label(format!("{w} × {h}"));
                    ui.label(format!("{:.0}%", self.canvas.zoom_percent()));
                    ui.separator();
                }
                ui.add(egui::Label::new(&self.status).truncate());
            });
        });

        let request = Panel::right("export")
            .default_size(230.0)
            .show(ui, |ui| {
                let size = self.document.as_ref().map(Document::size);
                let converted = self.preview.as_ref().map(|p| Converted {
                    summary: format!("{} result: {}", p.format.name(), p.size_text()),
                    visible: p.result.is_some(),
                });
                let busy = self.previewing.is_some() || self.converting.is_some();
                self.panel.show(ui, size, converted, busy)
            })
            .inner;
        self.discard_outdated_preview();

        CentralPanel::default().show(ui, |ui| self.show_picture(ui));

        if let Some(action) = action {
            self.run(&ctx, action);
        }
        if reveal_saved && let Some(path) = self.saved.clone() {
            self.reveal(&path);
        }
        match request {
            Some(Request::Convert) => self.convert(&ctx),
            Some(Request::Save) => self.save_preview(),
            Some(Request::Discard) => self.discard_preview(),
            Some(Request::ConvertFiles) => self.convert_files(&ctx),
            None => {}
        }
    }
}
