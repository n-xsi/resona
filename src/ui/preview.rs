//! Sample data for `RESONA_PREVIEW`, so layouts can be checked without an account.

use crate::spotify::{Card, Lane, LyricLine, Word};
use crate::ui::*;

impl App {
    /// Sample data for checking the layout without an account (RESONA_PREVIEW=1).
    pub(crate) fn preview(&mut self) {
        // RESONA_PREVIEW_SONGS=<file> swaps the made-up songs for real ones: a JSON file shaped
        // like the cached home page (recent, top_tracks, all_time, top_artists, albums).
        let real: Option<Home> = std::env::var("RESONA_PREVIEW_SONGS")
            .ok()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok());
        // Local images (RESONA_PREVIEW_ART=<folder of jpgs>) stand in for cover art; with real
        // songs, their album covers do.
        let mut pics: Vec<String> = std::env::var("RESONA_PREVIEW_ART")
            .ok()
            .and_then(|d| std::fs::read_dir(d).ok())
            .map(|rd| {
                rd.flatten().map(|e| format!("file://{}", e.path().display().to_string().replace('\\', "/"))).collect()
            })
            .unwrap_or_default();
        if let Some(h) = &real {
            pics.clear();
            for a in h.albums.iter().chain(h.recent.iter().chain(&h.top_tracks).filter_map(|t| t.album.as_ref())) {
                if let Some(img) = a.images.first() {
                    if !pics.contains(&img.url) {
                        pics.push(img.url.clone());
                    }
                }
            }
        }
        let pic = |i: usize| -> Vec<model::Image> {
            if pics.is_empty() {
                Vec::new()
            } else {
                vec![model::Image { url: pics[i % pics.len()].clone(), width: 640 }]
            }
        };
        let art = |n: &str| model::ArtistRef { id: format!("a{n}"), name: n.into() };
        let album = |n: &str, i: usize| Album {
            id: format!("al{n}"),
            name: n.into(),
            release_date: "2024-01-01".into(),
            artists: vec![art(ARTISTS[i % ARTISTS.len()])],
            images: pic(i),
            ..Default::default()
        };
        let made_up: Vec<Track> = (1..=24)
            .map(|i| Track {
                id: format!("t{i}"),
                uri: format!("spotify:track:{i:022}"),
                name: format!(
                    "{}{}",
                    TITLES[(i - 1) as usize % TITLES.len()],
                    if i % 7 == 0 { " (Extended Version)" } else { "" }
                ),
                duration_ms: 150_000 + i * 7_000,
                artists: if i % 5 == 0 {
                    vec![art(ARTISTS[i as usize % ARTISTS.len()]), art(ARTISTS[(i as usize + 3) % ARTISTS.len()])]
                } else {
                    vec![art(ARTISTS[i as usize % ARTISTS.len()])]
                },
                album: Some(album(ALBUMS[i as usize % ALBUMS.len()], i as usize)),
                explicit: i % 4 == 0,
                kind: "track".into(),
                ..Default::default()
            })
            .collect();
        let tracks: Vec<Track> = match &real {
            Some(h) => h.recent.iter().chain(&h.top_tracks).chain(&h.all_time).cloned().collect(),
            None => made_up.clone(),
        };
        self.phase = Phase::Ready;
        self.me = Some(Me {
            id: "you".into(),
            display_name: "Preview".into(),
            product: "premium".into(),
            ..Default::default()
        });
        self.library = (1..=12)
            .map(|i| {
                let names = [
                    "Late Night Drive",
                    "Focus Flow",
                    "Gym Rotation",
                    "Sunday Morning",
                    "Throwbacks",
                    "Rainy Days",
                    "Road Trip",
                    "Deep Cuts",
                    "Summer 2026",
                    "Lo-fi Study",
                    "Party Starters",
                    "Acoustic",
                ];
                Playlist {
                    id: format!("p{i}"),
                    name: names[(i - 1) as usize % names.len()].into(),
                    images: pic(60 + i as usize),
                    // One of them is someone else's, so it can't be changed.
                    owner: if i == 4 {
                        model::Owner { id: "nova".into(), display_name: "Nova".into() }
                    } else {
                        model::Owner { id: "you".into(), display_name: "you".into() }
                    },
                    ..Default::default()
                }
            })
            .collect();
        if real.is_some() {
            // With real songs: one made-up playlist, and real albums for the rest.
            self.library.truncate(1);
        }
        self.library_loaded = true;
        self.library_more = if let Some(h) = &real {
            LibraryMore {
                albums: h.albums.iter().take(12).cloned().collect(),
                artists: h.top_artists.iter().take(4).cloned().collect(),
            }
        } else {
            LibraryMore {
                albums: ["Midnight Static", "Glass Houses", "Paper Moons", "Low Light"]
                    .iter()
                    .enumerate()
                    .map(|(i, n)| {
                        let mut a = album(n, 80 + i);
                        a.artists = vec![art(["Nova Lane", "The Hollows", "Iris Vale", "Kite Season"][i])];
                        a
                    })
                    .collect(),
                artists: ["Nova Lane", "The Hollows", "Iris Vale"]
                    .iter()
                    .enumerate()
                    .map(|(i, n)| Artist {
                        id: format!("fa{i}"),
                        name: (*n).into(),
                        images: pic(90 + i),
                        ..Default::default()
                    })
                    .collect(),
            }
        };
        self.side = SidePrefs {
            pins: vec!["playlist:p3".into()],
            recent: vec!["playlist:p1".into(), "album:alGlass Houses".into()],
            ..Default::default()
        };
        if real.is_some() {
            let keys: Vec<String> = self.library_more.albums.iter().map(|a| format!("album:{}", a.id)).collect();
            self.side.pins = keys.iter().take(1).cloned().collect();
            self.side.recent =
                std::iter::once("playlist:p1".to_owned()).chain(keys.iter().skip(1).take(3).cloned()).collect();
        }
        let local: Vec<Track> = ["Night Swim", "Static Bloom", "Glasshouse", "Orbit", "Half Light", "Paper Planes"]
            .iter()
            .enumerate()
            .map(|(i, n)| Track {
                uri: format!("{}C:/Users/you/Music/Demo/{n}.flac", crate::local::PREFIX),
                name: (*n).into(),
                duration_ms: 180_000 + i as u64 * 13_000,
                artists: vec![model::ArtistRef {
                    id: String::new(),
                    name: ["Demo Tapes", "Kite Season"][i % 2].into(),
                }],
                album: Some(Album {
                    name: ["Bedroom Sessions", "Rough Mixes"][i % 2].into(),
                    images: pic(100 + i),
                    ..Default::default()
                }),
                kind: "track".into(),
                ..Default::default()
            })
            .collect();
        self.set_local(local);
        self.local_requested = true;
        self.side.local_dirs = Some(vec!["C:\\Users\\you\\Music".into(), "D:\\Recordings".into()]);
        // RESONA_PREVIEW_TAB picks the settings tab (account, playback, shortcuts, ...).
        if let Ok(t) = std::env::var("RESONA_PREVIEW_TAB") {
            self.settings_tab = match t.as_str() {
                "playback" => SettingsTab::Playback,
                "shortcuts" => SettingsTab::Shortcuts,
                "updates" => SettingsTab::Updates,
                "storage" => SettingsTab::Storage,
                "about" => SettingsTab::About,
                _ => SettingsTab::Account,
            };
        }
        // RESONA_PREVIEW_UPDATE=ready|downloading shows the update states.
        match std::env::var("RESONA_PREVIEW_UPDATE").as_deref() {
            Ok("ready") => self.updater.preview(crate::update::State::Ready("0.2.0".into())),
            Ok("downloading") => self.updater.preview(crate::update::State::Downloading {
                version: "0.2.0".into(),
                done: 4_200_000,
                total: 12_000_000,
            }),
            _ => {}
        }
        match std::env::var("RESONA_PREVIEW_SIDE").as_deref() {
            Ok("collapsed") => self.side.collapsed = true,
            Ok("compact") => self.side.compact = true,
            Ok("albums") => self.side.kind = Some(LibKind::Album),
            _ => {}
        }
        self.home = real.clone().map(|mut h| {
            h.jump = h
                .albums
                .iter()
                .skip(8)
                .take(5)
                .map(|a| Shortcut {
                    key: format!("album:{}", a.id),
                    title: a.name.clone(),
                    subtitle: a.artists.first().map(|x| x.name.clone()).unwrap_or_default(),
                    image: a.images.first().map(|i| i.url.clone()),
                })
                .collect();
            h
        });
        if real.is_none() {
            self.home = Some(Home {
                recent: tracks.iter().take(8).cloned().collect(),
                top_tracks: tracks.iter().skip(8).take(8).cloned().collect(),
                top_artists: (1..=8)
                    .map(|i| Artist {
                        id: format!("ar{i}"),
                        name: ARTISTS[i as usize % ARTISTS.len()].into(),
                        images: pic(30 + i),
                        ..Default::default()
                    })
                    .collect(),
                albums: (1..=8).map(|i| album(ALBUMS[i % ALBUMS.len()], 40 + i)).collect(),
                all_time: tracks.iter().skip(12).take(10).cloned().collect(),
                jump: (1..=5)
                    .map(|i| Shortcut {
                        key: format!("album:j{i}"),
                        title: ALBUMS[i % ALBUMS.len()].into(),
                        subtitle: ARTISTS[(i + 2) % ARTISTS.len()].into(),
                        image: pic(70 + i).first().map(|x| x.url.clone()),
                    })
                    .collect(),
                slow_at: 0,
            });
        }
        // RESONA_PREVIEW_SHELVES=1: as if Spotify's own home page was connected.
        if std::env::var("RESONA_PREVIEW_SHELVES").is_ok() {
            self.desktop = DesktopState::On;
            let card = |key: &str, title: &str, subtitle: &str, i: usize| Card {
                key: format!("{key}:s{i}"),
                title: title.into(),
                subtitle: subtitle.into(),
                image: pic(i).first().map(|x| x.url.clone()),
                track: None,
            };
            let by = "Playlist · Spotify";
            let mixes = (1..=6).map(|i| card("playlist", &format!("Daily Mix {i}"), by, i)).collect();
            let radio = |i: usize| card("playlist", &format!("{} Radio", ARTISTS[i % ARTISTS.len()]), by, 20 + i);
            let made = ["Discover Weekly", "Release Radar", "On Repeat", "Repeat Rewind", "Time Capsule"];
            let mut jump: Vec<Card> = (0..9)
                .map(|i| match i % 3 {
                    0 => card("album", ALBUMS[i % ALBUMS.len()], "Album · Nova Lane", 40 + i),
                    1 => card("artist", ARTISTS[i % ARTISTS.len()], "Artist", 40 + i),
                    _ => card("playlist", "Evening Acoustic", by, 40 + i),
                })
                .collect();
            jump.insert(
                1,
                Card { key: "liked".into(), title: "Liked Songs".into(), ..card("", "", "Your library", 0) },
            );
            let new = tracks.iter().take(9).map(|t| Card {
                key: format!("track:{}", t.id),
                title: t.name.clone(),
                subtitle: format!("Song · {}", t.artist_line()),
                image: t.image(300),
                track: Some(t.clone()),
            });
            self.shelves = vec![
                Shelf { title: "Made For Preview".into(), cards: mixes },
                Shelf { title: "Jump back in".into(), cards: jump },
                Shelf { title: "Recommended Stations".into(), cards: (0..12).map(radio).collect() },
                Shelf {
                    title: "Uniquely yours".into(),
                    cards: made.iter().enumerate().map(|(i, n)| card("playlist", n, by, 60 + i)).collect(),
                },
                Shelf { title: "New for you".into(), cards: new.collect() },
            ];
        }
        self.colls.insert(
            "playlist:p1".into(),
            Collection {
                key: "playlist:p1".into(),
                kind: Some(Kind::Playlist),
                id: "p1".into(),
                title: "Late Night Drive".into(),
                image: pic(7).first().map(|i| i.url.clone()),
                description: "Songs for the drive home, after the city goes quiet.".into(),
                owner: "you".into(),
                total: tracks.len() as u32,
                tracks: tracks.clone(),
                complete: true,
                ..Default::default()
            },
        );
        self.requested.insert("playlist:p1".into());
        if real.is_some() {
            // The playlist's cover: a song's album that isn't shown in the library itself.
            let cover = tracks
                .iter()
                .filter_map(|t| t.album.as_ref())
                .find(|a| !self.library_more.albums.iter().any(|b| b.id == a.id))
                .map(|a| a.images.clone())
                .unwrap_or_default();
            if let Some(p) = self.library.first_mut() {
                p.images = cover.clone();
            }
            if let Some(c) = self.colls.get_mut("playlist:p1") {
                c.image = cover.first().map(|i| i.url.clone());
            }
        }
        self.pb.track = tracks.get(2).cloned();
        self.pb.context = Some("playlist:p1".into());
        self.pb.position_ms = 61_000;
        self.pb.queue = tracks.iter().skip(14).take(2).cloned().collect();
        self.pb.upcoming = tracks.iter().skip(3).take(10).cloned().collect();
        self.engine = EngineInfo { state: EngineState::Ready, version: "2.0.0.24".into() };
        // RESONA_PREVIEW_REMOTE=<name>|<kind>: another device has the music ("Kitchen|speaker").
        if let Ok(v) = std::env::var("RESONA_PREVIEW_REMOTE") {
            let (name, kind) = v.split_once('|').unwrap_or((&v, "smartphone"));
            self.pb.elsewhere = true;
            self.pb.playing = true;
            self.pb.remote =
                (!name.is_empty()).then(|| crate::spotify::Device { name: name.into(), kind: kind.into() });
        }
        match std::env::var("RESONA_PREVIEW").as_deref() {
            Ok("playlist") => self.route = Route::Playlist("p1".into()),
            Ok("library") => self.route = Route::Library,
            Ok("local") => self.route = Route::Local,
            Ok("settings") => self.route = Route::Settings,
            // A real artist (and album) from the cache, by id: RESONA_PREVIEW_ARTIST, RESONA_PREVIEW_ALBUM.
            Ok(page @ ("artist" | "album"))
                if std::env::var("RESONA_PREVIEW_ARTIST")
                    .ok()
                    .and_then(|id| crate::config::load_json::<ArtistPage>(&format!("artist:{id}")))
                    .is_some() =>
            {
                let id = std::env::var("RESONA_PREVIEW_ARTIST").unwrap_or_default();
                let key = format!("artist:{id}");
                let mut a: ArtistPage = crate::config::load_json(&key).unwrap_or_default();
                model::dedupe_by_name(&mut a.top);
                self.artists.insert(key, a);
                if let Some(songs) = crate::config::load_json::<Vec<Track>>(&format!("artist-songs:{id}")) {
                    self.artist_songs.insert(id.clone(), songs);
                }
                self.artist_view = ArtistView::on_tab(&id, &std::env::var("RESONA_PREVIEW_TAB").unwrap_or_default());
                self.route = Route::Artist(id.clone());
                let album = std::env::var("RESONA_PREVIEW_ALBUM").unwrap_or_default();
                if page == "album" {
                    let key = format!("album:{album}");
                    if let Some(c) = crate::config::load_json::<Collection>(&key) {
                        self.colls.insert(key.clone(), c);
                        self.requested.insert(key);
                        self.route = Route::Album(album);
                    }
                }
            }
            Ok(page @ ("artist" | "album")) => {
                let a = Artist {
                    id: "ar1".into(),
                    name: "Nova Lane".into(),
                    genres: vec!["indie pop".into(), "bedroom pop".into()],
                    images: pic(12),
                    ..Default::default()
                };
                self.artists.insert(
                    "artist:ar1".into(),
                    ArtistPage {
                        artist: a,
                        top: tracks.iter().take(5).cloned().collect(),
                        albums: (0..14)
                            .map(|i| {
                                let mut al = album(
                                    &format!("{} {}", ALBUMS[i % ALBUMS.len()], ["", "II", "III"][i / 7])
                                        .trim()
                                        .to_owned(),
                                    50 + i,
                                );
                                let (group, kind) = match i {
                                    0..=3 => ("album", "album"),
                                    4..=10 => ("single", "single"),
                                    _ => ("appears_on", "album"),
                                };
                                al.album_group = group.into();
                                al.album_type = kind.into();
                                al.total_tracks = if kind == "single" { 1 + (i as u32 % 5) } else { 12 };
                                al.release_date = format!("{}-0{}-01", 2026 - i / 2, 1 + i % 9);
                                al
                            })
                            .collect(),
                        // RESONA_PREVIEW_BANNER=<picture>: a wide one, as with the extra sign-in.
                        extra: std::env::var("RESONA_PREVIEW_BANNER")
                            .map(|b| crate::spotify::ArtistExtra {
                                banner: Some(format!("file://{}", b.replace('\\', "/"))),
                                followers: 1_204_311,
                                monthly_listeners: 4_812_907,
                            })
                            .unwrap_or_default(),
                    },
                );
                self.artist_songs.insert("ar1".into(), tracks.clone());
                self.artist_view = ArtistView::on_tab("ar1", &std::env::var("RESONA_PREVIEW_TAB").unwrap_or_default());
                self.route = Route::Artist("ar1".into());
                if page == "album" {
                    // The artist's newest album, with songs of its own.
                    let mut al = self.artists["artist:ar1"].albums[0].clone();
                    al.label = "Harbor Lights Records".into();
                    al.artists = vec![model::ArtistRef { id: "ar1".into(), name: "Nova Lane".into() }];
                    let songs: Vec<Track> = tracks
                        .iter()
                        .take(11)
                        .map(|t| Track {
                            album: Some(al.clone()),
                            artists: vec![model::ArtistRef { id: "ar1".into(), name: "Nova Lane".into() }],
                            ..t.clone()
                        })
                        .collect();
                    let key = format!("album:{}", al.id);
                    self.colls.insert(
                        key.clone(),
                        Collection {
                            key: key.clone(),
                            kind: Some(Kind::Album),
                            id: al.id.clone(),
                            title: al.name.clone(),
                            artists: al.artists.clone(),
                            year: al.year().to_owned(),
                            image: al.images.first().map(|i| i.url.clone()),
                            total: songs.len() as u32,
                            tracks: songs,
                            complete: true,
                            ..Default::default()
                        },
                    );
                    self.requested.insert(key);
                    self.route = Route::Album(al.id.clone());
                }
            }
            Ok("queue") => self.show_queue = true,
            Ok("queue-page") => {
                self.pb.queue = tracks.iter().skip(14).take(4).cloned().collect();
                self.pb.rest_total = 37;
                self.route = Route::Queue;
            }
            Ok("history") => {
                // Plays spread over the last few days, a few minutes apart.
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let mut at = now - 600;
                self.history = tracks
                    .iter()
                    .cycle()
                    .take(40)
                    .enumerate()
                    .map(|(i, t)| {
                        at -= t.duration_ms / 1000 + if i % 9 == 8 { 20 * 3600 } else { 40 };
                        crate::history::Played {
                            track: t.clone(),
                            at,
                            context: (i % 3 == 0).then(|| "playlist:p1".to_string()),
                        }
                    })
                    .collect();
                self.history_asked = true;
                self.route = Route::History;
            }
            Ok("lyrics") | Ok("full") | Ok("lyrics-ar") => {
                let ar = [
                    "يا ليل يا عين",
                    "قلبي معاك في كل مكان",
                    "وأنا مستني على الطريق",
                    "",
                    "هوا هوا هوا",
                    "خدني معاك بعيد",
                    "Baby, hold on to the night",
                    "يا ليل يا عين",
                ];
                let en = [
                    "When the city lights are fading out",
                    "I still hear you in the static",
                    "Every road I take leads back to you",
                    "",
                    "Hold on, hold on to the night",
                    "We were never meant to say goodbye",
                    "Turn it up and let the silence break",
                    "Hold on, hold on to the night",
                    "Running through the dark like it's daylight",
                ];
                let custom = std::env::var("RESONA_PREVIEW_LYRICS").unwrap_or_default();
                let custom: Vec<&str> = custom.split('|').filter(|l| !l.is_empty()).collect();
                let words: Vec<&str> = if !custom.is_empty() {
                    custom
                } else if std::env::var("RESONA_PREVIEW").as_deref() == Ok("lyrics-ar") {
                    ar.to_vec()
                } else {
                    en.to_vec()
                };
                self.pb.track = made_up.get(2).cloned();
                if real.is_some() {
                    // A made-up song shouldn't wear a real album's cover.
                    if let Some(al) = self.pb.track.as_mut().and_then(|t| t.album.as_mut()) {
                        al.images.clear();
                    }
                }
                if let Some(t) = self.pb.track.as_mut() {
                    if words.len() == ar.len() {
                        t.name = "HAWA / هوا".into();
                    }
                }
                let uri = self.pb.track.as_ref().map(|t| t.uri.clone()).unwrap_or_default();
                self.lyrics_req = uri.clone();
                self.lyrics = Some(Lyrics {
                    uri,
                    found: true,
                    lines: preview_lines(&words),
                    credit: vec![("LRCLIB".into(), "https://lrclib.net".into())],
                    ..Default::default()
                });
                if std::env::var("RESONA_PREVIEW_LYRICS_PLAIN").is_ok() {
                    if let Some(l) = &mut self.lyrics {
                        l.plain = words.iter().map(|w| w.to_string()).collect();
                        l.lines.clear();
                    }
                }
                // RESONA_PREVIEW_AT=<ms>: where in the song to be, playing on from there.
                if let Some(ms) = std::env::var("RESONA_PREVIEW_AT").ok().and_then(|v| v.parse().ok()) {
                    self.pb.position_ms = ms;
                    self.pb.playing = std::env::var("RESONA_PREVIEW_PAUSED").is_err();
                    self.pb.stamp = Instant::now();
                }
                if std::env::var("RESONA_PREVIEW").as_deref() == Ok("full") {
                    self.immersive = true; // no real full screen in a preview
                } else {
                    self.route = Route::Lyrics;
                }
            }
            _ => {}
        }
    }
}

