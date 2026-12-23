//! The interface: one `App` holding the UI state, drawn every frame. Each screen and
//! part of the window lives in its own module and adds its methods to `App`.

mod bidi;
mod header;
mod keybinds;
mod lyrics;
mod now_playing;
mod onboarding;
mod pages;
mod player;
mod preview;
mod settings;
mod sidebar;
mod soft;
pub(crate) mod theme;
mod tracks;
mod updates;
mod widgets;

use header::*;
use keybinds::{Action, Binding, Keybinds};
use now_playing::*;
use onboarding::*;
use pages::*;
use player::*;
use settings::*;
use sidebar::*;
use soft::*;
use theme::{ic, *};
use tracks::*;
use widgets::*;

use crate::config::{self, REDIRECT_URI, Settings};
use crate::model::{self, Album, Artist, Me, Playlist, Track};
use crate::spotify::{
    ArtistPage, CacheSizes, Card, Cmd, Collection, DesktopState, Edit, EngineInfo, EngineState, Ev, Handle, Home, Kind,
    LibraryMore, Lyrics, Playback, Repeat, SearchResults, Shelf, Shortcut,
};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, FontId, Frame, Galley, Id, Key, Margin, Painter, Pos2, Rect,
    Response, Sense, Stroke, Ui, Vec2, pos2, text::LayoutJob, vec2,
};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Home,
    Search,
    Liked,
    Playlist(String),
    Album(String),
    Artist(String),
    Settings,
    Lyrics,
    /// Everything saved, as a grid.
    Library,
    /// Music files on this PC.
    Local,
    /// Everything that plays next, to manage it.
    Queue,
    /// Songs played before.
    History,
}

impl Route {
    fn key(&self) -> Option<String> {
        match self {
            Route::Liked => Some("liked".into()),
            Route::Playlist(id) => Some(format!("playlist:{id}")),
            Route::Album(id) => Some(format!("album:{id}")),
            Route::Artist(id) => Some(format!("artist:{id}")),
            Route::Local => Some("local".into()),
            _ => None,
        }
    }
    fn from_key(key: &str) -> Option<Route> {
        let (k, id) = key.split_once(':').unwrap_or((key, ""));
        Some(match k {
            "liked" => Route::Liked,
            "local" => Route::Local,
            "history" => Route::History,
            "playlist" => Route::Playlist(id.into()),
            "album" => Route::Album(id.into()),
            "artist" => Route::Artist(id.into()),
            _ => return None,
        })
    }
}

enum Act {
    Immersive(bool),
    Fullscreen(bool),
    Go(Route),
    Back,
    Forward,
    Play {
        key: String,
        tracks: Vec<Track>,
        index: usize,
    },
    /// Play a collection by key, loading it first if needed.
    PlayKey(String),
    /// Change the songs of a playlist (by id).
    EditPlaylist(String, Edit),
    Cmd(Cmd),
}

/// How much of the layout fits the window's width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Fit {
    /// Everything, as laid out for a normal window.
    #[default]
    Full,
    /// The sidebar is folded to its rail, whatever the user chose.
    Rail,
    /// As `Rail`, and the player column is a bar along the bottom.
    Bar,
}

impl Fit {
    fn of(width: f32) -> Self {
        // Without these the page between the sidebar and the player would shrink to nothing.
        if width < 820.0 {
            Fit::Bar
        } else if width < 1040.0 {
            Fit::Rail
        } else {
            Fit::Full
        }
    }
}

enum Phase {
    Starting,
    Setup { input: String, error: Option<String> },
    Login { busy: bool, error: Option<String>, step: String },
    Ready,
}

