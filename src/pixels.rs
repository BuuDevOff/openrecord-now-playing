//! Rectangles, and pictures put over one another.

use tiny_skia::{Pixmap, PremultipliedColorU8};

/// A rectangle, in pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn of(pixels: &Pixmap) -> Self {
        Self::new(0, 0, pixels.width() as i32, pixels.height() as i32)
    }

    pub const fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }

    pub fn and(self, other: Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let right = (self.x + self.w).min(other.x + other.w);
        let bottom = (self.y + self.h).min(other.y + other.h);
        Self::new(x, y, (right - x).max(0), (bottom - y).max(0))
    }

    /// The smallest one that holds both.
    pub fn with(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let right = (self.x + self.w).max(other.x + other.w);
        let bottom = (self.y + self.h).max(other.y + other.h);
        Self::new(x, y, right - x, bottom - y)
    }
}

/// The sides of a window where what is behind it goes away softly.
#[derive(Debug, Clone, Copy)]
pub struct Soft {
    pub window: Rect,
    /// Over how many pixels, on the left and on the right.
    pub left: i32,
    pub right: i32,
}

impl Soft {
    /// How much is left of the column `x`, of 255.
    fn at(self, x: i32) -> u32 {
        let from_left = x - self.window.x;
        let from_right = self.window.x + self.window.w - 1 - x;
        let share = |distance: i32, over: i32| {
            if distance >= over {
                255
            } else {
                (distance + 1).max(0) * 255 / (over + 1)
            }
        };
        (share(from_left, self.left) * share(from_right, self.right) / 255) as u32
    }
}

/// `color` with `share` of 255 of it left.
fn part(color: PremultipliedColorU8, share: u32) -> PremultipliedColorU8 {
    let one = |channel: u8| ((u32::from(channel) * share + 127) / 255) as u8;
    PremultipliedColorU8::from_rgba(
        one(color.red()),
        one(color.green()),
        one(color.blue()),
        one(color.alpha()),
    )
    .unwrap_or(PremultipliedColorU8::TRANSPARENT)
}

/// `top` over `under`.
fn over(top: PremultipliedColorU8, under: PremultipliedColorU8) -> PremultipliedColorU8 {
    let left = 255 - u32::from(top.alpha());
    let one = |top: u8, under: u8| {
        (u32::from(top) + (u32::from(under) * left + 127) / 255).min(255) as u8
    };
    PremultipliedColorU8::from_rgba(
        one(top.red(), under.red()),
        one(top.green(), under.green()),
        one(top.blue(), under.blue()),
        one(top.alpha(), under.alpha()),
    )
    .unwrap_or(top)
}

/// Put `layer` at (`x`, `y`) over `canvas`, only inside `clip`, with `alpha`
/// of 255 of it.
pub fn put(
    canvas: &mut Pixmap,
    layer: &Pixmap,
    (x, y): (i32, i32),
    clip: Rect,
    alpha: u32,
    soft: Option<Soft>,
) {
    let place = Rect::new(x, y, layer.width() as i32, layer.height() as i32);
    let mut to = place.and(clip).and(Rect::of(canvas));
    if let Some(soft) = soft {
        to = to.and(soft.window);
    }
    if to.is_empty() || alpha == 0 {
        return;
    }
    let stride = canvas.width() as i32;
    let (source, target) = (layer.pixels(), canvas.pixels_mut());
    for row in to.y..to.y + to.h {
        let from = ((row - y) * place.w + to.x - x) as usize;
        let into = (row * stride + to.x) as usize;
        let width = to.w as usize;
        let pairs = target[into..into + width].iter_mut();
        for (n, (under, &top)) in pairs.zip(&source[from..from + width]).enumerate() {
            if top.alpha() == 0 {
                continue;
            }
            let share = alpha * soft.map_or(255, |soft| soft.at(to.x + n as i32)) / 255;
            let top = if share == 255 { top } else { part(top, share) };
            *under = over(top, *under);
        }
    }
}

