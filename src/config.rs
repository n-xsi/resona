//! Settings file, data folders, the on-disk JSON cache and small filesystem helpers.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    hash::{Hash, Hasher},
    path::{Path, PathBuf},
};

pub const REDIRECT_URI: &str = "http://127.0.0.1:8898/login";
pub const DASHBOARD_URL: &str = "https://developer.spotify.com/dashboard";
pub const SOLOIST_KEY_URL: &str = "https://developer.spotify.com/dashboard/soloist";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Client ID of the user's own Spotify developer app, used for Web API requests.
    pub client_id: String,
    /// Whether a Soloist API key has been handed to Soloist (the key itself is kept by Soloist).
    pub soloist_key: bool,
    /// Audio cache limit in GB.
    pub audio_cache_gb: u32,
    /// Last volume, 0..1, restored at startup.
    pub volume: f32,
    /// Shuffle on/off, remembered between runs.
    pub shuffle: bool,
    /// How Resona keeps itself up to date.
    pub updates: UpdateMode,
    /// Settings from before 0.5.1 had updates install on their own by default; they're moved
    /// to asking first once (this marks it done). Missing from older files, so false there.
    #[serde(default)]
    pub updates_ask_first: bool,
    /// After a song played on its own, keep playing similar songs.
    pub radio: bool,
    /// Home offers to connect Spotify's own home page (until "Not now").
    pub offer_connect: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateMode {
    /// Check now and then, download and install in the background; it applies on restart.
    Auto,
    /// Check now and then, and say when there's a new version; install only when asked.
    #[default]
    Notify,
    /// Only check when asked to.
    Off,
}

impl UpdateMode {
    pub const ALL: [UpdateMode; 3] = [UpdateMode::Notify, UpdateMode::Auto, UpdateMode::Off];
    pub fn label(self) -> &'static str {
        match self {
            UpdateMode::Auto => "Install automatically",
            UpdateMode::Notify => "Tell me first",
            UpdateMode::Off => "Don't check",
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            client_id: String::new(),
            soloist_key: false,
            audio_cache_gb: 2,
            volume: 0.6,
            shuffle: false,
            updates: UpdateMode::Notify,
            updates_ask_first: true,
            radio: true,
            offer_connect: true,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let mut s: Self = std::fs::read_to_string(data_dir().join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if !s.updates_ask_first {
            s.updates_ask_first = true;
            if s.updates == UpdateMode::Auto {
                s.updates = UpdateMode::Notify;
            }
            s.save();
        }
        s
    }
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(data_dir());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(data_dir().join("settings.json"), s);
        }
    }
}

/// Write a file only the user can read, for logins. (Windows' app data folder already is.)
pub fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut o = std::fs::File::options();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(path)?;
    // The mode above is only for new files; earlier versions left theirs readable by everyone.
    #[cfg(unix)]
    f.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    f.write_all(text.as_bytes())
}

pub fn valid_client_id(s: &str) -> bool {
    s.len() == 32 && s.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Roaming app data: settings and login.
pub fn data_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| app_dir(dirs::config_dir().unwrap_or_else(std::env::temp_dir))).clone()
}

/// Local cache root.
pub fn cache_root() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| app_dir(dirs::cache_dir().unwrap_or_else(std::env::temp_dir))).clone()
}

/// `base\Resona`; previews use `base\Resona-preview` so they never touch real data.
fn app_dir(base: PathBuf) -> PathBuf {
    if std::env::var("RESONA_PREVIEW").is_ok() {
        return base.join("Resona-preview");
    }
    base.join("Resona")
}
pub fn image_dir() -> PathBuf {
    cache_root().join("images")
}
pub fn json_dir() -> PathBuf {
    cache_root().join("data")
}

pub(crate) fn hash_name(s: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

fn safe_key(key: &str) -> String {
    key.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

pub fn save_json<T: Serialize>(key: &str, value: &T) {
    let dir = json_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_vec(value) {
        let tmp = dir.join(format!("{}.tmp", safe_key(key)));
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(tmp, dir.join(format!("{}.json", safe_key(key))));
        }
    }
}

pub fn load_json<T: DeserializeOwned>(key: &str) -> Option<T> {
    let bytes = std::fs::read(json_dir().join(format!("{}.json", safe_key(key)))).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// Like `save_json`, but the entry keeps its age: for adding to it without making it fresh.
pub fn update_json<T: Serialize>(key: &str, value: &T) {
    let path = json_dir().join(format!("{}.json", safe_key(key)));
    let when = std::fs::metadata(&path).and_then(|m| m.modified());
    save_json(key, value);
    if let (Ok(t), Ok(f)) = (when, std::fs::File::options().write(true).open(&path)) {
        let _ = f.set_modified(t);
    }
}

pub fn remove_json(key: &str) {
    let _ = std::fs::remove_file(json_dir().join(format!("{}.json", safe_key(key))));
}

/// Age of a cached JSON entry.
pub fn json_age(key: &str) -> Option<std::time::Duration> {
    std::fs::metadata(json_dir().join(format!("{}.json", safe_key(key))))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
}

pub fn dir_size(p: &Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(p) else { return 0 };
    rd.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

pub fn clear_dir(p: &Path) {
    let _ = std::fs::remove_dir_all(p);
    let _ = std::fs::create_dir_all(p);
}

/// Delete the oldest files in `dir` until it is under `limit` bytes.
pub fn trim_dir(dir: &Path, limit: u64) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = rd
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            m.is_file().then(|| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    if total <= limit {
        return;
    }
    files.sort_by_key(|f| f.0);
    for (_, len, path) in files {
        if total <= limit {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

#[cfg(test)]
mod update_mode_tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn logins_are_private() {
        use std::os::unix::fs::PermissionsExt;
        let path = std::env::temp_dir().join(format!("resona-private-{}", std::process::id()));
        std::fs::write(&path, "an older, longer login").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_private(&path, "new").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn older_settings_ask_before_updating() {
        let old: Settings = serde_json::from_str(r#"{"client_id":"x","updates":"Auto"}"#).unwrap();
        assert!(!old.updates_ask_first, "older files must go through the one-time move");
        assert_eq!(Settings::default().updates, UpdateMode::Notify);
    }
}
