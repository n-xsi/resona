//! Linux desktop integration over D-Bus.
//!
//! - MPRIS: media keys, `playerctl`, and the "now playing" widgets of bars and desktops control
//!   Resona and show what's playing. It talks to the backend directly, not through the window, so
//!   it also works while the window is hidden on another workspace (where it isn't drawn).
//! - One Resona at a time: a second one would stop the first one's Soloist, as both use the same
//!   data folder. Starting Resona again asks the running one to show itself instead.
//!
//! Without a session bus, all of this is skipped and Resona works as before.

use crate::model::Track;
use crate::spotify::{Cmd, Playback, Repeat};
use eframe::egui;
use std::{
    collections::HashMap,
    fs::{File, TryLockError},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc,
    },
    time::Duration,
};
use tokio::sync::mpsc::UnboundedSender;
use zbus::{
    fdo,
    zvariant::{ObjectPath, OwnedValue, Value},
};

const NAME: &str = "org.mpris.MediaPlayer2.resona";
const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";
/// The track id MPRIS sets aside for "nothing".
const NO_TRACK: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";
/// A position further than this from where playback should be by now is a seek.
const JUMP_MS: f64 = 1000.0;

/// Another program asked Resona to quit. The window may be hidden and unable to close itself, so
/// the backend ends the process once it has stopped the player.
static QUIT: AtomicBool = AtomicBool::new(false);

pub fn quit_requested() -> bool {
    QUIT.load(Relaxed)
}

/// Makes this the only running Resona. False if there already is one, which is then asked to show
/// itself. The lock goes with the process, so a crash leaves nothing behind.
pub fn claim_single_instance() -> bool {
    static LOCK: Mutex<Option<File>> = Mutex::new(None);
    let dir = crate::config::cache_root();
    let _ = std::fs::create_dir_all(&dir);
    let Ok(file) = File::options().create(true).append(true).open(dir.join("resona.lock")) else { return true };
    if let Err(TryLockError::WouldBlock) = file.try_lock() {
        if let Err(e) = show_running() {
            eprintln!("resona: couldn't reach the running Resona: {e}");
        }
        return false;
    }
    *LOCK.lock().unwrap() = Some(file);
    true
}

/// Asks the running Resona for its window. Wayland only lets the compositor decide who gets the
/// focus, so a notification says where it went in case nothing happens.
fn show_running() -> zbus::Result<()> {
    eprintln!("resona: already running");
    let bus = zbus::blocking::Connection::session()?;
    let raised = bus.call_method(Some(NAME), PATH, Some("org.mpris.MediaPlayer2"), "Raise", &());
    let hints: HashMap<&str, Value> = HashMap::from([("desktop-entry", Value::from("resona"))]);
    bus.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &(
            "Resona",
            0u32,
            "resona",
            "Resona is already running",
            "Its window may be on another workspace.",
            Vec::<&str>::new(),
            hints,
            4000i32,
        ),
    )?;
    raised.map(|_| ())
}

/// The backend's end: tell it what's playing.
pub struct Mpris {
    tx: mpsc::Sender<Playback>,
}

impl Mpris {
    pub fn start(cmds: UnboundedSender<Cmd>, ctx: egui::Context) -> Self {
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("mpris".into()).spawn(move || {
            if let Err(e) = serve(rx, cmds, ctx) {
                log::warn!("no media controls (MPRIS): {e}");
            }
        });
        if let Err(e) = spawned {
            log::warn!("no media controls (MPRIS): {e}");
        }
        Self { tx }
    }

    pub fn update(&self, pb: &Playback) {
        let _ = self.tx.send(pb.clone());
    }
}

fn serve(rx: mpsc::Receiver<Playback>, cmds: UnboundedSender<Cmd>, ctx: egui::Context) -> zbus::Result<()> {
    let now = Arc::new(Mutex::new(Playback::default()));
    let bus = zbus::blocking::connection::Builder::session()?
        .serve_at(PATH, App { cmds: cmds.clone(), ctx })?
        .serve_at(PATH, Player { cmds, now: now.clone() })?
        .name(NAME)?
        .build()?;
    while let Ok(mut pb) = rx.recv() {
        // Several updates often come at once; only the last one counts.
        while let Ok(newer) = rx.try_recv() {
            pb = newer;
        }
        let old = std::mem::replace(&mut *now.lock().unwrap(), pb.clone());
        let changed = changes(&old, &pb);
        if !changed.is_empty() {
            let body = (PLAYER, changed, Vec::<&str>::new());
            bus.emit_signal(None::<&str>, PATH, "org.freedesktop.DBus.Properties", "PropertiesChanged", &body)?;
        }
        if jumped(&old, &pb) {
            bus.emit_signal(None::<&str>, PATH, PLAYER, "Seeked", &(micros(pb.position_now()),))?;
        }
    }
    Ok(())
}

