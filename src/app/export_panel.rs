//! The side panel: target format and its settings.

use eframe::egui::{self, DragValue, Slider, Ui};
use imagedesk::export::{self, ExportOptions, SvgMode};
use imagedesk::formats::Format;
use imagedesk::resize::Resize;

pub enum Request {
    Convert,
    Save,
    Discard,
    ConvertFiles,
}

/// What the panel needs to know about a finished conversion.
pub struct Converted {
    pub summary: String,
    /// False when the format cannot be shown (AVIF).
    pub visible: bool,
}

pub struct ExportPanel {
    pub format: Format,
    pub options: ExportOptions,
    resize: bool,
    width: u32,
    height: u32,
    keep_ratio: bool,
    /// While a conversion is shown, look at the source instead.
    pub show_original: bool,
}

impl Default for ExportPanel {
    fn default() -> Self {
        Self {
            format: Format::Png,
            options: ExportOptions::default(),
            resize: false,
            width: 0,
            height: 0,
            keep_ratio: true,
            show_original: false,
        }
    }
}

impl ExportPanel {
    /// Starts the size fields at the current image size.
    pub fn reset_size(&mut self, (width, height): (u32, u32)) {
        self.resize = false;
        self.width = width;
        self.height = height;
    }

    /// The settings for the open image.
    pub fn options(&self) -> ExportOptions {
        let resize = if self.resize {
            Resize {
                width: Some(self.width),
                height: Some(self.height),
            }
        } else {
            Resize::default()
        };
        ExportOptions {
            resize,
            ..self.options
        }
    }

    /// The settings for many files: with the ratio kept, only the width
    /// applies so each file keeps its own shape.
    pub fn batch_options(&self) -> ExportOptions {
        let mut options = self.options();
        if self.keep_ratio {
            options.resize.height = None;
        }
        options
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        image: Option<(u32, u32)>,
        converted: Option<Converted>,
        busy: bool,
    ) -> Option<Request> {
        let mut request = None;
        ui.heading("Convert");
        ui.add_space(6.0);

        egui::ComboBox::from_label("Format")
            .selected_text(self.format.name())
            .show_ui(ui, |ui| {
                for format in Format::ALL.into_iter().filter(|f| f.can_save()) {
                    ui.selectable_value(&mut self.format, format, format.name());
                }
            });

        if export::uses_quality(self.format) {
            ui.add(Slider::new(&mut self.options.quality, 1..=100).text("Quality"));
        }
        if export::uses_background(self.format) {
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut self.options.background);
                ui.label("Behind transparency");
            });
        }
        if self.format == Format::Svg {
            ui.label("Pixels to SVG:");
            for mode in SvgMode::ALL {
                ui.radio_value(&mut self.options.svg_mode, mode, mode.label())
                    .on_hover_text(mode.hint());
            }
        }

        ui.separator();
        ui.checkbox(&mut self.resize, "Resize");
        if self.resize {
            self.size_fields(ui, image);
        }

        ui.separator();
        ui.add_enabled_ui(!busy, |ui| {
            match converted {
                None => {
                    if ui
                        .add_enabled(image.is_some(), egui::Button::new("Convert"))
                        .on_hover_text("Shows the result. Nothing is saved yet.")
                        .clicked()
                    {
                        request = Some(Request::Convert);
                    }
                }
                Some(converted) => {
                    ui.label(converted.summary);
                    if converted.visible {
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.show_original, false, "Result");
                            ui.selectable_value(&mut self.show_original, true, "Original");
                        });
                    } else {
                        ui.label("This format cannot be previewed.");
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Save…").on_hover_text("Ctrl+S").clicked() {
                            request = Some(Request::Save);
                        }
                        if ui.button("Discard").clicked() {
                            request = Some(Request::Discard);
                        }
                    });
                }
            }
            ui.separator();
            if ui
                .button("Convert several files…")
                .on_hover_text("Uses these settings on every file you pick")
                .clicked()
            {
                request = Some(Request::ConvertFiles);
            }
        });
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Working…");
            });
        }
        request
    }

    fn size_fields(&mut self, ui: &mut Ui, image: Option<(u32, u32)>) {
        let side = |value| DragValue::new(value).range(1..=32768).suffix(" px");
        let mut width_changed = false;
        let mut height_changed = false;
        ui.horizontal(|ui| {
            width_changed = ui.add(side(&mut self.width)).changed();
            ui.label("×");
            height_changed = ui.add(side(&mut self.height)).changed();
        });
        ui.checkbox(&mut self.keep_ratio, "Keep aspect ratio");

        let Some(image) = image.filter(|_| self.keep_ratio) else {
            return;
        };
        let follow = |resize: Resize| resize.resolve(image).ok();
        if width_changed {
            let resize = Resize {
                width: Some(self.width),
                height: None,
            };
            if let Some((_, height)) = follow(resize) {
                self.height = height;
            }
        } else if height_changed {
            let resize = Resize {
                width: None,
                height: Some(self.height),
            };
            if let Some((width, _)) = follow(resize) {
                self.width = width;
            }
        }
    }
}
