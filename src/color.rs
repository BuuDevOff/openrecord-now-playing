//! Colors, and how well one is read over another.

/// Red, green and blue.
pub type Rgb = [u8; 3];

pub const WHITE: Rgb = [255; 3];
pub const BLACK: Rgb = [0; 3];

fn linear(channel: u8) -> f32 {
    let c = f32::from(channel) / 255.0;
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The relative luminance of WCAG, from 0 to 1.
pub fn luminance([r, g, b]: Rgb) -> f32 {
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// The contrast of WCAG, from 1 to 21.
#[cfg(test)]
pub fn contrast(one: Rgb, other: Rgb) -> f32 {
    let (a, b) = (luminance(one), luminance(other));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `share` of `to` over `from`.
pub fn mix(from: Rgb, to: Rgb, share: f32) -> Rgb {
    let one = |n: usize| {
        let (a, b) = (f32::from(from[n]), f32::from(to[n]));
        (a + (b - a) * share).round().clamp(0.0, 255.0) as u8
    };
    [one(0), one(1), one(2)]
}

/// `color` mixed with `end` just enough for `enough` to be true.
fn toward(color: Rgb, end: Rgb, enough: impl Fn(Rgb) -> bool) -> Rgb {
    (0..=32)
        .map(|step| mix(color, end, step as f32 / 32.0))
        .find(|&mixed| enough(mixed))
        .unwrap_or(end)
}

/// `color`, darker if it has to be to have a luminance of `most`.
pub fn at_most(color: Rgb, most: f32) -> Rgb {
    toward(color, BLACK, |c| luminance(c) <= most)
}

/// `color`, lighter if it has to be to have a luminance of `least`: as bright
/// as it can be first, then nearer to white.
pub fn at_least(color: Rgb, least: f32) -> Rgb {
    let most = f32::from(color.into_iter().max().unwrap_or(0).max(1));
    let bright = color.map(|c| (f32::from(c) * 255.0 / most) as u8);
    let enough = |c| luminance(c) >= least;
    if enough(bright) {
        toward(color, bright, enough)
    } else {
        toward(bright, WHITE, enough)
    }
}

/// How colorful `color` is, from 0 to 1.
pub fn chroma(color: Rgb) -> f32 {
    let most = color.into_iter().max().unwrap_or(0);
    let least = color.into_iter().min().unwrap_or(0);
    f32::from(most - least) / 255.0
}

/// `color` with its colors `times` as far from gray.
pub fn vivid(color: Rgb, times: f32) -> Rgb {
    let gray = color.iter().map(|&c| f32::from(c)).sum::<f32>() / 3.0;
    color.map(|c| (gray + (f32::from(c) - gray) * times).clamp(0.0, 255.0) as u8)
}

/// Read `#rrggbb` or `#rrggbbaa`.
pub fn read(text: &str) -> Option<[u8; 4]> {
    let digits = text.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |n: usize| {
        let pair = digits.get(n * 2..n * 2 + 2).unwrap_or("ff");
        u8::from_str_radix(pair, 16).ok()
    };
    Some([part(0)?, part(1)?, part(2)?, part(3)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_is_read_with_and_without_its_alpha() {
        assert_eq!(read("#7c3aed80"), Some([0x7c, 0x3a, 0xed, 0x80]));
        assert_eq!(read("#7C3AED"), Some([0x7c, 0x3a, 0xed, 0xff]));
        for wrong in ["", "7c3aed", "#7c3", "#7c3aeg", "#é3aed"] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_color_is_brought_to_a_luminance() {
        assert!(luminance(at_most([240, 200, 30], 0.1)) <= 0.1);
        assert!(luminance(at_least([40, 10, 90], 0.4)) >= 0.4);
        assert_eq!(at_most([10, 10, 10], 0.1), [10, 10, 10]);
        assert!((contrast(BLACK, WHITE) - 21.0).abs() < 0.01);
    }
}
