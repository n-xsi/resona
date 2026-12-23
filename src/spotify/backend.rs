//! The backend task: owns the player engines and the queue, and answers the UI's commands.

use super::*;

/// Index meaning "start anywhere": a random track when shuffle is on, else the first.
pub const ANY_INDEX: usize = usize::MAX;

pub(crate) fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub(crate) enum Internal {
    TrackInfo(Track),
    /// A local file finished (or failed); the number says which play it was.
    LocalEnded(u64, Option<String>),
    Paired(Result<()>),
    /// Radio songs for the lineup started as number `.0`.
    Radio(u64, Vec<Track>),
    /// Spotify's own recently played list, to fill in the history.
    Recent(Vec<crate::history::Played>),
    /// Which device is playing (see `Backend::check_device`).
    Device(std::result::Result<Option<Device>, String>),
}

pub(crate) struct Backend {
    pub(crate) api: Api,
    pub(crate) settings: Settings,
    pub(crate) engine: Engine,
    pub(crate) eng_rx: UnboundedReceiver<EngineEv>,
    pub(crate) int_tx: UnboundedSender<Internal>,
    pub(crate) int_rx: UnboundedReceiver<Internal>,
    pub(crate) info: EngineInfo,
    pub(crate) pb: Playback,
    /// Full track objects seen in lists, by URI; Soloist's own track info is sparser.
    pub(crate) known: HashMap<String, Track>,
    /// Last home refresh.
    pub(crate) home_at: Option<Instant>,
    /// What plays next (see lineup.rs).
    pub(crate) lineup: Lineup,
    /// Spotify's autoplay suggestions from the last queue report.
    pub(crate) autoplay: Vec<Track>,
    /// Old entries in Spotify's own queue (Resona never adds there); cleared on the next play.
    pub(crate) stale_queue: usize,
    /// When set, re-send the lineup at this time (Spotify drifted off it).
    pub(crate) fix_at: Option<Instant>,
    /// Soloist was asked whether it's still the device playing before the lineup is re-sent:
    /// another device taking over also looks like Spotify drifting off it.
    pub(crate) fix_asked: bool,
    /// Since when another device has been the one playing (see `set_active`).
    pub(crate) away_since: Option<Instant>,
    /// When Spotify was last asked which device that is, whether it's still answering, and
    /// whether it refused the last time.
    pub(crate) device_at: Option<Instant>,
    pub(crate) device_busy: bool,
    pub(crate) device_failed: bool,
    /// Our next track, put in Spotify's queue so it follows the current one without a gap.
    pub(crate) handoff: Option<String>,
    /// The current track isn't part of the lineup (autoplay or another app).
    pub(crate) foreign_now: bool,
    /// Volume reports are ignored while the queue is flushed with the volume down.
    pub(crate) flushing: bool,
    pub(crate) quitting: bool,
    pub(crate) crashes: Vec<Instant>,
    /// Player for music files on this PC.
    pub(crate) local: local::Player,
    /// The current track is a local file (Spotify's reports are ignored meanwhile).
    pub(crate) local_now: bool,
    /// Counts local plays, to match "ended" reports to the play they belong to.
    pub(crate) local_gen: u64,
    /// The local file finished with nothing after it; play starts it again.
    pub(crate) local_done: bool,
    /// Counts lineups started, so late radio results for an old one are dropped.
    pub(crate) radio_gen: u64,
    /// Radio songs are being fetched.
    pub(crate) radio_busy: bool,
    /// Soloist reported it has nothing playing (the last song ended).
    pub(crate) idle: bool,
    /// Listening history, newest first (see `crate::history`).
    pub(crate) history: Vec<crate::history::Played>,
    /// The current play is already in the history.
    pub(crate) heard: bool,
    /// When the current play started (Unix seconds).
    pub(crate) play_at: u64,
    /// Spotify's recently played list was merged into the history this run.
    pub(crate) history_synced: bool,
    /// Playlist changes, made one after another by `Api::edit_playlists`.
    pub(crate) edits: UnboundedSender<edit::Job>,
    /// Media keys and the desktop's player controls.
    #[cfg(target_os = "linux")]
    pub(crate) mpris: Option<crate::mpris::Mpris>,
}

/// How long before a song ends our next one is put in Spotify's queue.
const HANDOFF_MS: u64 = 10_000;
/// Another device playing this long has taken over (see `Backend::note_elsewhere`).
const AWAY: Duration = Duration::from_secs(3);
/// While another device plays, Spotify is asked which one it is this often, or this often after
/// it refused (see `Backend::check_device`).
const DEVICE_EVERY: Duration = Duration::from_secs(15);
const DEVICE_RETRY: Duration = Duration::from_secs(300);

impl Backend {
    pub(crate) fn new(ctx: egui::Context, tx: std::sync::mpsc::Sender<Ev>) -> Self {
        let settings = Settings::load();
        let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().unwrap_or_default();
        let web = load_web_login();
        let refresh = if web.client_id == settings.client_id { web.refresh_token } else { String::new() };
        let (eng_tx, eng_rx) = unbounded_channel();
        let (int_tx, int_rx) = unbounded_channel();
        let pb = Playback { volume: settings.volume.clamp(0.0, 1.0), shuffle: settings.shuffle, ..Default::default() };
        let ended_tx = int_tx.clone();
        let local = local::Player::start(move |n, err| {
            let _ = ended_tx.send(Internal::LocalEnded(n, err));
        });
        local.send(PlayerCmd::Volume(pb.volume));
        Self {
            api: Api {
                http,
                tok: Arc::new(tokio::sync::Mutex::new(Token {
                    client_id: settings.client_id.clone(),
                    access: String::new(),
                    expires: Instant::now(),
                    refresh,
                })),
                me_id: Arc::new(Mutex::new(config::load_json::<Me>("me").map(|m| m.id).unwrap_or_default())),
                gate: Arc::new(tokio::sync::Semaphore::new(API_PARALLEL)),
                blocked_until: Arc::new(Mutex::new(None)),
                playlist_locks: Default::default(),
                desktop: Desktop::load(),
                tx,
                ctx,
            },
            settings,
            engine: Engine::new(eng_tx),
            eng_rx,
            int_tx,
            int_rx,
            info: EngineInfo::default(),
            pb,
            known: HashMap::new(),
            home_at: None,
            lineup: Lineup::default(),
            autoplay: Vec::new(),
            stale_queue: 0,
            fix_at: None,
            fix_asked: false,
            away_since: None,
            device_at: None,
            device_busy: false,
            device_failed: false,
            handoff: None,
            foreign_now: false,
            flushing: false,
            quitting: false,
            crashes: Vec::new(),
            local,
            local_now: false,
            local_gen: 0,
            local_done: false,
            radio_gen: 0,
            radio_busy: false,
            idle: false,
            history: crate::history::load(),
            heard: false,
            play_at: 0,
            history_synced: false,
            edits: unbounded_channel().0,
            #[cfg(target_os = "linux")]
            mpris: None,
        }
    }

