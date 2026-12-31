//! The top bar and the keyboard shortcuts, both producing `Action`s.

use eframe::egui::{
    self, ColorImage, Key, KeyboardShortcut, Modifiers, TextureHandle, TextureOptions, Ui, Vec2,
};
use imagedesk::load::load_svg;

/// Size on screen, and the pixels each icon is drawn at so it stays sharp on
/// scaled displays.
const ICON_SIZE: f32 = 20.0;
const ICON_PIXELS: u32 = 48;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    Previous,
    Next,
    RotateLeft,
    RotateRight,
    FlipHorizontal,
    FlipVertical,
    Fit,
    ActualSize,
    /// Save the converted preview, converting first if there is none.
    Save,
    ShowInExplorer,
    MakeDefault,
}

/// When a button can be pressed.
#[derive(Clone, Copy)]
enum Needs {
    Nothing,
    Image,
    Neighbours,
}

struct Button {
    action: Action,
    /// Shown on hover, and read by screen readers.
    name: &'static str,
    keys: &'static str,
    svg: &'static str,
    needs: Needs,
}

macro_rules! button {
    ($action:ident, $file:literal, $name:literal, $keys:literal, $needs:ident) => {
        Button {
            action: Action::$action,
            name: $name,
            keys: $keys,
            svg: include_str!(concat!("../../assets/toolbar/", $file, ".svg")),
            needs: Needs::$needs,
        }
    };
}

/// The bar, left to right, in groups.
const GROUPS: &[&[Button]] = &[
    &[
        button!(Open, "open", "Open", "Ctrl+O", Nothing),
        button!(Previous, "previous", "Previous image", "←", Neighbours),
        button!(Next, "next", "Next image", "→", Neighbours),
    ],
    &[
        button!(RotateLeft, "rotate-left", "Rotate left", "Shift+R", Image),
        button!(RotateRight, "rotate-right", "Rotate right", "R", Image),
        button!(FlipHorizontal, "flip-horizontal", "Flip horizontally", "H", Image),
        button!(FlipVertical, "flip-vertical", "Flip vertically", "V", Image),
    ],
    &[
        button!(Fit, "fit", "Fit to window", "0", Image),
        button!(ActualSize, "actual-size", "Actual size", "1", Image),
    ],
    &[button!(ShowInExplorer, "explorer", "Show in Explorer", "", Image)],
    #[cfg(windows)]
    &[button!(MakeDefault, "make-default", "Make ImageDesk the default", "", Nothing)],
];

const fn key(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::NONE, key)
}

const fn ctrl(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, key)
}

/// Returns the action whose shortcut was pressed. Ignored while typing.
pub fn shortcut(ctx: &egui::Context) -> Option<Action> {
    if ctx.egui_wants_keyboard_input() {
        return None;
    }
    // Shift variants come first: a plain shortcut would also match them.
    let table = [
        (ctrl(Key::O), Action::Open),
        (ctrl(Key::S), Action::Save),
        (key(Key::ArrowLeft), Action::Previous),
        (key(Key::ArrowRight), Action::Next),
        (
            KeyboardShortcut::new(Modifiers::SHIFT, Key::R),
            Action::RotateLeft,
        ),
        (key(Key::R), Action::RotateRight),
        (key(Key::H), Action::FlipHorizontal),
        (key(Key::V), Action::FlipVertical),
        (key(Key::Num0), Action::Fit),
        (key(Key::Num1), Action::ActualSize),
    ];
    table
        .into_iter()
        .find(|(shortcut, _)| ctx.input_mut(|i| i.consume_shortcut(shortcut)))
        .map(|(_, action)| action)
}

#[derive(Default)]
pub struct Toolbar {
    /// One per button in `GROUPS`, in order; drawn on first use.
    icons: Vec<TextureHandle>,
}

impl Toolbar {
    pub fn show(&mut self, ui: &mut Ui, has_image: bool, can_browse: bool) -> Option<Action> {
        if self.icons.is_empty() {
            let buttons = GROUPS.iter().copied().flatten();
            self.icons = buttons.map(|b| draw_icon(ui.ctx(), b)).collect();
        }
        let mut clicked = None;
        let mut icons = self.icons.iter();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = Vec2::splat(6.0);
            for (index, group) in GROUPS.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                for (button, icon) in group.iter().zip(&mut icons) {
                    let enabled = match button.needs {
                        Needs::Nothing => true,
                        Needs::Image => has_image,
                        Needs::Neighbours => can_browse,
                    };
                    let image = egui::Image::new((icon.id(), Vec2::splat(ICON_SIZE)))
                        .alt_text(button.name);
                    let widget = egui::Button::image(image)
                        .image_tint_follows_text_color(true)
                        .frame_when_inactive(false);
                    let hint = match button.keys {
                        "" => button.name.to_owned(),
                        keys => format!("{} ({keys})", button.name),
                    };
                    if ui
                        .add_enabled(enabled, widget)
                        .on_hover_text(hint)
                        .clicked()
                    {
                        clicked = Some(button.action);
                    }
                }
            }
        });
        clicked
    }
}

fn draw_icon(ctx: &egui::Context, button: &Button) -> TextureHandle {
    // The icons are part of the program, so failing to draw one is a bug.
    let rgba = load_svg(button.svg.into(), None)
        .and_then(|icon| icon.render((ICON_PIXELS, ICON_PIXELS)))
        .expect("built-in icon")
        .to_rgba8();
    let size = [ICON_PIXELS as usize; 2];
    // The files are drawn in white, so the button can tint them with the
    // theme's text color.
    let image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    ctx.load_texture(button.name, image, TextureOptions::LINEAR)
}