/// The properties that differ between two states.
fn changes(old: &Playback, new: &Playback) -> HashMap<&'static str, Value<'static>> {
    let mut out: HashMap<&'static str, Value<'static>> = HashMap::new();
    if status(old) != status(new) {
        out.insert("PlaybackStatus", status(new).into());
    }
    if old.repeat != new.repeat {
        out.insert("LoopStatus", loop_status(new.repeat).into());
    }
    if old.shuffle != new.shuffle {
        out.insert("Shuffle", new.shuffle.into());
    }
    if old.volume != new.volume {
        out.insert("Volume", f64::from(new.volume).into());
    }
    let (was, is) = (metadata(old.track.as_ref()), metadata(new.track.as_ref()));
    if was != is {
        out.insert("Metadata", is.into());
    }
    if old.track.is_some() != new.track.is_some() {
        for p in ["CanGoNext", "CanGoPrevious", "CanPlay", "CanPause", "CanSeek"] {
            out.insert(p, new.track.is_some().into());
        }
    }
    out
}

/// Whether the same song is now somewhere it wouldn't have got to by just playing.
fn jumped(old: &Playback, new: &Playback) -> bool {
    let uri = |p: &Playback| p.track.as_ref().map(|t| t.uri.clone());
    uri(old).is_some() && uri(old) == uri(new) && (old.position_exact() - new.position_exact()).abs() > JUMP_MS
}

fn micros(ms: u64) -> i64 {
    i64::try_from(ms.saturating_mul(1000)).unwrap_or(i64::MAX)
}

fn status(p: &Playback) -> &'static str {
    match (&p.track, p.playing) {
        (None, _) => "Stopped",
        (_, true) => "Playing",
        _ => "Paused",
    }
}

fn loop_status(r: Repeat) -> &'static str {
    match r {
        Repeat::Off => "None",
        Repeat::All => "Playlist",
        Repeat::One => "Track",
    }
}

fn track_id(t: Option<&Track>) -> ObjectPath<'static> {
    let path = t.map(|t| format!("/dev/nxsi/resona/track/{}", crate::config::hash_name(&t.uri)));
    path.and_then(|p| ObjectPath::try_from(p).ok()).unwrap_or_else(|| ObjectPath::from_static_str_unchecked(NO_TRACK))
}

/// A `file://` address with everything but plain characters escaped (other addresses are as given).
fn escaped(url: &str) -> String {
    let Some(path) = url.strip_prefix("file://") else { return url.to_owned() };
    let mut out = String::from("file://");
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn metadata(t: Option<&Track>) -> HashMap<String, Value<'static>> {
    let mut m = HashMap::from([("mpris:trackid".to_owned(), Value::from(track_id(t)))]);
    let Some(t) = t else { return m };
    m.insert("xesam:title".into(), t.name.clone().into());
    m.insert("xesam:artist".into(), t.artists.iter().map(|a| a.name.clone()).collect::<Vec<_>>().into());
    if t.duration_ms > 0 {
        m.insert("mpris:length".into(), micros(t.duration_ms).into());
    }
    if let Some(al) = t.album.as_ref().filter(|a| !a.name.is_empty()) {
        m.insert("xesam:album".into(), al.name.clone().into());
    }
    if let Some(url) = t.image(300) {
        m.insert("mpris:artUrl".into(), escaped(&url).into());
    }
    match crate::local::path_of(&t.uri) {
        Some(p) => {
            m.insert("xesam:url".into(), escaped(&format!("file://{}", p.display())).into());
        }
        None if !t.id.is_empty() => {
            m.insert("xesam:url".into(), format!("https://open.spotify.com/track/{}", t.id).into());
        }
        None => {}
    }
    m
}

