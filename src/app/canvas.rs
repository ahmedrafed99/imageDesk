//! The picture area: zoom, pan, transparency checkerboard and the preview texture.

use eframe::egui::{
    self, Color32, ColorImage, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, Vec2,
};
use imagedesk::document::Document;
use imagedesk::resize::fit_within;

/// Longest side of an on-screen preview; larger images are scaled for display only.
const MAX_PREVIEW: u32 = 4096;
const CHECKER: f32 = 12.0;
const ZOOM_RANGE: std::ops::RangeInclusive<f32> = 0.01..=64.0;

#[derive(Default)]
pub struct Canvas {
    texture: Option<TextureHandle>,
    /// Screen pixels per image pixel; `None` means fit the window.
    zoom: Option<f32>,
    pan: Vec2,
    /// Zoom used in the last frame, so wheel zoom starts from what is visible.
    shown_zoom: f32,
}

impl Canvas {
    /// Forgets the preview after the pixels changed.
    pub fn invalidate(&mut self) {
        self.texture = None;
    }

    pub fn fit(&mut self) {
        self.zoom = None;
        self.pan = Vec2::ZERO;
    }

    pub fn actual_size(&mut self) {
        self.zoom = Some(1.0);
        self.pan = Vec2::ZERO;
    }

    pub fn zoom_percent(&self) -> f32 {
        self.shown_zoom * 100.0
    }

    pub fn show(&mut self, ui: &mut Ui, document: &Document) -> anyhow::Result<()> {
        let (area, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let pixels_per_point = ui.ctx().pixels_per_point();
        let (w, h) = document.size();
        let image_points = Vec2::new(w as f32, h as f32) / pixels_per_point;
        let fit = (area.width() / image_points.x).min(area.height() / image_points.y);
        // Fit shrinks large images but never blows up small photos.
        let fit = if document.is_vector() { fit } else { fit.min(1.0) };
        let mut zoom = self.zoom.unwrap_or(fit);

        if response.hovered() {
            let (scroll, pinch, pointer) = ui.input(|i| {
                (i.smooth_scroll_delta().y, i.zoom_delta(), i.pointer.hover_pos())
            });
            let factor = pinch * (scroll / 300.0).exp();
            if (factor - 1.0).abs() > 1e-4 {
                let new_zoom = (zoom * factor).clamp(*ZOOM_RANGE.start(), *ZOOM_RANGE.end());
                // Keep the point under the mouse where it is.
                if let Some(pointer) = pointer {
                    let from_center = pointer - (area.center() + self.pan);
                    self.pan += from_center * (1.0 - new_zoom / zoom);
                }
                zoom = new_zoom;
                self.zoom = Some(zoom);
            }
        }
        if response.dragged() {
            self.pan += response.drag_delta();
            self.zoom = Some(zoom);
        }
        if response.double_clicked() {
            if self.zoom.is_none() {
                self.actual_size();
                zoom = 1.0;
            } else {
                self.fit();
                zoom = fit;
            }
        }
        self.shown_zoom = zoom;

        let image_rect = Rect::from_center_size(area.center() + self.pan, image_points * zoom);
        let texture = self.texture_for(ui.ctx(), document, image_rect.size() * pixels_per_point)?;
        let painter = ui.painter_at(area);
        paint_checkerboard(&painter, image_rect.intersect(area));
        painter.image(
            texture,
            image_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        Ok(())
    }

    /// Rasters are uploaded once; vectors are redrawn when the zoom moves far
    /// enough from the resolution of the current preview.
    fn texture_for(
        &mut self,
        ctx: &egui::Context,
        document: &Document,
        on_screen: Vec2,
    ) -> anyhow::Result<egui::TextureId> {
        let max = (ctx.input(|i| i.max_texture_side) as u32).min(MAX_PREVIEW);
        let (w, h) = document.size();
        let wanted = if document.is_vector() {
            let longest = (on_screen.x.max(on_screen.y).ceil() as u32).clamp(1, max);
            let scale = longest as f64 / w.max(h) as f64;
            (
                ((w as f64 * scale).round() as u32).max(1),
                ((h as f64 * scale).round() as u32).max(1),
            )
        } else {
            fit_within((w, h), max)
        };
        let stale = self.texture.as_ref().is_none_or(|t| {
            let [width, height] = t.resolution();
            let have = width.max(height) as f32;
            let need = wanted.0.max(wanted.1) as f32;
            document.is_vector() && !(0.5..=1.2).contains(&(need / have))
        });
        if stale {
            let rgba = document.render(wanted)?.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let options = TextureOptions {
                // Sharp pixels when zoomed in, smooth when zoomed out.
                magnification: egui::TextureFilter::Nearest,
                ..TextureOptions::LINEAR
            };
            self.texture = Some(ctx.load_texture(
                "preview",
                ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()),
                options,
            ));
        }
        Ok(self.texture.as_ref().expect("created above").id())
    }
}

fn paint_checkerboard(painter: &egui::Painter, visible: Rect) {
    if !visible.is_positive() {
        return;
    }
    painter.rect_filled(visible, 0.0, Color32::from_gray(200));
    let columns = (visible.width() / CHECKER).ceil() as usize;
    let rows = (visible.height() / CHECKER).ceil() as usize;
    for row in 0..rows {
        for column in (row % 2..columns).step_by(2) {
            let corner = visible.min + Vec2::new(column as f32, row as f32) * CHECKER;
            let square = Rect::from_min_size(corner, Vec2::splat(CHECKER)).intersect(visible);
            painter.rect_filled(square, 0.0, Color32::from_gray(235));
        }
    }
}