/// Sample lyrics, timed word by word, 4 seconds a line. An empty line is a pause, the second line
/// after it has backing vocals and the one after that a second singer.
fn preview_lines(lines: &[&str]) -> Vec<LyricLine> {
    let lane = |text: &str, start: u64, len: u64| {
        let n = text.split_inclusive(' ').count() as u64;
        let words = text.split_inclusive(' ').enumerate().map(|(i, w)| {
            let at = |k: u64| start + len * k / n;
            Word { start: at(i as u64), end: at(i as u64 + 1), text: w.into() }
        });
        Lane { text: text.into(), words: words.collect() }
    };
    let mut at = 6000;
    let mut since = usize::MAX;
    let mut out = Vec::new();
    for l in lines {
        if l.is_empty() {
            at += 8000;
            since = 0;
            continue;
        }
        since = since.saturating_add(1);
        out.push(LyricLine {
            start: at,
            end: at + 3600,
            main: lane(l, at, 3200),
            back: (since == 2).then(|| lane("(never meant to)", at + 1800, 1600)),
            second: since == 3,
        });
        at += 4000;
    }
    out
}

// Made-up names for the sample data.
const TITLES: &[&str] = &[
    "Neon Harbor",
    "Slow Satellites",
    "Paper Lanterns",
    "Afterglow Avenue",
    "Velvet Static",
    "Northbound",
    "Copper Skies",
    "Silent Engines",
    "Golden Hour Loop",
    "Weightless",
    "City of Glass",
    "Low Orbit",
    "Polaroid Summer",
    "Echo Chamber",
    "Midnight Arcade",
    "Saltwater",
    "Hollow Bones",
    "First Light",
    "Distant Signals",
    "Lavender Haze Machine",
    "Overpass",
    "Quiet Riot of the Heart",
    "Cassette Dreams",
    "Undertow",
];
const ARTISTS: &[&str] = &[
    "Nova Lane",
    "The Hollows",
    "Iris Vale",
    "Kite Season",
    "Marlow Bay",
    "Static Gardens",
    "June Arrow",
    "Pale Comets",
];
const ALBUMS: &[&str] =
    &["Midnight Static", "Glass Houses", "Paper Moons", "Low Light", "Satellite Hearts", "Coastlines", "Night Bloom"];
