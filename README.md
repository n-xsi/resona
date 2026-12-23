<p align="center">
  <img src="assets/icon.png" width="96" alt="Resona icon">
</p>

<h1 align="center">Resona</h1>

<p align="center">
  A light, native Spotify client for Windows and Linux, with synced lyrics and local file playback.
</p>

<p align="center">
  <a href="https://resona.nxsi.dev">Website</a> ·
  <a href="https://github.com/n-xsi/resona/releases/latest">Download</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#building-from-source">Build from source</a>
</p>

![Home](docs/screenshots/home.png)

Resona is a small desktop app written in Rust. It browses your Spotify library through the Web
API and plays audio through **Spotify Soloist**, Spotify's official headless player, so the
Spotify app doesn't need to be running.

> [!NOTE]
> Resona is an independent project. It is not affiliated with or endorsed by Spotify.
> Playback requires a **Spotify Premium** account.

## Features

- **Your whole library**: playlists, saved albums, followed artists and Liked Songs in a
  sidebar you can filter, sort, pin to, and collapse into a slim rail (<kbd>Ctrl</kbd>+<kbd>B</kbd>).
- **Edit your playlists**: drag songs to reorder them, remove them, or right-click any song to
  add it to a playlist.
- **Home**: shortcuts to the places you were just listening, then shelves of recently played,
  top artists, songs on repeat and saved albums. Spotify's own shelves and the playlists it makes
  for you can be there too ([optional](#spotifys-own-home-page-optional)).
- **Artist pages** with popular songs, their latest release, every song they're on and their
  whole discography.
- **Synced lyrics**, word by word where they exist, from [LRCLIB](https://lrclib.net) and
  [Unison](https://unison.betterlyrics.org), with a full-screen view whose background is an
  animated gradient taken from the cover's colours. Right-to-left lyrics (Arabic, Hebrew, ...) are
  laid out correctly.
- **Local files**: add folders of MP3, FLAC, M4A/AAC, OGG or WAV files and play them in the same
  queue as Spotify tracks. Tags and embedded cover art are read automatically.
- **A real queue**: add to queue, play next, shuffle, repeat, and an up-next list that always
  shows what will actually play, plus a full queue page to manage it: drag songs to reorder
  them, move songs from the list into your queue, skip or remove them. A song played on its own
  is followed by a radio of similar songs.
- **Listening history**: a Recently played page with every song you've played in Resona,
  grouped by day and searchable, starting with your last 50 plays on Spotify. It stays on your
  PC.
- **Small and quick**: a single executable, GPU-drawn UI, cover art and library data cached on
  disk so it opens instantly.
- **Updates when you say so**: Resona tells you when a new version is out, and one click
  downloads it from this repository's releases, checks it against its published SHA-256 and
  installs it. In **Settings → Updates** you can have updates install on their own instead, or
  turn the check off.

| | |
|---|---|
| ![Playlist](docs/screenshots/playlist.png) | ![Lyrics](docs/screenshots/lyrics.png) |
| ![Library](docs/screenshots/library.png) | ![Local files](docs/screenshots/local.png) |

## Getting started

### 1. Install

**Windows.** Download the setup file (`resona-<version>-setup.exe`) from the
[latest release](https://github.com/n-xsi/resona/releases/latest) and run it. It installs Resona
for your user account (no admin rights needed) to `%LOCALAPPDATA%\Programs\Resona`, with a Start
menu shortcut, an optional desktop shortcut, and an uninstaller in **Settings → Apps**.

Prefer not to install? The release's `.zip` has the same `resona.exe`, which runs from any
folder. Either way, Resona tells you when there's a new version.

Windows 10 or 11 (64-bit) is required. The installer isn't code-signed, so Windows SmartScreen may
ask you to confirm: click **More info → Run anyway**.

**Linux.** Download `resona-<version>-linux-x86_64.zip` from the
[latest release](https://github.com/n-xsi/resona/releases/latest), unzip it and run `./resona`.
Nothing needs installing. To have it in your app menu, put the three files where your desktop
looks for them:

```sh
install -Dm755 resona ~/.local/bin/resona
install -Dm644 resona.desktop ~/.local/share/applications/resona.desktop
install -Dm644 resona.png ~/.local/share/icons/hicolor/256x256/apps/resona.png
```

(`~/.local/bin` needs to be on your `PATH`, as it is on most distributions.) To remove it,
delete those three files.

**Arch Linux.** Resona has its own signed pacman repository, so pacman installs and updates it
like any other package ([resona.nxsi.dev/arch](https://resona.nxsi.dev/arch) has the same steps).
Paste this once: it trusts the repository's signing key, adds the repository to
`/etc/pacman.conf`, and installs Resona along with any system updates.

```sh
curl -fsSL https://resona.nxsi.dev/arch.asc | sudo pacman-key --add - &&
sudo pacman-key --lsign-key 7B1F46E6E346B78F6077202010F1A67E9ECF2D3C &&
printf '\n[resona]\nServer = https://resona.nxsi.dev/arch/$arch\n' | sudo tee -a /etc/pacman.conf &&
sudo pacman -Syu resona-bin
```

Updates come with `sudo pacman -Syu`, and Resona leaves updating to pacman. To remove it, run
`sudo pacman -Rs resona-bin` and delete the `[resona]` lines from `/etc/pacman.conf`.

To build from source instead, `packaging/arch/PKGBUILD` builds your checkout and installs it
through pacman:

```sh
git clone https://github.com/n-xsi/resona.git
cd resona/packaging/arch
makepkg -si
```

Installed through pacman like this, Resona leaves updating to you (rebuild with `makepkg -si`
after a `git pull`).

You need 64-bit Linux with glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 or later),
X11 or Wayland, and PipeWire or PulseAudio for sound.

Media keys, `playerctl` and your desktop's or bar's player controls work with Resona (over MPRIS),
also while its window is on another workspace. In narrow tiles the sidebar folds up and the player
moves to a bar along the bottom.

### 2. Connect your Spotify developer app

Spotify heavily rate-limits the shared app IDs that open-source clients use, so Resona signs in
with a free developer app of your own. This takes about a minute and only happens once.

1. Open the [Spotify developer dashboard](https://developer.spotify.com/dashboard) and log in.
2. Click **Create app**. Use any name and description, and add this Redirect URI:
   ```
   http://127.0.0.1:8898/login
   ```
3. Under *Which API/SDKs are you planning to use?* tick **Web API**, accept the terms and save.
4. Open the app's **Settings**, copy the **Client ID** and paste it into Resona.
5. Click **Continue with Spotify** and approve Resona in your browser.

The Client ID isn't a secret; it is only used to sign in.

#### Spotify's own home page (optional)

Spotify doesn't let apps like yours see its home page, the playlists it makes (Daily Mix, Discover
Weekly, ...), artist banners or its lyrics. To get them, click **Connect** on Home or in
**Settings → Account**. This is a second sign-in, made with the ID of Spotify's desktop app, and
Resona then asks the services that app uses.

Spotify doesn't document or support this for other apps. It can stop working at any time, and
Spotify could act against accounts that use it. Resona never does it unless you click Connect, and
**Disconnect** deletes the sign-in.

### 3. Set up the player

1. In Resona, open **Settings** and click **Get key** next to *Soloist key*. This opens
   Spotify's Soloist page in your developer dashboard (Premium accounts only). Create a key and
   paste it into Resona.
2. Resona downloads Soloist from Spotify and starts it in the background.
3. Pair it once: open Spotify on your phone or another computer, tap the devices icon and
   pick **Resona**.

That's it. From now on Resona starts the player by itself and keeps it up to date.

## Keyboard shortcuts

Every shortcut can be changed in **Settings → Shortcuts**: click one and press the new keys. These
are the defaults:

| Keys | Action |
|---|---|
| <kbd>Space</kbd> | Play / pause |
| <kbd>Ctrl</kbd>+<kbd>→</kbd> / <kbd>Ctrl</kbd>+<kbd>←</kbd> | Next / previous track |
| <kbd>Shift</kbd>+<kbd>→</kbd> / <kbd>Shift</kbd>+<kbd>←</kbd> | Skip forward / back 10 seconds |
| <kbd>Ctrl</kbd>+<kbd>↑</kbd> / <kbd>Ctrl</kbd>+<kbd>↓</kbd> | Volume up / down |
| <kbd>M</kbd> | Mute / unmute |
| <kbd>Ctrl</kbd>+<kbd>S</kbd> / <kbd>Ctrl</kbd>+<kbd>R</kbd> | Shuffle / repeat |
| <kbd>Ctrl</kbd>+<kbd>L</kbd> | Like the current song |
| <kbd>Ctrl</kbd>+<kbd>K</kbd> | Search |
| <kbd>Alt</kbd>+<kbd>←</kbd> / <kbd>Alt</kbd>+<kbd>→</kbd> | Back / forward (mouse side buttons work too) |
| <kbd>Ctrl</kbd>+<kbd>B</kbd> | Collapse or expand the sidebar |
| <kbd>Ctrl</kbd>+<kbd>J</kbd> | Show or hide up next |
| <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Lyrics |
| <kbd>Ctrl</kbd>+<kbd>F</kbd> | Full-screen player (<kbd>Esc</kbd> leaves it) |
| <kbd>F11</kbd> | Full screen |
| <kbd>Ctrl</kbd>+<kbd>,</kbd> | Settings |

## Audio quality

Spotify decides the streaming quality, and Resona has no setting for it: Spotify's player
(Soloist) streams lossless, up to 24-bit/44.1 kHz, for Premium accounts. Local FLAC, ALAC and WAV
files play in full quality.

## Where your data lives

| What | Windows | Linux |
|---|---|---|
| Settings and sign-in | `%APPDATA%\Resona` | `~/.config/Resona` |
| Caches (audio, cover art, library data) and logs | `%LOCALAPPDATA%\Resona` | `~/.cache/Resona` |

Your Soloist key is handed straight to Soloist, which keeps it; Resona doesn't store it. To
remove everything, uninstall and delete both folders.

To find lyrics, Resona sends the song's title, artist, album and length to LRCLIB and Unison (and
its Spotify ID to Unison). Nothing about you is sent.

## Building from source

You need [Rust](https://rustup.rs) (stable, 1.89 or newer). On Linux, also install the ALSA and
OpenSSL headers and pkg-config (on Debian and Ubuntu: `sudo apt install libasound2-dev libssl-dev
pkg-config`).

```powershell
git clone https://github.com/n-xsi/resona.git
cd resona
cargo run --release
```

To build the installer, install [Inno Setup 6](https://jrsoftware.org/isinfo.php) and run
`iscc /DAppVersion=0.5.0 installer\resona.iss` after a release build; the setup file lands in
`target\installer`. `installer/mkimages.py` redraws its images from the app icon.

On Linux, Resona sets text in [Inter](https://rsms.me/inter/) and draws icons from
`assets/linux/resona-icons.ttf`: [Phosphor](https://phosphoricons.com) icons placed at the Segoe
Fluent code points the app uses on Windows (`assets/linux/mkicons.py` rebuilds it). Both fonts'
licenses are in `assets/linux`. To preview the Linux look on Windows, set
`RESONA_BUNDLED_FONTS=assets\linux`.

### Preview mode

Set `RESONA_PREVIEW` to start with sample data and no account, which is handy for working on
the interface. Values: `home`, `playlist`, `library`, `local`, `artist`, `album`, `settings`,
`queue`, `queue-page`, `history`, `lyrics`, `lyrics-ar`, `full`. `RESONA_PREVIEW_ART` can point to a folder of images to use as cover art,
`RESONA_PREVIEW_BANNER` to a picture for the artist's banner, `RESONA_PREVIEW_SHELVES=1` adds
shelves like Spotify's to Home, `RESONA_PREVIEW_AT` plays from that point (in ms),
`RESONA_PREVIEW_IDLE=1` lets the full-screen controls hide, `RESONA_PREVIEW_REMOTE=name|kind`
shows another device playing (kind as Spotify names it: `smartphone`, `speaker`, `computer`, ...),
`RESONA_PREVIEW_UPDATE=ready` or `downloading` shows the update prompts, and
`RESONA_PREVIEW_TAB` opens a settings tab. `RESONA_PREVIEW_SONGS` can point to a JSON file shaped
like Resona's cached home page (`recent`, `top_tracks`, `all_time`, `top_artists`, `albums`) to
show real songs instead of made-up ones.

```powershell
$env:RESONA_PREVIEW = "home"; cargo run --release
```

Previews use their own data folder (`Resona-preview`) and never touch a real install. Builds run
from a source checkout never update themselves.

### Project layout

```
src/
  main.rs        window setup and logging
  config.rs      settings, data folders, JSON cache
  art.rs         background cover-art loader
  model.rs       Spotify data types
  lineup.rs      the play queue
  local.rs       local file scanning and playback
  soloist.rs     running and talking to Spotify Soloist
  update.rs      self-update from GitHub Releases
  mpris.rs       media keys and desktop controls on Linux
  spotify/       backend task, Web API client, sign-in, Spotify's own services, lyrics
  ui/            the interface: sidebar, header, player, pages, theme
assets/          icons (generated by assets/mkicon.py)
```

## Contributing

Issues and pull requests are welcome. Please run `cargo fmt` and `cargo test` before opening a
pull request.

## License

[MIT](LICENSE)