/// `org.mpris.MediaPlayer2`: the program.
struct App {
    cmds: UnboundedSender<Cmd>,
    ctx: egui::Context,
}

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl App {
    fn raise(&self) {
        use egui::{UserAttentionType, ViewportCommand as V};
        self.ctx.send_viewport_cmd(V::Minimized(false));
        self.ctx.send_viewport_cmd(V::Focus);
        self.ctx.send_viewport_cmd(V::RequestUserAttention(UserAttentionType::Informational));
        self.ctx.request_repaint();
    }
    fn quit(&self) {
        QUIT.store(true, Relaxed);
        let _ = self.cmds.send(Cmd::Quit);
    }
    #[zbus(property)]
    fn can_quit(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn can_raise(&self) -> bool {
        true
    }
    #[zbus(property)]
    fn has_track_list(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn identity(&self) -> &str {
        "Resona"
    }
    #[zbus(property)]
    fn desktop_entry(&self) -> &str {
        "resona"
    }
    #[zbus(property)]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }
    #[zbus(property)]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

/// `org.mpris.MediaPlayer2.Player`: what's playing.
struct Player {
    cmds: UnboundedSender<Cmd>,
    now: Arc<Mutex<Playback>>,
}

impl Player {
    fn send(&self, c: Cmd) {
        let _ = self.cmds.send(c);
    }
    fn read<T>(&self, f: impl FnOnce(&Playback) -> T) -> T {
        f(&self.now.lock().unwrap())
    }
    fn has_track(&self) -> bool {
        self.read(|p| p.track.is_some())
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn next(&self) {
        self.send(Cmd::Next);
    }
    fn previous(&self) {
        self.send(Cmd::Prev);
    }
    fn play_pause(&self) {
        self.send(Cmd::TogglePause);
    }
    fn play(&self) {
        self.send(Cmd::SetPlaying(true));
    }
    fn pause(&self) {
        self.send(Cmd::SetPlaying(false));
    }
    fn stop(&self) {
        self.send(Cmd::SetPlaying(false));
    }
    /// Seek by `offset` microseconds. Past the end means the next song.
    fn seek(&self, offset: i64) {
        let Some((at, len)) = self.read(|p| p.track.as_ref().map(|t| (p.position_now(), t.duration_ms))) else {
            return;
        };
        let to = at.saturating_add_signed(offset / 1000);
        self.send(if len > 0 && to >= len { Cmd::Next } else { Cmd::Seek(to) });
    }
    /// Seek to `position` microseconds, unless another song has started since or it's out of range.
    fn set_position(&self, track: ObjectPath<'_>, position: i64) {
        let Ok(us) = u64::try_from(position) else { return };
        let fits =
            self.read(|p| p.track.as_ref().is_some_and(|t| track_id(Some(t)) == track && us / 1000 <= t.duration_ms));
        if fits {
            self.send(Cmd::Seek(us / 1000));
        }
    }
    fn open_uri(&self, _uri: &str) -> fdo::Result<()> {
        Err(fdo::Error::NotSupported("Resona doesn't open links".into()))
    }

    #[zbus(property)]
    fn playback_status(&self) -> &'static str {
        self.read(status)
    }
    #[zbus(property)]
    fn loop_status(&self) -> &'static str {
        self.read(|p| loop_status(p.repeat))
    }
    #[zbus(property)]
    fn set_loop_status(&self, s: String) {
        let r = match s.as_str() {
            "Track" => Repeat::One,
            "Playlist" => Repeat::All,
            _ => Repeat::Off,
        };
        self.send(Cmd::Repeat(r));
    }
    #[zbus(property)]
    fn shuffle(&self) -> bool {
        self.read(|p| p.shuffle)
    }
    #[zbus(property)]
    fn set_shuffle(&self, on: bool) {
        self.send(Cmd::Shuffle(on));
    }
    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.read(|p| p.volume.into())
    }
    #[zbus(property)]
    fn set_volume(&self, v: f64) {
        self.send(Cmd::Volume(v.clamp(0.0, 1.0) as f32));
    }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedValue> {
        let m = self.read(|p| metadata(p.track.as_ref()));
        m.into_iter().filter_map(|(k, v)| Some((k, OwnedValue::try_from(v).ok()?))).collect()
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        self.read(|p| micros(p.position_now()))
    }
    #[zbus(property)]
    fn rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn set_rate(&self, _rate: f64) {}
    #[zbus(property)]
    fn minimum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn maximum_rate(&self) -> f64 {
        1.0
    }
    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.has_track()
    }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.has_track()
    }
    #[zbus(property)]
    fn can_play(&self) -> bool {
        self.has_track()
    }
    #[zbus(property)]
    fn can_pause(&self) -> bool {
        self.has_track()
    }
    #[zbus(property)]
    fn can_seek(&self) -> bool {
        self.has_track()
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_control(&self) -> bool {
        true
    }
}

