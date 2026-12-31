//! Lines of text turned into pixels: Inter, which comes with the plugin, and
//! the fonts of the system for the characters it does not have.

use std::sync::Arc;

use cosmic_text::{
    fontdb, Attrs, Buffer, Color, Ellipsize, EllipsizeHeightLimit, Family, FeatureTag,
    FontFeatures, FontSystem, Metrics, Shaping, SwashCache, Weight, Wrap,
};
use tiny_skia::{Pixmap, PremultipliedColorU8};

use crate::color::Rgb;

/// Inter, by The Inter Project Authors, under the SIL Open Font License:
/// `font/OFL.txt`.
static INTER: &[u8] = include_bytes!("../font/InterVariable.ttf");

/// Longest text drawn, in characters.
pub const MAX_CHARS: usize = 160;

/// The space kept around a line for what goes past it, such as an accent or
/// the shadow.
pub const MARGIN: i32 = 12;

/// One line, drawn.
#[derive(Debug, Clone)]
pub struct Line {
    pub pixels: Pixmap,
    /// The width of the text, without the margins.
    pub width: i32,
    /// From the top of `pixels` to the line the letters stand on.
    pub baseline: i32,
    /// It is read from right to left.
    pub rtl: bool,
}

/// How a line is written.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub size: f32,
    pub weight: u16,
    pub color: Rgb,
    pub alpha: f32,
    /// A soft shadow, for a text without a background.
    pub shadow: bool,
}

/// Writes lines.
pub struct Writer {
    fonts: FontSystem,
    inter: ttf_parser::Face<'static>,
    glyphs: SwashCache,
    /// The fonts of the system were looked for.
    system: bool,
}

impl Default for Writer {
    fn default() -> Self {
        Self::new()
    }
}

impl Writer {
    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        db.load_font_source(fontdb::Source::Binary(Arc::new(INTER)));
        Self {
            fonts: FontSystem::new_with_locale_and_db("en".to_owned(), db),
            inter: ttf_parser::Face::parse(INTER, 0).expect("the font of the plugin"),
            glyphs: SwashCache::new(),
            system: false,
        }
    }

    /// Whether `texts` have a character Inter does not.
    pub fn lacks(&self, texts: &[&str]) -> bool {
        let missing =
            |c: char| !c.is_whitespace() && !is_unseen(c) && self.inter.glyph_index(c).is_none();
        texts.iter().flat_map(|text| text.chars()).any(missing)
    }

    /// Get ready for `texts`, those of one track: the fonts of the system are
    /// looked for once Inter lacks a character, and the shape of Chinese
    /// characters follows the language the texts are in.
    pub fn prepare(&mut self, texts: &[&str]) {
        // The glyphs of the track before are not needed any more.
        self.glyphs = SwashCache::new();
        if !self.lacks(texts) {
            return;
        }
        let all = || texts.iter().flat_map(|text| text.chars());
        let locale = if all().any(|c| matches!(c, '\u{3040}'..='\u{30ff}')) {
            "ja".to_owned()
        } else if all().any(|c| matches!(c, '\u{ac00}'..='\u{d7af}')) {
            "ko".to_owned()
        } else {
            of_the_system()
        };
        if self.system && self.fonts.locale() == locale {
            return;
        }
        let empty = FontSystem::new_with_locale_and_db(String::new(), fontdb::Database::new());
        let (_, mut db) = std::mem::replace(&mut self.fonts, empty).into_locale_and_db();
        if !self.system {
            db.load_system_fonts();
            self.system = true;
        }
        self.fonts = FontSystem::new_with_locale_and_db(locale, db);
    }

    /// Draw `text` on one line; cut with an ellipsis past `most` pixels, when
    /// there is such a limit. `None` when there is nothing to see.
    pub fn line(&mut self, text: &str, style: Style, most: Option<f32>) -> Option<Line> {
        let text = clean(text);
        if text.is_empty() {
            return None;
        }
        let mut features = FontFeatures::new();
        // Figures of one width, for times that do not shake.
        features.enable(FeatureTag::new(b"tnum"));
        let attrs = Attrs::new()
            .family(Family::Name("Inter Variable"))
            .weight(Weight(style.weight))
            .font_features(features);
        let height = (style.size * 1.7).ceil();
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(style.size, height));
        buffer.set_wrap(Wrap::None);
        if most.is_some() {
            buffer.set_size(most, None);
            buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        }
        buffer.set_text(&text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        let run = buffer.layout_runs().next()?;
        let (rtl, baseline) = (run.rtl, run.line_y.round() as i32);
        let glyphs = run.glyphs.iter();
        let left = glyphs.clone().map(|g| g.x).fold(f32::MAX, f32::min);
        let right = glyphs.map(|g| g.x + g.w).fold(f32::MIN, f32::max);
        if right <= left {
            return None;
        }
        let (left, width) = (left.floor() as i32, (right.ceil() - left.floor()) as i32);
        let size = |n: i32| u32::try_from(n + 2 * MARGIN).ok();
        let mut pixels = Pixmap::new(size(width)?, size(height as i32)?)?;
        let (stride, rows) = (pixels.width() as i32, pixels.height() as i32);
        let [r, g, b] = style.color;
        let color = Color::rgb(r, g, b);
        // The pixels of a glyph come without the alpha of the color asked for.
        let share = (style.alpha.clamp(0.0, 1.0) * 255.0) as u32;
        let target = pixels.pixels_mut();
        buffer.draw(
            &mut self.fonts,
            &mut self.glyphs,
            color,
            |x, y, _, _, color| {
                let (x, y) = (x - left + MARGIN, y + MARGIN);
                if (0..stride).contains(&x) && (0..rows).contains(&y) && color.a() > 0 {
                    let under = &mut target[(y * stride + x) as usize];
                    *under = over(*under, color, u32::from(color.a()) * share / 255);
                }
            },
        );
        if style.shadow {
            shade(&mut pixels, (style.size * 0.09).clamp(1.5, 4.0));
        }
        let (pixels, above) = crop(&pixels)?;
        Some(Line {
            pixels,
            width,
            baseline: baseline + MARGIN - above,
            rtl,
        })
    }
}