/// Copy `clip` of `from` to the same place of `canvas`, of the same size.
pub fn copy(canvas: &mut Pixmap, from: &Pixmap, clip: Rect) {
    let clip = clip.and(Rect::of(canvas));
    let stride = canvas.width() as i32;
    let (source, target) = (from.pixels(), canvas.pixels_mut());
    for row in clip.y..clip.y + clip.h {
        let start = (row * stride + clip.x) as usize;
        let end = start + clip.w as usize;
        target[start..end].copy_from_slice(&source[start..end]);
    }
}

/// `share` of 255 of `to`, and the rest of `from`: all of the same size.
pub fn blend(canvas: &mut Pixmap, from: &Pixmap, to: &Pixmap, share: u32) {
    let pairs = from.data().iter().zip(to.data());
    for (into, (&from, &to)) in canvas.data_mut().iter_mut().zip(pairs) {
        *into = ((u32::from(from) * (255 - share) + u32::from(to) * share + 127) / 255) as u8;
    }
}

/// Write `clip` of `canvas` into `rgba`, as OpenRecord takes it: straight
/// alpha, here with `share` of 255 of it.
pub fn write(rgba: &mut [u8], canvas: &Pixmap, clip: Rect, share: u32) {
    let clip = clip.and(Rect::of(canvas));
    let stride = canvas.width() as i32;
    let (target, _) = rgba.as_chunks_mut::<4>();
    for row in clip.y..clip.y + clip.h {
        let start = (row * stride + clip.x) as usize;
        let end = start + clip.w as usize;
        for (into, pixel) in target[start..end]
            .iter_mut()
            .zip(&canvas.pixels()[start..end])
        {
            let pixel = pixel.demultiply();
            let alpha = (u32::from(pixel.alpha()) * share + 127) / 255;
            *into = [pixel.red(), pixel.green(), pixel.blue(), alpha as u8];
        }
    }
}

#[cfg(test)]
mod tests {
    use tiny_skia::Color;

    use super::*;

    fn filled(side: u32, color: [u8; 4]) -> Pixmap {
        let mut pixels = Pixmap::new(side, side).unwrap();
        let [r, g, b, a] = color;
        pixels.fill(Color::from_rgba8(r, g, b, a));
        pixels
    }

    #[test]
    fn rectangles_meet_and_join() {
        let (one, other) = (Rect::new(0, 0, 4, 4), Rect::new(2, 3, 10, 10));
        assert_eq!(one.and(other), Rect::new(2, 3, 2, 1));
        assert_eq!(one.with(other), Rect::new(0, 0, 12, 13));
        assert!(one.and(Rect::new(9, 9, 1, 1)).is_empty());
        assert_eq!(Rect::default().with(other), other);
    }

    #[test]
    fn a_layer_stays_in_its_clip_and_goes_past_the_canvas() {
        let mut canvas = filled(4, [0, 0, 0, 255]);
        let layer = filled(4, [255, 255, 255, 255]);
        put(
            &mut canvas,
            &layer,
            (-1, 2),
            Rect::new(0, 0, 2, 4),
            255,
            None,
        );
        let lit = canvas.pixels().iter().filter(|p| p.red() == 255).count();
        assert_eq!(lit, 4);
        put(
            &mut canvas,
            &layer,
            (40, -90),
            Rect::new(0, 0, 4, 4),
            255,
            None,
        );
    }

    #[test]
    fn a_window_ends_softly_on_the_side_asked() {
        let mut canvas = filled(20, [0, 0, 0, 255]);
        let layer = filled(20, [255, 255, 255, 255]);
        let window = Rect::new(0, 0, 20, 20);
        let soft = Soft {
            window,
            left: 0,
            right: 8,
        };
        put(&mut canvas, &layer, (0, 0), window, 255, Some(soft));
        let red = |x: usize| canvas.pixels()[x].red();
        assert_eq!((red(0), red(11)), (255, 255));
        assert!(red(13) > red(16) && red(16) > red(19) && red(19) < 40);
    }

    #[test]
    fn what_openrecord_gets_has_a_straight_alpha() {
        let canvas = filled(2, [200, 100, 0, 128]);
        let mut rgba = vec![0; 16];
        write(&mut rgba, &canvas, Rect::new(1, 0, 1, 1), 128);
        assert_eq!(rgba[..4], [0; 4]);
        assert!(rgba[4].abs_diff(200) < 3 && rgba[5].abs_diff(100) < 3);
        assert_eq!(rgba[7], 64);
    }
}
