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
- **YouTube Music:** search, playlists and likes inside Lume. Read the warning below.
- **Mini player, sleep timer and custom shortcuts.**

The songs, artists and covers in the screenshots are made up.

## Install

Download the `.zip` from [Releases](https://github.com/Ryanm07/Lume/releases), extract it and open `Lume.exe`. There is no installer. The program is not signed, so Windows may show a warning the first time. You can also build it yourself with [Rust](https://rustup.rs) and the Microsoft C++ tools:

```powershell
cargo run --release
```

## Privacy

Lume has no server, no account of its own and no usage tracking. Your music files are never uploaded. Everything that uses the internet is off until you turn it on, and **Settings > About** lists what each feature sends.

## About YouTube Music

Lume is **not a Google or YouTube product** and is not approved by them.

- This part plays through YouTube's player off screen and uses internal addresses that Google does not document. **YouTube's rules for apps do not allow this.** It may stop working at any time and puts the account you use at risk.
- If you have a channel or an important account, use it signed out or with another account.
- You sign in on Google's own page. Lume never sees or stores your password.
- Ads are not blocked or skipped.
- You can leave this part off. Everything else works without it.

## License

Copyright (C) 2026 Ryanm07. Free software under the [GNU GPL, version 3](LICENSE), with no warranty. Third-party code is listed in [TERCEIROS.txt](TERCEIROS.txt).
