//! Writes the pictures of the listing: `cargo run --example pictures`. They
//! come from the same code as the plugin, over a plain background in place of
//! a scene. The tracks, the artists and the covers are made up. With `all`,
//! writes a picture of each template and setting in `target/looks` as well.

mod art;

use std::rc::Rc;

use now_playing::cover::Cover;
use now_playing::settings::Settings;
use now_playing::text::Writer;
use now_playing::view::{Told, View};
use openrecord_plugin_kit::protocol::Playing;
use tiny_skia::{ColorU8, FilterQuality, Pixmap, PixmapPaint, Transform};

struct Studio {
    writer: Writer,
    tracks: Vec<Told>,
}

const SEA: usize = 0;
const LEAVES: usize = 1;
const TOWN: usize = 2;
const RINGS: usize = 3;
const HILLS: usize = 4;
const LONG: usize = 5;
const JAPANESE: usize = 6;
const KOREAN: usize = 7;
const ARABIC: usize = 8;
const CYRILLIC: usize = 9;
const GREEK: usize = 10;
const BARE: usize = 11;

type Look<'a> = (usize, u64, &'a [(&'a str, &'a str)]);
type Track<'a> = (&'a str, &'a str, &'a str, u64, u64, Option<Vec<u8>>);

impl Studio {
    fn new() -> Self {
        let long = "The Very Long Title of a Song That Does Not Fit in One Line";
        let tracks: [Track; 12] = [
            (
                "Low Tide Postcard",
                "Placeholder Parade",
                "Sample Shores",
                83,
                214,
                Some(art::sea()),
            ),
            (
                "Glasshouse Lights",
                "Lorem & Ipsum",
                "Test Garden",
                151,
                247,
                Some(art::leaves()),
            ),
            (
                "Last Bus, Row Five",
                "The Demo Avenue",
                "Night Fixtures",
                42,
                198,
                Some(art::town()),
            ),
            (
                "Soft Static",
                "Mock Orbit",
                "Rings for Nobody",
                127,
                183,
                Some(art::rings()),
            ),
            (
                "Grayscale Hills",
                "Unit Test Trio",
                "No Colors",
                61,
                305,
                Some(art::hills()),
            ),
            (
                long,
                "Placeholder Parade and the Orchestra of Examples",
                "Sample Shores",
                83,
                214,
                Some(art::town()),
            ),
            (
                "見本の朝、海まで",
                "サンプル楽団",
                "例のうた",
                83,
                214,
                Some(art::sea()),
            ),
            (
                "예시의 새벽",
                "견본 밴드",
                "시험 노래",
                83,
                214,
                Some(art::rings()),
            ),
            (
                "أغنية المثال الأولى",
                "فرقة النموذج",
                "ألبوم التجربة",
                83,
                214,
                Some(art::leaves()),
            ),
            (
                "Пример на рассвете",
                "Оркестр Образцов",
                "Проба",
                83,
                214,
                Some(art::town()),
            ),
            (
                "Δείγμα της αυγής",
                "Ορχήστρα Δοκιμής",
                "Πρόβα",
                83,
                214,
                Some(art::sea()),
            ),
            (
                "A Track Without a Cover",
                "Nobody Yet",
                "",
                3700,
                5025,
                None,
            ),
        ];
        let told = |(title, artist, album, at, whole, art): Track| Told {
            playing: Playing {
                player: "Player".to_owned(),
                title: title.to_owned(),
                artist: artist.to_owned(),
                album: album.to_owned(),
                playing: true,
                position_ms: at * 1000,
                duration_ms: whole * 1000,
                at_us: 1_000_000,
            },
            cover: art.and_then(|art| Cover::read(&art)).map(Rc::new),
        };
        Self {
            writer: Writer::new(),
            tracks: tracks.map(told).into(),
        }
    }

    /// The source `after_ms` after `track` started to be shown.
    fn at(&mut self, track: usize, settings: &[(&str, &str)], after_ms: u64) -> Pixmap {
        let own = |&(key, value): &(&str, &str)| (key.to_owned(), value.to_owned());
        let mut view = View::new(Settings::read(&settings.iter().map(own).collect()));
        view.tell(Some(&self.tracks[track]), 1_000_000);
        for at in [0, 500, 1000, after_ms] {
            view.draw(1_000_000 + at * 1000, &mut self.writer);
        }
        pixmap(&view)
    }

