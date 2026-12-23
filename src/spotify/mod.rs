//! Backend: one tokio runtime on its own thread.
//! - Browsing (library, search, home) goes through the Web API with the user's own developer app.
//! - What that API leaves out (Spotify's home shelves and playlists, artist banners) comes from the
//!   services its desktop app uses, if the user signs in for it (see `desktop.rs`).
//! - Audio is played by Spotify Soloist (see `soloist.rs`), driven over its local WebSocket,
//!   or by the local file player (see `local.rs`).
//!
//! The UI talks to it with `Cmd` and gets `Ev` back.

mod api;
mod auth;
mod backend;
mod desktop;
mod edit;
mod lyrics;
mod proto;
mod radio;

pub use backend::ANY_INDEX;
pub use desktop::{ArtistExtra, Card, DesktopState, Shelf};
pub use edit::Edit;

use api::*;
use auth::*;
use backend::*;
use desktop::Desktop;

use crate::config::{self, REDIRECT_URI, Settings};
use crate::lineup::{self, Change, Lineup};
use crate::local::{self, PlayerCmd};
use crate::model::{self, Album, Artist, ArtistRef, Me, Playlist, Track};
use crate::soloist::{self, Engine, EngineEv};
use anyhow::{Context as _, Result, anyhow};
use eframe::egui;
use librespot_oauth::OAuthClientBuilder;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Playlist,
    Album,
    Liked,
}

pub enum Cmd {
    SaveClientId(String),
    SaveSoloistKey(String),
    Login,
    Logout,
    /// Sign in for Spotify's own shelves, playlists and artist banners.
    DesktopLogin,
    /// Stop waiting for that sign-in.
    DesktopCancel,
    DesktopLogout,
    Home,
    Liked,
    /// Playlist id and the snapshot id from the library list, if known.
    Playlist(String, Option<String>),
    Album(String),
    Artist(String),
    /// Every song on an artist's releases.
    ArtistSongs(String),
    Search(String),
    /// Play `tracks[index]`; `key` names the context ("playlist:ID", "album:ID", "liked", ...).
    Play {
        key: String,
        tracks: Vec<Track>,
        index: usize,
    },
    /// Play the i-th queued track now.
    JumpQueue(usize),
    /// Play the j-th track of "next from" now.
    JumpNext(usize),
    Enqueue(Track),
    PlayNext(Track),
    Dequeue(usize),
    /// Remove the j-th track of "next from" for this run of the list.
    RemoveNext(usize),
    QueueTop(usize),
    /// Move queue item up (false) or down (true).
    QueueMove(usize, bool),
    ClearQueue,
    /// Move queue item `.0` to position `.1`.
    QueueMoveTo(usize, usize),
    /// Move the j-th track of "next from" to the front of the queue.
    NextToQueue(usize),
    /// Send the whole listening history (answered with `Ev::History`).
    History,
    ClearHistory,
    /// Forget the play that started at this time (Unix seconds).
    ForgetPlay(u64),
    /// Find audio files in these folders (answered with `Ev::Local`).
    LocalScan(Vec<String>),
    /// Look up lyrics for a track (answered with `Ev::Lyrics`).
    Lyrics(Track),
    TogglePause,
    /// Play or pause, whichever it isn't doing already.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    SetPlaying(bool),
    /// Move playback from another device to this PC.
    PlayHere,
    Next,
    Prev,
    Seek(u64),
    Volume(f32),
    Shuffle(bool),
    Repeat(Repeat),
    SetSaved(String, bool),
    /// Change the songs of a playlist (`title` is for messages).
    EditPlaylist {
        id: String,
        title: String,
        edit: Edit,
    },
    ApplySettings(Settings),
    CacheInfo,
    ClearCache,
    RestartEngine,
    UpdateEngine,
    Repair,
    Quit,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Collection {
    pub key: String,
    pub kind: Option<Kind>,
    pub id: String,
    pub uri: String,
    pub snapshot: String,
    pub title: String,
    pub description: String,
    pub owner: String,
    pub artists: Vec<ArtistRef>,
    pub year: String,
    pub image: Option<String>,
    pub tracks: Vec<Track>,
    pub total: u32,
    pub complete: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub recent: Vec<Track>,
    pub top_tracks: Vec<Track>,
    pub top_artists: Vec<Artist>,
    pub albums: Vec<Album>,
    /// Top tracks over all time.
    pub all_time: Vec<Track>,
    /// Albums, playlists and artists played lately, newest first.
    pub jump: Vec<Shortcut>,
    /// Unix seconds when the slow-changing parts (tops, albums) were fetched.
    pub slow_at: u64,
}

/// The rest of the library beside playlists.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LibraryMore {
    pub albums: Vec<Album>,
    pub artists: Vec<Artist>,
}

