//! Output size rules: a missing side follows the aspect ratio.

use anyhow::{Result, ensure};

/// Upper bound on pixels (16384 x 16384) so a typo cannot exhaust memory.
pub const MAX_PIXELS: u64 = 1 << 28;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Resize {
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl Resize {
    pub fn is_none(self) -> bool {
        self == Self::default()
    }

    pub fn resolve(self, (w, h): (u32, u32)) -> Result<(u32, u32)> {
        let scaled = |side: u32, to: u32, from: u32| {
            ((side as u64 * to as u64 + from as u64 / 2) / from as u64).clamp(1, u32::MAX as u64)
                as u32
        };
        let (out_w, out_h) = match (self.width, self.height) {
            (Some(nw), Some(nh)) => (nw, nh),
            (Some(nw), None) => (nw, scaled(h, nw, w)),
            (None, Some(nh)) => (scaled(w, nh, h), nh),
            (None, None) => (w, h),
        };
        ensure!(out_w > 0 && out_h > 0, "width and height must be at least 1");
        ensure!(
            out_w as u64 * out_h as u64 <= MAX_PIXELS,
            "{out_w}x{out_h} is too large"
        );
        Ok((out_w, out_h))
    }
}

/// The largest size with the same aspect ratio that fits in `max` x `max`;
/// never enlarges.
pub fn fit_within((w, h): (u32, u32), max: u32) -> (u32, u32) {
    let longest = w.max(h);
    if longest <= max {
        return (w, h);
    }
    let scale = |v: u32| ((v as u64 * max as u64 / longest as u64) as u32).max(1);
    (scale(w), scale(h))
}
