//! The picture of the album: read within bounds, made small, and the colors
//! taken from it.

use std::io::Cursor;

use tiny_skia::{ColorU8, Pixmap, PremultipliedColorU8};
use zune_core::bytestream::ZCursor;
use zune_core::colorspace::ColorSpace;
use zune_core::options::DecoderOptions;

use crate::color::{self, Rgb};

/// A side larger than this is refused before its pixels are read.
const MAX_SIDE: u32 = 4096;
/// Most pixels read.
const MAX_PIXELS: u32 = 3000 * 3000;
/// The side kept, in pixels: more than any template shows at its size.
const KEPT: u32 = 640;
/// What is behind a picture that lets something through.
const BEHIND: Rgb = [0x18, 0x18, 0x1b];
/// The side of the few colors the background is made of.
pub const PATCHES: usize = 4;

/// A cover, square, and its colors.
#[derive(Debug, Clone, PartialEq)]
pub struct Cover {
    pub pixels: Pixmap,
    /// The colors of its parts, row after row.
    pub patches: [Rgb; PATCHES * PATCHES],
    /// The color that is seen first: the most vivid of those that count.
    /// Nothing for a cover in grays.
    pub accent: Option<Rgb>,
}

/// Pixels as they come out of a file.
struct Read {
    width: usize,
    height: usize,
    channels: usize,
    bytes: Vec<u8>,
}

impl Cover {
    /// Read a PNG or a JPEG. `None` when it is neither, is damaged, or is
    /// too large.
    pub fn read(file: &[u8]) -> Option<Self> {
        let read = if file.starts_with(b"\x89PNG") {
            read_png(file)?
        } else if file.starts_with(&[0xff, 0xd8]) {
            read_jpeg(file)?
        } else {
            return None;
        };
        Self::of(shrink(&read)?)
    }

    /// The cover made of `pixels`, a square.
    fn of(pixels: Pixmap) -> Option<Self> {
        let patches = average(&pixels, PATCHES);
        let accent = accent(&average_all(&pixels, 40));
        Some(Self {
            patches: patches.try_into().ok()?,
            accent,
            pixels,
        })
    }
}

fn in_bounds(width: u32, height: u32) -> bool {
    (1..=MAX_SIDE).contains(&width)
        && (1..=MAX_SIDE).contains(&height)
        && width * height <= MAX_PIXELS
}

fn read_png(file: &[u8]) -> Option<Read> {
    let limits = png::Limits {
        bytes: MAX_PIXELS as usize * 4,
    };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(file), limits);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let (width, height) = decoder.read_header_info().ok()?.size();
    if !in_bounds(width, height) {
        return None;
    }
    let mut reader = decoder.read_info().ok()?;
    let mut bytes = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut bytes).ok()?;
    Some(Read {
        width: frame.width as usize,
        height: frame.height as usize,
        channels: frame.color_type.samples(),
        bytes,
    })
}

fn read_jpeg(file: &[u8]) -> Option<Read> {
    let options = DecoderOptions::default()
        .set_max_width(MAX_SIDE as usize)
        .set_max_height(MAX_SIDE as usize)
        .jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(file), options);
    decoder.decode_headers().ok()?;
    let (width, height) = decoder.dimensions()?;
    if !in_bounds(u32::try_from(width).ok()?, u32::try_from(height).ok()?) {
        return None;
    }
    let bytes = decoder.decode().ok()?;
    Some(Read {
        width,
        height,
        channels: 3,
        bytes,
    })
}

/// The middle square of `read`, [`KEPT`] pixels wide at most, each pixel the
/// average of those it stands for.
fn shrink(read: &Read) -> Option<Pixmap> {
    let side = read.width.min(read.height);
    if read.bytes.len() < read.width * read.height * read.channels {
        return None;
    }
    let kept = side.min(KEPT as usize);
    let (left, top) = ((read.width - side) / 2, (read.height - side) / 2);
    let mut pixels = Pixmap::new(kept as u32, kept as u32)?;
    let over = |value: u8, alpha: u8, behind: u8| {
        (u32::from(value) * u32::from(alpha) + u32::from(behind) * (255 - u32::from(alpha))) / 255
    };
    for (n, pixel) in pixels.pixels_mut().iter_mut().enumerate() {
        let (x, y) = (n % kept, n / kept);
        let (mut sum, mut count) = ([0_u32; 3], 0);
        for row in top + y * side / kept..top + (y + 1) * side / kept {
            let start = (row * read.width + left + x * side / kept) * read.channels;
            let end = (row * read.width + left + (x + 1) * side / kept) * read.channels;
            for one in read.bytes[start..end].chunks_exact(read.channels) {
                let ([r, g, b], alpha) = match *one {
                    [gray] => ([gray; 3], 255),
                    [gray, alpha] => ([gray; 3], alpha),
                    [r, g, b] => ([r, g, b], 255),
                    [r, g, b, alpha] => ([r, g, b], alpha),
                    _ => return None,
                };
                sum[0] += over(r, alpha, BEHIND[0]);
                sum[1] += over(g, alpha, BEHIND[1]);
                sum[2] += over(b, alpha, BEHIND[2]);
                count += 1;
            }
        }
        let [r, g, b] = sum.map(|channel| (channel / count) as u8);
        *pixel = ColorU8::from_rgba(r, g, b, 255).premultiply();
    }
    Some(pixels)
}