/// Song lyrics: `lines` when they're timed, else `plain`.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lyrics {
    pub uri: String,
    pub found: bool,
    pub instrumental: bool,
    pub lines: Vec<LyricLine>,
    pub plain: Vec<String>,
    /// Where they're from: names and links.
    pub credit: Vec<(String, String)>,
    /// Which lookup found these (see `lyrics.rs`).
    pub lookup: u32,
    /// Not every service could be asked.
    pub incomplete: bool,
    /// Timed lines as saved before 0.5.3: (start ms, line).
    #[serde(skip_serializing)]
    pub synced: Vec<(u64, String)>,
}

/// A timed line; times are in milliseconds.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LyricLine {
    pub start: u64,
    /// 0 if it isn't known.
    pub end: u64,
    pub main: Lane,
    /// Backing vocals sung along with it.
    pub back: Option<Lane>,
    /// Sung by the second of two singers.
    pub second: bool,
}

/// Text, and the times of its words if they're known (their texts joined are the whole text).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lane {
    pub text: String,
    pub words: Vec<Word>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Word {
    pub start: u64,
    pub end: u64,
    pub text: String,
}

/// A place to jump back into: "album:ID", "playlist:ID", "artist:ID" or "liked".
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcut {
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub image: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtistPage {
    pub artist: Artist,
    pub top: Vec<Track>,
    pub albums: Vec<Album>,
    /// Only with the extra Spotify sign-in.
    pub extra: ArtistExtra,
}

#[derive(Clone, Default)]
pub struct SearchResults {
    pub query: String,
    pub tracks: Vec<Track>,
    pub artists: Vec<Artist>,
    pub albums: Vec<Album>,
    pub playlists: Vec<Playlist>,
}

#[derive(Clone, Copy, Default)]
pub struct CacheSizes {
    pub audio: u64,
    pub images: u64,
    pub data: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum EngineState {
    #[default]
    Off,
    NeedKey,
    Downloading,
    Starting,
    /// Running, waiting for the user to pick "Resona" in a Spotify app.
    Unpaired,
    Ready,
    Failed(String),
}

#[derive(Clone, Default)]
pub struct EngineInfo {
    pub state: EngineState,
    pub version: String,
}

#[derive(Clone)]
pub struct Playback {
    pub track: Option<Track>,
    pub playing: bool,
    pub loading: bool,
    pub position_ms: u64,
    pub stamp: Instant,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub volume: f32,
    pub context: Option<String>,
    /// Tracks the user queued.
    pub queue: Vec<Track>,
    /// The rest of the list being played.
    pub upcoming: Vec<Track>,
    /// Spotify's autoplay suggestions (after a single song, or when the list ends).
    pub autoplay: Vec<Track>,
    /// Started from a single song; autoplay follows it.
    pub radio: bool,
    /// How many tracks are left in the list (`upcoming` holds only the first of them).
    pub rest_total: usize,
    /// Another device (a phone, say) is the one playing: what's shown is what plays there.
    pub elsewhere: bool,
    /// Which device that is, when Spotify says.
    pub remote: Option<Device>,
}

/// A Spotify Connect device other than this PC.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Device {
    pub name: String,
    /// Spotify's word for it, in lower case: "smartphone", "computer", "speaker", "tv", ...
    pub kind: String,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            track: None,
            playing: false,
            loading: false,
            position_ms: 0,
            stamp: Instant::now(),
            shuffle: false,
            repeat: Repeat::Off,
            volume: 0.6,
            context: None,
            queue: Vec::new(),
            upcoming: Vec::new(),
            autoplay: Vec::new(),
            radio: false,
            rest_total: 0,
            elsewhere: false,
            remote: None,
        }
    }
}