pub struct App {
    be: Handle,
    rx: Receiver<Ev>,
    phase: Phase,
    fit: Fit,
    me: Option<Me>,
    library: Vec<Playlist>,
    library_loaded: bool,
    /// Saved albums and followed artists.
    library_more: LibraryMore,
    lib_filter: String,
    /// The library filter box is open, and wants focus.
    lib_search: bool,
    lib_focus: bool,
    side: SidePrefs,
    /// Library page: kind shown and filter text.
    lib_page_kind: Option<LibKind>,
    lib_page_q: String,
    /// Local music found on this PC, and the state of looking for it.
    local: Vec<Track>,
    local_loaded: bool,
    local_scanning: bool,
    local_requested: bool,
    local_q: String,
    /// Answer from the open "add folder" dialog.
    folder_pick: Option<Receiver<Option<std::path::PathBuf>>>,
    updater: crate::update::Updater,
    keybinds: Keybinds,
    /// The shortcut being recorded in Settings.
    recording: Option<Action>,
    settings_tab: SettingsTab,
    /// When to look for a new version next (unless updates are off).
    next_update_check: Instant,
    home: Option<Home>,
    /// Spotify's own home shelves, with the extra sign-in.
    shelves: Vec<Shelf>,
    desktop: DesktopState,
    /// Blurred copies of the last artists' pictures, by address.
    washes: Vec<(String, [egui::TextureHandle; 2])>,
    /// Heading of the shelf about to be drawn, if it scrolls (see `rail_head`).
    rail: Option<(Rect, Id)>,
    colls: HashMap<String, Collection>,
    artists: HashMap<String, ArtistPage>,
    artist_view: ArtistView,
    /// Every song per artist id, for the artist page's "All songs".
    artist_songs: HashMap<String, Vec<Track>>,
    artist_songs_requested: std::collections::HashSet<String>,
    /// Listening history, newest first, once asked for (see `page_history`).
    history: Vec<crate::history::Played>,
    history_asked: bool,
    history_filter: String,
    /// Last time unused cover art was freed.
    evicted_at: Instant,
    search_q: String,
    search_sent: String,
    search_edit: Option<Instant>,
    search: Option<SearchResults>,
    search_focus: bool,
    route: Route,
    back: Vec<Route>,
    fwd: Vec<Route>,
    requested: std::collections::HashSet<String>,
    pending_play: Option<String>,
    pb: Playback,
    saved: HashMap<String, bool>,
    toasts: Vec<(String, Instant)>,
    show_queue: bool,
    /// Lyrics of the current track, once looked up.
    lyrics: Option<Lyrics>,
    /// Track URI lyrics were last requested for.
    lyrics_req: String,
    /// Counts the lyrics received: a better set for the same song can follow the first.
    lyrics_serial: u64,
    sheet: Option<lyrics::Sheet>,
    /// Full-screen now-playing view.
    immersive: bool,
    /// Lyrics beside the cover in the full-screen view.
    immersive_lyrics: bool,
    /// Cover colours for the now-playing gradient: (art url, colours), plus the previous set and when it changed, for a crossfade.
    palette: Option<(String, Palette)>,
    palette_prev: Palette,
    palette_at: f64,
    /// What the full-screen controls are doing (see `Rest`).
    rest: Rest,
    /// Full-screen change to send to the window.
    fs_pending: Option<bool>,
    /// The window is in real full screen (only with the now-playing view).
    fullscreen: bool,
    seek_drag: Option<f32>,
    vol_before_mute: f32,
    profile_open: bool,
    last_scroll: f64,
    settings: Settings,
    client_id_input: String,
    engine: EngineInfo,
    key_input: String,
    cache_sizes: Option<CacheSizes>,
    acts: Vec<Act>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        theme::install_style(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        crate::art::ArtLoader::install(&cc.egui_ctx);
        #[cfg(windows)]
        crate::trim::watch(cc);
        // Previews never start the backend (it would take over the running player).
        let (be, rx) = if std::env::var("RESONA_PREVIEW").is_ok() {
            crate::spotify::dummy()
        } else {
            crate::spotify::start(cc.egui_ctx.clone())
        };
        let mut app = Self {
            be,
            rx,
            phase: Phase::Starting,
            fit: Fit::default(),
            me: None,
            library: Vec::new(),
            library_loaded: false,
            library_more: LibraryMore::default(),
            lib_filter: String::new(),
            lib_search: false,
            lib_focus: false,
            side: SidePrefs::load(),
            lib_page_kind: None,
            lib_page_q: String::new(),
            local: Vec::new(),
            local_loaded: false,
            local_scanning: false,
            local_requested: false,
            local_q: String::new(),
            folder_pick: None,
            updater: crate::update::Updater::new(cc.egui_ctx.clone()),
            keybinds: if std::env::var("RESONA_PREVIEW").is_ok() { Keybinds::default() } else { Keybinds::load() },
            recording: None,
            settings_tab: SettingsTab::default(),
            next_update_check: Instant::now() + Duration::from_secs(8),
            home: None,
            shelves: Vec::new(),
            desktop: DesktopState::Off,
            washes: Vec::new(),
            rail: None,
            colls: HashMap::new(),
            artists: HashMap::new(),
            artist_view: ArtistView::default(),
            artist_songs: HashMap::new(),
            artist_songs_requested: Default::default(),
            history: Vec::new(),
            history_asked: false,
            history_filter: String::new(),
            evicted_at: Instant::now(),
            search_q: String::new(),
            search_sent: String::new(),
            search_edit: None,
            search: None,
            search_focus: false,
            route: Route::Home,
            back: Vec::new(),
            fwd: Vec::new(),
            requested: Default::default(),
            pending_play: None,
            pb: Playback::default(),
            saved: HashMap::new(),
            toasts: Vec::new(),
            show_queue: true,
            lyrics: None,
            lyrics_req: String::new(),
            lyrics_serial: 0,
            sheet: None,
            immersive: false,
            immersive_lyrics: true,
            palette: None,
            palette_prev: DEFAULT_PALETTE,
            palette_at: -10.0,
            rest: Rest::default(),
            fs_pending: None,
            fullscreen: false,
            seek_drag: None,
            vol_before_mute: 0.6,
            profile_open: false,
            last_scroll: -1.0,
            settings: Settings::default(),
            client_id_input: String::new(),
            engine: EngineInfo::default(),
            key_input: String::new(),
            cache_sizes: None,
            acts: Vec::new(),
        };
        if std::env::var("RESONA_PREVIEW").is_ok() {
            app.preview();
        }
        app
    }

