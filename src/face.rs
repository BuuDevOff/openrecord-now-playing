//! One track, drawn: what stays, and over it what moves.

use tiny_skia::{
    Color, FillRule, FilterQuality, GradientStop, LinearGradient, Mask, Paint, Path, PathBuilder,
    Pattern, Pixmap, PixmapPaint, Point, RadialGradient, Shader, SpreadMode, Stroke, Transform,
};

use crate::color::{Rgb, BLACK, WHITE};
use crate::cover::Cover;
use crate::layout::{Clock, Layout, Row, Shown};
use crate::pixels::{put, Rect, Soft};
use crate::settings::{Settings, Template};
use crate::text::{blur, Line, Style, Writer, MARGIN};
use crate::theme::Theme;

/// What is written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Texts {
    pub title: String,
    pub artist: String,
    pub album: String,
}

/// What moves while a track plays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Moving {
    /// How much of the bar was played, in pixels.
    pub played: i32,
    /// In seconds, with [`Self::left`]: nothing when it is not known.
    pub elapsed: Option<u64>,
    pub left: Option<u64>,
    /// How far each line that is too long has scrolled.
    pub scrolled: [i32; 3],
    /// How far the record has turned, in degrees.
    pub turned: i32,
    pub paused: bool,
}

/// A line in its place.
struct Placed {
    line: Line,
    row: Row,
}

/// A layer, and where it is.
struct Layer {
    pixels: Pixmap,
    at: Rect,
}

/// One track, drawn.
pub struct Face {
    pub layout: Layout,
    theme: Theme,
    /// What does not move: the background and the cover.
    pub base: Pixmap,
    lines: [Option<Placed>; 3],
    /// The cover a record turns with, a square larger than the label.
    label: Option<Pixmap>,
    turned: Option<Layer>,
    bar: Option<Layer>,
    elapsed: Option<Layer>,
    left: Option<Layer>,
    paused: Option<Layer>,
    pub moving: Moving,
    /// What moves was drawn once.
    drawn: bool,
}

/// The space between the end of a text that scrolls and its start again, for
/// a letter of size 1.
const BETWEEN: f32 = 2.2;

impl Face {
    pub fn new(
        settings: &Settings,
        texts: &Texts,
        cover: Option<&Cover>,
        writer: &mut Writer,
    ) -> Option<Self> {
        writer.prepare(&[&texts.title, &texts.artist, &texts.album]);
        let album = settings.album && !texts.album.is_empty() && texts.album != texts.title;
        // The big cover has a line for the album. The others have it after
        // the artist.
        let apart = settings.template == Template::Cover && !texts.artist.is_empty();
        let under = match (texts.artist.is_empty(), album) {
            (false, true) if !apart => format!("{} · {}", texts.artist, texts.album),
            (true, true) => texts.album.clone(),
            _ => texts.artist.clone(),
        };
        let shown = Shown {
            under: !under.is_empty(),
            album: album && apart,
        };
        let layout = Layout::new(settings, shown);
        let theme = Theme::new(settings, cover);
        let mut write = |text: &str, row: Row, weight, share: f32| {
            let style = Style {
                size: row.size,
                weight,
                color: theme.ink,
                alpha: theme.ink_alpha * share,
                shadow: layout.plate.is_none() || theme.opacity < 0.5,
            };
            let mut line = writer.line(text, style, None)?;
            if line.width > row.width && !settings.scrolls {
                line = writer.line(text, style, Some(row.width as f32))?;
            }
            Some(Placed { line, row })
        };
        let album = if shown.album {
            texts.album.as_str()
        } else {
            ""
        };
        let lines = [
            write(&texts.title, layout.title, 700, 1.0),
            write(&under, layout.under, 500, theme.soft),
            write(album, layout.album, 500, theme.soft * 0.86),
        ];
        let turns = settings.template == Template::Vinyl { turns: true };
        Some(Self {
            base: base(&layout, &theme, cover, turns)?,
            label: layout
                .art
                .filter(|_| turns)
                .and_then(|(at, _)| picture(cover, at.w as u32)),
            layout,
            theme,
            lines,
            turned: None,
            bar: None,
            elapsed: None,
            left: None,
            paused: None,
            moving: Moving::default(),
            drawn: false,
        })
    }