    pub(crate) fn emit(&self, ev: Ev) {
        self.api.emit(ev);
    }

    pub(crate) fn emit_pb(&mut self) {
        if self.lineup.managed {
            self.pb.queue = self.lineup.queue.clone();
            self.pb.upcoming = self
                .lineup
                .rest()
                .iter()
                .take(300)
                .map(|t| self.known.get(&t.uri).cloned().unwrap_or_else(|| t.clone()))
                .collect();
            self.pb.radio = self.lineup.radio;
            self.pb.rest_total = self.lineup.rest().len();
        }
        self.pb.autoplay = self.autoplay.clone();
        #[cfg(target_os = "linux")]
        if let Some(m) = &self.mpris {
            m.update(&self.pb);
        }
        self.emit(Ev::Playback(self.pb.clone()));
    }

    pub(crate) fn set_engine(&mut self, state: EngineState) {
        self.info.state = state;
        self.emit(Ev::Engine(self.info.clone()));
    }

    pub(crate) async fn run(mut self, mut rx: UnboundedReceiver<Cmd>) {
        let (edits, jobs) = unbounded_channel();
        self.edits = edits;
        tokio::spawn(self.api.clone().edit_playlists(jobs));
        self.emit(Ev::Settings(self.settings.clone()));
        self.startup().await;
        let mut tick = tokio::time::interval(Duration::from_secs(3));
        loop {
            let wake = self.next_wake();
            tokio::select! {
                cmd = rx.recv() => match cmd {
                    None | Some(Cmd::Quit) => break,
                    Some(c) => self.handle(c).await,
                },
                Some(e) = self.eng_rx.recv() => self.on_engine(e).await,
                Some(i) = self.int_rx.recv() => self.on_internal(i).await,
                _ = tokio::time::sleep_until(wake.into()) => self.on_wake().await,
                _ = tick.tick() => {
                    self.note_listen();
                    self.note_elsewhere();
                    self.check_device(false);
                    if self.info.state == EngineState::Unpaired {
                        self.engine.command("get_auth_state", json!({}));
                    }
                }
            }
        }
        self.quitting = true;
        self.settings.save();
        self.engine.stop().await;
    }

    pub(crate) async fn startup(&mut self) {
        if self.settings.client_id.is_empty() {
            return self.emit(Ev::NeedSetup);
        }
        if !self.api.has_web_login().await {
            return self.emit(Ev::NeedLogin);
        }
        self.after_login().await;
    }

    pub(crate) async fn after_login(&mut self) {
        let me = config::load_json::<Me>("me").unwrap_or_default();
        self.emit(Ev::Ready(me));
        if let Some(l) = config::load_json::<Vec<Playlist>>("library") {
            self.emit(Ev::Library(l));
        }
        if let Some(m) = config::load_json::<LibraryMore>("library-more") {
            self.emit(Ev::LibraryMore(m));
        }
        if let Some(h) = config::load_json::<Home>("home") {
            self.emit(Ev::Home(h));
        }
        if self.api.desktop.connected().await {
            self.emit(Ev::Desktop(DesktopState::On));
        }
        self.spawn_quiet(|a| async move { a.home_shelves().await });
        self.spawn(|a| async move { a.me().await });
        self.spawn(|a| async move { a.library().await });
        self.home_at = Some(Instant::now());
        self.spawn(|a| async move { a.home().await });
        self.emit_pb();
        self.start_engine(false).await;
    }

    pub(crate) fn spawn<F, Fut>(&self, f: F)
    where
        F: FnOnce(Api) -> Fut,
        Fut: std::future::Future<Output = Result<()>> + Send + 'static,
    {
        let api = self.api.clone();
        let fut = f(api.clone());
        tokio::spawn(async move {
            if let Err(e) = fut.await {
                log::warn!("{e:#}");
                api.emit(Ev::Toast(short_err(&e)));
            }
        });
    }

    /// Like `spawn`, but failures are only logged (for background checks the user didn't ask for).
    pub(crate) fn spawn_quiet<F, Fut>(&self, f: F)
    where
        F: FnOnce(Api) -> Fut,
        Fut: std::future::Future<Output = Result<()>> + Send + 'static,
    {
        let fut = f(self.api.clone());
        tokio::spawn(async move {
            if let Err(e) = fut.await {
                log::warn!("{e:#}");
            }
        });
    }

    // ---- Soloist lifecycle -------------------------------------------------------------------

    pub(crate) async fn start_engine(&mut self, force_update: bool) {
        if !self.settings.soloist_key {
            return self.set_engine(EngineState::NeedKey);
        }
        if let Err(e) = self.ensure_binary(force_update).await {
            return self.set_engine(EngineState::Failed(format!("Couldn't download Soloist: {e}")));
        }
        self.set_engine(EngineState::Starting);
        let cache_mb = self.settings.audio_cache_gb.max(1) * 1024;
        let vol = (self.pb.volume * 100.0).round() as u8;
        match self.engine.start(cache_mb, vol).await {
            Ok(()) => {}
            Err(e) => {
                let msg = e.to_string();
                log::warn!("soloist start failed: {msg}");
                if msg.to_lowercase().contains("api key") {
                    self.settings.soloist_key = false;
                    self.settings.save();
                    self.emit(Ev::Settings(self.settings.clone()));
                    self.set_engine(EngineState::NeedKey);
                } else {
                    self.set_engine(EngineState::Failed(msg));
                }
            }
        }
    }

    pub(crate) async fn ensure_binary(&mut self, force: bool) -> Result<()> {
        let missing = !soloist::exe().exists();
        if force || missing || soloist::needs_update().await {
            self.set_engine(EngineState::Downloading);
            if !missing {
                self.engine.stop().await;
            }
            soloist::download(&self.api.http).await?;
        }
        self.info.version = soloist::version().await.map(|v| v.0).unwrap_or_default();
        Ok(())
    }

