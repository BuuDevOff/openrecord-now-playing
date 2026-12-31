//! Where each thing goes, for each template.

use crate::pixels::Rect;
use crate::settings::{Settings, Template};

/// OpenRecord takes no picture wider or higher.
const MAX_SIDE: i32 = 3840;

/// A line of text: its size, and where it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub size: f32,
    /// The letters stand on it.
    pub baseline: i32,
    /// The columns the text stays in.
    pub left: i32,
    pub width: i32,
}

/// The lines there are to show, besides the title.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shown {
    /// The artist, or what stands for it.
    pub under: bool,
    /// The album, on a line of its own where the template has one.
    pub album: bool,
}

/// One time, and the side of it that does not move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    pub row: Row,
    pub to_the_right: bool,
}

/// The whole picture.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub width: i32,
    pub height: i32,
    /// The background, and the radius of its corners.
    pub plate: Option<(Rect, f32)>,
    /// The cover, and the radius of its corners.
    pub art: Option<(Rect, f32)>,
    /// The record the cover is the label of.
    pub record: Option<Rect>,
    pub title: Row,
    pub under: Row,
    pub album: Row,
    pub bar: Option<Rect>,
    pub elapsed: Option<Clock>,
    pub left: Option<Clock>,
}

/// The sizes of a column of text.
struct Sizes {
    title: f32,
    under: f32,
    album: f32,
    bar: f32,
    times: f32,
}

/// What a column holds, from its top at 0.
struct Column {
    height: f32,
    title: f32,
    under: f32,
    album: f32,
    bar: f32,
    times: f32,
}

/// The height of a capital of Inter, for a size of 1.
const CAPITAL: f32 = 0.727;

impl Column {
    fn new(sizes: &Sizes, shown: Shown, bar: bool, times: bool) -> Self {
        let title = sizes.title * CAPITAL;
        let under = title + sizes.under * 1.55;
        let mut last = if shown.under { under } else { title };
        let album = last + sizes.album * 1.55;
        if shown.album {
            last = album;
        }
        let bar_top = last + sizes.under * 0.95;
        if bar {
            last = bar_top + sizes.bar;
        }
        let times_line = last + sizes.times * if bar { 1.5 } else { 2.0 };
        if times {
            last = times_line;
        }
        Self {
            height: last,
            title,
            under,
            album,
            bar: bar_top,
            times: times_line,
        }
    }
}

fn round(value: f32) -> i32 {
    value.round() as i32
}

impl Layout {
    pub fn new(settings: &Settings, shown: Shown) -> Self {
        let mut layout = match settings.template {
            Template::Card => card(settings, shown),
            Template::Bar => bar(settings, shown),
            Template::Cover => cover(settings, shown),
            Template::Text => text(settings, shown),
            Template::Vinyl { .. } => vinyl(settings, shown),
        };
        layout.width = layout.width.min(MAX_SIDE);
        layout.height = layout.height.min(MAX_SIDE);
        layout
    }

    /// The text, the bar and the times in a column from `left` to `right`,
    /// from `top`.
    fn fill(&mut self, settings: &Settings, sizes: &Sizes, column: &Column, at: [f32; 3]) {
        let [left, right, top] = at;
        let (start, width) = (round(left), round(right - left));
        let row = |size: f32, baseline: f32| Row {
            size,
            baseline: round(top + baseline),
            left: start,
            width,
        };
        self.title = row(sizes.title, column.title);
        self.under = row(sizes.under, column.under);
        self.album = row(sizes.album, column.album);
        if settings.progress.bar {
            let height = round(sizes.bar).max(2);
            self.bar = Some(Rect::new(start, round(top + column.bar), width, height));
        }
        if settings.progress.times {
            let row = row(sizes.times, column.times);
            self.elapsed = Some(Clock {
                row,
                to_the_right: false,
            });
            self.left = Some(Clock {
                row,
                to_the_right: true,
            });
        }
    }

