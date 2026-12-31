//! What a source shows as time goes by, without OpenRecord.

use std::rc::Rc;

use now_playing::cover::Cover;
use now_playing::pixels::Rect;
use now_playing::settings::Settings;
use now_playing::text::Writer;
use now_playing::view::{Told, View};
use openrecord_plugin_kit::protocol::Playing;

const SECOND: u64 = 1_000_000;
/// A picture, 60 times a second.
const FRAME: u64 = SECOND / 60;

fn settings(values: &[(&str, &str)]) -> Settings {
    let own = |&(key, value): &(&str, &str)| (key.to_owned(), value.to_owned());
    Settings::read(&values.iter().map(own).collect())
}

fn track(title: &str) -> Told {
    Told {
        playing: Playing {
            player: "Player".to_owned(),
            title: title.to_owned(),
            artist: "Somebody".to_owned(),
            album: "Something".to_owned(),
            playing: true,
            position_ms: 10_000,
            duration_ms: 200_000,
            at_us: SECOND,
        },
        cover: None,
    }
}

fn paused(told: &Told, at_us: u64) -> Told {
    let mut told = told.clone();
    told.playing.position_ms += (at_us - told.playing.at_us) / 1000;
    (told.playing.at_us, told.playing.playing) = (at_us, false);
    told
}

fn plain(color: [u8; 3]) -> Rc<Cover> {
    let mut pixels = tiny_skia::Pixmap::new(300, 300).unwrap();
    let [r, g, b] = color;
    pixels.fill(tiny_skia::Color::from_rgba8(r, g, b, 255));
    Rc::new(Cover::read(&pixels.encode_png().unwrap()).unwrap())
}

/// A source asked for its pictures as a scene does.
struct Scene {
    view: View,
    writer: Writer,
    now: u64,
}

impl Scene {
    fn new(values: &[(&str, &str)]) -> Self {
        Self {
            view: View::new(settings(values)),
            writer: Writer::new(),
            now: SECOND,
        }
    }

    fn tell(&mut self, told: Option<&Told>) {
        self.view.tell(told, self.now);
    }

    /// The parts of each picture that changed over `time`.
    fn play(&mut self, time: u64) -> Vec<Vec<Rect>> {
        let end = self.now + time;
        let mut changed = Vec::new();
        while self.now < end {
            changed.push(self.view.draw(self.now, &mut self.writer));
            self.now += FRAME;
        }
        changed.retain(|parts| !parts.is_empty());
        changed
    }

    fn all(&self) -> i32 {
        (self.view.size.0 * self.view.size.1) as i32
    }

    fn is_empty(&self) -> bool {
        self.view
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[3] == 0)
    }
}

/// The most pixels drawn for one picture.
fn largest(changed: &[Vec<Rect>]) -> i32 {
    let drawn = |parts: &Vec<Rect>| parts.iter().map(|part| part.w * part.h).sum();
    changed.iter().map(drawn).max().unwrap_or(0)
}

#[test]
fn when_only_the_progress_moves_a_small_part_is_drawn_a_few_times_a_second() {
    for template in ["card", "bar", "cover", "text", "vinyl"] {
        let mut scene = Scene::new(&[("template", template)]);
        scene.tell(Some(&track("Short")));
        assert!(!scene.play(2 * SECOND).is_empty());
        let changed = scene.play(10 * SECOND);
        assert!(
            (10..=41).contains(&changed.len()),
            "{template}: {}",
            changed.len()
        );
        let part = largest(&changed) * 100 / scene.all();
        assert!(part <= 15, "{template}: {part}% of the picture");
    }
}

