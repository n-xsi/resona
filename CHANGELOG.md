# Changelog

## Unreleased

- Resona now updates itself from GitHub Releases: it checks at start and every few hours,
  verifies the download's SHA-256 and installs it in the background, ready on the next restart.
  Choose between installing automatically, being asked first, or checking by hand in
  Settings → Updates. Updating from 0.1.0 needs one manual download, since 0.1.0 can't update itself.
- Fixed the home banner's text, buttons and cover overlapping in narrow windows and with long
  titles; the banner now grows to fit and drops the cover when there isn't room.
- Fixed the album name in the player card running into the progress bar in short windows.

## 0.1.0

First public release.

- Browse your Spotify library, home, search, playlists, albums and artists.
- Playback through Spotify Soloist, downloaded and kept up to date automatically.
- Synced lyrics from LRCLIB, with a full-screen player and right-to-left text support.
- Local file playback (MP3, FLAC, M4A/AAC, OGG, WAV) in the same queue as Spotify tracks.
- Sidebar with filters, sorting, pins and a collapsible rail.
- Queue with play next, shuffle and repeat.