    fn empty(width: f32, height: f32) -> Self {
        let row = Row {
            size: 0.0,
            baseline: 0,
            left: 0,
            width: 0,
        };
        Self {
            width: round(width),
            height: round(height),
            plate: None,
            art: None,
            record: None,
            title: row,
            under: row,
            album: row,
            bar: None,
            elapsed: None,
            left: None,
        }
    }
}

/// The corners of something `inside` pixels from corners of `radius`.
fn inner(radius: f32, inside: f32) -> f32 {
    (radius - inside).max(radius * 0.45)
}

fn square(x: f32, y: f32, side: f32) -> Rect {
    Rect::new(round(x), round(y), round(side), round(side))
}

/// The cover on the left, the text on its right.
fn card(settings: &Settings, shown: Shown) -> Layout {
    let s = settings.text_size;
    let (pad, art, gap) = (20.0 * s, 140.0 * s, 24.0 * s);
    let width = (660.0 * settings.width).max(pad + art + gap + 170.0 * s);
    let height = art + 2.0 * pad;
    let sizes = Sizes {
        title: 31.0 * s,
        under: 21.0 * s,
        album: 21.0 * s,
        bar: 6.0 * s,
        times: 16.0 * s,
    };
    let shown = Shown {
        album: false,
        ..shown
    };
    let column = Column::new(
        &sizes,
        shown,
        settings.progress.bar,
        settings.progress.times,
    );
    let mut layout = Layout::empty(width, height);
    let radius = (settings.roundness * s).min(height / 2.0);
    layout.plate = Some((Rect::new(0, 0, layout.width, layout.height), radius));
    layout.art = Some((square(pad, pad, art), inner(radius, pad)));
    let at = [
        pad + art + gap,
        width - pad - 8.0 * s,
        (height - column.height) / 2.0,
    ];
    layout.fill(settings, &sizes, &column, at);
    layout
}

/// Everything on one line, for the top or the bottom of the screen.
fn bar(settings: &Settings, shown: Shown) -> Layout {
    let s = settings.text_size;
    let (pad, art) = (12.0 * s, 72.0 * s);
    let height = art + 2.0 * pad;
    let progress = settings.progress;
    let times = if progress.times { 76.0 * s } else { 0.0 };
    let width = (1280.0 * settings.width).max(if progress.bar { 620.0 * s } else { 460.0 * s });
    let sizes = Sizes {
        title: 25.0 * s,
        under: 18.0 * s,
        album: 18.0 * s,
        bar: 6.0 * s,
        times: 17.0 * s,
    };
    let shown = Shown {
        album: false,
        ..shown
    };
    let column = Column::new(&sizes, shown, false, false);
    let mut layout = Layout::empty(width, height);
    let radius = (settings.roundness * s).min(height / 2.0);
    layout.plate = Some((Rect::new(0, 0, layout.width, layout.height), radius));
    layout.art = Some((square(pad, pad, art), inner(radius, pad)));
    let left = pad + art + 20.0 * s;
    let right = width - 28.0 * s;
    // The text has the first part of what is left, the progress the other.
    let split = if progress.bar {
        left + (right - left) * 0.46
    } else {
        right - 2.0 * times
    };
    let gap = 32.0 * s;
    let without = Settings {
        progress: crate::settings::Progress {
            bar: false,
            times: false,
        },
        ..settings.clone()
    };
    let top = (height - column.height) / 2.0;
    let end = if progress.bar || progress.times {
        split - gap
    } else {
        right
    };
    layout.fill(&without, &sizes, &column, [left, end, top]);
    if progress.bar {
        let (from, to) = (split + times, right - times);
        let y = (height - sizes.bar) / 2.0;
        let bar = Rect::new(
            round(from),
            round(y),
            round(to - from),
            round(sizes.bar).max(2),
        );
        layout.bar = Some(bar);
    }
    if progress.times {
        let baseline = round(height / 2.0 + sizes.times * CAPITAL / 2.0);
        let row = |left: f32| Row {
            size: sizes.times,
            baseline,
            left: round(left),
            width: round(times - 16.0 * s),
        };
        let first = if progress.bar {
            split
        } else {
            right - 2.0 * times + 16.0 * s
        };
        layout.elapsed = Some(Clock {
            row: row(first),
            to_the_right: true,
        });
        layout.left = Some(Clock {
            row: row(right - times + 16.0 * s),
            to_the_right: !progress.bar,
        });
    }
    layout
}