#[test]
fn nothing_is_drawn_when_nothing_changes() {
    let mut scene = Scene::new(&[("hide", "never")]);
    let told = track("Short");
    scene.tell(Some(&told));
    scene.play(2 * SECOND);
    scene.tell(Some(&paused(&told, scene.now)));
    scene.play(SECOND);
    assert!(scene.play(30 * SECOND).is_empty());
    // Told the same again: still nothing.
    scene.tell(Some(&paused(&told, scene.now)));
    scene.play(FRAME);
    assert!(scene.play(5 * SECOND).is_empty() && !scene.is_empty());
    // No bar and no times: a track that plays changes nothing either.
    let mut scene = Scene::new(&[("progress", "none")]);
    scene.tell(Some(&told));
    scene.play(2 * SECOND);
    assert!(scene.play(10 * SECOND).is_empty());
}

#[test]
fn a_track_of_unknown_length_has_no_bar_and_is_not_drawn_for_it() {
    let mut told = track("On air");
    told.playing.duration_ms = 0;
    let mut scene = Scene::new(&[("progress", "bar")]);
    scene.tell(Some(&told));
    scene.play(2 * SECOND);
    assert!(scene.play(10 * SECOND).is_empty());
}

#[test]
fn what_is_drawn_in_parts_is_what_is_drawn_whole() {
    let long = "A long title that does not fit in the card and has to scroll";
    for template in ["card", "bar", "cover", "text", "vinyl", "vinyl-turns"] {
        let mut told = track(long);
        told.cover = Some(plain([200, 60, 40]));
        let mut parts = Scene::new(&[("template", template)]);
        let mut whole = Scene::new(&[("template", template)]);
        parts.tell(Some(&told));
        whole.tell(Some(&told));
        parts.play(9 * SECOND);
        for at in [0, 1, 2] {
            whole.view.draw((at + 1) * SECOND, &mut whole.writer);
        }
        // Paused and hidden a little, then back: all is drawn again.
        whole.view.draw(parts.now - FRAME, &mut whole.writer);
        let now = parts.now - FRAME;
        let mut again = Scene::new(&[("template", template), ("change", "cut")]);
        again.tell(Some(&told));
        again.view.draw(SECOND, &mut again.writer);
        again.view.draw(now, &mut again.writer);
        assert!(
            parts.view.rgba == again.view.rgba,
            "{template}, against one drawn at once"
        );
        assert!(
            parts.view.rgba == whole.view.rgba,
            "{template}, against few parts"
        );
    }
}

#[test]
fn a_long_title_scrolls_or_is_cut() {
    let long = track("A long title that does not fit in the card and has to scroll");
    let mut scene = Scene::new(&[]);
    scene.tell(Some(&long));
    // It rests first.
    scene.play(SECOND);
    assert!(scene.play(SECOND).len() <= 6);
    scene.play(SECOND);
    let changed = scene.play(2 * SECOND);
    assert!((40..=70).contains(&changed.len()), "{}", changed.len());
    assert!(largest(&changed) * 3 < scene.all());
    let mut cut = Scene::new(&[("long", "cut")]);
    cut.tell(Some(&long));
    cut.play(3 * SECOND);
    assert!(cut.play(2 * SECOND).len() <= 9);
}

#[test]
fn a_paused_track_goes_away_after_its_time_and_comes_back() {
    let mut scene = Scene::new(&[("hide-after", "3")]);
    let told = track("Short");
    scene.tell(Some(&told));
    scene.play(2 * SECOND);
    scene.tell(Some(&paused(&told, scene.now)));
    scene.play(29 * SECOND / 10);
    assert!(!scene.is_empty(), "too early");
    let size = scene.view.size;
    // It fades, over several pictures.
    assert!(scene.play(SECOND).len() > 15);
    assert!(scene.is_empty() && scene.view.size == size);
    assert!(scene.play(60 * SECOND).is_empty());
    let mut back = told.clone();
    back.playing.at_us = scene.now;
    scene.tell(Some(&back));
    assert!(scene.play(SECOND).len() > 15 && !scene.is_empty());
}

