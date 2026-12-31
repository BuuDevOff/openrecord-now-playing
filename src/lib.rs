//! Shows the music the computer plays, as a source of an OpenRecord scene.
//!
//! OpenRecord starts the program, tells it what plays when that changes, and
//! asks it for pictures. Each source of the scene that shows the plugin has
//! settings of its own, and so a picture of its own.

pub mod color;
pub mod cover;
pub mod face;
pub mod layout;
pub mod pixels;
pub mod settings;
pub mod text;
pub mod theme;
pub mod view;

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::rc::Rc;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use openrecord_plugin_kit::protocol::Playing;
use openrecord_plugin_kit::sdk::{Event, PluginSession, SdkError};

use crate::cover::Cover;
use crate::face::Texts;
use crate::settings::Settings;
use crate::text::{Style, Writer};
use crate::view::{Told, View};

/// The same as in `plugin.json`: OpenRecord checks.
pub const PLUGIN_ID: &str = "studio.openrecord.now-playing";
pub const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Speak with OpenRecord until it says to stop.
pub fn run<R: Read, W: Write>(input: R, output: W) -> Result<(), SdkError> {
    let mut session = PluginSession::connect(input, output, PLUGIN_ID, PLUGIN_VERSION)?;
    session.offer_settings(settings::offered())?;
    let mut desk = Desk::new();
    let mut told: Option<Told> = None;
    // The last track, kept when nothing plays any more: its cover is not sent
    // again if it comes back.
    let mut last: Option<Told> = None;
    let mut views: BTreeMap<u32, View> = BTreeMap::new();
    let mut clock = Clock::default();
    loop {
        match session.next_event()? {
            Event::NowPlaying { playing, art } => {
                told = playing.map(|playing| tell(last.take(), playing, &art));
                last = told.clone().or(last);
                let now = clock.now(told.as_ref());
                for view in views.values_mut() {
                    view.tell(told.as_ref(), now);
                }
            }
            Event::PictureSettings { picture, settings } => {
                let view = new_view(Settings::read(&settings), told.as_ref(), &clock);
                views.insert(picture, view);
            }
            Event::PictureEnd(picture) => {
                views.remove(&picture);
            }
            Event::Draw(asked) => {
                clock.set(asked.time_us);
                let Some(writer) = desk.writer(told.as_ref()) else {
                    // What was shown stays until the fonts are there.
                    session.no_frame(asked)?;
                    continue;
                };
                let first = || new_view(Settings::default(), told.as_ref(), &clock);
                let view = views.entry(asked.picture).or_insert_with(first);
                if view.draw(asked.time_us, writer).is_empty() {
                    session.no_frame(asked)?;
                } else {
                    session.frame(asked, view.size.0, view.size.1, &view.rgba)?;
                }
            }
            Event::Shutdown | Event::Closed => return Ok(()),
            _ => {}
        }
    }
}

/// Where the writer is: here, or looking for fonts on a thread of its own. The
/// first text of a script Inter does not have may take a second, and OpenRecord
/// stops a plugin that says nothing for two.
struct Desk {
    here: Option<Writer>,
    away: Option<JoinHandle<Writer>>,
    /// The texts the fonts were last looked for.
    ready: Option<Texts>,
}

impl Desk {
    fn new() -> Self {
        Self {
            here: Some(Writer::new()),
            away: None,
            ready: None,
        }
    }

    /// The writer, once it has the fonts for `told`.
    fn writer(&mut self, told: Option<&Told>) -> Option<&mut Writer> {
        if let Some(away) = self.away.take_if(|away| away.is_finished()) {
            self.here = Some(away.join().unwrap_or_default());
        }
        let writer = self.here.as_ref()?;
        if let Some(texts) = told.map(Told::texts) {
            let all = [&texts.title, &texts.artist, &texts.album].map(String::as_str);
            if self.ready.as_ref() != Some(&texts) && writer.lacks(&all) {
                let mut writer = self.here.take()?;
                self.ready = Some(texts.clone());
                self.away = Some(thread::spawn(move || {
                    look_for_fonts(&mut writer, &texts);
                    writer
                }));
                return None;
            }
        }
        self.here.as_mut()
    }
}

/// Write `texts` once, in the weights of a face: the fonts found are kept.
fn look_for_fonts(writer: &mut Writer, texts: &Texts) {
    let all = [&texts.title, &texts.artist, &texts.album].map(String::as_str);
    writer.prepare(&all);
    for (text, weight) in all.into_iter().zip([700, 500, 500]) {
        let style = Style {
            size: 20.0,
            weight,
            color: color::WHITE,
            alpha: 1.0,
            shadow: false,
        };
        writer.line(text, style, None);
    }
}

fn new_view(settings: Settings, told: Option<&Told>, clock: &Clock) -> View {
    let mut view = View::new(settings);
    view.tell(told, clock.now(told));
    view
}

/// `playing` with its cover. OpenRecord sends no picture both when there is
/// none and when it is the one sent last, which it is for the same track only:
/// another one comes with its own.
fn tell(before: Option<Told>, playing: Playing, art: &[u8]) -> Told {
    let cover = if art.is_empty() {
        let of = |playing: &Playing| {
            let Playing {
                player,
                title,
                artist,
                album,
                ..
            } = playing.clone();
            (player, title, artist, album)
        };
        before
            .filter(|before| of(&before.playing) == of(&playing))
            .and_then(|before| before.cover)
    } else {
        Cover::read(art).map(Rc::new)
    };
    Told { playing, cover }
}

/// The clock of OpenRecord, between two pictures it asks for.
#[derive(Default)]
struct Clock {
    last: Option<(u64, Instant)>,
}

impl Clock {
    fn set(&mut self, time_us: u64) {
        self.last = Some((time_us, Instant::now()));
    }

    /// Now, or when `told` was true before any picture was asked for.
    fn now(&self, told: Option<&Told>) -> u64 {
        match self.last {
            Some((time, at)) => time + u64::try_from(at.elapsed().as_micros()).unwrap_or(0),
            None => told.map_or(0, |told| told.playing.at_us),
        }
    }
}
