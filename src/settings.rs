//! What the user can set on each source that shows the music.

use std::collections::BTreeMap;

use openrecord_plugin_kit::protocol::settings::{Choice, Label, Setting};

use crate::color;

/// How the music is laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    Card,
    Bar,
    Cover,
    Text,
    Vinyl {
        /// The label of the record turns while the music plays.
        turns: bool,
    },
}

/// Where the colors come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colors {
    Cover,
    Dark,
    Light,
    Own {
        back: [u8; 4],
        text: [u8; 4],
        accent: [u8; 4],
    },
}

/// What tells how far the music is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub bar: bool,
    pub times: bool,
}

/// When the source goes away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hide {
    Paused,
    Stopped,
    Never,
}

/// How one track gives way to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Slide,
    Fade,
    Cut,
}

/// The settings of one source.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub template: Template,
    pub colors: Colors,
    /// Of the background, from 0 to 1.
    pub opacity: f32,
    /// 1 for the size the template is drawn for.
    pub text_size: f32,
    /// 1 for the width the template is drawn for.
    pub width: f32,
    /// The radius of the corners, in pixels at a text size of 1.
    pub roundness: f32,
    /// Long texts scroll, rather than being cut.
    pub scrolls: bool,
    pub album: bool,
    pub progress: Progress,
    pub change: Change,
    pub hide: Hide,
    pub hide_after_us: u64,
    pub players: Players,
}

impl Settings {
    /// Read what OpenRecord hands over: a value for each setting offered.
    pub fn read(values: &BTreeMap<String, String>) -> Self {
        let value = |key: &str| values.get(key).map_or("", String::as_str);
        let number = |key: &str, least: f32, most: f32, first: f32| {
            let read = value(key).parse::<f32>().ok().filter(|n| n.is_finite());
            read.unwrap_or(first).clamp(least, most)
        };
        let color = |key: &str, first| color::read(value(key)).unwrap_or(first);
        Self {
            template: match value("template") {
                "bar" => Template::Bar,
                "cover" => Template::Cover,
                "text" => Template::Text,
                "vinyl" => Template::Vinyl { turns: false },
                "vinyl-turns" => Template::Vinyl { turns: true },
                _ => Template::Card,
            },
            colors: match value("colors") {
                "dark" => Colors::Dark,
                "light" => Colors::Light,
                "own" => Colors::Own {
                    back: color("back", BACK),
                    text: color("text", TEXT),
                    accent: color("accent", ACCENT),
                },
                _ => Colors::Cover,
            },
            opacity: number("opacity", 0.0, 100.0, 100.0) / 100.0,
            text_size: number("size", 60.0, 200.0, 100.0) / 100.0,
            width: number("width", 50.0, 200.0, 100.0) / 100.0,
            roundness: number("roundness", 0.0, 60.0, 22.0),
            scrolls: value("long") != "cut",
            album: value("album") != "false",
            progress: match value("progress") {
                "bar" => Progress {
                    bar: true,
                    times: false,
                },
                "times" => Progress {
                    bar: false,
                    times: true,
                },
                "none" => Progress {
                    bar: false,
                    times: false,
                },
                _ => Progress {
                    bar: true,
                    times: true,
                },
            },
            change: match value("change") {
                "fade" => Change::Fade,
                "cut" => Change::Cut,
                _ => Change::Slide,
            },
            hide: match value("hide") {
                "stopped" => Hide::Stopped,
                "never" => Hide::Never,
                _ => Hide::Paused,
            },
            hide_after_us: (number("hide-after", 0.0, 120.0, 5.0) * 1e6) as u64,
            players: Players::read(value("players")),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::read(&BTreeMap::new())
    }
}

/// The players shown: `Spotify, -Chrome` is Spotify and not Chrome.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Players {
    only: Vec<String>,
    not: Vec<String>,
}

impl Players {
    fn read(text: &str) -> Self {
        let mut players = Self::default();
        for name in text.split(',') {
            let name = name.trim().to_lowercase();
            let (list, name) = match name.strip_prefix(['-', '\u{2212}']) {
                Some(name) => (&mut players.not, name.trim()),
                None => (&mut players.only, name.as_str()),
            };
            if !name.is_empty() {
                list.push(name.to_owned());
            }
        }
        players
    }

    /// Whether what the player `name` plays is shown: a part of its name is
    /// enough, in capitals or not.
    pub fn take(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        let among = |list: &[String]| list.iter().any(|one| name.contains(one.as_str()));
        !among(&self.not) && (self.only.is_empty() || among(&self.only))
    }
}

const BACK: [u8; 4] = [0x14, 0x12, 0x1c, 0xff];
const TEXT: [u8; 4] = [0xff; 4];
const ACCENT: [u8; 4] = [0x8b, 0x5c, 0xf6, 0xff];

/// A text in English and in French.
fn label(english: &str, french: &str) -> Label {
    Label::from([
        ("en".to_owned(), english.to_owned()),
        ("fr".to_owned(), french.to_owned()),
    ])
}

fn choice(key: &str, named: Label, options: &[(&str, &str, &str)]) -> Setting {
    let option = |&(value, english, french): &(&str, &str, &str)| Choice {
        value: value.to_owned(),
        label: label(english, french),
    };
    Setting::Choice {
        key: key.to_owned(),
        label: named,
        options: options.iter().map(option).collect(),
        default: options[0].0.to_owned(),
    }
}

fn number(key: &str, named: Label, (min, max): (f64, f64), step: f64, default: f64) -> Setting {
    Setting::Number {
        key: key.to_owned(),
        label: named,
        min,
        max,
        step,
        default,
        only_when: None,
    }
}

