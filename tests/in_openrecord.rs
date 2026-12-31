//! The plugin in OpenRecord's own plugin host: packaged, signed, installed
//! and run as a user would have it, told what plays, and asked for its
//! pictures.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use openrecord_application::ports::media_sessions::{
    MediaSessionError, MediaSessions, MediaWatch, NowPlaying, Tell,
};
use openrecord_application::ports::plugin_host::PluginHostPort;
use openrecord_application::ports::plugin_pictures::{PluginPicture, PluginPictures, PluginView};
use openrecord_domain::plugin::PluginId;
use openrecord_media_core::VideoFrame;
use openrecord_plugins::host::{HostConfig, PackageHost};
use openrecord_plugins::manifest::Target;
use openrecord_plugins::pack::pack;
use openrecord_plugins::runtime::{PluginRuntime, Sources};
use openrecord_plugins::signature::SigningKey;
use openrecord_plugins::trust::{Publisher, TrustStore};

const PATIENCE: Duration = Duration::from_secs(60);

/// A computer that plays what the test says.
#[derive(Default)]
struct Computer(Mutex<Option<Tell>>);

impl std::fmt::Debug for Computer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Computer")
    }
}

impl MediaSessions for Computer {
    fn watch(&self, tell: Tell) -> Result<MediaWatch, MediaSessionError> {
        *self.0.lock().unwrap() = Some(tell);
        Ok(MediaWatch::new(()))
    }
}

impl Computer {
    fn play(&self, playing: Option<NowPlaying>) {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(tell) = &*self.0.lock().unwrap() {
                return tell(playing);
            }
            assert!(Instant::now() < deadline, "nobody asks what plays");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn song(title: &str, color: [u8; 3]) -> NowPlaying {
    let mut pixels = tiny_skia::Pixmap::new(200, 200).unwrap();
    let [r, g, b] = color;
    pixels.fill(tiny_skia::Color::from_rgba8(r, g, b, 255));
    NowPlaying {
        player: "Player".into(),
        title: title.into(),
        artist: "Somebody".into(),
        album: String::new(),
        playing: true,
        position: Duration::from_secs(20),
        length: Duration::from_secs(200),
        at: Instant::now(),
        art: Some(pixels.encode_png().unwrap().into()),
    }
}

struct Installed {
    root: PathBuf,
    runtime: PluginRuntime,
    id: PluginId,
    start: Instant,
}

impl Installed {
    fn new(computer: Arc<Computer>) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("in-openrecord");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let key = SigningKey::from_seed(&[7; 32]);
        let program = PathBuf::from(env!("CARGO_BIN_EXE_now-playing"));
        let programs = [(Target::current().unwrap(), program)];
        let description = Path::new(env!("CARGO_MANIFEST_DIR")).join("plugin.json");
        let package = pack(&description, &programs, &root.join("package"), &key).unwrap();
        let publisher = Publisher {
            name: "The test".into(),
            key: key.public_key(),
            id_prefix: None,
        };
        let trust = TrustStore::new(None, vec![publisher]).unwrap();
        let host = PackageHost::open(HostConfig::new(root.join("data"), trust)).unwrap();
        let review = host.review(&package).unwrap();
        let id = review.manifest.id.clone();
        let asked = review.manifest.capabilities.clone();
        host.install(review, &asked).unwrap();
        let sources = Sources {
            sessions: computer,
            ..Sources::default()
        };
        Self {
            root,
            runtime: PluginRuntime::new(Arc::new(host), Arc::default()).with_sources(sources),
            id,
            start: Instant::now(),
        }
    }

    /// Ask as a scene does, at each frame, until `done` with the picture.
    fn look(&self, settings: &[(&str, &str)], mut done: impl FnMut(&[u8], u32, u32) -> bool) {
        let settings = settings.iter();
        let view = PluginView {
            plugin: self.id.clone(),
            settings: settings
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
            place: None,
        };
        let deadline = Instant::now() + PATIENCE;
        loop {
            self.runtime.want(&view, self.start.elapsed());
            if let PluginPicture::Frame(VideoFrame::Cpu {
                data,
                width,
                height,
                ..
            }) = self.runtime.shown(&view).1
            {
                if done(&data, width, height) {
                    return;
                }
            }
            assert!(Instant::now() < deadline, "the picture never came");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Whether the cover of `color` is there, opaque.
fn has(picture: &[u8], [r, g, b]: [u8; 3]) -> bool {
    let pixels = picture.as_chunks::<4>().0.iter();
    pixels.filter(|&&pixel| pixel == [r, g, b, 255]).count() > 2000
}

#[test]
fn a_source_shows_what_the_computer_plays() {
    let computer = Arc::new(Computer::default());
    let plugin = Installed::new(Arc::clone(&computer));
    plugin.runtime.set_enabled(&plugin.id, true).unwrap();
    let deadline = Instant::now() + PATIENCE;
    while plugin.runtime.settings(&plugin.id).is_empty() {
        assert!(Instant::now() < deadline, "no setting was offered");
        std::thread::sleep(Duration::from_millis(10));
    }
    let (red, green) = ([200, 30, 40], [30, 160, 70]);
    computer.play(Some(song("One", red)));
    plugin.look(&[], |picture, width, height| {
        (width, height) == (660, 180) && has(picture, red)
    });
    computer.play(Some(song("Two", green)));
    plugin.look(&[], |picture, _, _| has(picture, green));
    // Another source, wide.
    plugin.look(&[("template", "bar")], |picture, width, height| {
        (width, height) == (1280, 96) && has(picture, green)
    });
    // It stops: the source goes away after its five seconds.
    computer.play(None);
    plugin.look(&[], |picture, _, _| {
        picture.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0)
    });
    plugin.runtime.shut_down();
    let _ = std::fs::remove_dir_all(&plugin.root);
}