/// `pixels` without the empty rows above and below, and how many were above.
fn crop(pixels: &Pixmap) -> Option<(Pixmap, i32)> {
    let row = pixels.width() as usize * 4;
    let rows = || pixels.data().chunks_exact(row);
    let is_drawn = |row: &[u8]| row.iter().any(|&byte| byte != 0);
    let first = rows().position(is_drawn)?;
    let last = rows().rposition(is_drawn)?;
    let mut cropped = Pixmap::new(pixels.width(), (last - first + 1) as u32)?;
    let kept = &pixels.data()[first * row..(last + 1) * row];
    cropped.data_mut().copy_from_slice(kept);
    Some((cropped, first as i32))
}

/// Characters that show nothing by themselves.
fn is_unseen(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}')
}

/// The language of the system, as the fallback of the fonts names it.
fn of_the_system() -> String {
    let locale = sys_locale::get_locale().unwrap_or_default();
    match locale.get(..2) {
        Some("ja") => "ja".to_owned(),
        Some("ko") => "ko".to_owned(),
        _ => locale,
    }
}

/// `text` on one line, without what is not to be drawn, and no longer than
/// [`MAX_CHARS`].
pub fn clean(text: &str) -> String {
    let words = text.split(|c: char| c.is_whitespace() || c.is_control());
    let mut clean = String::new();
    for word in words.filter(|word| !word.is_empty()) {
        if !clean.is_empty() {
            clean.push(' ');
        }
        clean.push_str(word);
    }
    match clean.char_indices().nth(MAX_CHARS) {
        Some((end, _)) => format!("{}…", clean[..end].trim_end()),
        None => clean,
    }
}

fn over(under: PremultipliedColorU8, color: Color, alpha: u32) -> PremultipliedColorU8 {
    let one = |new: u8, old: u8| {
        ((u32::from(new) * alpha + u32::from(old) * (255 - alpha) + 127) / 255) as u8
    };
    let a = one(255, under.alpha());
    PremultipliedColorU8::from_rgba(
        one(color.r(), under.red()).min(a),
        one(color.g(), under.green()).min(a),
        one(color.b(), under.blue()).min(a),
        a,
    )
    .unwrap_or(under)
}

/// Put a black shadow, blurred over `radius` pixels, under what is drawn.
fn shade(pixels: &mut Pixmap, radius: f32) {
    let (width, height) = (pixels.width() as usize, pixels.height() as usize);
    let mut shadow: Vec<u8> = pixels.pixels().iter().map(|p| p.alpha()).collect();
    blur(&mut shadow, width, height, radius.round() as usize);
    let down = (radius * 0.5).round() as usize;
    for (n, pixel) in pixels.pixels_mut().iter_mut().enumerate() {
        let dark = n.checked_sub(down * width).map_or(0, |n| shadow[n]);
        // Twice over: a thin letter leaves little once it is blurred.
        let dark = (u32::from(dark) * 2).min(255) * 170 / 255;
        let left = 255 - u32::from(pixel.alpha());
        let a = u32::from(pixel.alpha()) + dark * left / 255;
        if let Some(shaded) = PremultipliedColorU8::from_rgba(
            pixel.red(),
            pixel.green(),
            pixel.blue(),
            a.min(255) as u8,
        ) {
            *pixel = shaded;
        }
    }
}

/// Blur `mask`, `width` by `height`: three averages over `radius` pixels on
/// each side, close to a bell.
pub fn blur(mask: &mut [u8], width: usize, height: usize, radius: usize) {
    if radius == 0 {
        return;
    }
    let mut line = Vec::new();
    for _ in 0..3 {
        for y in 0..height {
            average(mask, y * width, 1, width, radius, &mut line);
        }
        for x in 0..width {
            average(mask, x, width, height, radius, &mut line);
        }
    }
}