/// The colors of `side` by `side` parts of an opaque square.
fn average(pixels: &Pixmap, side: usize) -> Vec<Rgb> {
    let width = pixels.width() as usize;
    let all = pixels.pixels();
    let part = |n: usize| {
        let bounds = |at: usize| {
            let from = at * width / side;
            from..((at + 1) * width / side).max(from + 1)
        };
        let (mut sum, mut count) = ([0_u32; 3], 0);
        for y in bounds(n / side) {
            for x in bounds(n % side) {
                let pixel: PremultipliedColorU8 = all[y * width + x];
                sum[0] += u32::from(pixel.red());
                sum[1] += u32::from(pixel.green());
                sum[2] += u32::from(pixel.blue());
                count += 1;
            }
        }
        sum.map(|channel| (channel / count) as u8)
    };
    (0..side * side).map(part).collect()
}

fn average_all(pixels: &Pixmap, most: usize) -> Vec<Rgb> {
    average(pixels, most.min(pixels.width() as usize))
}

/// The color that is seen first among `colors`: those alike are counted
/// together, and a vivid one counts for more than a dull one.
fn accent(colors: &[Rgb]) -> Option<Rgb> {
    const STEPS: usize = 6;
    let mut found = vec![([0_u32; 3], 0_u32); STEPS * STEPS * STEPS];
    for color in colors {
        let place = color.iter().fold(0, |place, &channel| {
            place * STEPS + usize::from(channel) * STEPS / 256
        });
        let (sum, count) = &mut found[place];
        for (sum, &channel) in sum.iter_mut().zip(color) {
            *sum += u32::from(channel);
        }
        *count += 1;
    }
    let weight = |color: Rgb, count: u32| {
        let share = count as f32 / colors.len() as f32;
        // Past a tenth of the picture, more of it makes no difference.
        color::chroma(color).powi(2) * (share * 10.0).min(1.0).sqrt()
    };
    found
        .into_iter()
        .filter(|&(_, count)| count > 0)
        .map(|(sum, count)| (sum.map(|channel| (channel / count) as u8), count))
        .filter(|&(color, _)| color::chroma(color) > 0.16)
        .max_by(|a, b| weight(a.0, a.1).total_cmp(&weight(b.0, b.1)))
        .map(|(color, _)| color)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, color: png::ColorType, bytes: &[u8]) -> Vec<u8> {
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(bytes).unwrap();
        writer.finish().unwrap();
        file
    }

    #[test]
    fn a_cover_is_square_small_and_gives_its_colors() {
        // Gray, with a red band at the bottom, and green sides to be cut.
        let (width, height) = (1200, 800);
        let pixel = |n: u32| match (n % width, n / width) {
            (0..200 | 1000.., _) => [0, 255, 0],
            (_, 0..600) => [90, 90, 94],
            _ => [220, 30, 40],
        };
        let bytes: Vec<u8> = (0..width * height).flat_map(pixel).collect();
        let cover = Cover::read(&png(width, height, png::ColorType::Rgb, &bytes)).unwrap();
        assert_eq!((cover.pixels.width(), cover.pixels.height()), (640, 640));
        assert_eq!(cover.accent, Some([220, 30, 40]));
        assert_eq!(cover.patches[0], [90, 90, 94]);
        assert_eq!(cover.patches[15], [220, 30, 40]);
    }

    #[test]
    fn grays_have_no_accent_and_what_lets_through_is_over_a_dark_gray() {
        let bytes = [200, 255, 200, 0];
        let cover = Cover::read(&png(2, 1, png::ColorType::GrayscaleAlpha, &bytes)).unwrap();
        assert_eq!(cover.accent, None);
        assert_eq!(cover.patches[0], [200; 3]);
        let clear = png(1, 1, png::ColorType::Rgba, &[255, 0, 0, 0]);
        assert_eq!(Cover::read(&clear).unwrap().patches[0], BEHIND);
    }

    #[test]
    fn a_file_that_is_too_large_damaged_or_something_else_is_refused() {
        let mut large = png(1, 1, png::ColorType::Grayscale, &[0]);
        // The width in the header, with the checksum it then has to have.
        large[16..20].copy_from_slice(&100_000_u32.to_be_bytes());
        let sum = crc(&large[12..29]);
        large[29..33].copy_from_slice(&sum.to_be_bytes());
        assert_eq!(Cover::read(&large), None);
        let whole = png(64, 64, png::ColorType::Grayscale, &[7; 64 * 64]);
        assert!(Cover::read(&whole).is_some());
        assert_eq!(Cover::read(&whole[..60]), None);
        for wrong in [
            &b""[..],
            b"GIF89a",
            &[0xff, 0xd8],
            &[0xff, 0xd8, 0xff, 0xe0, 0, 4],
        ] {
            assert_eq!(Cover::read(wrong), None);
        }
    }

    /// The checksum of PNG.
    fn crc(bytes: &[u8]) -> u32 {
        !bytes.iter().fold(!0, |mut crc, &byte| {
            crc ^= u32::from(byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (0_u32.wrapping_sub(crc & 1)));
            }
            crc
        })
    }
}
