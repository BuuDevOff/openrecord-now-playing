# OR Now Playing

An [OpenRecord](https://openrecord.studio) plugin that shows the music your
computer plays, as a source of your scene: title, artist, album, cover, and how
far it is.

![The templates of the plugin, with made-up tracks](listing/banner.png)

- Six templates: compact card, wide bar, big cover, text only, vinyl, vinyl that
  turns.
- Colors taken from the cover, dark, light, or yours.
- Text size, width, round corners, background opacity.
- Long titles scroll gently, or are cut.
- Goes away when the music is paused or stopped, after the time you set.
- Shows only the players you choose, or leaves some out.

The tracks, the artists and the covers in the pictures are made up.

User guide: [English](docs/guide.md), [français](docs/guide.fr.md).

## Install

Needs an OpenRecord version after 1.0.0-beta.1 (host API 0.1.4).

```sh
or plugin add https://github.com/BuuDevOff/openrecord-now-playing
```

The plugin is then in the Marketplace of OpenRecord. Install it, turn it on,
then in Production choose **Add source > Plugin** and pick it in the menu of the
source. The same menu holds the settings.

## What it is allowed to do

| Permission | Why |
|---|---|
| `video-source` | to be a source of a scene |
| `media-session` | to be told by OpenRecord what the computer plays |

The plugin does not go on the network, reads no music and writes nothing: no
file, no log. It gets the texts, the position and the picture of the album from
OpenRecord, and keeps the last track in memory only.

## How it draws

It is asked for a picture at each frame of the scene, and answers that nothing
changed whenever that is true.

- While only the progress moves, it draws at most 4 times a second, and only the
  bar and the times.
- A title that scrolls and the label of a record that turns are drawn at most 30
  times a second, and only them.
- Once hidden, it keeps no picture and draws nothing.

Measured on Windows 11, one source, a release build, 60 pictures asked for a
second (`cargo run --release --example measure`):

| Template | Size | Progress | Scrolling | Track change | First picture of a track |
|---|---|---|---|---|---|
| Card | 660 x 180 | 0.05 ms | 0.07 ms | 0.5 ms | 7.5 ms |
| Bar | 1280 x 96 | 0.05 ms | 0.08 ms | 0.5 ms | 7.8 ms |
| Big cover | 440 x 611 | 0.06 ms | 0.08 ms | 1.3 ms | 18.3 ms |
| Text | 760 x 173 | 0.12 ms | 0.56 ms | 1.2 ms | 3.5 ms |
| Vinyl | 720 x 220 | 0.04 ms | 0.06 ms | 0.7 ms | 7.1 ms |
| Vinyl that turns | 720 x 220 | 0.36 ms | 0.46 ms | 1.2 ms | 9.6 ms |

The computer was building other programs meanwhile; a second run gave up to twice
these times. Each is the mean for one picture that is drawn, apart from the last column, one
picture. A card that plays for 20 seconds gave 55 pictures out of 1200 asked for
and took 0.55 % of one core, its pipe included. The program used 9.7 MiB of memory
with one track, and 13 MiB after 100 tracks and titles in Japanese, Korean, Arabic
and Hindi.

## Languages

Latin, Greek and Cyrillic are written with Inter, which comes with the plugin.
Other characters take a font of your system. Japanese, Korean, Arabic, Hebrew and
Hindi are tested on Windows. Texts from right to left are written, cut and
scrolled from the right.

## Limits

- A player that does not tell the system what it plays cannot be shown. Some
  give no album, no picture or no length: without a length there is no bar and
  no time left.
- Some players give the cover a moment after the title. A violet note is shown
  until it comes.
- A picture is sent whole to OpenRecord even when a small part of it was drawn:
  the protocol has no other way.
- Only the label of the record turns. The grooves and the light on them do not
  move.
- Covers of more than 9 million pixels, or more than 4096 on a side, are not
  read. PNG and JPEG are.
- Tried with the plugin host of OpenRecord and made-up tracks, not yet in the
  application with a real player.
- The first title in a script Inter does not have waits for the fonts of the
  system: 0.5 s at most was measured, 1.3 s while the computer was busy. They are
  looked for on the side, and the source keeps its last picture meanwhile.
- Fonts of the system were tried on Windows only.

## Build

```sh
cargo test
cargo run --release --example pictures   # draws the pictures of the listing
cargo run --release --example measure    # times the drawing
```

| File | What it does |
|---|---|
| [`src/lib.rs`](src/lib.rs) | the conversation with OpenRecord |
| [`src/settings.rs`](src/settings.rs) | what the user can set on each source |
| [`src/view.rs`](src/view.rs) | what a source shows as time goes by |
| [`src/layout.rs`](src/layout.rs) | where things go in each template |
| [`src/face.rs`](src/face.rs) | the drawing of one track |
| [`src/theme.rs`](src/theme.rs) | the colors |
| [`src/cover.rs`](src/cover.rs) | the picture of the album and its colors |
| [`src/text.rs`](src/text.rs) | the texts |
| [`tests/over_pipes.rs`](tests/over_pipes.rs) | the program, with a host made for the test |
| [`tests/in_openrecord.rs`](tests/in_openrecord.rs) | the plugin packaged, installed and run by OpenRecord's own plugin host |

## Licence

The code is under the [MIT licence](LICENSE).

The font is [Inter](https://github.com/rsms/inter), copyright The Inter Project
Authors, under the [SIL Open Font License 1.1](font/OFL.txt). It is not changed.
The font file built into the program holds its copyright and its licence, and
each release has `Inter-OFL.txt` next to the plugin.

The libraries built into the program are listed in
[THIRD-PARTY.md](THIRD-PARTY.md).
