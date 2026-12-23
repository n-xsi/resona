# Changelog

## Unreleased

- **Media keys on Linux.** Play, pause and skip with your keyboard's media keys, `playerctl` or
  your bar's player widget (MPRIS), also while Resona is on another workspace.
- **Fits narrow tiles.** In tiling window managers, a narrow Resona showed only the sidebar and
  the player, with no page between them. Now the sidebar folds up when there's no room for it,
  and in the narrowest windows the player is a bar along the bottom.
- **"Restart now" after an update starts the new version** on Linux. It started the old one again.
- **One Resona at a time** on Linux. Starting it twice made the two stop each other's player; now
  the second start points to the one that's running.
- **Your Spotify sign-in is readable only by you** on Linux. Other accounts on the same computer
  could read the file.
- **Arch packages** name everything Spotify's player needs, and building from source no longer
  installs an empty debug package.

## 0.5.5

- **Sharp covers.** The playing song's cover was sometimes blurry, in the Now Playing panel and
  in full screen. Spotify's player lists each cover in several sizes without saying how big they
  are, and Resona took the smallest. Now it picks one big enough for where it's drawn, also on
  screens scaled above 100%.

## 0.5.4

- **Music started on your phone stays there.** With Resona open, playing a song on another
  device could move it straight back to Resona. Now Resona starts nothing by itself while another
  device is playing, and the sidebar says "Playing on another device".
- **See which device is playing, and bring the music here.** While another device has the music,
  the card at the bottom of the sidebar shows which one, with **Play on this PC** to move it to
  Resona where it left off. The full-screen player shows it at the top, and so does the device
  button of the folded sidebar. The name comes from Spotify; when Spotify doesn't say, it's
  "Another device".

## 0.5.3

- **New full-screen lyrics.** Large bold lines that fill in as they're sung, while the others
  dim and blur with distance. A second singer is on the other side, backing vocals sit
  under their line, and dots count down long pauses. Scroll to look around, click a line to jump
  to it. The Lyrics page has them too.
- **Word-by-word lyrics from more places.** Resona asks LRCLIB and Unison at once (and Spotify, if
  you connect its home page), keeps the most detailed lyrics and says where they're from.
- **Full-screen controls get out of the way.** A second after the mouse rests or leaves the
  window, they fade out and the cover grows into their place. Move the mouse to bring them back.
- **Volume in the full-screen player.** Point at the speaker button next to repeat and a slider
  rises above it. Scroll to change the volume, click to mute. Changing it with the keyboard
  shows the new level.
- **Artist banners.** Artist pages open with the artist's banner across the top, melting into the
  page, with their monthly listeners and followers. Without a banner, their photo's colours are
  used.
- **Spotify's own shelves on Home.** Daily Mix, Discover Weekly, Release Radar and the rest, in
  Spotify's order, and their playlists open and play in Resona. Shelves on Home scroll sideways.
- **Connecting Spotify's home page** is what brings its shelves, banners and lyrics, and is up to
  you: Home offers it, and it's under **Settings → Account**. It's a second sign-in, made the way
  Spotify's desktop app does. Spotify doesn't support that for other apps, so it can stop
  working, and Spotify could act against accounts that use it. Everything else works without it.
- **Edit your playlists.** Right-click a song in a playlist of yours (or a collaborative one) to
  move it or remove it, or drag songs to reorder them.
- **Add to playlist**, and **Copy link**, when you right-click a song in any playlist, album,
  artist page or search result.
- **Bold Arabic, Chinese, Japanese and Korean** in titles and lyrics on Windows, which used to
  show them in regular weight.

## 0.5.2

- **Play buttons on cards always play.** On touchpads (seen on Hyprland) the button could flicker
  and a click on it opened the playlist instead of playing it.
- **Settings no longer crash in narrow windows**, as tiling window managers can make them.
- **Playlists opened from Home are the same playlist as in your library**, not a second copy.

## 0.5.1

- **Updates wait for you.** Resona tells you when a new version is out and installs it only
  when you click. If you had updates installing on their own (the old default), you're moved to
  being asked first; you can switch back in **Settings → Updates**.
