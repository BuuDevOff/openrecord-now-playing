//! One source of a scene: what it shows, and when.

use std::rc::Rc;

use openrecord_plugin_kit::protocol::Playing;
use tiny_skia::Pixmap;

use crate::cover::Cover;
use crate::face::{Face, Moving, Texts};
use crate::layout::{Layout, Shown};
use crate::pixels::{blend, copy, write, Rect};
use crate::settings::{Change, Hide, Settings, Template};
use crate::text::{clean, Writer};

/// How long one track takes to give way to the next.
const CHANGE_US: u64 = 480_000;
/// How long the source takes to come and to go.
const FADE_US: u64 = 400_000;
/// What moves all the time moves 30 times a second at most.
const STEP_US: u64 = 33_333;
/// The bar and the times move 4 times a second at most.
const PROGRESS_MS: u64 = 250;
/// How long a long title stays before it scrolls.
const REST_US: u64 = 2_500_000;
/// How fast it scrolls, in pixels a second for a text size of 1.
const SCROLL: f32 = 42.0;
/// A record turns 33 times and a third a minute.
const DEGREES_A_SECOND: f32 = 200.0;

/// What the computer plays, as every source is told.
#[derive(Debug, Clone)]
pub struct Told {
    pub playing: Playing,
    pub cover: Option<Rc<Cover>>,
}

impl Told {
    pub fn texts(&self) -> Texts {
        let title = clean(&self.playing.title);
        Texts {
            // A player that gives no title is named instead.
            title: if title.is_empty() {
                clean(&self.playing.player)
            } else {
                title
            },
            artist: clean(&self.playing.artist),
            album: clean(&self.playing.album),
        }
    }

    /// Where the track is at `now_us`, in milliseconds.
    fn position_ms(&self, now_us: u64) -> u64 {
        let playing = &self.playing;
        let since = now_us.saturating_sub(playing.at_us) / 1000;
        let position = playing
            .position_ms
            .saturating_add(if playing.playing { since } else { 0 });
        match playing.duration_ms {
            0 => position,
            duration => position.min(duration),
        }
    }
}

/// One source of a scene.
pub struct View {
    settings: Settings,
    told: Option<Told>,
    /// Since when the music is paused or stopped, and whether it is stopped.
    idle: Option<(u64, bool)>,
    /// The face has to be drawn again, and whether it is of another track.
    stale: Option<bool>,
    face: Option<Face>,
    /// The face that goes away, and since when.
    before: Option<(Face, Change, u64)>,
    /// Since when the face is shown.
    shown_at: u64,
    /// How much of the source is seen, from 0 to 1.
    seen: f32,
    last_us: Option<u64>,
    canvas: Option<Pixmap>,
    /// The picture, as OpenRecord takes it.
    pub rgba: Vec<u8>,
    pub size: (u32, u32),
}