#[test]
fn hiding_follows_the_setting() {
    let shown_after = |hide: &str, stops: bool| {
        let mut scene = Scene::new(&[("hide", hide), ("hide-after", "0")]);
        let told = track("Short");
        scene.tell(Some(&told));
        scene.play(2 * SECOND);
        scene.tell(Some(&paused(&told, scene.now)));
        if stops {
            scene.play(SECOND / 5);
            scene.tell(None);
        }
        scene.play(3 * SECOND);
        !scene.is_empty()
    };
    assert!(!shown_after("paused", false) && !shown_after("paused", true));
    assert!(shown_after("stopped", false) && !shown_after("stopped", true));
    assert!(shown_after("never", false) && shown_after("never", true));
}

#[test]
fn before_any_music_one_empty_picture_is_given() {
    let mut scene = Scene::new(&[]);
    assert_eq!(scene.play(5 * SECOND).len(), 1);
    assert!(scene.is_empty() && scene.view.size == (660, 180));
}

#[test]
fn a_player_left_out_is_as_if_nothing_played() {
    let mut scene = Scene::new(&[("players", "-play"), ("hide-after", "0")]);
    scene.tell(Some(&track("Short")));
    scene.play(2 * SECOND);
    assert!(scene.is_empty());
    let mut other = track("Short");
    other.playing.player = "Another".to_owned();
    scene.tell(Some(&other));
    scene.play(2 * SECOND);
    assert!(!scene.is_empty());
    scene.tell(Some(&track("Of the one left out")));
    scene.play(2 * SECOND);
    assert!(scene.is_empty());
}

#[test]
fn the_next_track_slides_in_and_a_late_cover_fades_in() {
    for (change, animated) in [("slide", true), ("fade", true), ("cut", false)] {
        let mut scene = Scene::new(&[("change", change), ("progress", "none")]);
        scene.tell(Some(&track("One")));
        scene.play(2 * SECOND);
        scene.tell(Some(&track("Two")));
        assert_eq!(scene.play(2 * SECOND).len() > 20, animated, "{change}");
        assert!(scene.play(2 * SECOND).is_empty());
        let mut late = track("Two");
        late.cover = Some(plain([20, 200, 90]));
        scene.tell(Some(&late));
        assert!(scene.play(2 * SECOND).len() > 20);
        // The middle of the cover of the card.
        let at = (90 * scene.view.size.0 as usize + 90) * 4;
        assert_eq!(scene.view.rgba[at..at + 4], [20, 200, 90, 255]);
    }
}

#[test]
fn the_position_is_counted_on_and_does_not_go_past_the_end() {
    // Two seconds before the end: the bar stops, and nothing more is drawn.
    let mut told = track("Short");
    told.playing.position_ms = 198_000;
    let mut scene = Scene::new(&[]);
    scene.tell(Some(&told));
    scene.play(3 * SECOND);
    assert!(scene.play(10 * SECOND).is_empty());
}

#[test]
fn a_track_with_only_a_player_or_nothing_is_shown_without_harm() {
    for template in ["card", "bar", "cover", "text", "vinyl"] {
        for player in ["Player", ""] {
            let mut told = track("");
            told.playing.player = player.to_owned();
            told.playing.artist.clear();
            told.playing.album.clear();
            told.playing.duration_ms = 0;
            let mut scene = Scene::new(&[("template", template)]);
            scene.tell(Some(&told));
            scene.play(SECOND);
            assert!(!scene.is_empty(), "{template} {player}");
        }
    }
}

#[test]
fn the_largest_settings_fit_what_openrecord_takes() {
    for template in ["card", "bar", "cover", "text", "vinyl"] {
        for size in ["60", "200"] {
            for width in ["50", "200"] {
                let values = [("template", template), ("size", size), ("width", width)];
                let mut scene = Scene::new(&values);
                scene.tell(Some(&track("Short")));
                scene.play(SECOND);
                let (width, height) = scene.view.size;
                assert!(
                    width <= 3840 && height <= 2160,
                    "{values:?}: {width} x {height}"
                );
                assert_eq!(scene.view.rgba.len(), (width * height * 4) as usize);
            }
        }
    }
}
