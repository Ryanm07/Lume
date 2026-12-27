# Lume

[Português](README.md)

A music player for Windows, written in Rust. It plays the music on your PC, follows the lyrics, and changes its whole look: each theme has its own layout, lyrics, effects and transitions.

**This is a beta.** It has only been tested on Windows 11, 64-bit. If something breaks, please open an issue.

![Now playing in eight themes](arte/fotos/temas.png)

## What it does

- **Your music:** finds files in the folders you choose and sorts them by song, album and artist. Reads MP3, FLAC, WAV, M4A, AAC, OGG, AIFF and MP4.
- **Sound:** 10-band equalizer, smooth transitions, original sample rate and output selection.
- **Lyrics:** follow the song, from `.lrc` files, song tags or [LRCLIB](https://lrclib.net), if you allow it.
- **12 themes and an editor:** change colors, layout, background, effects and fonts, then save or share your own.
- **7 languages:** English, Brazilian and European Portuguese, Spanish, French, Chinese and Japanese. Translations live in `src/lang.tsv`, one line per text. They have not been reviewed by native speakers yet, so corrections are welcome.
- **Discord:** shows the current song on your profile, if you turn it on.
- **Other players:** shows and controls what plays in Spotify and other apps, through Windows.
- **YouTube Music:** search, playlists and likes inside Lume. This feature is optional and works with or without an account.
- **Mini player, sleep timer and custom shortcuts.**

The songs, artists and covers in the screenshots are made up.

## New in 1.4.0

![Galaxy](arte/fotos/galaxia.jpg)

- **Every song becomes a planet.** For music on your PC, terrain, weather and colors come from analyzing the sound. For YouTube Music, they come from the title, artist, duration and cover color. Lume does not download the audio.
- **Planets change with you.** They develop as you listen. After 7 days without a play, they slowly start to freeze.
- **Galaxy.** All your songs live on one map. Drag to pan, scroll to zoom and double-click to play. When a song ends, Lume moves on to its neighbors.
- **The light at the center.** Click it to see time listened, planets, frozen planets and your most played song, which wears a crown.
- **YouTube Music in the galaxy.** It includes songs you play, your likes, and the playlists and albums you open. This is the least tested part, so please open an issue if something is missing.

## New in 1.3.0

- **Local playlists.** In **Playlists**, create, rename or delete a list with confirmation. Add files with the button, drop them onto a list or right-click a song. Drag the handle on the left to reorder tracks. Play in order or shuffle. Removing a track keeps the file on disk.
- **M3U and M3U8.** Relative paths start at the playlist folder. Exports use UTF-8 and relative paths on the same drive. Older Windows-1252 M3U files are also supported. Missing tracks stay on the list and become available again when the drive returns.
- **Settings > Sound > Normalize volume.** On by default for local music. Lume reads ReplayGain or analyzes one track at a time at low priority. Results are saved locally and apply on the next play. Peak protection follows equalization and mixing. Turn this off for the 1.2.2 audio path.
- **Settings > About.** Automatic alerts are off by default. When on, Lume checks once every 24 hours, including beta releases. **Check now** checks right away. Lume opens the releases page on request. It never downloads or installs updates.
- **Settings > Advanced.** **Keep playing when closed** puts Lume in the notification area with playback controls, **Open** and **Exit**. Launching the app again restores the window. **Start with Windows** applies to the current user only and, with the previous option on, starts without showing the window. If you move the folder, open Lume at its new location to update the path. Both options are off by default.

## Install

Download the `.zip` from [Releases](https://github.com/Ryanm07/Lume/releases), extract it and open `Lume.exe`. There is no installer. The program is not signed, so Windows may show a warning the first time. You can also build it yourself with [Rust](https://rustup.rs) and the Microsoft C++ tools:

```powershell
cargo run --release
```

## Privacy

Lume has no server, no account of its own and no usage tracking. Your music files are never uploaded. The library, settings, covers, playlists, volume measurements, planets and listening history stay in `%LOCALAPPDATA%\Lume\player`. Automatic online checks are off by default. **Settings > About** lists what each feature sends.

| Feature | Destination | Data sent |
| --- | --- | --- |
| Synced lyrics | LRCLIB | Artist, title and duration |
| Missing covers | MusicBrainz and Cover Art Archive | Artist and album or title |
| Artist photos | YouTube Music, signed out | Artist names |
| Version checks | GitHub Releases | Request for public Lume releases without library or account data |
| Discord profile | Discord running on this PC | The current song |
| YouTube Music | Google | Searches and playback, as on the website |

Local playlists and volume analysis work offline. Start with Windows uses the `Lume.Player` value under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Turning the option off removes that value.

## About YouTube Music

Lume is an unofficial client. It isn't affiliated with Google or YouTube. Changes to the site may affect this feature. If you sign in, you do so at your own risk.

- You can use YouTube Music with or without an account.
- You sign in on Google’s own page. Lume never sees or stores your password. Your session stays on your PC, and you can clear it in **Settings > Account**.
- Lume doesn’t block or skip ads.
- This feature is optional. Everything else works without it.

## License

Copyright (C) 2026 Ryanm07. Free software under the [GNU GPL, version 3](LICENSE), with no warranty. Third-party code is listed in [TERCEIROS.txt](TERCEIROS.txt).