/// Ends the process after `QUIT`, giving the window a moment to close by itself first.
pub fn finish_quit(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    ctx.request_repaint();
    std::thread::sleep(Duration::from_millis(500));
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing(uri: &str, at: u64) -> Playback {
        let track = Track { uri: uri.into(), name: uri.into(), duration_ms: 200_000, ..Default::default() };
        Playback { track: Some(track), playing: true, position_ms: at, ..Default::default() }
    }

    #[test]
    fn only_what_changed_is_announced() {
        let a = playing("spotify:track:a", 0);
        assert!(changes(&a, &a.clone()).is_empty());
        let paused = Playback { playing: false, ..a.clone() };
        assert_eq!(changes(&a, &paused).into_keys().collect::<Vec<_>>(), ["PlaybackStatus"]);
        assert!(changes(&a, &playing("spotify:track:b", 0)).contains_key("Metadata"));
        assert!(changes(&Playback::default(), &a).contains_key("CanPlay"));
    }

    #[test]
    fn seeks_are_told_from_playing_on_and_from_new_songs() {
        let a = playing("a", 10_000);
        assert!(!jumped(&a, &playing("a", 10_300)));
        assert!(jumped(&a, &playing("a", 60_000)));
        assert!(!jumped(&a, &playing("b", 60_000)));
    }

    #[test]
    fn file_addresses_are_escaped() {
        assert_eq!(escaped("file:///m/A b#1é.mp3"), "file:///m/A%20b%231%C3%A9.mp3");
        assert_eq!(escaped("https://i.scdn.co/image/a?b"), "https://i.scdn.co/image/a?b");
    }

    #[test]
    fn nothing_playing_still_has_a_track_id() {
        assert_eq!(track_id(None).as_str(), NO_TRACK);
        assert_eq!(metadata(None).len(), 1);
        assert_eq!(status(&Playback::default()), "Stopped");
    }

    /// Plays a silent file through the real backend and controls it from another connection, as a
    /// media key would. Needs a sound output, and a bus and folders of its own:
    /// `dbus-run-session -- cargo test --release -- --ignored media_controls`
    #[test]
    #[ignore = "needs a session bus and sound"]
    fn media_controls_reach_the_player() {
        let dir = std::env::temp_dir().join(format!("resona-mpris-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Safety: run on its own (see above), so nothing else reads the environment meanwhile.
        unsafe {
            std::env::set_var("XDG_CONFIG_HOME", &dir);
            std::env::set_var("XDG_CACHE_HOME", &dir);
        }
        // A minute of silence: 8 kHz, 16 bit, mono.
        let len = 60 * 16_000u32;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + len).to_le_bytes());
        wav.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
        wav.extend(8000u32.to_le_bytes());
        wav.extend(16_000u32.to_le_bytes());
        wav.extend(b"\x02\0\x10\0data");
        wav.extend(len.to_le_bytes());
        wav.resize(wav.len() + len as usize, 0);
        let songs: Vec<Track> = ["one #1.wav", "two.wav"]
            .iter()
            .map(|name| {
                let path = dir.join(name);
                std::fs::write(&path, &wav).unwrap();
                Track {
                    uri: format!("{}{}", crate::local::PREFIX, path.display()),
                    name: (*name).into(),
                    duration_ms: 60_000,
                    kind: "track".into(),
                    ..Default::default()
                }
            })
            .collect();

        let (backend, _events) = crate::spotify::start(egui::Context::default());
        let bus = zbus::blocking::Connection::session().unwrap();
        let player = || zbus::blocking::Proxy::new(&bus, NAME, PATH, PLAYER).unwrap();
        // Uncached, so each check asks Resona.
        let get = |p: &str| -> Option<OwnedValue> {
            let m = bus.call_method(Some(NAME), PATH, Some("org.freedesktop.DBus.Properties"), "Get", &(PLAYER, p));
            m.ok()?.body().deserialize().ok()
        };
        let text = |p: &str| get(p).and_then(|v| String::try_from(v).ok()).unwrap_or_default();
        let title = || {
            let m = get("Metadata").and_then(|v| HashMap::<String, OwnedValue>::try_from(v).ok()).unwrap_or_default();
            m.get("xesam:title").and_then(|t| t.downcast_ref::<String>().ok()).unwrap_or_default()
        };
        let at = || get("Position").and_then(|v| i64::try_from(v).ok()).unwrap_or(-1);
        let wait = |what: &str, ok: &dyn Fn() -> bool| {
            for _ in 0..100 {
                if ok() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            panic!("never happened: {what}");
        };

        wait("on the bus", &|| text("PlaybackStatus") == "Stopped");
        backend.send(Cmd::Play { key: "local".into(), tracks: songs, index: 0 });
        wait("playing", &|| text("PlaybackStatus") == "Playing" && title() == "one #1.wav");
        wait("time passes", &|| at() > 300_000);
        player().call_method("Pause", &()).unwrap();
        wait("paused", &|| text("PlaybackStatus") == "Paused");
        player().call_method("Pause", &()).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(text("PlaybackStatus"), "Paused", "pausing twice doesn't play");
        player().call_method("PlayPause", &()).unwrap();
        wait("playing again", &|| text("PlaybackStatus") == "Playing");
        player().call_method("Seek", &(30_000_000i64,)).unwrap();
        wait("seeked", &|| (30_000_000..40_000_000).contains(&at()));
        player().call_method("Next", &()).unwrap();
        wait("the next song", &|| title() == "two.wav");
        player().set_property("Volume", 0.25).unwrap();
        wait("volume", &|| get("Volume").and_then(|v| f64::try_from(v).ok()) == Some(0.25));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
