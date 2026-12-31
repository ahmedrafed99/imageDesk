//! Accumulated rotate/flip state: a horizontal flip followed by quarter turns.

use image::DynamicImage;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Orientation {
    /// Clockwise quarter turns, 0..4, applied after the flip.
    pub turns: u8,
    pub flipped: bool,
}

impl Orientation {
    pub fn rotate_right(&mut self) {
        self.turns = (self.turns + 1) % 4;
    }

    pub fn rotate_left(&mut self) {
        self.turns = (self.turns + 3) % 4;
    }

    pub fn flip_horizontal(&mut self) {
        self.turns = (4 - self.turns) % 4;
        self.flipped = !self.flipped;
    }

    pub fn flip_vertical(&mut self) {
        self.flip_horizontal();
        self.turns = (self.turns + 2) % 4;
    }

    pub fn is_identity(self) -> bool {
        self == Self::default()
    }

    /// Width and height after orienting; also converts back (it is symmetric).
    pub fn size(self, (w, h): (u32, u32)) -> (u32, u32) {
        if self.turns % 2 == 1 { (h, w) } else { (w, h) }
    }

    pub fn apply(self, mut img: DynamicImage) -> DynamicImage {
        if self.flipped {
            img = img.fliph();
        }
        match self.turns {
            1 => img.rotate90(),
            2 => img.rotate180(),
            3 => img.rotate270(),
            _ => img,
        }
    }

    /// The same operation as an SVG transform, for a `w`x`h` drawing before orienting.
    pub fn svg_transform(self, (w, h): (u32, u32)) -> String {
        let (out_w, out_h) = self.size((w, h));
        let turn = match self.turns {
            1 => format!("translate({out_w} 0) rotate(90)"),
            2 => format!("translate({out_w} {out_h}) rotate(180)"),
            3 => format!("translate(0 {out_h}) rotate(270)"),
            _ => String::new(),
        };
        if self.flipped {
            format!("{turn} translate({w} 0) scale(-1 1)")
        } else {
            turn
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn sample() -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_fn(3, 2, |x, y| {
            Rgba([x as u8, y as u8, 0, 255])
        }))
    }

    #[test]
    fn combined_operations_match_applying_them_one_by_one() {
        type Step = (fn(&mut Orientation), fn(&DynamicImage) -> DynamicImage);
        let steps: [Step; 4] = [
            (Orientation::rotate_right, DynamicImage::rotate90),
            (Orientation::rotate_left, DynamicImage::rotate270),
            (Orientation::flip_horizontal, DynamicImage::fliph),
            (Orientation::flip_vertical, DynamicImage::flipv),
        ];
        for a in steps {
            for b in steps {
                for c in steps {
                    let mut state = Orientation::default();
                    let mut expected = sample();
                    for (update, direct) in [a, b, c] {
                        update(&mut state);
                        expected = direct(&expected);
                    }
                    let actual = state.apply(sample());
                    assert_eq!(actual.to_rgba8(), expected.to_rgba8(), "{state:?}");
                }
            }
        }
    }
}