    pub(crate) async fn on_engine(&mut self, e: EngineEv) {
        match e {
            EngineEv::WsConnected => {
                for c in ["get_auth_state", "get_state"] {
                    self.engine.command(c, json!({}));
                }
                self.engine.command("get_queue", json!({ "limit": 100 }));
            }
            EngineEv::WsClosed => log::info!("soloist websocket closed"),
            EngineEv::Exited { generation, code, tail } => {
                if self.quitting || generation != self.engine.generation() {
                    return;
                }
                log::warn!("soloist exited with {code:?}: {tail}");
                self.pb.playing = false;
                self.emit_pb();
                let lower = tail.to_lowercase();
                if code == Some(10) {
                    self.emit(Ev::Toast("Updating Spotify Soloist…".into()));
                    return self.start_engine(true).await;
                }
                if lower.contains("api key") || lower.contains("api-key") {
                    self.settings.soloist_key = false;
                    self.settings.save();
                    self.emit(Ev::Settings(self.settings.clone()));
                    return self.set_engine(EngineState::NeedKey);
                }
                self.crashes.retain(|t| t.elapsed() < Duration::from_secs(120));
                self.crashes.push(Instant::now());
                if self.crashes.len() > 3 {
                    let last = tail.lines().last().unwrap_or("Soloist keeps stopping").to_owned();
                    return self.set_engine(EngineState::Failed(last));
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
                self.start_engine(false).await;
            }
            EngineEv::Ws(v) => self.on_ws(v),
        }
    }

    pub(crate) fn on_ws(&mut self, v: Value) {
        let t = v.get("type").and_then(|t| t.as_str()).unwrap_or("");
        if self.local_now && matches!(t, "playback_state" | "track_changed" | "playback_changed" | "position_sync") {
            return;
        }
        if let Some(active) = v.get("is_active").and_then(|a| a.as_bool()) {
            self.set_active(active);
        }
        match t {
            "auth_state" => {
                let logged_in = v.get("logged_in").and_then(|b| b.as_bool()).unwrap_or(false);
                let want = if logged_in { EngineState::Ready } else { EngineState::Unpaired };
                if self.info.state != want {
                    self.set_engine(want);
                    if logged_in {
                        self.engine.command("get_state", json!({}));
                        self.engine.command("get_queue", json!({ "limit": 100 }));
                    }
                }
            }
            "playback_state" => {
                if let Some(s) = v.get("status").and_then(|s| s.as_str()) {
                    self.apply_status(s);
                }
                if let Some(i) = v.get("item").filter(|i| i.is_object()) {
                    self.apply_track(i);
                }
                match v.get("context").and_then(|c| c.get("uri")).and_then(|u| u.as_str()) {
                    Some(u) => self.set_context(u),
                    None => {}
                }
                if let Some(p) = v.get("position") {
                    self.apply_position(p);
                }
                if let Some(vol) = v.get("volume").and_then(|x| x.as_f64()) {
                    self.pb.volume = (vol / 100.0) as f32;
                }
                if let Some(o) = v.get("options") {
                    self.apply_options(o);
                }
                // The answer to `fix_asked`: decide now, with what Soloist just said.
                if self.fix_asked && self.fix_at.is_none() {
                    self.fix_at = Some(Instant::now());
                }
                self.emit_pb();
            }
            "track_changed" => {
                if let Some(i) = v.get("item") {
                    self.apply_track(i);
                    self.pb.position_ms = 0;
                    self.pb.stamp = Instant::now();
                }
                self.engine.command("get_queue", json!({ "limit": 100 }));
                self.emit_pb();
            }
            "playback_changed" => {
                if let Some(s) = v.get("status").and_then(|s| s.as_str()) {
                    self.apply_status(s);
                }
                self.emit_pb();
            }
            "position_sync" => {
                if let Some(p) = v.get("position") {
                    self.apply_position(p);
                }
                self.emit_pb();
            }
            "volume_changed" if self.flushing => {}
            "volume_changed" => {
                if let Some(vol) = v.get("volume").and_then(|x| x.as_f64()) {
                    self.pb.volume = (vol / 100.0) as f32;
                    self.settings.volume = self.pb.volume;
                }
                self.emit_pb();
            }
            "options_changed" => {
                if let Some(o) = v.get("options") {
                    self.apply_options(o);
                }
                self.emit_pb();
            }
            "context_changed" => {
                if let Some(u) = v.pointer("/context/uri").and_then(|u| u.as_str()) {
                    self.set_context(u);
                }
                self.emit_pb();
            }
            "queue_changed" => {
                let up = v.get("upcoming").and_then(|u| u.as_array()).cloned().unwrap_or_default();
                let source = |e: &Value| e.get("source").and_then(|s| s.as_str()).unwrap_or("").to_owned();
                let tracks_of = |s: &Self, want: &str| -> Vec<Track> {
                    up.iter()
                        .filter(|e| source(e) == want)
                        .filter_map(|e| {
                            let t = entity_track(e.get("item").unwrap_or(e))?;
                            Some(s.known.get(&t.uri).cloned().unwrap_or(t))
                        })
                        .collect()
                };
                self.autoplay = tracks_of(self, "autoplay").into_iter().take(30).collect();
                if self.lineup.managed {
                    // Resona never adds to Spotify's queue, so anything there is left over.
                    self.stale_queue = up.iter().filter(|e| source(e) == "queue").count();
                } else {
                    self.stale_queue = 0;
                    self.pb.queue = tracks_of(self, "queue");
                    self.pb.upcoming = tracks_of(self, "context");
                    self.pb.radio = false;
                }
                self.emit_pb();
            }
            "device_changed" => self.emit_pb(),
            "error" => {
                let msg = v.get("message").and_then(|m| m.as_str()).unwrap_or("").to_owned();
                log::warn!("soloist error: {msg}");
                if msg.contains("authentication") {
                    self.set_engine(EngineState::Unpaired);
                } else if !msg.is_empty() {
                    self.emit(Ev::Toast(format!("Soloist: {msg}")));
                }
            }
            _ => {}
        }
    }

    /// Whether Soloist is the device playing. While another device (a phone, say) is, Resona
    /// starts nothing by itself: what plays is shown, and only played here when asked.
    pub(crate) fn set_active(&mut self, active: bool) {
        if self.pb.elsewhere != active {
            return;
        }
        self.pb.elsewhere = !active;
        if active {
            // Back before it counted as a move: Spotify can pass playback around for a moment
            // while starting it, and the lineup carries on.
            self.away_since = None;
            self.pb.remote = None;
            return;
        }
        log::info!("this PC isn't the device playing");
        self.away_since = Some(Instant::now());
        self.fix_at = None;
        self.fix_asked = false;
        self.check_device(true);
    }

    /// Ask Spotify which device is playing, while it isn't this PC: right away when `now` (unless
    /// it refused not long ago), else every `DEVICE_EVERY`.
    pub(crate) fn check_device(&mut self, now: bool) {
        if !self.pb.elsewhere || self.device_busy || self.info.state != EngineState::Ready {
            return;
        }
        let wait = if self.device_failed {
            DEVICE_RETRY
        } else if now {
            Duration::ZERO
        } else {
            DEVICE_EVERY
        };
        if self.device_at.is_some_and(|t| t.elapsed() < wait) {
            return;
        }
        self.device_busy = true;
        self.device_at = Some(Instant::now());
        let (api, tx) = (self.api.clone(), self.int_tx.clone());
        tokio::spawn(async move {
            // A moment for Spotify to catch up with the switch.
            if now {
                tokio::time::sleep(Duration::from_millis(800)).await;
            }
            let _ = tx.send(Internal::Device(api.playing_device().await.map_err(|e| format!("{e:#}"))));
        });
    }

    /// Called every few seconds: once another device has been playing for a while, what plays
    /// next is up to it, and Resona follows along.
    pub(crate) fn note_elsewhere(&mut self) {
        if !self.away_since.is_some_and(|t| t.elapsed() >= AWAY) {
            return;
        }
        self.away_since = None;
        if self.lineup.managed {
            log::info!("playback moved to another device");
            self.lineup.release();
            self.handoff = None;
            self.foreign_now = false;
            self.emit_pb();
        }
    }

    pub(crate) fn set_context(&mut self, uri: &str) {
        let key = context_key(uri);
        let real =
            key.starts_with("playlist:") || key.starts_with("album:") || key.starts_with("artist:") || key == "liked";
        if real {
            // Resona only ever sends plain track lists, so a real context means playback was
            // started from another Spotify app: follow it and stop managing the lineup.
            if self.lineup.managed {
                log::info!("playback taken over elsewhere ({key})");
                self.lineup.release();
                self.fix_at = None;
            }
            self.pb.context = Some(key);
        } else if !self.lineup.managed {
            self.pb.context = Some(key);
        }
    }

    pub(crate) fn apply_status(&mut self, s: &str) {
        let now = self.pb.position_now();
        self.pb.playing = s == "playing" || s == "buffering";
        self.idle = s == "idle";
        self.pb.loading = s == "buffering";
        self.pb.position_ms = now;
        self.pb.stamp = Instant::now();
    }

    pub(crate) fn apply_position(&mut self, p: &Value) {
        let pos = p.get("position_ms").and_then(|x| x.as_u64()).unwrap_or(0);
        let ts = p.get("timestamp_ms").and_then(|x| x.as_u64()).unwrap_or(0);
        let speed = p.get("speed").and_then(|x| x.as_f64()).unwrap_or(0.0);
        let mut at = pos;
        if speed > 0.0 && ts > 0 {
            let now = now_ms();
            if now > ts && now - ts < 60_000 {
                at += ((now - ts) as f64 * speed) as u64;
            }
        }
        self.pb.position_ms = at;
        self.pb.stamp = Instant::now();
    }

    pub(crate) fn apply_options(&mut self, o: &Value) {
        // Shuffle is done by Resona (Spotify's own shuffle repeats the same order), so Spotify's
        // flag is expected to be off and isn't mirrored.
        self.pb.shuffle = self.settings.shuffle;
        if let Some(r) = o.get("repeat").and_then(|r| r.as_str()) {
            self.pb.repeat = match r {
                "context" => Repeat::All,
                "track" => Repeat::One,
                _ => Repeat::Off,
            };
        }
    }

    pub(crate) fn apply_track(&mut self, item: &Value) {
        let Some(t) = entity_track(item) else { return };
        let same = self.pb.track.as_ref().is_some_and(|c| c.uri == t.uri);
        let full = self.known.get(&t.uri).cloned();
        let have_full = full.is_some();
        self.pb.track = Some(full.unwrap_or_else(|| {
            // Keep artist links / album from an earlier lookup of the same track.
            match (&self.pb.track, same) {
                (Some(c), true) => c.clone(),
                _ => t.clone(),
            }
        }));
        if !same {
            self.new_play();
            if self.handoff.take().is_some_and(|u| u != t.uri) {
                log::info!("handed-off track was skipped");
            }
            let change = self.lineup.on_track(&t.uri);
            self.top_up_radio();
            self.foreign_now = change == Change::Foreign;
            let ours = !self.pb.elsewhere;
            if ours && change == Change::Foreign && self.lineup.managed && self.lineup.upcoming().next().is_some() {
                // Spotify played something we didn't send (an old queue entry). Put our next
                // track back unless another app takes over in the meantime.
                log::info!("unexpected track {}, returning to the lineup", t.uri);
                self.fix_at = Some(Instant::now() + Duration::from_millis(700));
                self.fix_asked = false;
            }
            let id = t.id.clone();
            if !id.is_empty() && t.kind == "track" {
                if !have_full {
                    let tx = self.int_tx.clone();
                    let idc = id.clone();
                    self.spawn_quiet(move |a| async move {
                        let tr = a.track(&idc).await?;
                        let _ = tx.send(Internal::TrackInfo(tr));
                        Ok(())
                    });
                }
                self.spawn_quiet(move |a| async move { a.check_saved(&id).await });
            }
        }
    }

    pub(crate) async fn on_internal(&mut self, i: Internal) {
        match i {
            Internal::LocalEnded(n, err) => {
                if !self.local_now || n != self.local_gen {
                    return;
                }
                if let Some(e) = &err {
                    let name = self.pb.track.as_ref().map(|t| t.name.clone()).unwrap_or_default();
                    log::warn!("local file \"{name}\": {e}");
                    self.emit(Ev::Toast(format!("Couldn't play \"{name}\"")));
                }
                let next = if self.pb.repeat == Repeat::One && err.is_none() {
                    self.pb.track.clone()
                } else {
                    self.lineup.advance()
                };
                match next {
                    Some(t) => self.start_track(t, 0).await,
                    None => {
                        self.local_done = true;
                        self.pb.playing = false;
                        self.pb.position_ms = 0;
                        self.pb.stamp = Instant::now();
                        self.emit_pb();
                    }
                }
            }
            Internal::Device(found) => {
                self.device_busy = false;
                match found {
                    Ok(d) => {
                        self.device_failed = false;
                        if self.pb.elsewhere && self.pb.remote != d {
                            self.pb.remote = d;
                            self.emit_pb();
                        }
                    }
                    Err(e) => {
                        if !self.device_failed {
                            log::warn!("couldn't find out which device is playing: {e}");
                        }
                        self.device_failed = true;
                    }
                }
            }
            Internal::Recent(list) => {
                if crate::history::merge(&mut self.history, list) {
                    crate::history::save(&self.history);
                    self.emit(Ev::History(self.history.clone()));
                }
            }
            Internal::Radio(batch, tracks) => {
                if batch != self.radio_gen {
                    return;
                }
                self.radio_busy = false;
                log::info!("radio: adding {} songs", tracks.len());
                if tracks.is_empty() {
                    // Nothing found: leave it to Spotify's autoplay, if it has anything.
                    if self.idle && !self.local_now {
                        self.engine.command("skip_next", json!({}));
                    }
                    return;
                }
                for t in &tracks {
                    self.known.insert(t.uri.clone(), t.clone());
                }
                self.lineup.extend(tracks);
                self.emit_pb();
                // The song already ended while these were being picked: carry on (unless another
                // device has taken over since).
                if self.idle && !self.local_now && !self.pb.elsewhere {
                    if let Some(t) = self.lineup.advance() {
                        self.start_track(t, 0).await;
                    }
                }
            }
            Internal::TrackInfo(t) => {
                if self.known.len() > 20_000 {
                    self.known.clear();
                }
                self.known.insert(t.uri.clone(), t.clone());
                if self.pb.track.as_ref().is_some_and(|c| c.uri == t.uri) {
                    self.pb.track = Some(t);
                    self.emit_pb();
                }
            }
            Internal::Paired(r) => {
                match r {
                    Ok(()) => self.emit(Ev::Toast("Paired with Spotify".into())),
                    Err(e) => self.emit(Ev::Toast(format!("Pairing didn't finish: {e}"))),
                }
                self.start_engine(false).await;
            }
        }
    }

    // ---- Login -------------------------------------------------------------------------------

    pub(crate) async fn login(&mut self) {
        if self.settings.client_id.is_empty() {
            return self.emit(Ev::NeedSetup);
        }
        self.emit(Ev::LoggingIn("Approve Resona in your browser".into()));
        let id = self.settings.client_id.clone();
        match browser_login(id.clone(), WEB_SCOPES).await {
            Ok(t) => {
                {
                    let mut tok = self.api.tok.lock().await;
                    tok.client_id = id.clone();
                    tok.access = t.access_token;
                    tok.expires = t.expires_at;
                    tok.refresh = t.refresh_token;
                    save_web_login(&WebLogin { client_id: id, refresh_token: tok.refresh.clone() });
                }
                self.after_login().await;
            }
            Err(e) => {
                let msg = e.to_string();
                let hint = if msg.contains("redirect") || msg.to_lowercase().contains("invalid_client") {
                    format!("{msg}. Check the Client ID and that the redirect URI {REDIRECT_URI} is added to your app.")
                } else {
                    msg
                };
                self.emit(Ev::LoginFailed(hint));
            }
        }
    }

    /// Sign in for what the Web API leaves out, in the background: music keeps playing and the app
    /// stays usable while the browser is open.
    fn desktop_login(&self) {
        self.emit(Ev::Desktop(DesktopState::Waiting));
        let api = self.api.clone();
        tokio::spawn(async move {
            match api.desktop.sign_in().await {
                Ok(()) => {
                    api.emit(Ev::Desktop(DesktopState::On));
                    if let Err(e) = api.home_shelves().await {
                        log::warn!("{e:#}");
                        api.emit(Ev::Toast("Connected, but Spotify's home page didn't load.".into()));
                    }
                }
                Err(e) => {
                    log::warn!("extra sign-in: {e:#}");
                    api.emit(Ev::Desktop(DesktopState::Off));
                    api.emit(Ev::Toast("Spotify wasn't connected.".into()));
                }
            }
        });
    }

    pub(crate) async fn logout(&mut self) {
        self.engine.command("pause", json!({}));
        self.engine.stop().await;
        let _ = std::fs::remove_file(web_login_path());
        self.api.desktop.cancel().await;
        self.api.desktop.forget().await;
        config::remove_json("shelves");
        self.emit(Ev::Desktop(DesktopState::Off));
        config::clear_dir(&config::json_dir());
        {
            let mut t = self.api.tok.lock().await;
            t.access.clear();
            t.refresh.clear();
        }
        self.pb = Playback { volume: self.pb.volume, ..Default::default() };
        self.emit_pb();
        self.set_engine(EngineState::Off);
        self.emit(Ev::NeedLogin);
    }

    pub(crate) async fn apply_settings(&mut self, s: Settings) {
        let old = std::mem::replace(&mut self.settings, s.clone());
        s.save();
        self.emit(Ev::Settings(s.clone()));
        if s.client_id != old.client_id {
            {
                let mut t = self.api.tok.lock().await;
                t.client_id = s.client_id.clone();
                t.access.clear();
                t.refresh.clear();
            }
            let _ = std::fs::remove_file(web_login_path());
            self.engine.stop().await;
            self.set_engine(EngineState::Off);
            return self.emit(Ev::NeedLogin);
        }
        if s.audio_cache_gb != old.audio_cache_gb && self.engine.running() {
            self.start_engine(false).await;
        }
    }

    pub(crate) fn cache_info(&self) {
        let api = self.api.clone();
        tokio::task::spawn_blocking(move || {
            api.emit(Ev::CacheInfo(CacheSizes {
                audio: config::dir_size(&soloist::cache_dir()),
                images: config::dir_size(&config::image_dir()),
                data: config::dir_size(&config::json_dir()),
            }));
        });
    }

    // ---- Playback ----------------------------------------------------------------------------

    pub(crate) fn ready(&self) -> bool {
        if self.info.state == EngineState::Ready {
            return true;
        }
        let msg = match &self.info.state {
            EngineState::NeedKey => "Add your Soloist key in Settings to play music.",
            EngineState::Unpaired => "Pick \"Resona\" from the devices list in a Spotify app first.",
            EngineState::Downloading | EngineState::Starting => "The player is still starting.",
            _ => "The player isn't running. Check Settings.",
        };
        self.emit(Ev::Toast(msg.into()));
        false
    }

    pub(crate) async fn play(&mut self, key: String, tracks: Vec<Track>, index: usize, position_ms: u64) {
        // Local files play without Spotify.
        if key != "local" && !self.ready() {
            return;
        }
        let playable: Vec<&Track> = tracks.iter().filter(|t| t.playable()).collect();
        if playable.is_empty() {
            return self.emit(Ev::Toast("Nothing playable here.".into()));
        }
        let shuffle = self.settings.shuffle;
        let target = if index == ANY_INDEX {
            if shuffle {
                let mut pick = playable.clone();
                lineup::shuffle_in_place(&mut pick);
                pick[0].clone()
            } else {
                playable[0].clone()
            }
        } else {
            match tracks
                .get(index)
                .filter(|t| t.playable())
                .or_else(|| tracks.iter().skip(index).find(|t| t.playable()))
            {
                Some(t) => t.clone(),
                None => return self.emit(Ev::Toast("Nothing playable here.".into())),
            }
        };
        for t in &tracks {
            if !t.uri.is_empty() {
                self.known.insert(t.uri.clone(), t.clone());
            }
        }
        // Songs picked from search or home play like on Spotify: that song, then autoplay radio.
        let collection = key == "liked"
            || key == "local"
            || key.starts_with("playlist:")
            || key.starts_with("album:")
            || key.starts_with("artist:");
        self.lineup.start(&key, &tracks, &target, shuffle, !collection);
        self.radio_gen += 1;
        self.radio_busy = false;
        log::info!(
            "play {key}: \"{}\" (shuffle {shuffle}, {}, {} tracks)",
            target.name,
            if collection { "list" } else { "radio" },
            playable.len()
        );
        self.pb.context = Some(key);
        self.start_track(target, position_ms).await;
        self.top_up_radio();
    }

    /// For a song started on its own, keep a few songs lined up after it. Spotify's own autoplay
    /// suggestions are used when it has them; otherwise Resona picks (see radio.rs). Spotify's
    /// autoplay can't be relied on: it's off for some accounts and never starts after a plain
    /// list of songs on others.
    pub(crate) fn top_up_radio(&mut self) {
        if !self.settings.radio
            || !self.lineup.radio
            || !self.lineup.managed
            || self.radio_busy
            || self.lineup.left() >= 5
        {
            return;
        }
        let Some(seed) = self.pb.track.clone().filter(|t| !t.id.is_empty()) else { return };
        let exclude = self.lineup.all_uris();
        let suggested: Vec<Track> = self.autoplay.iter().filter(|t| !exclude.contains(&t.uri)).cloned().collect();
        if suggested.len() >= 3 {
            log::info!("radio: adding {} of Spotify's autoplay suggestions", suggested.len());
            self.lineup.extend(suggested);
            self.emit_pb();
            return;
        }
        self.radio_busy = true;
        let (batch, tx) = (self.radio_gen, self.int_tx.clone());
        self.spawn_quiet(move |a| async move {
            let tracks = a.radio(&seed, &exclude).await;
            let _ = tx.send(Internal::Radio(batch, tracks));
            Ok(())
        });
    }

    /// Hand Spotify the lineup, starting with `cur`.
    pub(crate) async fn start_track(&mut self, cur: Track, position_ms: u64) {
        if let Some(path) = local::path_of(&cur.uri) {
            if !self.local_now && self.pb.playing && self.info.state == EngineState::Ready {
                self.engine.command("pause", json!({}));
            }
            self.local_now = true;
            self.local_done = false;
            self.local_gen += 1;
            self.new_play();
            self.foreign_now = false;
            self.fix_at = None;
            self.pb.track = Some(self.known.get(&cur.uri).cloned().unwrap_or_else(|| cur.clone()));
            self.pb.playing = true;
            self.pb.loading = false;
            self.pb.position_ms = position_ms;
            self.pb.stamp = Instant::now();
            self.local.send(PlayerCmd::Volume(self.pb.volume));
            self.local.send(PlayerCmd::Load(path, position_ms, self.local_gen));
            self.emit_pb();
            return;
        }
        if self.local_now {
            self.local.send(PlayerCmd::Stop);
            self.local_now = false;
        }
        if !self.ready() {
            self.pb.playing = false;
            return self.emit_pb();
        }
        self.handoff = None;
        let restore = self.flush_stale_queue().await;
        // Spotify gets the list up to the next local file; that one is started from here.
        let uris: Vec<String> = self.lineup.uris_from(&cur).into_iter().take_while(|u| !local::is_local(u)).collect();
        let mut body = json!({ "uris": uris });
        if position_ms > 0 {
            body["position_ms"] = json!(position_ms);
        }
        self.fix_at = None;
        self.foreign_now = false;
        self.pb.track = Some(self.known.get(&cur.uri).cloned().unwrap_or_else(|| cur.clone()));
        self.pb.playing = true;
        self.pb.loading = true;
        self.pb.position_ms = position_ms;
        self.pb.stamp = Instant::now();
        self.emit_pb();

        self.away_since = None;
        // Spotify's shuffle stays off: the list above is already in shuffled order.
        self.engine.command("set_shuffle", json!({ "enabled": false }));
        self.engine.command("activate", json!({}));
        let device = self.api.device_id().await;
        match self.api.start_playback(device.as_deref(), body).await {
            Ok(()) => self.lineup.sent(uris),
            Err(e) => {
                // Play just this track; the rest is sent again when it ends.
                log::warn!("Web API play failed, using Soloist directly: {e:#}");
                self.engine.command("play", json!({ "uri": cur.uri }));
                self.lineup.sent(vec![cur.uri.clone()]);
            }
        }
        if let Some(vol) = restore {
            tokio::time::sleep(Duration::from_millis(400)).await;
            self.engine.command("set_volume", json!({ "volume": vol }));
            self.flushing = false;
        }
    }

    /// Skip through old entries in Spotify's own queue with the volume down. Returns the
    /// volume to restore once the new playback has started.
    pub(crate) async fn flush_stale_queue(&mut self) -> Option<u32> {
        let n = std::mem::take(&mut self.stale_queue);
        if n == 0 {
            return None;
        }
        log::info!("clearing {n} old tracks from Spotify's queue");
        let vol = (self.pb.volume * 100.0).round() as u32;
        self.flushing = true;
        self.engine.command("set_volume", json!({ "volume": 0 }));
        for _ in 0..n {
            self.engine.command("skip_next", json!({}));
        }
        tokio::time::sleep(Duration::from_millis(220 * n.min(100) as u64 + 300)).await;
        Some(vol)
    }

    /// When the run loop should wake up for lineup work.
    pub(crate) fn next_wake(&self) -> Instant {
        let far = Instant::now() + Duration::from_secs(3600);
        if self.local_now {
            return far;
        }
        if let Some(t) = self.fix_at {
            return t;
        }
        if !self.pb.playing || self.pb.loading || self.pb.repeat == Repeat::One || !self.lineup.needs_sync() {
            return far;
        }
        let Some(dur) = self.pb.track.as_ref().map(|t| t.duration_ms).filter(|d| *d > 0) else { return far };
        let left = dur.saturating_sub(self.pb.position_now());
        // Hand our next track to Spotify's queue a little before the end; if that can't be done
        // (or it went stale), switch over just before Spotify would play its own next.
        let before = if self.handoff_target().is_some() && self.handoff.is_none() { HANDOFF_MS } else { 700 };
        Instant::now() + Duration::from_millis(left.saturating_sub(before))
    }

    pub(crate) async fn on_wake(&mut self) {
        if self.local_now {
            return;
        }
        if self.fix_at.take().is_some() {
            let asked = std::mem::take(&mut self.fix_asked);
            if !self.lineup.managed || !self.foreign_now || self.pb.elsewhere {
                return;
            }
            if !asked {
                // Ask Soloist first, then decide when it answers (see "playback_state").
                self.fix_asked = true;
                self.engine.command("get_state", json!({}));
                return;
            }
            if let Some(t) = self.lineup.advance() {
                self.start_track(t, 0).await;
            }
            return;
        }
        let Some(dur) = self.pb.track.as_ref().map(|t| t.duration_ms) else { return };
        if !self.pb.playing || self.pb.elsewhere || !self.lineup.needs_sync() {
            return;
        }
        let left = dur.saturating_sub(self.pb.position_now());
        if self.handoff.is_none() && left <= HANDOFF_MS + 500 {
            if let Some(uri) = self.handoff_target() {
                log::info!("handing {uri} to Spotify's queue");
                self.engine.command("add_to_queue", json!({ "uri": uri }));
                self.handoff = Some(uri);
                return;
            }
        }
        // A handoff that still matches the lineup will play by itself.
        if self.handoff.is_some() && self.handoff == self.handoff_target() {
            return;
        }
        if left <= 900 {
            match self.lineup.advance() {
                Some(t) => {
                    log::info!("queue changed: continuing with \"{}\"", t.name);
                    self.start_track(t, 0).await;
                }
                // Nothing left of ours. Radio picks may still be on their way (they start the
                // next song when they arrive); otherwise let Spotify carry on.
                None if self.lineup.radio && self.radio_busy => {}
                None => {
                    self.engine.command("skip_next", json!({}));
                }
            }
        }
    }

    /// A new song started: it isn't in the history until it has played a while.
    pub(crate) fn new_play(&mut self) {
        self.heard = false;
        self.play_at = now_ms() / 1000;
    }

    /// Called every few seconds: once the current song has played long enough, add it to the
    /// listening history.
    pub(crate) fn note_listen(&mut self) {
        if self.heard || !self.pb.playing || self.pb.loading {
            return;
        }
        let Some(t) = self.pb.track.clone() else { return };
        if self.pb.position_now() < crate::history::counts_after(t.duration_ms) {
            return;
        }
        self.heard = true;
        let p = crate::history::Played { track: t, at: self.play_at, context: self.pb.context.clone() };
        crate::history::push(&mut self.history, p.clone());
        let list = self.history.clone();
        tokio::task::spawn_blocking(move || crate::history::save(&list));
        self.emit(Ev::Played(p));
    }

    /// The track to hand to Spotify's queue before the current one ends: our next one, unless
    /// it's a local file (those are played by Resona itself).
    pub(crate) fn handoff_target(&self) -> Option<String> {
        if !self.lineup.managed || self.pb.repeat == Repeat::One {
            return None;
        }
        self.lineup.upcoming().next().map(|t| t.uri.clone()).filter(|u| !local::is_local(u))
    }

    pub(crate) async fn handle(&mut self, c: Cmd) {
        match c {
            Cmd::SaveClientId(id) => {
                let mut s = self.settings.clone();
                s.client_id = id;
                self.apply_settings(s).await;
            }
            Cmd::SaveSoloistKey(key) => {
                if let Err(e) = self.ensure_binary(false).await {
                    return self.set_engine(EngineState::Failed(format!("Couldn't download Soloist: {e}")));
                }
                self.engine.stop().await;
                match soloist::save_key(&key).await {
                    Ok(()) => {
                        self.settings.soloist_key = true;
                        self.settings.save();
                        self.emit(Ev::Settings(self.settings.clone()));
                        self.emit(Ev::Toast("Soloist key saved".into()));
                        self.start_engine(false).await;
                    }
                    Err(e) => {
                        self.emit(Ev::Toast(format!("Soloist rejected the key: {e}")));
                        self.set_engine(EngineState::NeedKey);
                    }
                }
            }
            Cmd::Login => self.login().await,
            Cmd::Logout => self.logout().await,
            Cmd::DesktopLogin => self.desktop_login(),
            Cmd::DesktopCancel => {
                let desktop = self.api.desktop.clone();
                tokio::spawn(async move { desktop.cancel().await });
            }
            Cmd::DesktopLogout => {
                self.api.desktop.forget().await;
                self.emit(Ev::Desktop(DesktopState::Off));
                tokio::task::spawn_blocking(|| config::remove_json("shelves"));
            }
            Cmd::Home => {
                // Opening Home again within a minute shows what's there; no refetch.
                if self.home_at.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
                    self.home_at = Some(Instant::now());
                    self.spawn(|a| async move { a.home().await });
                    self.spawn_quiet(|a| async move { a.home_shelves().await });
                }
            }
            Cmd::Liked => self.spawn(|a| async move { a.liked().await }),
            Cmd::Playlist(id, snap) => self.spawn(move |a| async move { a.playlist(&id, snap).await }),
            Cmd::Album(id) => self.spawn(move |a| async move { a.album(&id).await }),
            Cmd::Artist(id) => self.spawn(move |a| async move { a.artist(&id).await }),
            Cmd::ArtistSongs(id) => self.spawn(move |a| async move { a.artist_songs(&id).await }),
            Cmd::Search(q) => self.spawn(move |a| async move { a.search(&q).await }),
            Cmd::Lyrics(t) => self.spawn_quiet(move |a| async move { a.lyrics(t).await }),
            Cmd::LocalScan(dirs) => {
                let api = self.api.clone();
                tokio::spawn(async move {
                    if let Ok(tracks) = tokio::task::spawn_blocking(move || local::scan(&dirs)).await {
                        log::info!("local files: {} tracks", tracks.len());
                        api.emit(Ev::Local(tracks));
                    }
                });
            }
            Cmd::SetSaved(id, s) => self.spawn(move |a| async move { a.set_saved(&id, s).await }),
            Cmd::EditPlaylist { id, title, edit } => {
                let _ = self.edits.send(edit::Job { id, title, edit });
            }
            Cmd::ApplySettings(s) => self.apply_settings(s).await,
            Cmd::CacheInfo => self.cache_info(),
            Cmd::ClearCache => {
                let was_running = self.engine.running();
                self.engine.stop().await;
                tokio::task::spawn_blocking(|| {
                    config::clear_dir(&config::image_dir());
                    config::clear_dir(&config::json_dir());
                    config::clear_dir(&soloist::cache_dir());
                })
                .await
                .ok();
                self.emit(Ev::Toast("Cache cleared".into()));
                self.cache_info();
                if was_running {
                    self.start_engine(false).await;
                }
            }
            Cmd::RestartEngine => {
                self.crashes.clear();
                self.start_engine(false).await;
            }
            Cmd::UpdateEngine => {
                self.crashes.clear();
                self.start_engine(true).await;
            }
            Cmd::Repair => {
                if !self.settings.soloist_key {
                    return self.set_engine(EngineState::NeedKey);
                }
                self.engine.stop().await;
                self.set_engine(EngineState::Unpaired);
                let tx = self.int_tx.clone();
                tokio::spawn(async move {
                    let _ = tx.send(Internal::Paired(soloist::pair().await));
                });
            }
            Cmd::Play { key, tracks, index } => self.play(key, tracks, index, 0).await,
            Cmd::JumpQueue(i) => {
                if self.ready() || self.local_now {
                    if let Some(t) = self.lineup.jump_queue(i) {
                        self.start_track(t, 0).await;
                    }
                }
            }
            Cmd::JumpNext(j) => {
                if self.ready() || self.local_now {
                    if let Some(t) = self.lineup.jump_rest(j) {
                        self.start_track(t, 0).await;
                    }
                }
            }
            Cmd::Enqueue(t) | Cmd::PlayNext(t) if !self.lineup.managed && !local::is_local(&t.uri) => {
                // Playback belongs to another Spotify app: use Spotify's own queue.
                if t.playable() && self.ready() {
                    self.engine.command("add_to_queue", json!({ "uri": t.uri }));
                    self.emit(Ev::Toast(format!("Added \"{}\" to queue", t.name)));
                }
            }
            Cmd::Enqueue(t) => {
                if t.playable() {
                    self.emit(Ev::Toast(format!("Added \"{}\" to queue", t.name)));
                    self.known.insert(t.uri.clone(), t.clone());
                    self.lineup.add(t);
                    self.emit_pb();
                }
            }
            Cmd::PlayNext(t) => {
                if t.playable() {
                    self.emit(Ev::Toast(format!("\"{}\" plays next", t.name)));
                    self.known.insert(t.uri.clone(), t.clone());
                    self.lineup.play_next(t);
                    self.emit_pb();
                }
            }
            Cmd::Dequeue(i) => {
                self.lineup.remove(i);
                self.emit_pb();
            }
            Cmd::RemoveNext(j) => {
                self.lineup.remove_rest(j);
                self.emit_pb();
            }
            Cmd::QueueTop(i) => {
                self.lineup.move_to_top(i);
                self.emit_pb();
            }
            Cmd::QueueMove(i, down) => {
                self.lineup.move_by(i, down);
                self.emit_pb();
            }
            Cmd::ClearQueue => {
                self.lineup.clear();
                self.emit_pb();
            }
            Cmd::QueueMoveTo(from, to) => {
                self.lineup.move_to(from, to);
                self.emit_pb();
            }
            Cmd::NextToQueue(j) => {
                self.lineup.rest_to_queue(j);
                self.emit_pb();
            }
            Cmd::History => {
                self.emit(Ev::History(self.history.clone()));
                if !self.history_synced {
                    self.history_synced = true;
                    let tx = self.int_tx.clone();
                    self.spawn_quiet(move |a| async move {
                        let v = a.get("/me/player/recently-played?limit=50").await?;
                        let _ = tx.send(Internal::Recent(crate::history::from_spotify(&v)));
                        Ok(())
                    });
                }
            }
            Cmd::ClearHistory => {
                self.history.clear();
                crate::history::save(&self.history);
                self.emit(Ev::History(Vec::new()));
            }
            Cmd::ForgetPlay(at) => {
                self.history.retain(|p| p.at != at);
                crate::history::save(&self.history);
                self.emit(Ev::History(self.history.clone()));
            }
            Cmd::TogglePause if self.local_now => {
                if self.local_done {
                    if let Some(t) = self.pb.track.clone() {
                        self.start_track(t, 0).await;
                    }
                } else if self.pb.playing {
                    self.local.send(PlayerCmd::Pause);
                    self.pb.position_ms = self.pb.position_now();
                    self.pb.playing = false;
                } else {
                    self.local.send(PlayerCmd::Resume);
                    self.pb.playing = true;
                    self.pb.stamp = Instant::now();
                }
                self.emit_pb();
            }
            Cmd::SetPlaying(on) => {
                if self.pb.playing != on {
                    Box::pin(self.handle(Cmd::TogglePause)).await;
                }
            }
            Cmd::PlayHere => {
                if self.local_now || !self.ready() {
                    return;
                }
                // Becoming the active device takes over what the other one was playing, where it
                // was; if it was playing, it plays on here.
                log::info!("moving playback to this PC");
                self.engine.command("activate", json!({}));
                if self.pb.playing {
                    self.engine.command("play", json!({}));
                }
            }
            Cmd::TogglePause => {
                if self.pb.track.is_none() || !self.ready() {
                    return;
                }
                if self.pb.playing {
                    self.engine.command("pause", json!({}));
                    self.pb.position_ms = self.pb.position_now();
                    self.pb.playing = false;
                } else {
                    self.engine.command("play", json!({}));
                    self.pb.playing = true;
                    self.pb.stamp = Instant::now();
                }
                self.emit_pb();
            }
            Cmd::Next if self.local_now => match self.lineup.advance() {
                Some(t) => self.start_track(t, 0).await,
                None => {
                    self.local.send(PlayerCmd::Stop);
                    self.local_done = true;
                    self.pb.playing = false;
                    self.pb.position_ms = 0;
                    self.pb.stamp = Instant::now();
                    self.emit_pb();
                }
            },
            Cmd::Prev if self.local_now => {
                let back = if self.pb.position_now() > 3000 { None } else { self.lineup.back() };
                match back {
                    Some(t) => self.start_track(t, 0).await,
                    None => {
                        self.local.send(PlayerCmd::Seek(0));
                        self.pb.position_ms = 0;
                        self.pb.stamp = Instant::now();
                        self.emit_pb();
                    }
                }
            }
            Cmd::Seek(ms) if self.local_now => {
                self.local.send(PlayerCmd::Seek(ms));
                self.pb.position_ms = ms;
                self.pb.stamp = Instant::now();
                self.emit_pb();
            }
            Cmd::Next => {
                if self.ready() {
                    // If Spotify's list is out of date, go to our next track directly.
                    if self.lineup.managed && self.lineup.needs_sync() {
                        if let Some(t) = self.lineup.advance() {
                            return self.start_track(t, 0).await;
                        }
                    }
                    self.engine.command("skip_next", json!({}));
                }
            }
            Cmd::Prev => {
                if self.ready() {
                    if self.pb.position_now() > 3000 {
                        self.engine.command("seek", json!({ "position_ms": 0 }));
                        self.pb.position_ms = 0;
                        self.pb.stamp = Instant::now();
                        self.emit_pb();
                    } else if self.lineup.managed && !self.foreign_now {
                        match self.lineup.back() {
                            Some(t) => self.start_track(t, 0).await,
                            None => {
                                self.engine.command("seek", json!({ "position_ms": 0 }));
                            }
                        }
                    } else {
                        self.engine.command("skip_prev", json!({}));
                    }
                }
            }
            Cmd::Seek(ms) => {
                if self.engine.command("seek", json!({ "position_ms": ms })) {
                    self.pb.position_ms = ms;
                    self.pb.stamp = Instant::now();
                    self.emit_pb();
                }
            }
            Cmd::Volume(v) => {
                self.pb.volume = v.clamp(0.0, 1.0);
                self.settings.volume = self.pb.volume;
                self.engine.command("set_volume", json!({ "volume": (self.pb.volume * 100.0).round() as u32 }));
                self.local.send(PlayerCmd::Volume(self.pb.volume));
                self.emit_pb();
            }
            Cmd::Shuffle(on) => {
                self.settings.shuffle = on;
                self.settings.save();
                self.pb.shuffle = on;
                // Reorders what's coming; the current song keeps playing.
                self.lineup.set_shuffle(on);
                self.emit_pb();
            }
            Cmd::Repeat(r) if self.local_now && !self.ready() => {
                self.pb.repeat = r;
                self.emit_pb();
            }
            Cmd::Repeat(r) => {
                if self.ready() {
                    let (ctx, track) = match r {
                        Repeat::Off => (false, false),
                        Repeat::All => (true, false),
                        Repeat::One => (true, true),
                    };
                    self.engine.command("set_repeat_context", json!({ "enabled": ctx }));
                    self.engine.command("set_repeat_track", json!({ "enabled": track }));
                    self.pb.repeat = r;
                    self.emit_pb();
                }
            }
            Cmd::Quit => self.local.send(PlayerCmd::Stop),
        }
    }
}

pub(crate) fn short_err(e: &anyhow::Error) -> String {
    let s = format!("{e}");
    if s.starts_with("rate limited") {
        s
    } else if s.starts_with("403") {
        let what = s.split_whitespace().nth(1).unwrap_or("");
        format!("Spotify refused {what} (403). Details are in resona.log.")
    } else if s.contains("404") {
        "Not found.".into()
    } else if s.contains("network") {
        "Network error. Check your connection.".into()
    } else {
        s.chars().take(140).collect()
    }
}