impl Playback {
    pub fn position_now(&self) -> u64 {
        self.position_exact() as u64
    }

    /// The position in milliseconds, with fractions of them (for animations).
    pub fn position_exact(&self) -> f64 {
        let mut p = self.position_ms as f64;
        if self.playing && !self.loading {
            p += self.stamp.elapsed().as_secs_f64() * 1000.0;
        }
        let dur = self.track.as_ref().map(|t| t.duration_ms).unwrap_or(0);
        if dur > 0 { p.min(dur as f64) } else { p }
    }
}

pub enum Ev {
    /// The whole listening history, newest first.
    History(Vec<crate::history::Played>),
    /// A song just counted as played.
    Played(crate::history::Played),
    NeedSetup,
    NeedLogin,
    LoggingIn(String),
    LoginFailed(String),
    Ready(Me),
    Settings(Settings),
    Engine(EngineInfo),
    CacheInfo(CacheSizes),
    Library(Vec<Playlist>),
    /// Saved albums and followed artists, for the sidebar library.
    LibraryMore(LibraryMore),
    /// Audio files found on this PC.
    Local(Vec<Track>),
    Home(Home),
    /// Spotify's own home shelves.
    Shelves(Vec<Shelf>),
    /// Whether the extra Spotify sign-in is there.
    Desktop(DesktopState),
    Collection(Collection),
    CollectionMore {
        key: String,
        tracks: Vec<Track>,
        complete: bool,
    },
    Artist(ArtistPage),
    ArtistSongs(String, Vec<Track>),
    Search(SearchResults),
    Playback(Playback),
    Saved(String, bool),
    Toast(String),
    Lyrics(Lyrics),
}

#[derive(Clone)]
pub struct Handle {
    tx: UnboundedSender<Cmd>,
}

impl Handle {
    pub fn send(&self, c: Cmd) {
        let _ = self.tx.send(c);
    }
}

/// A handle that goes nowhere, for layout previews (no backend, so no Soloist).
pub fn dummy() -> (Handle, std::sync::mpsc::Receiver<Ev>) {
    let (tx, _rx) = unbounded_channel();
    let (_etx, erx) = std::sync::mpsc::channel();
    (Handle { tx }, erx)
}

pub fn start(ctx: egui::Context) -> (Handle, std::sync::mpsc::Receiver<Ev>) {
    let (tx, rx) = unbounded_channel();
    let (etx, erx) = std::sync::mpsc::channel();
    #[cfg(target_os = "linux")]
    let cmds = tx.clone();
    std::thread::Builder::new()
        .name("resona-backend".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("tokio runtime");
            #[cfg_attr(not(target_os = "linux"), allow(unused_mut))]
            let mut backend = Backend::new(ctx.clone(), etx);
            #[cfg(target_os = "linux")]
            {
                backend.mpris = Some(crate::mpris::Mpris::start(cmds, ctx.clone()));
            }
            rt.block_on(backend.run(rx));
            #[cfg(target_os = "linux")]
            if crate::mpris::quit_requested() {
                crate::mpris::finish_quit(&ctx);
            }
        })
        .expect("spawn backend");
    (Handle { tx }, erx)
}
