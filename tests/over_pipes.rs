//! The program itself, started as OpenRecord starts it, with a host made
//! here at the other end of its pipes.

use std::collections::BTreeMap;
use std::io::{BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use openrecord_plugin_kit::protocol::settings::may_be_offered;
use openrecord_plugin_kit::protocol::{
    read_frame, write_frame, write_frame_with, Call, HostMessage, Outcome, Playing, PluginMessage,
    PROTOCOL_VERSION,
};

struct Host {
    child: Child,
    to: ChildStdin,
    from: BufReader<ChildStdout>,
    seq: u64,
}

impl Host {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_now-playing"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let to = child.stdin.take().unwrap();
        let from = BufReader::new(child.stdout.take().unwrap());
        let mut host = Self {
            child,
            to,
            from,
            seq: 0,
        };
        host.send(&HostMessage::Hello {
            protocol: PROTOCOL_VERSION,
            host_api: "0.1.4".into(),
            plugin_id: "studio.openrecord.now-playing".into(),
            granted: vec!["video-source".into(), "media-session".into()],
        });
        let manifest: serde_json::Value =
            serde_json::from_str(include_str!("../plugin.json")).unwrap();
        let welcome = PluginMessage::Welcome {
            protocol: PROTOCOL_VERSION,
            plugin_id: manifest["id"].as_str().unwrap().into(),
            plugin_version: manifest["plugin_version"].as_str().unwrap().into(),
        };
        assert_eq!(host.receive(), welcome);
        let PluginMessage::Request {
            id,
            call: Call::OfferSettings { settings },
        } = host.receive()
        else {
            panic!("the settings come first");
        };
        assert!(may_be_offered(&settings));
        host.send(&HostMessage::Reply {
            id,
            outcome: Outcome::Done,
        });
        host
    }

    fn send(&mut self, message: &HostMessage) {
        write_frame(&mut self.to, message).unwrap();
    }

    fn receive(&mut self) -> PluginMessage {
        read_frame(&mut self.from).unwrap().expect("a message")
    }

    fn play(&mut self, title: &str, at_us: u64, art: &[u8]) {
        let playing = Playing {
            player: "Player".into(),
            title: title.into(),
            artist: "Somebody".into(),
            album: String::new(),
            playing: true,
            position_ms: 0,
            duration_ms: 100_000,
            at_us,
        };
        let message = HostMessage::NowPlaying {
            playing: Some(playing),
            art_bytes: art.len() as u32,
        };
        write_frame_with(&mut self.to, &message, art).unwrap();
    }

    /// The picture `picture` at `time_us`, or nothing when it did not change.
    fn draw(&mut self, picture: Option<u32>, time_us: u64) -> Option<(u32, u32, Vec<u8>)> {
        self.seq += 1;
        let seq = self.seq;
        self.send(&HostMessage::DrawFrame {
            seq,
            time_us,
            picture,
        });
        match self.receive() {
            PluginMessage::NoFrame { seq: answered } => {
                assert_eq!(answered, seq);
                None
            }
            PluginMessage::VideoFrame {
                seq: answered,
                width,
                height,
                bytes,
            } => {
                assert_eq!((answered, bytes), (seq, width * height * 4));
                let mut rgba = vec![0; bytes as usize];
                self.from.read_exact(&mut rgba).unwrap();
                Some((width, height, rgba))
            }
            other => panic!("{other:?}"),
        }
    }

    /// The last picture of those asked for from `start_us`, over two seconds.
    fn settle(&mut self, picture: Option<u32>, start_us: u64) -> (u32, u32, Vec<u8>) {
        let pictures = (0..60).filter_map(|n| self.draw(picture, start_us + n * 33_333));
        pictures.last().expect("a picture")
    }
}

/// A square of one color, as PNG.
fn art(color: [u8; 3]) -> Vec<u8> {
    let mut pixels = tiny_skia::Pixmap::new(200, 200).unwrap();
    let [r, g, b] = color;
    pixels.fill(tiny_skia::Color::from_rgba8(r, g, b, 255));
    pixels.encode_png().unwrap()
}

/// The middle of the cover of a card.
fn on_the_cover((width, _, rgba): &(u32, u32, Vec<u8>)) -> [u8; 4] {
    let at = (90 * *width as usize + 90) * 4;
    rgba[at..at + 4].try_into().unwrap()
}

#[test]
fn a_whole_conversation() {
    let mut host = Host::start();
    // Nothing plays: an empty picture, once.
    let (width, height, rgba) = host.draw(None, 1_000_000).unwrap();
    assert_eq!((width, height), (660, 180));
    assert!(rgba.iter().all(|&byte| byte == 0));
    assert_eq!(host.draw(None, 1_016_000), None);

    host.play("One", 1_020_000, &art([200, 30, 40]));
    let shown = host.settle(None, 1_050_000);
    assert_eq!(on_the_cover(&shown), [200, 30, 40, 255]);
    // The same track goes on, its cover is not sent again.
    host.play("One", 3_100_000, &[]);
    let shown = host.settle(None, 3_100_000);
    assert_eq!(on_the_cover(&shown), [200, 30, 40, 255]);
    // It stops and comes back: OpenRecord does not send the cover again.
    host.send(&HostMessage::NowPlaying {
        playing: None,
        art_bytes: 0,
    });
    host.play("One", 5_000_000, &[]);
    let shown = host.settle(None, 5_000_000);
    assert_eq!(on_the_cover(&shown), [200, 30, 40, 255]);
    // Another without a cover does not keep the one before.
    host.play("Two", 7_500_000, &[]);
    let shown = host.settle(None, 7_500_000);
    assert_ne!(on_the_cover(&shown), [200, 30, 40, 255]);
    // A script Inter does not have: OpenRecord is answered while the fonts are
    // looked for, then the title comes.
    host.play("見本の朝", 9_600_000, &art([20, 90, 200]));
    let start = std::time::Instant::now();
    let mut now = 9_600_000;
    loop {
        let asked = std::time::Instant::now();
        let shown = host.draw(None, now);
        assert!(
            asked.elapsed().as_millis() < 1000,
            "too long without an answer"
        );
        if shown.is_some_and(|shown| on_the_cover(&shown) == [20, 90, 200, 255]) {
            break;
        }
        assert!(start.elapsed().as_secs() < 60, "the title never came");
        now += 5_000;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    // Damaged: as if there were none.
    host.play("Three", 90_000_000, b"\x89PNG and nothing more");
    host.settle(None, 90_000_000);

    // Another source, with its own settings, drawn from what plays already.
    let settings = BTreeMap::from([("template".to_owned(), "bar".to_owned())]);
    host.send(&HostMessage::PictureSettings {
        picture: 4,
        settings,
    });
    let (width, height, _) = host.settle(Some(4), 95_000_000);
    assert_eq!((width, height), (1280, 96));
    host.send(&HostMessage::EndPicture { picture: 4 });

    host.send(&HostMessage::Ping { seq: 9 });
    assert_eq!(host.receive(), PluginMessage::Pong { seq: 9 });
    host.send(&HostMessage::Shutdown {});
    assert_eq!(host.receive(), PluginMessage::Goodbye {});
    assert!(host.child.wait().unwrap().success());
    let mut said = String::new();
    host.child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    assert_eq!(said, "", "nothing is written");
}

#[test]
fn the_program_ends_when_the_host_is_gone() {
    let mut host = Host::start();
    host.to.flush().unwrap();
    let Host {
        mut child,
        to,
        from,
        ..
    } = host;
    drop((to, from));
    assert!(child.wait().unwrap().success());
}