/// A color of the user's own.
fn own(key: &str, named: Label, [r, g, b, a]: [u8; 4]) -> Setting {
    Setting::Color {
        key: key.to_owned(),
        label: named,
        default: format!("#{r:02x}{g:02x}{b:02x}{a:02x}"),
        only_when: Some(("colors".to_owned(), "own".to_owned())),
    }
}

/// What the plugin offers when it starts: 16, the most there can be.
pub fn offered() -> Vec<Setting> {
    vec![
        choice(
            "template",
            label("Template", "Modèle"),
            &[
                ("card", "Compact card", "Carte compacte"),
                ("bar", "Wide bar", "Bandeau large"),
                ("cover", "Big cover", "Grande pochette"),
                ("text", "Text only", "Texte seul"),
                ("vinyl", "Vinyl", "Vinyle"),
                ("vinyl-turns", "Vinyl that turns", "Vinyle qui tourne"),
            ],
        ),
        choice(
            "colors",
            label("Colors", "Couleurs"),
            &[
                ("cover", "From the cover", "De la pochette"),
                ("dark", "Dark", "Sombres"),
                ("light", "Light", "Claires"),
                ("own", "My own", "Les miennes"),
            ],
        ),
        own("back", label("Background", "Fond"), BACK),
        own("text", label("Text", "Texte"), TEXT),
        own(
            "accent",
            label("Progress bar", "Barre de progression"),
            ACCENT,
        ),
        number(
            "opacity",
            label("Background opacity (%)", "Opacité du fond (%)"),
            (0.0, 100.0),
            5.0,
            100.0,
        ),
        number(
            "size",
            label("Text size (%)", "Taille du texte (%)"),
            (60.0, 200.0),
            5.0,
            100.0,
        ),
        number(
            "width",
            label("Width (%)", "Largeur (%)"),
            (50.0, 200.0),
            5.0,
            100.0,
        ),
        number(
            "roundness",
            label("Round corners", "Coins arrondis"),
            (0.0, 60.0),
            1.0,
            22.0,
        ),
        choice(
            "long",
            label("Long titles", "Titres longs"),
            &[
                ("scroll", "Scroll", "Défilent"),
                ("cut", "Are cut", "Sont coupés"),
            ],
        ),
        Setting::Toggle {
            key: "album".to_owned(),
            label: label("Show the album", "Afficher l'album"),
            default: true,
        },
        choice(
            "progress",
            label("Progress", "Progression"),
            &[
                ("all", "Bar and times", "Barre et temps"),
                ("bar", "Bar", "Barre"),
                ("times", "Times", "Temps"),
                ("none", "None", "Aucune"),
            ],
        ),
        choice(
            "change",
            label("When the track changes", "Au changement de morceau"),
            &[
                ("slide", "Slide", "Glissement"),
                ("fade", "Fade", "Fondu"),
                ("cut", "Nothing", "Rien"),
            ],
        ),
        choice(
            "hide",
            label("Hide", "Masquer"),
            &[
                ("paused", "When paused or stopped", "En pause ou à l'arrêt"),
                ("stopped", "When stopped", "À l'arrêt"),
                ("never", "Never", "Jamais"),
            ],
        ),
        number(
            "hide-after",
            label("Hide after (seconds)", "Masquer après (secondes)"),
            (0.0, 120.0),
            1.0,
            5.0,
        ),
        Setting::Text {
            key: "players".to_owned(),
            label: label(
                "Players, such as: Spotify, -Chrome",
                "Lecteurs, par exemple : Spotify, -Chrome",
            ),
            default: String::new(),
            max_chars: 200,
            only_when: None,
        },
    ]
}

#[cfg(test)]
mod tests {
    use openrecord_plugin_kit::protocol::settings::may_be_offered;

    use super::*;

    #[test]
    fn openrecord_accepts_what_is_offered_and_its_first_values_are_the_default() {
        let offered = offered();
        assert!(may_be_offered(&offered));
        let first = offered.iter().map(|one| match one {
            Setting::Choice { key, default, .. }
            | Setting::Color { key, default, .. }
            | Setting::Text { key, default, .. } => (key.clone(), default.clone()),
            Setting::Toggle { key, default, .. } => (key.clone(), default.to_string()),
            Setting::Number { key, default, .. } => (key.clone(), default.to_string()),
            _ => panic!("another kind"),
        });
        assert_eq!(Settings::read(&first.collect()), Settings::default());
    }

    #[test]
    fn a_value_out_of_bounds_is_brought_back() {
        let values = [
            ("size", "9000"),
            ("width", "NaN"),
            ("opacity", "-3"),
            ("hide-after", "1e30"),
        ];
        let values = values.map(|(k, v)| (k.to_owned(), v.to_owned())).into();
        let read = Settings::read(&values);
        assert_eq!((read.text_size, read.width, read.opacity), (2.0, 1.0, 0.0));
        assert_eq!(read.hide_after_us, 120_000_000);
    }

    #[test]
    fn players_are_chosen_or_left_out_by_name() {
        let take = |text: &str, name: &str| Players::read(text).take(name);
        assert!(take("", "Spotify") && take(" , ", "") && take("", ""));
        assert!(take("spot", "Spotify") && !take("spot", "Chrome"));
        assert!(take("-chrome", "Spotify") && !take("- Chrome", "Google Chrome"));
        assert!(!take("Google, -chrome", "Google Chrome"));
        assert!(take("vlc, Spotify", "VLC media player"));
        assert!(
            !take("Spotify", ""),
            "an unknown player is not the one chosen"
        );
    }
}
