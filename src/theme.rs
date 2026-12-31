//! The colors of a source: taken from the cover, or set.

use tiny_skia::{ColorU8, Pixmap};

use crate::color::{self, Rgb, BLACK, WHITE};
use crate::cover::{Cover, PATCHES};
use crate::settings::{Colors, Settings, Template};

/// White is read over anything darker, at 7 to 1.
const DARK_ENOUGH: f32 = 0.09;

/// The violet of OpenRecord's plugins, for a track without a cover.
const VIOLET: Rgb = [0x7c, 0x3a, 0xed];

/// What the background is filled with.
#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    /// One color, a little darker at the bottom.
    Plain(Rgb),
    /// The colors of the parts of the cover, running into each other.
    Patches([Rgb; PATCHES * PATCHES]),
}

/// The colors of a source.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub fill: Fill,
    /// How much of the background there is, from 0 to 1.
    pub opacity: f32,
    pub ink: Rgb,
    pub ink_alpha: f32,
    /// How much of the ink the artist and the times have.
    pub soft: f32,
    /// The part of the bar that was played.
    pub accent: Rgb,
    /// The thin edge of the background.
    pub edge: Rgb,
}

impl Theme {
    pub fn new(settings: &Settings, cover: Option<&Cover>) -> Self {
        let vivid = cover.map_or(Some(VIOLET), |cover| cover.accent);
        let dark = Self {
            fill: Fill::Plain([0x18, 0x17, 0x1e]),
            opacity: settings.opacity,
            ink: WHITE,
            ink_alpha: 1.0,
            soft: 0.72,
            // Read over the darkest and the lightest of the backgrounds.
            accent: vivid.map_or(WHITE, |color| color::at_least(color, 0.42)),
            edge: WHITE,
        };
        match settings.colors {
            Colors::Dark => dark,
            // Without a background, light colors would be a black text.
            Colors::Light if settings.template == Template::Text => dark,
            Colors::Light => Self {
                fill: Fill::Plain([0xfa, 0xfa, 0xfc]),
                ink: [0x15, 0x14, 0x1a],
                soft: 0.68,
                accent: color::at_most(vivid.unwrap_or(BLACK), 0.2),
                edge: BLACK,
                ..dark
            },
            Colors::Own { back, text, accent } => {
                let [r, g, b, alpha] = back;
                let light = color::luminance([r, g, b]) > 0.4;
                Self {
                    fill: Fill::Plain([r, g, b]),
                    opacity: settings.opacity * f32::from(alpha) / 255.0,
                    ink: [text[0], text[1], text[2]],
                    ink_alpha: f32::from(text[3]) / 255.0,
                    accent: [accent[0], accent[1], accent[2]],
                    edge: if light { BLACK } else { WHITE },
                    ..dark
                }
            }
            Colors::Cover => {
                let none = [color::mix(VIOLET, BLACK, 0.55); PATCHES * PATCHES];
                let patches = cover.map_or(none, |cover| cover.patches);
                Self {
                    fill: Fill::Patches(calm(patches, settings.template).map(background)),
                    ..dark
                }
            }
        }
    }
}

/// The colors of `patches`, nearer to each other. Over a wide bar, those of a
/// column are nearly one: they would be stripes.
fn calm(patches: [Rgb; PATCHES * PATCHES], template: Template) -> [Rgb; PATCHES * PATCHES] {
    let mean = |colors: &mut dyn Iterator<Item = Rgb>| {
        let (mut sum, mut count) = ([0_u32; 3], 0);
        for color in colors {
            for (sum, channel) in sum.iter_mut().zip(color) {
                *sum += u32::from(channel);
            }
            count += 1;
        }
        sum.map(|channel| (channel / count) as u8)
    };
    let all = mean(&mut patches.into_iter());
    std::array::from_fn(|n| {
        let column = mean(&mut (0..PATCHES).map(|row| patches[row * PATCHES + n % PATCHES]));
        let share = if template == Template::Bar { 0.85 } else { 0.0 };
        color::mix(color::mix(patches[n], column, share), all, 0.4)
    })
}

/// `color` for a background: dark enough for a white text, and not black.
fn background(color: Rgb) -> Rgb {
    let dark = color::at_most(color::vivid(color, 1.25), DARK_ENOUGH);
    color::mix(dark, [0x1c, 0x1b, 0x22], 0.22)
}

