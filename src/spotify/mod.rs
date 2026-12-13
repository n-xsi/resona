//! Backend: one tokio runtime on its own thread.
//! - Browsing (library, search, home) goes through the Web API with the user's own developer app.
//! - Audio is played by Spotify Soloist (see `soloist.rs`), driven over its local WebSocket,
//!   or by the local file player (see `local.rs`).
//!
//! The UI talks to it with `Cmd` and gets `Ev` back.

mod api;
mod auth;
mod backend;
mod lyrics;
mod radio;

pub use backend::ANY_INDEX;

use api::*;
use auth::*;
use backend::*;
use lyrics::*;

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
    Next,
    Prev,
    Seek(u64),
    Volume(f32),
    Shuffle(bool),
    Repeat(Repeat),
    SetSaved(String, bool),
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

/// Song lyrics. `synced` holds (start ms, line) when timed lyrics exist.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lyrics {
    pub uri: String,
    pub found: bool,
    pub instrumental: bool,
    pub synced: Vec<(u64, String)>,
    pub plain: Vec<String>,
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
        }
    }
}

impl Playback {
    pub fn position_now(&self) -> u64 {
        let mut p = self.position_ms;
        if self.playing && !self.loading {
            p += self.stamp.elapsed().as_millis() as u64;
        }
        let dur = self.track.as_ref().map(|t| t.duration_ms).unwrap_or(0);
        if dur > 0 { p.min(dur) } else { p }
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
    std::thread::Builder::new()
        .name("resona-backend".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("tokio runtime");
            rt.block_on(Backend::new(ctx, etx).run(rx));
        })
        .expect("spawn backend");
    (Handle { tx }, erx)
}
