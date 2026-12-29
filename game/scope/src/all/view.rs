//! From places on the ground to pixels.

use math::{clamp, clamp_finite};

/// Which part of the world the window shows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View {
    middle: [f64; 2],
    metres_per_pixel: f64,
    width: f64,
    height: f64,
    scale: f64,
}

impl View {
    /// `middle` is the place in the middle of the window, whose `size` is in pixels. Numbers that make no sense become some
    /// that do.
    pub fn new(middle: [f64; 2], metres_per_pixel: f64, size: (u32, u32)) -> View {
        let (width, height) = (size.0.clamp(1, 16384) as f64, size.1.clamp(1, 16384) as f64);
        View {
            middle: [clamp_finite(middle[0], -1e8, 1e8), clamp_finite(middle[1], -1e8, 1e8)],
            metres_per_pixel: clamp(metres_per_pixel, 0.01, 1e6),
            width,
            height,
            // Letters below this size can't be read.
            scale: (height / 1080.0).max(0.65),
        }
    }

    /// Where a place is in the window, in pixels from the top left.
    pub fn pixel(&self, place: [f64; 2]) -> [f64; 2] {
        let [x, y] = self.middle;
        [0.5 * self.width + (place[0] - x) / self.metres_per_pixel, 0.5 * self.height - (place[1] - y) / self.metres_per_pixel]
    }

    /// The place below a pixel, as for the mouse.
    pub fn place(&self, pixel: [f64; 2]) -> [f64; 2] {
        let [x, y] = self.middle;
        [x + (pixel[0] - 0.5 * self.width) * self.metres_per_pixel, y + (0.5 * self.height - pixel[1]) * self.metres_per_pixel]
    }

    pub fn metres_per_pixel(&self) -> f64 {
        self.metres_per_pixel
    }

    /// Of the window, in pixels.
    pub fn size(&self) -> [f64; 2] {
        [self.width, self.height]
    }

    /// Pixels for each unit of the design, which is a pixel in a window 1080 pixels high.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Whether a pixel is in the window or at most `margin` pixels outside.
    pub(super) fn sees(&self, pixel: [f64; 2], margin: f64) -> bool {
        let [x, y] = pixel;
        x >= -margin && y >= -margin && x <= self.width + margin && y <= self.height + margin
    }

    /// The part of the line between two pixels that is in the window or at most `margin` pixels outside, as shares of the way.
    pub(super) fn seen_part(&self, from: [f64; 2], to: [f64; 2], margin: f64) -> Option<(f64, f64)> {
        let size = self.size();
        let (mut begin, mut end) = (0.0f64, 1.0f64);
        for axis in 0..2 {
            let (at, way) = (from[axis], to[axis] - from[axis]);
            if !(at.is_finite() && way.is_finite()) {
                return None;
            }
            let (low, high) = (-margin - at, size[axis] + margin - at);
            if way == 0.0 {
                if low > 0.0 || high < 0.0 {
                    return None;
                }
                continue;
            }
            let (one, other) = (low / way, high / way);
            begin = begin.max(one.min(other));
            end = end.min(one.max(other));
        }
        if begin <= end { Some((begin, end)) } else { None }
    }
}
