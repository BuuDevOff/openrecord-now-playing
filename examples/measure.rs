//! How long the pictures take to draw: `cargo run --release --example measure`.

mod art;

use std::rc::Rc;
use std::time::Instant;

use now_playing::cover::Cover;
use now_playing::settings::Settings;
use now_playing::text::Writer;
use now_playing::view::{Told, View};
use openrecord_plugin_kit::protocol::Playing;

fn told(title: &str, cover: &Rc<Cover>) -> Told {
    Told {
        playing: Playing {
            player: "Player".to_owned(),
            title: title.to_owned(),
            artist: "Placeholder Parade".to_owned(),
            album: "Sample Shores".to_owned(),
            playing: true,
            position_ms: 0,
            duration_ms: 200_000,
            at_us: 0,
        },
        cover: Some(Rc::clone(cover)),
    }
}

fn main() {
    let start = Instant::now();
    let mut writer = Writer::new();
    println!(
        "the font of the plugin: {:.1} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    for (name, file) in [("600 x 600", art::sea()), ("night", art::town())] {
        let start = Instant::now();
        Cover::read(&file).expect("a cover");
        println!(
            "reading a cover, {name}: {:.1} ms",
            start.elapsed().as_secs_f64() * 1e3
        );
    }
    let start = Instant::now();
    writer.prepare(&["見本"]);
    println!(
        "the fonts of the system, once: {:.1} ms",
        start.elapsed().as_secs_f64() * 1e3
    );
    let cover = Rc::new(Cover::read(&art::sea()).expect("a cover"));
    println!(
        "{:<12} {:>12} {:>9} {:>22} {:>22} {:>22}",
        "",
        "size",
        "new face",
        "progress (mean, most)",
        "scroll (mean, most)",
        "change (mean, most)"
    );
    for template in ["card", "bar", "cover", "text", "vinyl", "vinyl-turns"] {
        let own = [("template".to_owned(), template.to_owned())].into();
        let mut view = View::new(Settings::read(&own));
        let mut now = 0;
        let mut play = |view: &mut View, title: &str, seconds: u64| {
            view.tell(Some(&told(title, &cover)), now);
            let mut times = Vec::new();
            for _ in 0..seconds * 60 {
                let start = Instant::now();
                if !view.draw(now, &mut writer).is_empty() {
                    times.push(start.elapsed().as_secs_f64() * 1e3);
                }
                now += 16_667;
            }
            times
        };
        play(&mut view, "Low Tide Postcard", 2);
        let progress = play(&mut view, "Low Tide Postcard", 20);
        let change = play(&mut view, "Glasshouse Lights", 1);
        let long =
            "The Very Long Title of a Song That Does Not Fit in One Line, Whatever the Template Is";
        play(&mut view, long, 4);
        let scroll = play(&mut view, long, 1);
        let mean = |times: &[f64]| {
            let most = times.iter().copied().fold(0.0, f64::max);
            format!(
                "{:.2} {:.2} ms",
                times.iter().sum::<f64>() / times.len() as f64,
                most
            )
        };
        println!(
            "{template:<12} {:>12} {:>6.1} ms {:>22} {:>22} {:>22}",
            format!("{} x {}", view.size.0, view.size.1),
            change[0],
            mean(&progress),
            mean(&scroll),
            mean(&change[1..]),
        );
    }
}