- **No install script on Linux.** The Linux download is just the program, its launcher and its
  icon: run `./resona` from wherever you unzip it, or copy the three files into place (the README
  has the commands).
- **A pacman repository for Arch Linux.** Add Resona's signed repository and install
  `resona-bin` with pacman; updates come with `pacman -Syu`. The README has the three steps. Or
  build from source: `packaging/arch/PKGBUILD` builds and installs Resona through pacman
  (`makepkg -si`). Installed system-wide by a package manager, Resona leaves updating to it.

## 0.5.0

- **Linux.** Resona now runs on 64-bit Linux (X11 or Wayland). Download the Linux zip, unzip it
  and run `./install.sh`: it installs for your user account, adds Resona to your app menu, and
  Resona keeps itself up to date from there. Playback uses Spotify Soloist's Linux build, which
  Resona downloads from Spotify like on Windows.

## 0.4.2

- **Half the memory.** Resona now uses about 115 MB instead of about 220 MB. Fonts are read from
  Windows only as far as they're drawn, one graphics driver is loaded instead of three, and
  cover art that has scrolled away is let go.
- **Almost nothing while minimized.** A few seconds after you minimize Resona, it gives its
  memory back to Windows. The music keeps playing, and the window comes back instantly.

## 0.4.1

- **A full queue page.** Open it from Up next (or with Ctrl+Shift+J) to see everything that
  plays next: what's playing, your queue, the rest of the list and autoplay picks. Drag queued
  songs to reorder them (in Up next too), move songs from the list into your queue, play, skip or
  remove any of them.
- **Recently played.** A new page in the sidebar (Ctrl+H) lists the songs you've played, by day,
  with the time, where you played them from, a filter, and Play all. A song counts once it has
  played for 30 seconds; your last 50 plays on Spotify are added too. The history stays on this
  PC, and you can remove songs from it or clear it.

## 0.4.0

- **Installer.** A proper Windows installer replaces the PowerShell install script. It installs
  for your user account without admin rights, adds a Start menu shortcut (and a desktop one if
  you like), and registers an uninstaller in Settings → Apps, which can also remove your settings
  and caches. Updates Resona installs itself show their version there too. The zip is still
  published for running Resona without installing it.
- **Artist pages, redesigned.** A header with the artist's photo on a panel tinted with its
  colour, their genres, and their numbers (albums, singles & EPs, songs you've liked) in a column
  of their own; then tabs for an overview (popular songs beside the latest release, songs from
  your Liked Songs, a shelf per kind of release), **all songs** (every song on their releases,
  with a filter and sorting) and the full discography. "Show all" jumps straight to it.
- **Album pages, redesigned** to match: a tinted header with the release type, the artists (with
  a photo) as links, and the year, song count and length; the release date and label under the
  tracklist; and more releases by the same artist.
- **A calmer home page**: a greeting, one grid of shortcuts, then plain shelves. The rotating
  banner and the boxed panels are gone, and songs you have on repeat get their own shelf.
- Fixed a split second of a different song playing when a song ended. When what's coming up has
  changed (songs added to the queue, radio picks), Resona now hands the next song to Spotify's
  player shortly before the end, instead of switching over at the last moment.
- The settings button and account menu line up with the player column below them.

## 0.3.0

- Fixed playback stopping after a song played on its own (from Home or Search). Resona no longer
  relies on Spotify's autoplay, which is off or never starts for some accounts: it lines up its
  own radio of similar songs (the artist, their genres and your favourites), using Spotify's
  autoplay picks when there are any. It can be turned off in Settings → Playback.
- Redesigned Settings: tabs (Account, Playback, Shortcuts, Updates, Storage, About) with grouped
  cards.
- Custom keyboard shortcuts, with new actions: skip 10 seconds, volume, mute, shuffle, repeat,
  like, up next, lyrics, full-screen player and settings. Holding Space no longer toggles
  play/pause over and over.
- Settings → About links to the source code and to reporting a problem, and opens the log folder.

## 0.2.0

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