    pub fn size(&self) -> (i32, i32) {
        (self.layout.width, self.layout.height)
    }

    /// How far each line scrolls before it is at its start again: 0 for the
    /// one that has room.
    pub fn laps(&self) -> [i32; 3] {
        [0, 1, 2].map(|n| self.lines[n].as_ref().map_or(0, Placed::lap))
    }

    /// Take `moving`, and give the parts of the picture it changes.
    pub fn turn_to(&mut self, moving: Moving, writer: &mut Writer) -> Vec<Rect> {
        let first = !std::mem::replace(&mut self.drawn, true);
        let old = std::mem::replace(&mut self.moving, moving);
        let mut changed = Vec::new();
        for (n, line) in self.lines.iter().enumerate() {
            if let Some(line) = line
                .as_ref()
                .filter(|_| old.scrolled[n] != moving.scrolled[n])
            {
                changed.push(line.window());
            }
        }
        if let Some(at) = self
            .layout
            .bar
            .filter(|_| first || old.played != moving.played)
        {
            let known = moving.left.is_some() || moving.played > 0;
            self.bar = known
                .then(|| bar(at, moving.played, &self.theme))
                .flatten()
                .map(|pixels| Layer { pixels, at });
            changed.push(at);
        }
        if old.elapsed != moving.elapsed {
            let before = at_of(&self.elapsed);
            self.elapsed = self.clock(self.layout.elapsed, moving.elapsed, "", writer);
            changed.push(before.with(at_of(&self.elapsed)));
        }
        if old.left != moving.left {
            let before = at_of(&self.left);
            self.left = self.clock(self.layout.left, moving.left, "\u{2212}", writer);
            changed.push(before.with(at_of(&self.left)));
        }
        if let Some((at, _)) = self.layout.art {
            if let Some(label) = self
                .label
                .as_ref()
                .filter(|_| first || old.turned != moving.turned)
            {
                self.turned = turn(label, moving.turned).map(|pixels| Layer { pixels, at });
                changed.push(at);
            }
            if old.paused != moving.paused {
                self.paused = moving.paused.then(|| self.pause()).flatten();
                changed.push(at);
            }
        }
        changed.retain(|part| !part.is_empty());
        changed
    }

    fn clock(
        &self,
        clock: Option<Clock>,
        seconds: Option<u64>,
        sign: &str,
        writer: &mut Writer,
    ) -> Option<Layer> {
        let (clock, seconds) = (clock?, seconds?);
        let style = Style {
            size: clock.row.size,
            weight: 500,
            color: self.theme.ink,
            alpha: self.theme.ink_alpha * self.theme.soft,
            shadow: self.layout.plate.is_none() || self.theme.opacity < 0.5,
        };
        let line = writer.line(&format!("{sign}{}", time(seconds)), style, None)?;
        let x = if clock.to_the_right {
            clock.row.left + clock.row.width - line.width
        } else {
            clock.row.left
        };
        let mut at = Rect::of(&line.pixels);
        (at.x, at.y) = (x - MARGIN, clock.row.baseline - line.baseline);
        Some(Layer {
            pixels: line.pixels,
            at,
        })
    }

    /// Draw what moves over `canvas`, inside `clip`: `share` of 255 of it,
    /// `down` pixels lower.
    pub fn put(&self, canvas: &mut Pixmap, clip: Rect, share: u32, down: i32) {
        for layer in [&self.bar, &self.elapsed, &self.left].into_iter().flatten() {
            let at = (layer.at.x, layer.at.y + down);
            put(canvas, &layer.pixels, at, clip, share, None);
        }
        for (line, &scrolled) in self.lines.iter().zip(&self.moving.scrolled) {
            if let Some(line) = line {
                line.put(canvas, clip, share, down, scrolled);
            }
        }
    }