/// The cover above, as wide as the text under it.
fn cover(settings: &Settings, shown: Shown) -> Layout {
    let s = settings.text_size;
    let width = 440.0 * settings.width;
    let pad = 24.0 * settings.width.min(1.5);
    let art = width - 2.0 * pad;
    let sizes = Sizes {
        title: 32.0 * s,
        under: 22.0 * s,
        album: 18.0 * s,
        bar: 7.0 * s,
        times: 17.0 * s,
    };
    let column = Column::new(
        &sizes,
        shown,
        settings.progress.bar,
        settings.progress.times,
    );
    let top = pad + art + 28.0 * s;
    let height = top + column.height + pad + 4.0 * s;
    let mut layout = Layout::empty(width, height);
    let radius = settings.roundness * settings.width.min(1.5) * 1.3;
    layout.plate = Some((Rect::new(0, 0, layout.width, layout.height), radius));
    layout.art = Some((square(pad, pad, art), inner(radius, pad)));
    layout.fill(settings, &sizes, &column, [pad, width - pad, top]);
    layout
}

/// No background: the text over the scene.
fn text(settings: &Settings, shown: Shown) -> Layout {
    let s = settings.text_size;
    // Room for the shadow.
    let pad = 10.0 * s;
    let width = (760.0 * settings.width).max(260.0 * s);
    let sizes = Sizes {
        title: 46.0 * s,
        under: 28.0 * s,
        album: 28.0 * s,
        bar: 6.0 * s,
        times: 20.0 * s,
    };
    let shown = Shown {
        album: false,
        ..shown
    };
    let column = Column::new(
        &sizes,
        shown,
        settings.progress.bar,
        settings.progress.times,
    );
    let mut layout = Layout::empty(width, column.height + 2.0 * pad + 14.0 * s);
    layout.fill(settings, &sizes, &column, [pad, width - pad, pad + 4.0 * s]);
    layout
}

/// A record that comes out of the card, the cover as its label.
fn vinyl(settings: &Settings, shown: Shown) -> Layout {
    let s = settings.text_size;
    let (record, inset, start) = (220.0 * s, 22.0 * s, 74.0 * s);
    let width = (720.0 * settings.width).max(record + 24.0 * s + 200.0 * s);
    let sizes = Sizes {
        title: 31.0 * s,
        under: 21.0 * s,
        album: 21.0 * s,
        bar: 6.0 * s,
        times: 16.0 * s,
    };
    let shown = Shown {
        album: false,
        ..shown
    };
    let column = Column::new(
        &sizes,
        shown,
        settings.progress.bar,
        settings.progress.times,
    );
    let mut layout = Layout::empty(width, record);
    let (top, bottom) = (round(inset), round(record - inset));
    let from = round(start);
    let plate = Rect::new(from, top, layout.width - from, bottom - top);
    let radius = (settings.roundness * s).min((bottom - top) as f32 / 2.0);
    layout.plate = Some((plate, radius));
    layout.record = Some(square(0.0, 0.0, record));
    let label = record * 0.5;
    let at = (record - label) / 2.0;
    layout.art = Some((square(at, at, label), label / 2.0));
    let at = [
        record + 24.0 * s,
        width - 28.0 * s,
        (record - column.height) / 2.0,
    ];
    layout.fill(settings, &sizes, &column, at);
    layout
}
