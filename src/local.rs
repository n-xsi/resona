//! Music files on this PC: finding them, reading their tags, and playing them.
//!
//! Local tracks are ordinary `Track`s whose URI is `resona-local:<path>`, so they go through
//! the same lists, queue and controls as Spotify tracks; only the audio comes from here.

use crate::config;
use crate::model::{Album, ArtistRef, Image, Track};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

pub const PREFIX: &str = "resona-local:";
const EXTS: &[&str] = &["mp3", "flac", "m4a", "aac", "mp4", "ogg", "oga", "wav"];
const MAX_FILES: usize = 50_000;

pub fn is_local(uri: &str) -> bool {
    uri.starts_with(PREFIX)
}

pub fn path_of(uri: &str) -> Option<PathBuf> {
    uri.strip_prefix(PREFIX).map(PathBuf::from)
}

/// The user's Music folder, the default place to look.
pub fn default_dirs() -> Vec<String> {
    dirs::audio_dir().map(|d| vec![d.display().to_string()]).unwrap_or_default()
}

/// Tags already read, by path, with the file's size and modified time when read.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Index {
    files: HashMap<String, (u64, u64, Track)>,
}

/// Every audio file under `dirs` (recursively), sorted by artist, album and title. Tags are
/// read only for files that are new or changed since the last scan.
pub fn scan(dirs: &[String]) -> Vec<Track> {
    // Tests use their own index, so they never touch the real one.
    let key = if cfg!(test) { "local-index-test" } else { "local-index-3" };
    let old: Index = config::load_json(key).unwrap_or_default();
    let mut index = Index::default();
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut stack: Vec<(PathBuf, u32)> = dirs.iter().map(|d| (PathBuf::from(d), 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if depth < 12 {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            let ext = p.extension().and_then(|x| x.to_str()).map(|x| x.to_ascii_lowercase()).unwrap_or_default();
            if !EXTS.contains(&ext.as_str()) {
                continue;
            }
            let key = p.display().to_string();
            if !seen.insert(key.to_lowercase()) || out.len() >= MAX_FILES {
                continue;
            }
            let meta = e.metadata().ok();
            let len = meta.as_ref().map(|m| m.len()).unwrap_or(0);
            let mtime = meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let t = match old.files.get(&key) {
                Some((m, l, t)) if *m == mtime && *l == len => t.clone(),
                _ => read_track(&p),
            };
            index.files.insert(key, (mtime, len, t.clone()));
            out.push(t);
        }
    }
    config::save_json(key, &index);
    let k = |t: &Track| {
        (
            t.artist_line().to_lowercase(),
            t.album.as_ref().map(|a| a.name.to_lowercase()).unwrap_or_default(),
            t.name.to_lowercase(),
        )
    };
    out.sort_by_cached_key(k);
    out
}

/// A track from a file's tags, falling back to its file name.
fn read_track(p: &Path) -> Track {
    use lofty::prelude::*;
    let mut title = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (mut artist, mut album, mut dur, mut art) = (String::new(), String::new(), 0u64, None);
    match lofty::read_from_path(p) {
        Ok(f) => {
            dur = f.properties().duration().as_millis() as u64;
            if let Some(tag) = f.primary_tag().or_else(|| f.first_tag()) {
                if let Some(t) = tag.title().filter(|t| !t.trim().is_empty()) {
                    title = t.into_owned();
                }
                artist = tag.artist().map(|s| s.into_owned()).unwrap_or_default();
                album = tag.album().map(|s| s.into_owned()).unwrap_or_default();
                if let Some(pic) = tag.pictures().first() {
                    art = save_art(p, pic.data());
                }
            }
        }
        Err(e) => log::debug!("tags of {}: {e}", p.display()),
    }
    if art.is_none() {
        art = folder_art(p);
    }
    let artists: Vec<ArtistRef> = artist
        .split(['/', ';'])
        .map(|a| a.trim())
        .filter(|a| !a.is_empty())
        .map(|a| ArtistRef { id: String::new(), name: a.to_owned() })
        .collect();
    Track {
        uri: format!("{PREFIX}{}", p.display()),
        name: title,
        duration_ms: dur,
        artists: if artists.is_empty() {
            vec![ArtistRef { id: String::new(), name: "Unknown artist".into() }]
        } else {
            artists
        },
        album: Some(Album {
            name: album,
            images: art.map(|url| vec![Image { url, width: 640 }]).unwrap_or_default(),
            ..Default::default()
        }),
        kind: "track".into(),
        ..Default::default()
    }
}

fn file_url(p: &Path) -> String {
    format!("file://{}", p.display().to_string().replace('\\', "/"))
}

/// Saves a file's embedded cover so the art loader can show it.
fn save_art(p: &Path, bytes: &[u8]) -> Option<String> {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    p.hash(&mut h);
    let dir = config::cache_root().join("local-art");
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join(format!("{:016x}.img", h.finish()));
    std::fs::write(&out, bytes).ok()?;
    Some(file_url(&out))
}

/// cover.jpg / folder.jpg next to the file.
fn folder_art(p: &Path) -> Option<String> {
    let dir = p.parent()?;
    ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "front.jpg", "front.png", "album.jpg"]
        .iter()
        .map(|n| dir.join(n))
        .find(|f| f.is_file())
        .map(|f| file_url(&f))
}