    /// Draw what goes with the cover, which does not slide.
    pub fn put_art(&self, canvas: &mut Pixmap, clip: Rect, share: u32) {
        for layer in [&self.turned, &self.paused].into_iter().flatten() {
            put(
                canvas,
                &layer.pixels,
                (layer.at.x, layer.at.y),
                clip,
                share,
                None,
            );
        }
    }

    /// Two bars over a darker cover.
    fn pause(&self) -> Option<Layer> {
        let (at, radius) = self.layout.art?;
        let side = at.w as f32;
        let mut pixels = Pixmap::new(at.w as u32, at.h as u32)?;
        let all = rounded(0.0, 0.0, side, side, radius)?;
        fill(&mut pixels, &all, BLACK, 0.5);
        let unit = side.min(200.0);
        let (wide, high) = (unit * 0.085, unit * 0.3);
        for x in [side / 2.0 - wide * 1.6, side / 2.0 + wide * 0.6] {
            let one = rounded(x, (side - high) / 2.0, wide, high, wide * 0.35)?;
            fill(&mut pixels, &one, WHITE, 0.95);
        }
        Some(Layer { pixels, at })
    }
}

fn at_of(layer: &Option<Layer>) -> Rect {
    layer.as_ref().map_or_else(Rect::default, |layer| layer.at)
}

impl Placed {
    /// Where the line is seen.
    fn window(&self) -> Rect {
        let height = self.line.pixels.height() as i32;
        let top = self.row.baseline - self.line.baseline;
        if self.lap() > 0 {
            Rect::new(self.row.left, top, self.row.width, height)
        } else {
            let width = self.row.width + 2 * MARGIN;
            Rect::new(self.row.left - MARGIN, top, width, height)
        }
    }

    fn lap(&self) -> i32 {
        if self.line.width > self.row.width {
            self.line.width + (self.row.size * BETWEEN) as i32
        } else {
            0
        }
    }

    fn put(&self, canvas: &mut Pixmap, clip: Rect, share: u32, down: i32, scrolled: i32) {
        let (row, line, lap) = (self.row, &self.line, self.lap());
        let y = row.baseline - line.baseline + down;
        // Where the text starts when it has not moved: on the right for one
        // that is read from there.
        let right = row.left + row.width - line.width - MARGIN;
        let start = if line.rtl { right } else { row.left - MARGIN };
        if lap == 0 {
            return put(canvas, &line.pixels, (start, y), clip, share, None);
        }
        let mut window = self.window();
        window.y += down;
        let over = (row.size * 1.1) as i32;
        // Sharp where the text starts, soft once it has moved past there.
        let first = scrolled.min(lap - scrolled).clamp(0, over);
        let (left, right) = if line.rtl {
            (over, first)
        } else {
            (first, over)
        };
        let soft = Some(Soft {
            window,
            left,
            right,
        });
        let way = if line.rtl { 1 } else { -1 };
        for x in [start + way * scrolled, start + way * (scrolled - lap)] {
            put(canvas, &line.pixels, (x, y), clip, share, soft);
        }
    }
}