    fn drain(&mut self) {
        if std::env::var("RESONA_PREVIEW").is_ok() {
            while self.rx.try_recv().is_ok() {}
            return;
        }
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                Ev::NeedSetup => {
                    self.phase = Phase::Setup { input: String::new(), error: None };
                }
                Ev::NeedLogin => {
                    self.phase = Phase::Login { busy: false, error: None, step: String::new() };
                    self.reset_data();
                }
                Ev::LoggingIn(step) => {
                    if !matches!(self.phase, Phase::Ready) {
                        self.phase = Phase::Login { busy: true, error: None, step };
                    }
                }
                Ev::LoginFailed(e) => {
                    self.phase = Phase::Login { busy: false, error: Some(e), step: String::new() };
                }
                Ev::Settings(st) => {
                    self.client_id_input = st.client_id.clone();
                    self.settings = st;
                }
                Ev::Engine(e) => {
                    if e.state == EngineState::Ready && self.engine.state != EngineState::Ready {
                        self.key_input.clear();
                    }
                    self.engine = e;
                }
                Ev::CacheInfo(c) => self.cache_sizes = Some(c),
                Ev::Ready(me) => {
                    self.me = Some(me);
                    self.phase = Phase::Ready;
                }
                Ev::Library(l) => {
                    self.library = l;
                    self.library_loaded = true;
                }
                Ev::Home(h) => self.home = Some(h),
                Ev::Shelves(s) => self.shelves = s,
                Ev::Desktop(d) => {
                    self.desktop = d;
                    if d != DesktopState::On {
                        self.shelves.clear();
                    } else {
                        // Ask again for pages that couldn't load, or had less to show, without it.
                        self.requested.retain(|k| !k.starts_with("playlist:") && !k.starts_with("artist:"));
                    }
                }
                Ev::LibraryMore(m) => self.library_more = m,
                Ev::Local(t) => self.set_local(t),
                Ev::Collection(c) => {
                    let key = c.key.clone();
                    let ready = !c.tracks.is_empty();
                    self.colls.insert(key.clone(), c);
                    if ready && self.pending_play.as_deref() == Some(key.as_str()) {
                        self.pending_play = None;
                        self.play_key(&key);
                    }
                }
                Ev::CollectionMore { key, tracks, complete } => {
                    if let Some(c) = self.colls.get_mut(&key) {
                        c.tracks.extend(tracks);
                        c.complete = complete;
                    }
                }
                Ev::Artist(a) => {
                    let key = format!("artist:{}", a.artist.id);
                    self.artists.insert(key.clone(), a);
                    if self.pending_play.as_deref() == Some(key.as_str()) {
                        self.pending_play = None;
                        self.play_key(&key);
                    }
                }
                Ev::ArtistSongs(id, songs) => {
                    self.artist_songs.insert(id, songs);
                }
                Ev::History(list) => self.history = list,
                Ev::Played(p) => {
                    if self.history_asked {
                        self.history.insert(0, p);
                    }
                }
                Ev::Search(r) => {
                    if r.query == self.search_sent {
                        self.search = Some(r);
                    }
                }
                Ev::Playback(p) => self.pb = p,
                Ev::Saved(id, s) => {
                    self.saved.insert(id, s);
                    self.colls.remove("liked");
                    self.requested.remove("liked");
                    if self.route == Route::Liked {
                        self.request(&Route::Liked);
                    }
                }
                Ev::Toast(t) => self.toasts.push((t, Instant::now())),
                Ev::Lyrics(l) => {
                    if l.uri == self.lyrics_req {
                        self.lyrics = Some(l);
                        self.lyrics_serial += 1;
                    }
                }
            }
        }
    }

    fn reset_data(&mut self) {
        self.me = None;
        self.library.clear();
        self.library_loaded = false;
        self.home = None;
        self.shelves.clear();
        self.colls.clear();
        self.artists.clear();
        self.search = None;
        self.requested.clear();
        self.route = Route::Home;
        self.back.clear();
        self.fwd.clear();
    }

    fn request(&mut self, r: &Route) {
        let Some(key) = r.key() else { return };
        if !self.requested.insert(key) {
            return;
        }
        self.be.send(match r.clone() {
            Route::Liked => Cmd::Liked,
            Route::Playlist(id) => {
                let snap = self.library.iter().find(|p| p.id == id).map(|p| p.snapshot_id.clone());
                Cmd::Playlist(id, snap)
            }
            Route::Album(id) => Cmd::Album(id),
            Route::Artist(id) => Cmd::Artist(id),
            _ => return,
        });
    }

    fn go(&mut self, r: Route) {
        if r == self.route {
            return;
        }
        self.request(&r);
        if r == Route::Search {
            self.search_focus = true;
        }
        if r == Route::Settings {
            self.be.send(Cmd::CacheInfo);
        }
        let old = std::mem::replace(&mut self.route, r);
        self.back.push(old);
        self.fwd.clear();
    }

    fn tracks_for(&self, key: &str) -> Option<Vec<Track>> {
        if key.starts_with("artist:") {
            return self.artists.get(key).map(|a| a.top.clone());
        }
        self.colls.get(key).map(|c| c.tracks.clone())
    }

    fn play_key(&mut self, key: &str) {
        match self.tracks_for(key) {
            Some(t) if !t.is_empty() => {
                // The backend picks a random start when shuffle is on.
                self.be.send(Cmd::Play { key: key.to_owned(), tracks: t, index: crate::spotify::ANY_INDEX });
            }
            _ => {
                self.pending_play = Some(key.to_owned());
                if let Some(r) = Route::from_key(key) {
                    self.requested.remove(key);
                    self.request(&r);
                }
            }
        }
    }

    fn apply(&mut self) {
        for a in std::mem::take(&mut self.acts) {
            match a {
                // The now-playing view; leaving it also leaves full screen.
                Act::Immersive(on) => {
                    self.immersive = on;
                    if !on && self.fullscreen {
                        self.fullscreen = false;
                        self.fs_pending = Some(false);
                    }
                }
                // Real full screen, always with the now-playing view.
                Act::Fullscreen(on) => {
                    if on != self.fullscreen {
                        self.fullscreen = on;
                        self.fs_pending = Some(on);
                    }
                    if on {
                        self.immersive = true;
                    }
                }
                Act::Go(r) => {
                    self.immersive = false;
                    if self.fullscreen {
                        self.fullscreen = false;
                        self.fs_pending = Some(false);
                    }
                    self.go(r)
                }
                Act::Back => {
                    if let Some(r) = self.back.pop() {
                        let old = std::mem::replace(&mut self.route, r);
                        self.fwd.push(old);
                    }
                }
                Act::Forward => {
                    if let Some(r) = self.fwd.pop() {
                        let old = std::mem::replace(&mut self.route, r);
                        self.back.push(old);
                    }
                }
                Act::Play { key, tracks, index } => self.be.send(Cmd::Play { key, tracks, index }),
                Act::PlayKey(k) => self.play_key(&k),
                Act::EditPlaylist(id, edit) => {
                    // Shown right away; the backend sends the playlist again once it's saved, or
                    // if it couldn't be.
                    if let Some(c) = self.colls.get_mut(&format!("playlist:{id}")) {
                        edit.apply(c);
                    }
                    let title = self.library.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_default();
                    self.be.send(Cmd::EditPlaylist { id, title, edit });
                }
                Act::Cmd(c) => self.be.send(c),
            }
        }
    }

    fn is_ctx(&self, key: &str) -> bool {
        self.pb.context.as_deref() == Some(key)
    }

    /// Whether the signed-in user may change this playlist's songs.
    fn can_edit(&self, id: &str) -> bool {
        let me = self.me.as_ref().map(|m| m.id.as_str()).unwrap_or("");
        self.library.iter().any(|p| p.id == id && p.editable_by(me))
    }

    fn cur_uri(&self) -> Option<String> {
        self.pb.track.as_ref().map(|t| t.uri.clone())
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // While a shortcut is being recorded in Settings, keys go there instead.
        if self.recording.is_some() {
            if self.route != Route::Settings {
                self.recording = None;
            }
            return;
        }
        let typing = ctx.memory(|m| m.focused().is_some());
        let (actions, mouse_back, mouse_fwd, esc) = ctx.input(|i| {
            (
                self.keybinds.pressed(i, typing),
                i.pointer.button_pressed(egui::PointerButton::Extra1),
                i.pointer.button_pressed(egui::PointerButton::Extra2),
                i.key_pressed(Key::Escape),
            )
        });
        if mouse_back {
            self.acts.push(Act::Back);
        }
        if mouse_fwd {
            self.acts.push(Act::Forward);
        }
        if self.immersive && esc {
            self.acts.push(Act::Immersive(false));
        }
        for a in actions {
            self.run_action(a);
        }
    }

    fn run_action(&mut self, a: Action) {
        let cmd = |s: &mut Self, c: Cmd| s.acts.push(Act::Cmd(c));
        match a {
            Action::PlayPause => cmd(self, Cmd::TogglePause),
            Action::Next => cmd(self, Cmd::Next),
            Action::Previous => cmd(self, Cmd::Prev),
            Action::SeekForward | Action::SeekBack => {
                let Some(dur) = self.pb.track.as_ref().map(|t| t.duration_ms) else { return };
                let now = self.pb.position_now();
                let to = if a == Action::SeekForward {
                    (now + 10_000).min(dur.saturating_sub(500))
                } else {
                    now.saturating_sub(10_000)
                };
                cmd(self, Cmd::Seek(to));
            }
            Action::VolumeUp => cmd(self, Cmd::Volume((self.pb.volume + 0.05).min(1.0))),
            Action::VolumeDown => cmd(self, Cmd::Volume((self.pb.volume - 0.05).max(0.0))),
            Action::Mute => {
                if self.pb.volume > 0.001 {
                    self.vol_before_mute = self.pb.volume;
                    cmd(self, Cmd::Volume(0.0));
                } else {
                    cmd(self, Cmd::Volume(self.vol_before_mute.max(0.05)));
                }
            }
            Action::Shuffle => cmd(self, Cmd::Shuffle(!self.pb.shuffle)),
            Action::Repeat => {
                let next = match self.pb.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                };
                cmd(self, Cmd::Repeat(next));
            }
            Action::Like => {
                if let Some(id) = self.pb.track.as_ref().map(|t| t.id.clone()).filter(|id| !id.is_empty()) {
                    let saved = self.saved.get(&id).copied().unwrap_or(false);
                    cmd(self, Cmd::SetSaved(id, !saved));
                }
            }
            Action::Search => {
                self.search_focus = true;
                self.acts.push(Act::Go(Route::Search));
            }
            Action::Back => self.acts.push(Act::Back),
            Action::Forward => self.acts.push(Act::Forward),
            Action::ToggleSidebar => {
                let on = !self.side.collapsed;
                self.set_collapsed(on);
            }
            Action::ToggleQueue => self.show_queue = !self.show_queue,
            Action::Lyrics => {
                self.acts.push(if self.route == Route::Lyrics { Act::Back } else { Act::Go(Route::Lyrics) })
            }
            Action::NowPlaying => self.acts.push(Act::Immersive(!self.immersive)),
            Action::Fullscreen => self.acts.push(Act::Fullscreen(!self.fullscreen)),
            Action::Settings => self.acts.push(Act::Go(Route::Settings)),
            Action::Queue => self.acts.push(Act::Go(Route::Queue)),
            Action::History => self.acts.push(Act::Go(Route::History)),
        }
    }

    fn main_area(&mut self, ui: &mut Ui) {
        let full = ui.max_rect();
        let body_rect = Rect::from_min_max(pos2(full.left(), full.top() + 2.0), full.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(body_rect), |ui| {
            let salt = format!("{:?}", self.route);
            let mut area = egui::ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]);
            // Preview only: start scrolled down, to check the lower part of a page.
            if let Some(y) = std::env::var("RESONA_PREVIEW_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
                area = area.vertical_scroll_offset(y);
            }
            area.show(ui, |ui| {
                Frame::new().inner_margin(Margin { left: 28, right: 20, top: 4, bottom: 28 }).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    match self.route.clone() {
                        Route::Home => self.page_home(ui),
                        Route::Settings => self.page_settings(ui),
                        Route::Lyrics => self.page_lyrics(ui),
                        Route::Library => self.page_library(ui),
                        Route::Local => self.page_local(ui),
                        Route::Queue => self.page_queue(ui),
                        Route::History => self.page_history(ui),
                        Route::Search => self.page_search(ui),
                        Route::Artist(id) => self.page_artist(ui, &id),
                        r => {
                            let key = r.key().unwrap_or_default();
                            self.page_collection(ui, &key)
                        }
                    }
                });
            });
        });
    }

    fn toasts(&mut self, ctx: &egui::Context) {
        self.toasts.retain(|(_, t)| t.elapsed() < Duration::from_millis(3500));
        let Some((msg, _)) = self.toasts.last() else { return };
        let screen = ctx.content_rect();
        egui::Area::new(Id::unique("toast"))
            .order(egui::Order::Tooltip)
            .anchor(Align2::CENTER_BOTTOM, vec2(-60.0, -28.0))
            .interactable(false)
            .show(ctx, |ui| {
                Frame::new().fill(ACCENT).corner_radius(8).inner_margin(Margin::symmetric(16, 10)).show(ui, |ui| {
                    ui.set_max_width(screen.width() * 0.5);
                    ui.label(egui::RichText::new(msg).font(semi(14.0)).color(ON_ACCENT));
                });
            });
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.drain();
        let ctx = ui.ctx().clone();
        // Let go of cover art that hasn't been on screen for two minutes.
        if self.evicted_at.elapsed() > Duration::from_secs(10) {
            self.evicted_at = Instant::now();
            crate::art::evict_unused(&ctx, Duration::from_secs(120));
        }
        self.auto_update(&ctx);
        self.fit = Fit::of(ctx.content_rect().width());
        let ready = matches!(self.phase, Phase::Ready);
        if ready && self.immersive {
            self.shortcuts(&ctx);
            self.want_lyrics();
            egui::CentralPanel::no_frame().show(ui, |ui| self.immersive_view(ui));
            if !self.fullscreen {
                resize_edges(&ctx);
            }
            self.toasts(&ctx);
            self.apply();
            self.send_fullscreen(&ctx);
            return;
        }
        egui::Panel::top("titlebar")
            .show_separator_line(false)
            .resizable(false)
            .exact_size(if ready { HEADER_H } else { TITLE_H })
            .frame(Frame::NONE)
            .show(ui, |ui| if ready { self.header(ui) } else { title_bar(ui, 0.0) });
        resize_edges(&ctx);
        match self.phase {
            Phase::Starting => {
                egui::CentralPanel::no_frame().show(ui, |ui| {
                    let r = ui.max_rect();
                    ui.painter().rect_filled(r, 0.0, BG);
                    logo(ui, r.center(), 26.0);
                });
                return;
            }
            Phase::Setup { .. } => {
                self.setup_screen(ui);
                return;
            }
            Phase::Login { .. } => {
                self.login_screen(ui);
                return;
            }
            Phase::Ready => {}
        }
        self.shortcuts(&ctx);
        self.want_lyrics();

        // Hover effects pause while the wheel moves content (see `hover_ok`).
        let now = ctx.input(|i| i.time);
        // Touchpads can send a trickle of tiny scroll events while fingers rest on them, so only
        // real movement counts, and moving the pointer brings hover back at once.
        let (scrolled, moved) = ctx.input(|i| (i.smooth_scroll_delta.length() > 1.0, i.pointer.delta() != Vec2::ZERO));
        if scrolled {
            self.last_scroll = now;
        } else if moved {
            self.last_scroll = f64::NEG_INFINITY;
        }
        let scrolling = now - self.last_scroll < 0.15;
        ctx.data_mut(|d| d.insert_temp(Id::unique("resona-scrolling"), scrolling));
        if scrolling {
            ctx.request_repaint_after(Duration::from_millis(160));
        }

        egui::Panel::left("sidebar")
            .show_separator_line(false)
            .resizable(false)
            .exact_size(self.side_w())
            .frame(Frame::new().fill(SIDEBAR))
            .show(ui, |ui| self.sidebar(ui));
        if self.fit == Fit::Bar {
            egui::Panel::bottom("player-bar")
                .show_separator_line(false)
                .resizable(false)
                .exact_size(PLAYER_BAR_H)
                .frame(Frame::new().fill(PANEL))
                .show(ui, |ui| self.player_bar(ui));
        } else {
            egui::Panel::right("player")
                .show_separator_line(false)
                .resizable(false)
                .exact_size(PLAYER_W)
                .frame(Frame::new().fill(BG).inner_margin(Margin { left: 0, right: 20, top: 2, bottom: 20 }))
                .show(ui, |ui| self.player_panel(ui));
        }
        egui::CentralPanel::no_frame().frame(Frame::new().fill(BG)).show(ui, |ui| self.main_area(ui));

        // Preview only: an open context menu, to check its size.
        if std::env::var("RESONA_PREVIEW_MENU").is_ok() {
            egui::Popup::new(
                Id::unique("preview-menu"),
                ctx.clone(),
                pos2(160.0, 430.0),
                egui::LayerId::new(egui::Order::Foreground, Id::unique("preview-menu-layer")),
            )
            .open(true)
            .kind(egui::PopupKind::Menu)
            .show(|ui| {
                menu_item(ui, ic::PLAY, "Play");
                menu_item(ui, ic::SHUFFLE, "Shuffle play");
                menu_item(ui, ic::PIN, "Pin to top");
                menu_item(ui, ic::COPY, "Copy link");
            });
        }
        self.toasts(&ctx);
        self.apply();
        self.send_fullscreen(&ctx);
    }

    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        BG.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self) {
        self.be.send(Cmd::Quit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever the width, the page keeps enough room to be used.
    #[test]
    fn the_page_always_has_room() {
        for w in (480..2600).step_by(10) {
            let w = w as f32;
            let page = match Fit::of(w) {
                Fit::Full => w - SIDEBAR_W - PLAYER_W,
                Fit::Rail => w - SIDEBAR_RAIL - PLAYER_W,
                Fit::Bar => w - SIDEBAR_RAIL,
            };
            assert!(page >= 400.0, "{page} left at {w}");
        }
    }
}
