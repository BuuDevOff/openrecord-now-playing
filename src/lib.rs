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
use std::time::Instant;

use openrecord_plugin_kit::protocol::Playing;
use openrecord_plugin_kit::sdk::{Event, PluginSession, SdkError};

use crate::cover::Cover;
use crate::settings::Settings;
use crate::text::Writer;
use crate::view::{Told, View};

/// The same as in `plugin.json`: OpenRecord checks.
pub const PLUGIN_ID: &str = "studio.openrecord.now-playing";
pub const PLUGIN_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Speak with OpenRecord until it says to stop.
pub fn run<R: Read, W: Write>(input: R, output: W) -> Result<(), SdkError> {
    let mut session = PluginSession::connect(input, output, PLUGIN_ID, PLUGIN_VERSION)?;
    session.offer_settings(settings::offered())?;
    let mut writer = Writer::new();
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
                let first = || new_view(Settings::default(), told.as_ref(), &clock);
                let view = views.entry(asked.picture).or_insert_with(first);
                if view.draw(asked.time_us, &mut writer).is_empty() {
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