impl View {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings,
            told: None,
            idle: None,
            stale: None,
            face: None,
            before: None,
            shown_at: 0,
            seen: 0.0,
            last_us: None,
            canvas: None,
            rgba: Vec::new(),
            size: (0, 0),
        }
    }

    /// Take what the computer plays since `now_us`.
    pub fn tell(&mut self, told: Option<&Told>, now_us: u64) {
        let taken = told.filter(|told| self.settings.players.take(&told.playing.player));
        let Some(told) = taken else {
            // What was shown stays until its time is up.
            if self.told.is_some() && !matches!(self.idle, Some((_, true))) {
                self.idle = Some((now_us, true));
                if let Some(old) = &mut self.told {
                    old.playing.position_ms = old.position_ms(now_us);
                    old.playing.playing = false;
                }
            }
            return;
        };
        self.idle = match self.idle {
            _ if told.playing.playing => None,
            Some((since, false)) => Some((since, false)),
            _ => Some((now_us, false)),
        };
        let cover = |told: &Told| told.cover.as_ref().map(Rc::as_ptr);
        let other = self.told.as_ref().map(Told::texts) != Some(told.texts());
        if other || self.told.as_ref().and_then(cover) != cover(told) || self.face.is_none() {
            self.stale = Some(self.stale == Some(true) || other);
        }
        self.told = Some(told.clone());
    }

    fn wanted(&self, now_us: u64) -> bool {
        let Some((since, stopped)) = self.idle else {
            return self.told.is_some();
        };
        let hides = match self.settings.hide {
            Hide::Paused => true,
            Hide::Stopped => stopped,
            Hide::Never => false,
        };
        !hides || now_us.saturating_sub(since) < self.settings.hide_after_us
    }

    /// Draw the picture of `now_us` into [`Self::rgba`], and give the parts of
    /// it that changed: none when it is the same.
    pub fn draw(&mut self, now_us: u64, writer: &mut Writer) -> Vec<Rect> {
        self.try_draw(now_us, writer).unwrap_or_default()
    }

    fn try_draw(&mut self, now_us: u64, writer: &mut Writer) -> Option<Vec<Rect>> {
        let passed = now_us.saturating_sub(self.last_us.unwrap_or(now_us));
        let first = self.last_us.replace(now_us).is_none();
        let wanted = self.wanted(now_us);
        let seen = self.seen;
        let step = passed as f32 / FADE_US as f32;
        self.seen = (seen + if wanted { step } else { -step }).clamp(0.0, 1.0);
        if !wanted && self.seen == 0.0 {
            return self.clear(first).map(|all| vec![all]);
        }
        if self.face.is_none() {
            self.stale = Some(true);
        }
        let mut whole = seen != self.seen;
        if let Some(other) = self.stale.take() {
            self.change(other, now_us, writer)?;
            whole = true;
        }
        let share = (ease(self.seen) * 255.0) as u32;
        let moving = self.moving(now_us)?;
        let face = self.face.as_mut()?;
        let mut changed = face.turn_to(moving, writer);
        let canvas = self.canvas.as_mut()?;
        let all = Rect::of(canvas);
        if let Some((before, how, since)) = &self.before {
            let done = now_us.saturating_sub(*since) as f32 / CHANGE_US as f32;
            if done < 1.0 {
                cross(canvas, before, face, *how, done);
                write(&mut self.rgba, canvas, all, share);
                return Some(vec![all]);
            }
            self.before = None;
            whole = true;
        }
        if whole {
            changed = vec![all];
        }
        for &part in &changed {
            copy(canvas, &face.base, part);
            face.put_art(canvas, part, 255);
            face.put(canvas, part, 255, 0);
            write(&mut self.rgba, canvas, part, share);
        }
        Some(changed)
    }

    /// Show nothing, and keep nothing: one empty picture, then no other.
    fn clear(&mut self, first: bool) -> Option<Rect> {
        if self.face.is_none() && !first {
            return None;
        }
        let (width, height) = self.face.take().map_or_else(
            || {
                let shown = Shown {
                    under: true,
                    album: self.settings.album,
                };
                let layout = Layout::new(&self.settings, shown);
                (layout.width, layout.height)
            },
            |face| face.size(),
        );
        (self.before, self.canvas) = (None, None);
        self.size = (width as u32, height as u32);
        self.rgba = vec![0; width as usize * height as usize * 4];
        Some(Rect::new(0, 0, width, height))
    }

    /// Draw the face of what is told now: `other` for another track.
    fn change(&mut self, other: bool, now_us: u64, writer: &mut Writer) -> Option<()> {
        let told = self.told.as_ref()?;
        let texts = told.texts();
        let face = Face::new(&self.settings, &texts, told.cover.as_deref(), writer)?;
        let (width, height) = face.size();
        let size = (width as u32, height as u32);
        let how = if other {
            self.settings.change
        } else {
            Change::Fade
        };
        let before = self.face.replace(face);
        // A cover that comes late does not start the texts again.
        if other {
            self.shown_at = now_us;
        }
        // Two pictures of two sizes do not run into each other.
        self.before = before
            .filter(|before| {
                how != Change::Cut && before.size() == (width, height) && self.seen > 0.0
            })
            .map(|before| (before, how, now_us));
        if self.size != size || self.canvas.is_none() {
            self.canvas = Some(Pixmap::new(size.0, size.1)?);
            self.rgba = vec![0; size.0 as usize * size.1 as usize * 4];
            self.size = size;
        }
        Some(())
    }

    fn moving(&self, now_us: u64) -> Option<Moving> {
        let (told, face) = (self.told.as_ref()?, self.face.as_ref()?);
        let exact = told.position_ms(now_us);
        let position = exact / PROGRESS_MS * PROGRESS_MS;
        let duration = told.playing.duration_ms;
        let width = face.layout.bar.map_or(0, |bar| bar.w) as u64;
        let played = (position * width).checked_div(duration).unwrap_or(0);
        let times = self.settings.progress.times;
        let turns = self.settings.template == Template::Vinyl { turns: true };
        let turned = if turns {
            let step = exact * 1000 / STEP_US;
            let lap = 360.0 / DEGREES_A_SECOND * 1e6 / STEP_US as f32;
            ((step % lap.round() as u64) as f32 / lap.round() * 360.0) as i32
        } else {
            0
        };
        let known = duration > 0;
        Some(Moving {
            played: played as i32,
            elapsed: times.then_some(position / 1000),
            left: (known && (times || width > 0))
                .then(|| (duration / 1000).saturating_sub(position / 1000)),
            scrolled: face.laps().map(|lap| self.scrolled(lap, now_us)),
            turned,
            paused: !told.playing.playing,
        })
    }

    /// How far a text whose way around is `lap` pixels has scrolled.
    fn scrolled(&self, lap: i32, now_us: u64) -> i32 {
        if lap == 0 {
            return 0;
        }
        let shown = now_us.saturating_sub(self.shown_at) / STEP_US * STEP_US;
        let speed = SCROLL * self.settings.text_size;
        let way = (lap as f32 / speed * 1e6) as u64;
        let since = (shown % (REST_US + way)).saturating_sub(REST_US);
        ((since as f32 / 1e6 * speed) as i32).min(lap)
    }
}

/// Fast first, then slower.
fn ease(share: f32) -> f32 {
    1.0 - (1.0 - share).powi(3)
}

/// Draw the change from `before` to `after`, of which `done` is over.
fn cross(canvas: &mut Pixmap, before: &Face, after: &Face, how: Change, done: f32) {
    let all = Rect::of(canvas);
    let share = ease(done);
    let part = |share: f32| (share.clamp(0.0, 1.0) * 255.0) as u32;
    blend(canvas, &before.base, &after.base, part(share));
    before.put_art(canvas, all, 255);
    after.put_art(canvas, all, part(share));
    let far = if how == Change::Slide {
        after.layout.title.size * 0.6
    } else {
        0.0
    };
    let (out, into) = (
        ease((done * 2.2).min(1.0)),
        ease(((done - 0.3) / 0.7).max(0.0)),
    );
    before.put(canvas, all, part(1.0 - out), (-far * out) as i32);
    after.put(canvas, all, part(into), (far * (1.0 - into)) as i32);
}
