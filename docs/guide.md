# OR Now Playing: user guide

[Français](guide.fr.md)

## Show the music

1. Turn the plugin on in the Marketplace of OpenRecord, and allow what it asks.
2. In Production, choose **Add source > Plugin**, then **OR Now Playing**.
3. Play some music. The source appears.

As long as nothing plays the source is empty: you see its frame only, and can
place it.

You can add the source several times, each with its own settings.

## Settings

| Setting | What it does |
|---|---|
| Template | Compact card, wide bar, big cover, text only, vinyl, vinyl that turns |
| Colors | From the cover, dark, light, or your own background, text and progress bar |
| Background opacity | From 0 (no background) to 100 |
| Text size | The text, and what goes with it. Prefer it to stretching the source: the text stays sharp |
| Width | Of the source. On the big cover, the size of the cover |
| Round corners | 0 for square corners |
| Long titles | Scroll, or are cut with an ellipsis |
| Show the album | After the artist, or on its own line under a big cover |
| Progress | Bar and times, one of them, or none |
| When the track changes | The texts slide, fade, or nothing |
| Hide | When paused or stopped, only when stopped, or never |
| Hide after | How many seconds later |
| Players | Which players are shown, see below |

"Text only" has no background: it is over your scene with a soft shadow.

## Choose the players

Leave **Players** empty to show whatever plays. Otherwise write names separated by
commas. A part of the name is enough, in capitals or not.

- `Spotify` shows Spotify only.
- `-Chrome` shows everything but Chrome.
- `Spotify, VLC, -Chrome` shows Spotify and VLC, never Chrome.

A player left out is treated as if nothing played.

## When something is missing

- **Nothing appears.** Check that the player shows its track in the media controls
  of your system (on Windows, next to the volume). If it does not, OpenRecord does
  not know what plays.
- **No bar, or no time left.** The player does not say how long the track is. This
  is the case of live radio.
- **A violet note instead of the cover.** The player gives no cover.
- **Squares instead of letters.** No font of your system has these characters:
  install one for that language.