pub enum PlayerCmd {
    /// Play a file from a position (ms); the number tags the "ended" report.
    Load(PathBuf, u64, u64),
    Pause,
    Resume,
    Seek(u64),
    Volume(f32),
    Stop,
}

/// Plays one file at a time on its own thread. `ended(n, error)` is called when the file
/// started by `Load(.., n)` finishes or can't be played.
pub struct Player {
    tx: mpsc::Sender<PlayerCmd>,
}

impl Player {
    pub fn start(ended: impl Fn(u64, Option<String>) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel::<PlayerCmd>();
        std::thread::Builder::new()
            .name("local-audio".into())
            .spawn(move || {
                // The output device opens on first use, so Spotify-only sessions never touch it.
                let mut sink: Option<rodio::MixerDeviceSink> = None;
                let mut player: Option<rodio::Player> = None;
                let (mut current, mut vol, mut live) = (0u64, 0.6f32, false);
                loop {
                    match rx.recv_timeout(Duration::from_millis(200)) {
                        Ok(PlayerCmd::Load(path, pos, n)) => {
                            current = n;
                            live = false;
                            if let Some(p) = player.take() {
                                p.stop();
                            }
                            if sink.is_none() {
                                match rodio::DeviceSinkBuilder::open_default_sink() {
                                    Ok(mut s) => {
                                        s.log_on_drop(false);
                                        sink = Some(s);
                                    }
                                    Err(e) => {
                                        ended(n, Some(format!("no audio output: {e}")));
                                        continue;
                                    }
                                }
                            }
                            let dec = std::fs::File::open(&path)
                                .map_err(|e| e.to_string())
                                .and_then(|f| rodio::Decoder::try_from(f).map_err(|e| e.to_string()));
                            match dec {
                                Ok(d) => {
                                    let p = rodio::Player::connect_new(sink.as_ref().unwrap().mixer());
                                    p.set_volume(gain(vol));
                                    p.append(d);
                                    if pos > 0 {
                                        let _ = p.try_seek(Duration::from_millis(pos));
                                    }
                                    player = Some(p);
                                    live = true;
                                }
                                Err(e) => ended(n, Some(e)),
                            }
                        }
                        Ok(PlayerCmd::Pause) => {
                            if let Some(p) = &player {
                                p.pause();
                            }
                        }
                        Ok(PlayerCmd::Resume) => {
                            if let Some(p) = &player {
                                p.play();
                            }
                        }
                        Ok(PlayerCmd::Seek(ms)) => {
                            if let Some(p) = &player {
                                if let Err(e) = p.try_seek(Duration::from_millis(ms)) {
                                    log::warn!("local seek: {e}");
                                }
                            }
                        }
                        Ok(PlayerCmd::Volume(v)) => {
                            vol = v;
                            if let Some(p) = &player {
                                p.set_volume(gain(v));
                            }
                        }
                        Ok(PlayerCmd::Stop) => {
                            live = false;
                            if let Some(p) = player.take() {
                                p.stop();
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                    if live && player.as_ref().is_some_and(|p| p.empty()) {
                        live = false;
                        ended(current, None);
                    }
                }
            })
            .expect("spawn local audio thread");
        Player { tx }
    }

    pub fn send(&self, c: PlayerCmd) {
        let _ = self.tx.send(c);
    }
}

/// Slider position to loudness: a squared curve sounds even across the range.
fn gain(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One second of silence as a 16-bit mono WAV.
    fn wav(path: &Path) {
        let rate = 8000u32;
        let data = vec![0u8; rate as usize * 2];
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&16u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(&data);
        std::fs::write(path, b).unwrap();
    }

    #[test]
    fn finds_reads_and_decodes_files() {
        let dir = std::env::temp_dir().join(format!("resona-local-test-{}", std::process::id()));
        let sub = dir.join("Album");
        std::fs::create_dir_all(&sub).unwrap();
        wav(&sub.join("First Song.wav"));
        std::fs::write(sub.join("notes.txt"), "not music").unwrap();
        let tracks: Vec<Track> = {
            let found = scan(&[dir.display().to_string()]);
            found.into_iter().filter(|t| t.uri.contains("resona-local-test")).collect()
        };
        assert_eq!(tracks.len(), 1);
        let t = &tracks[0];
        assert_eq!(t.name, "First Song");
        assert!(t.playable() && is_local(&t.uri));
        assert!((900..=1100).contains(&t.duration_ms), "duration {}", t.duration_ms);
        let path = path_of(&t.uri).unwrap();
        if let Err(e) = rodio::Decoder::try_from(std::fs::File::open(path).unwrap()) {
            panic!("decode: {e}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