/// `1:05`, `1:02:03`.
pub fn time(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A rectangle with round corners.
pub fn rounded(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    // How far the handles of a curve are for it to be a quarter of a circle.
    let k = r * 0.552_284_8;
    let (right, bottom) = (x + w, y + h);
    let mut path = PathBuilder::new();
    path.move_to(x + r, y);
    path.line_to(right - r, y);
    path.cubic_to(right - r + k, y, right, y + r - k, right, y + r);
    path.line_to(right, bottom - r);
    path.cubic_to(
        right,
        bottom - r + k,
        right - r + k,
        bottom,
        right - r,
        bottom,
    );
    path.line_to(x + r, bottom);
    path.cubic_to(x + r - k, bottom, x, bottom - r + k, x, bottom - r);
    path.line_to(x, y + r);
    path.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    path.close();
    path.finish()
}

fn shade([r, g, b]: Rgb, alpha: f32) -> Color {
    Color::from_rgba8(r, g, b, (alpha * 255.0).round() as u8)
}

fn fill(pixels: &mut Pixmap, path: &Path, color: Rgb, alpha: f32) {
    let paint = Paint {
        shader: Shader::SolidColor(shade(color, alpha)),
        ..Paint::default()
    };
    pixels.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
}

fn stroke(pixels: &mut Pixmap, path: &Path, color: Rgb, alpha: f32, width: f32) {
    let paint = Paint {
        shader: Shader::SolidColor(shade(color, alpha)),
        ..Paint::default()
    };
    let stroke = Stroke {
        width,
        ..Stroke::default()
    };
    pixels.stroke_path(path, &paint, &stroke, Transform::identity(), None);
}

/// Fill `path` with `picture`, whose corner is at (`x`, `y`).
fn fill_with(pixels: &mut Pixmap, path: &Path, picture: &Pixmap, (x, y): (i32, i32), alpha: f32) {
    let paint = Paint {
        shader: Pattern::new(
            picture.as_ref(),
            SpreadMode::Pad,
            FilterQuality::Nearest,
            alpha,
            Transform::from_translate(x as f32, y as f32),
        ),
        ..Paint::default()
    };
    pixels.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None);
}

/// The bar, `played` pixels of it in the color that stands out.
fn bar(at: Rect, played: i32, theme: &Theme) -> Option<Pixmap> {
    let (width, height) = (at.w as f32, at.h as f32);
    let mut pixels = Pixmap::new(at.w as u32, at.h as u32)?;
    let all = rounded(0.0, 0.0, width, height, height / 2.0)?;
    fill(&mut pixels, &all, theme.ink, theme.ink_alpha * 0.22);
    if played > 0 {
        let played = (played as f32).clamp(height, width);
        let part = rounded(0.0, 0.0, played, height, height / 2.0)?;
        fill(&mut pixels, &part, theme.accent, 1.0);
    }
    Some(pixels)
}

/// The cover, `side` pixels wide, or what stands for the one that is missing.
fn picture(cover: Option<&Cover>, side: u32) -> Option<Pixmap> {
    let Some(cover) = cover else {
        return missing(side as f32);
    };
    let from = cover.pixels.width();
    let mut half = None;
    let mut source = &cover.pixels;
    // By halves first: a filter over four pixels misses the others.
    while source.width() / 2 >= side {
        half = Some(halve(source)?);
        source = half.as_ref()?;
    }
    if source.width() == side {
        return Some(half.unwrap_or_else(|| cover.pixels.clone()));
    }
    let mut pixels = Pixmap::new(side, side)?;
    let scale = side as f32 / source.width() as f32;
    let paint = PixmapPaint {
        quality: if from < side {
            FilterQuality::Bicubic
        } else {
            FilterQuality::Bilinear
        },
        ..PixmapPaint::default()
    };
    let grow = Transform::from_scale(scale, scale);
    pixels.fill(shade(BLACK, 1.0));
    pixels.draw_pixmap(0, 0, source.as_ref(), &paint, grow, None);
    Some(pixels)
}

fn halve(from: &Pixmap) -> Option<Pixmap> {
    let side = from.width() / 2;
    let stride = from.width() as usize * 4;
    let mut pixels = Pixmap::new(side, side)?;
    let data = from.data();
    for (n, byte) in pixels.data_mut().iter_mut().enumerate() {
        let row = side as usize * 4;
        let (x, y) = (n % row / 4, n / row);
        let at = y * 2 * stride + x * 8 + n % 4;
        let four = [at, at + 4, at + stride, at + stride + 4];
        let sum: u32 = four.iter().map(|&at| u32::from(data[at])).sum();
        *byte = ((sum + 2) / 4) as u8;
    }
    Some(pixels)
}