impl Fill {
    /// Fill a picture of `width` by `height`.
    pub fn draw(&self, width: u32, height: u32) -> Option<Pixmap> {
        let mut pixels = Pixmap::new(width, height)?;
        let target = pixels.pixels_mut().chunks_exact_mut(width as usize);
        match self {
            Self::Plain(color) => {
                for (y, row) in target.enumerate() {
                    let share = 0.12 * y as f32 / height as f32;
                    let [r, g, b] = color::mix(*color, BLACK, share * 0.5);
                    row.fill(ColorU8::from_rgba(r, g, b, 255).premultiply());
                }
            }
            Self::Patches(patches) => {
                let across: Vec<_> = (0..width).map(|x| between(x, width)).collect();
                for (y, row) in target.enumerate() {
                    let (above, below, down) = between(y as u32, height);
                    for (x, (pixel, &(left, right, along))) in
                        row.iter_mut().zip(&across).enumerate()
                    {
                        let one = |channel: usize| {
                            let at = |row: usize, column: usize| {
                                f32::from(patches[row * PATCHES + column][channel])
                            };
                            let top = at(above, left) * (1.0 - along) + at(above, right) * along;
                            let bottom = at(below, left) * (1.0 - along) + at(below, right) * along;
                            // Dark colors run in steps: a grain hides them.
                            let grain = GRAIN[y % 4][x % 4] - 0.5;
                            (top * (1.0 - down) + bottom * down + 0.5 + grain) as u8
                        };
                        *pixel = ColorU8::from_rgba(one(0), one(1), one(2), 255).premultiply();
                    }
                }
            }
        }
        Some(pixels)
    }
}

/// An ordered grain, from 0 to 1.
const GRAIN: [[f32; 4]; 4] = [
    [0.03, 0.53, 0.16, 0.66],
    [0.78, 0.28, 0.91, 0.41],
    [0.22, 0.72, 0.09, 0.59],
    [0.97, 0.47, 0.84, 0.34],
];

/// The patches on each side of `at`, of `whole` pixels, and how far it is
/// from the first to the second.
fn between(at: u32, whole: u32) -> (usize, usize, f32) {
    let place = (at as f32 + 0.5) / whole as f32 * PATCHES as f32 - 0.5;
    let place = place.clamp(0.0, (PATCHES - 1) as f32);
    let first = (place as usize).min(PATCHES - 2);
    let share = place - first as f32;
    (first, first + 1, share * share * (3.0 - 2.0 * share))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::contrast;

    fn cover(color: Rgb) -> Cover {
        Cover {
            pixels: Pixmap::new(1, 1).unwrap(),
            patches: [color; PATCHES * PATCHES],
            accent: (color::chroma(color) > 0.16).then_some(color),
        }
    }

    #[test]
    fn the_texts_and_the_bar_are_read_over_any_cover() {
        let read = |colors, cover: &Cover| {
            Theme::new(
                &Settings {
                    colors,
                    ..Settings::default()
                },
                Some(cover),
            )
        };
        for r in [0, 90, 170, 255] {
            for g in [0, 90, 170, 255] {
                for b in [0, 90, 170, 255] {
                    let cover = cover([r, g, b]);
                    for colors in [Colors::Cover, Colors::Dark, Colors::Light] {
                        let theme = read(colors, &cover);
                        let back = match &theme.fill {
                            Fill::Plain(color) => *color,
                            Fill::Patches(patches) => patches[0],
                        };
                        let soft = color::mix(back, theme.ink, theme.soft);
                        let what = format!("{colors:?} {:?}", [r, g, b]);
                        assert!(contrast(back, theme.ink) >= 7.0, "{what}");
                        assert!(contrast(back, soft) >= 4.5, "{what}");
                        assert!(contrast(back, theme.accent) >= 3.0, "{what}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_background_runs_from_one_color_to_the_next() {
        let mut patches = [[10, 20, 30]; 16];
        patches[15] = [60, 20, 30];
        let drawn = Fill::Patches(patches).draw(200, 100).unwrap();
        let red = |x: usize, y: usize| drawn.pixels()[y * 200 + x].red();
        assert!(red(5, 5).abs_diff(10) <= 1 && red(199, 99).abs_diff(60) <= 1);
        assert!(red(150, 99) > 12 && red(150, 99) < 58);
    }
}