    fn of(&mut self, track: usize, settings: &[(&str, &str)]) -> Pixmap {
        self.at(track, settings, 1000)
    }
}

fn pixmap(view: &View) -> Pixmap {
    let mut pixels = Pixmap::new(view.size.0, view.size.1).expect("a size");
    let straight = view.rgba.as_chunks::<4>().0;
    for (pixel, &[r, g, b, a]) in pixels.pixels_mut().iter_mut().zip(straight) {
        *pixel = ColorU8::from_rgba(r, g, b, a).premultiply();
    }
    pixels
}

/// Put `picture` on `page`, `scale` of its size, its corner at (`x`, `y`).
fn put(page: &mut Pixmap, picture: &Pixmap, scale: f32, x: f32, y: f32) {
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    let place = Transform::from_translate(x, y).pre_scale(scale, scale);
    page.draw_pixmap(0, 0, picture.as_ref(), &paint, place, None);
}

fn save(page: &Pixmap, name: &str) {
    page.save_png(format!("listing/{name}.png"))
        .expect("a file");
}

fn main() {
    let mut studio = Studio::new();
    if std::env::args().any(|word| word == "all") {
        looks(&mut studio);
    }
    banner(&mut studio);
    templates(&mut studio);
    colors(&mut studio);
    scripts(&mut studio);
}

fn banner(studio: &mut Studio) {
    let mut page = art::gradient(1600, 900, [18, 13, 34], [64, 34, 128], 1.0);
    put(
        &mut page,
        &studio.of(SEA, &[("template", "cover")]),
        1.0,
        90.0,
        96.0,
    );
    put(
        &mut page,
        &studio.of(LEAVES, &[("width", "135")]),
        1.0,
        607.0,
        96.0,
    );
    put(
        &mut page,
        &studio.of(RINGS, &[("template", "vinyl"), ("width", "124")]),
        1.0,
        605.0,
        304.0,
    );
    let text = studio.of(TOWN, &[("template", "text"), ("width", "125")]);
    put(&mut page, &text, 0.9, 620.0, 548.0);
    let bar = studio.of(TOWN, &[("template", "bar"), ("width", "110")]);
    put(&mut page, &bar, 1.0, 90.0, 736.0);
    save(&page, "banner");
}

fn templates(studio: &mut Studio) {
    let mut page = art::gradient(1280, 720, [22, 26, 44], [30, 70, 96], 1.0);
    put(
        &mut page,
        &studio.of(TOWN, &[("template", "cover")]),
        0.82,
        50.0,
        40.0,
    );
    put(&mut page, &studio.of(SEA, &[]), 1.0, 480.0, 40.0);
    put(
        &mut page,
        &studio.of(LEAVES, &[("template", "vinyl")]),
        1.0,
        480.0,
        242.0,
    );
    let bar = studio.of(RINGS, &[("template", "bar"), ("width", "92")]);
    put(&mut page, &bar, 1.0, 50.0, 584.0);
    save(&page, "templates");
}

fn colors(studio: &mut Studio) {
    let mut page = art::gradient(1280, 720, [54, 24, 58], [24, 28, 70], 1.0);
    let own = [
        ("colors", "own"),
        ("back", "#0f3d3eff"),
        ("text", "#fff4dcff"),
        ("accent", "#ffb347ff"),
        ("roundness", "0"),
    ];
    let looks: [(usize, &[(&str, &str)]); 6] = [
        (RINGS, &[]),
        (RINGS, &[("colors", "dark")]),
        (RINGS, &[("colors", "light")]),
        (RINGS, &own),
        (RINGS, &[("opacity", "45"), ("roundness", "60")]),
        (RINGS, &[("opacity", "0"), ("progress", "bar")]),
    ];
    for (n, (track, settings)) in looks.into_iter().enumerate() {
        let (x, y) = ((n % 2) as f32 * 600.0 + 48.0, (n / 2) as f32 * 212.0 + 60.0);
        put(&mut page, &studio.of(track, settings), 0.88, x, y);
    }
    save(&page, "colors");
}