/// A note over a violet square.
fn missing(side: f32) -> Option<Pixmap> {
    let mut pixels = Pixmap::new(side as u32, side as u32)?;
    let all = rounded(0.0, 0.0, side, side, 0.0)?;
    let stops = vec![
        GradientStop::new(0.0, shade([0xa7, 0x8b, 0xfa], 1.0)),
        GradientStop::new(1.0, shade([0x4c, 0x1d, 0x95], 1.0)),
    ];
    let shader = LinearGradient::new(
        Point::zero(),
        Point::from_xy(side, side),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    let paint = Paint {
        shader,
        ..Paint::default()
    };
    pixels.fill_path(&all, &paint, FillRule::Winding, Transform::identity(), None);
    // Two notes joined, on a grid of 24.
    let mut note = PathBuilder::new();
    note.move_to(9.0, 6.6);
    note.line_to(17.6, 4.8);
    note.line_to(17.6, 14.9);
    note.line_to(16.1, 14.9);
    note.line_to(16.1, 8.4);
    note.line_to(10.5, 9.6);
    note.line_to(10.5, 16.7);
    note.line_to(9.0, 16.7);
    note.close();
    note.push_oval(tiny_skia::Rect::from_xywh(5.6, 14.8, 4.9, 4.0)?);
    note.push_oval(tiny_skia::Rect::from_xywh(12.7, 13.0, 4.9, 4.0)?);
    let grow = Transform::from_scale(side / 24.0, side / 24.0);
    fill(&mut pixels, &note.finish()?.transform(grow)?, WHITE, 0.92);
    Some(pixels)
}

/// `label` turned by `degrees`, in a circle.
fn turn(label: &Pixmap, degrees: i32) -> Option<Pixmap> {
    let side = label.width() as f32;
    let mut pixels = Pixmap::new(label.width(), label.height())?;
    let paint = Paint {
        shader: Pattern::new(
            label.as_ref(),
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.0,
            Transform::from_rotate_at(degrees as f32, side / 2.0, side / 2.0),
        ),
        ..Paint::default()
    };
    let circle = PathBuilder::from_circle(side / 2.0, side / 2.0, side / 2.0)?;
    pixels.fill_path(
        &circle,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    hole(&mut pixels, side / 2.0, side / 2.0, side);
    Some(pixels)
}

/// The hole of a record, and the edge of its label of `side` pixels.
fn hole(pixels: &mut Pixmap, x: f32, y: f32, side: f32) {
    if let Some(circle) = PathBuilder::from_circle(x, y, side / 2.0 - 1.0) {
        stroke(pixels, &circle, BLACK, 0.45, 2.0);
    }
    if let Some(circle) = PathBuilder::from_circle(x, y, side * 0.055) {
        fill(pixels, &circle, [0x0c, 0x0c, 0x0e], 1.0);
        stroke(pixels, &circle, WHITE, 0.25, 1.0);
    }
}

/// What does not move.
fn base(layout: &Layout, theme: &Theme, cover: Option<&Cover>, turns: bool) -> Option<Pixmap> {
    let mut pixels = Pixmap::new(layout.width as u32, layout.height as u32)?;
    if let Some((at, radius)) = layout.plate.filter(|_| theme.opacity > 0.0) {
        let (x, y, w, h) = (at.x as f32, at.y as f32, at.w as f32, at.h as f32);
        let path = rounded(x, y, w, h, radius)?;
        let picture = theme.fill.draw(at.w as u32, at.h as u32)?;
        fill_with(&mut pixels, &path, &picture, (at.x, at.y), theme.opacity);
        let edge = rounded(x + 0.75, y + 0.75, w - 1.5, h - 1.5, radius - 0.75)?;
        stroke(&mut pixels, &edge, theme.edge, 0.11 * theme.opacity, 1.5);
    }
    if let Some(at) = layout.record {
        record(&mut pixels, at)?;
    }
    let Some((at, radius)) = layout.art else {
        return Some(pixels);
    };
    let (x, y, side) = (at.x as f32, at.y as f32, at.w as f32);
    if layout.record.is_none() {
        shadow(&mut pixels, at, radius, 0.38);
    }
    if turns {
        return Some(pixels);
    }
    let path = rounded(x, y, side, side, radius)?;
    let picture = picture(cover, at.w as u32)?;
    fill_with(&mut pixels, &path, &picture, (at.x, at.y), 1.0);
    if layout.record.is_some() {
        hole(&mut pixels, x + side / 2.0, y + side / 2.0, side);
    } else {
        let edge = rounded(x + 0.5, y + 0.5, side - 1.0, side - 1.0, radius - 0.5)?;
        stroke(&mut pixels, &edge, WHITE, 0.1, 1.0);
    }
    Some(pixels)
}

/// A soft shadow under the square `at`, on what is already drawn only.
fn shadow(pixels: &mut Pixmap, at: Rect, radius: f32, alpha: f32) {
    let (width, height) = (pixels.width(), pixels.height());
    let Some(mut mask) = Mask::new(width, height) else {
        return;
    };
    let side = at.w as f32;
    let down = side * 0.025;
    let Some(path) = rounded(at.x as f32, at.y as f32 + down, side, side, radius) else {
        return;
    };
    mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
    let spread = (side * 0.03).round() as usize;
    blur(mask.data_mut(), width as usize, height as usize, spread);
    for (pixel, &dark) in pixels.pixels_mut().iter_mut().zip(mask.data()) {
        let left = 1.0 - f32::from(dark) / 255.0 * alpha;
        let one = |channel: u8| (f32::from(channel) * left) as u8;
        let darker = tiny_skia::PremultipliedColorU8::from_rgba(
            one(pixel.red()),
            one(pixel.green()),
            one(pixel.blue()),
            pixel.alpha(),
        );
        *pixel = darker.unwrap_or(*pixel);
    }
}

/// A black record: its grooves, and the light on them.
fn record(pixels: &mut Pixmap, at: Rect) -> Option<()> {
    let radius = at.w as f32 / 2.0;
    let (x, y) = (at.x as f32 + radius, at.y as f32 + radius);
    let disc = PathBuilder::from_circle(x, y, radius - 0.5)?;
    let stops = vec![
        GradientStop::new(0.0, shade([0x26, 0x26, 0x2b], 1.0)),
        GradientStop::new(0.94, shade([0x12, 0x12, 0x15], 1.0)),
        GradientStop::new(1.0, shade([0x2b, 0x2b, 0x31], 1.0)),
    ];
    let center = Point::from_xy(x, y);
    let shader = RadialGradient::new(
        center,
        0.0,
        center,
        radius,
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    let paint = Paint {
        shader,
        ..Paint::default()
    };
    pixels.fill_path(
        &disc,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    // The light falls from two sides, across the grooves.
    for start in [-62.0_f32, 118.0] {
        for n in 1..=16 {
            let (half, alpha) = (n as f32 * 1.7, 0.012);
            let mut beam = PathBuilder::new();
            beam.move_to(x, y);
            for step in 0..=8 {
                let turn = (start - half + half * 2.0 * step as f32 / 8.0).to_radians();
                beam.line_to(
                    x + turn.cos() * (radius - 2.0),
                    y + turn.sin() * (radius - 2.0),
                );
            }
            beam.close();
            fill(pixels, &beam.finish()?, WHITE, alpha);
        }
    }
    let grooves = 15;
    for n in 0..grooves {
        let share = 0.55 + 0.41 * n as f32 / (grooves - 1) as f32;
        // A wider gap now and then, as between two tracks.
        let (alpha, width) = if n % 5 == 4 { (0.55, 1.6) } else { (0.3, 0.9) };
        let circle = PathBuilder::from_circle(x, y, radius * share)?;
        stroke(pixels, &circle, BLACK, alpha, width);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_has_hours_only_when_there_are() {
        assert_eq!(time(0), "0:00");
        assert_eq!(time(65), "1:05");
        assert_eq!(time(3723), "1:02:03");
    }
}