/// Average the `count` values from `start`, one each `step`.
fn average(mask: &mut [u8], start: usize, step: usize, count: usize, r: usize, line: &mut Vec<u8>) {
    line.clear();
    line.extend((0..count).map(|n| mask[start + n * step]));
    let whole = (2 * r + 1) as u32;
    let mut sum: u32 = line.iter().take(r).map(|&v| u32::from(v)).sum();
    for n in 0..count {
        sum += line.get(n + r).map_or(0, |&v| u32::from(v));
        mask[start + n * step] = (sum / whole) as u8;
        sum -= n.checked_sub(r).map_or(0, |n| u32::from(line[n]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Style = Style {
        size: 30.0,
        weight: 600,
        color: [255, 255, 255],
        alpha: 1.0,
        shadow: false,
    };

    fn ink(line: &Line) -> u32 {
        let pixels = line.pixels.pixels().iter();
        pixels.map(|p| u32::from(p.alpha())).sum::<u32>() / 255
    }

    #[test]
    fn latin_greek_and_cyrillic_need_no_font_of_the_system() {
        let mut writer = Writer::new();
        for text in [
            "Señal – Übung № 9",
            "Ελληνικά άσμα",
            "Привіт, їжак",
            "Tiếng Việt",
        ] {
            writer.prepare(&[text]);
            assert!(!writer.system, "{text}");
            let line = writer.line(text, PLAIN, None).unwrap();
            assert!(!line.rtl && line.width > 100 && ink(&line) > 300, "{text}");
        }
    }

    #[test]
    fn figures_all_have_the_same_width() {
        let mut writer = Writer::new();
        let mut width = |text| writer.line(text, PLAIN, None).unwrap().width;
        assert_eq!(width("1:11"), width("0:58"));
    }

    #[test]
    fn a_bold_text_has_more_ink() {
        let mut writer = Writer::new();
        let mut of = |weight| {
            ink(&writer
                .line("Weight", Style { weight, ..PLAIN }, None)
                .unwrap())
        };
        assert!(of(800) * 10 > of(400) * 13);
    }

    #[test]
    fn a_text_may_let_the_background_through() {
        let mut writer = Writer::new();
        let mut of = |alpha| ink(&writer.line("Soft", Style { alpha, ..PLAIN }, None).unwrap());
        let (whole, half) = (of(1.0), of(0.5));
        assert!((45..=55).contains(&(half * 100 / whole)));
    }

    #[test]
    fn a_long_text_is_cut_within_its_width() {
        let mut writer = Writer::new();
        let text = "A title that goes on and on and does not end";
        let whole = writer.line(text, PLAIN, None).unwrap();
        let cut = writer.line(text, PLAIN, Some(200.0)).unwrap();
        assert!(whole.width > 400);
        assert!((120..=200).contains(&cut.width), "{}", cut.width);
    }

    #[test]
    fn a_text_is_cleaned_and_bounded() {
        assert_eq!(clean("  One\n two\t\u{7} three "), "One two three");
        assert_eq!(clean("\u{0}\n"), "");
        assert_eq!(clean(&"é".repeat(5000)).chars().count(), MAX_CHARS + 1);
        assert!(Writer::new().line(" \n", PLAIN, None).is_none());
    }

    /// Needs fonts of the system: those of Windows are always there.
    #[cfg(windows)]
    #[test]
    fn other_scripts_take_the_fonts_of_the_system() {
        let mut writer = Writer::new();
        let missing = |writer: &mut Writer, text: &str| {
            let attrs = Attrs::new().family(Family::Name("Inter Variable"));
            let mut buffer = Buffer::new(&mut writer.fonts, Metrics::new(30.0, 40.0));
            buffer.set_text(text, &attrs, Shaping::Advanced, None);
            buffer.shape_until_scroll(&mut writer.fonts, false);
            let run = buffer.layout_runs().next().unwrap();
            run.glyphs
                .iter()
                .filter(|glyph| glyph.glyph_id == 0)
                .count()
        };
        for (text, rtl, locale) in [
            ("夜明けのうた", false, Some("ja")),
            ("새벽의 노래", false, Some("ko")),
            ("أغنية الفجر", true, None),
            ("שיר השחר", true, None),
            ("गीत", false, None),
        ] {
            writer.prepare(&[text]);
            assert_eq!(missing(&mut writer, text), 0, "{text}");
            let line = writer.line(text, PLAIN, None).unwrap();
            assert_eq!(line.rtl, rtl, "{text}");
            assert!(ink(&line) > 200, "{text}");
            assert!(locale.is_none_or(|locale| writer.fonts.locale() == locale));
        }
    }
}