fn scripts(studio: &mut Studio) {
    let mut page = art::gradient(1280, 720, [16, 42, 50], [44, 26, 72], 1.0);
    for (n, track) in [JAPANESE, KOREAN, ARABIC, CYRILLIC, GREEK, LONG]
        .into_iter()
        .enumerate()
    {
        let (x, y) = ((n % 2) as f32 * 600.0 + 48.0, (n / 2) as f32 * 212.0 + 60.0);
        let picture = studio.at(track, &[], if track == LONG { 4500 } else { 1000 });
        put(&mut page, &picture, 0.88, x, y);
    }
    save(&page, "languages");
}

/// Every template, with what may go wrong in it.
fn looks(studio: &mut Studio) {
    let folder = std::env::args().nth(2).expect("a folder");
    std::fs::create_dir_all(&folder).expect("a folder");
    for template in ["card", "bar", "cover", "text", "vinyl", "vinyl-turns"] {
        let mut page = art::gradient(1980, 1900, [40, 48, 60], [120, 130, 150], 1.0);
        let (mut x, mut y, mut high) = (20.0, 20.0, 0.0_f32);
        let sets: [Look; 14] = [
            (SEA, 1000, &[]),
            (LONG, 4500, &[]),
            (LONG, 1000, &[("long", "cut")]),
            (ARABIC, 1000, &[]),
            (JAPANESE, 1000, &[("colors", "light")]),
            (BARE, 1000, &[]),
            (HILLS, 1000, &[]),
            (RINGS, 1000, &[("size", "150")]),
            (LEAVES, 1000, &[("width", "50")]),
            (LEAVES, 1000, &[("progress", "bar")]),
            (LEAVES, 1000, &[("progress", "times")]),
            (LEAVES, 1000, &[("progress", "none"), ("album", "false")]),
            (KOREAN, 1000, &[("opacity", "40"), ("roundness", "60")]),
            (TOWN, 1000, &[("roundness", "0"), ("size", "60")]),
        ];
        for (track, at, settings) in sets {
            let mut settings = settings.to_vec();
            settings.push(("template", template));
            let picture = studio.at(track, &settings, at);
            let (wide, tall) = (picture.width() as f32 * 0.7, picture.height() as f32 * 0.7);
            if x + wide > 1970.0 {
                (x, y, high) = (20.0, y + high + 20.0, 0.0);
            }
            put(&mut page, &picture, 0.7, x, y);
            x += wide + 20.0;
            high = high.max(tall);
        }
        page.save_png(format!("{folder}/{template}.png"))
            .expect("a file");
    }
    // One track giving way to the next, and the pause.
    let mut page = art::gradient(1980, 700, [40, 48, 60], [120, 130, 150], 1.0);
    let mut view = View::new(Settings::default());
    view.tell(Some(&studio.tracks[SEA]), 1_000_000);
    for at in [1000, 1500, 2000] {
        view.draw(at * 1000, &mut studio.writer);
    }
    view.tell(Some(&studio.tracks[LEAVES]), 2_000_000);
    for (n, at) in (0..8).map(|n| (n, 2000 + n * 68)) {
        view.draw(at * 1000, &mut studio.writer);
        let (x, y) = ((n % 4) as f32 * 490.0 + 10.0, (n / 4) as f32 * 160.0 + 20.0);
        put(&mut page, &pixmap(&view), 0.72, x, y);
    }
    let mut paused = studio.tracks[LEAVES].clone();
    paused.playing.playing = false;
    for (n, template) in ["card", "cover", "vinyl-turns"].into_iter().enumerate() {
        let own = [("template".to_owned(), template.to_owned())].into();
        let mut view = View::new(Settings::read(&own));
        view.tell(Some(&paused), 1_000_000);
        for at in [1000, 1500, 2000] {
            view.draw(at * 1000, &mut studio.writer);
        }
        put(
            &mut page,
            &pixmap(&view),
            0.6,
            n as f32 * 500.0 + 10.0,
            340.0,
        );
    }
    page.save_png(format!("{folder}/changes.png"))
        .expect("a file");
}
