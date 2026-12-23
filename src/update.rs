//! Self-update from GitHub Releases.
//!
//! A check asks GitHub for the latest release. If it is newer, its zip is downloaded, checked
//! against the `.sha256` file published next to it, and the program (`resona.exe`, or `resona` on
//! Linux) is taken out of it. The running program is then renamed to `resona.old.exe` /
//! `resona.old` (Windows and Linux both allow renaming a running program) and the new one put in its place, so the next start runs the new version. The old file is
//! deleted on the next start.
//!
//! Work runs on a background thread; the UI polls `Updater::state`.

use anyhow::{Context as _, Result, anyhow, bail};
use eframe::egui;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

/// The GitHub repository releases come from.
pub const REPO: &str = "n-xsi/resona";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Release asset to install, e.g. `resona-0.2.0-windows-x64.zip`.
/// The release zip for this platform, and the program's name inside it.
#[cfg(windows)]
const ASSET_SUFFIX: &str = "-windows-x64.zip";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const ASSET_SUFFIX: &str = "-linux-x86_64.zip";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const ASSET_SUFFIX: &str = "-linux-arm64.zip";
#[cfg(windows)]
const BIN_NAME: &str = "resona.exe";
#[cfg(not(windows))]
const BIN_NAME: &str = "resona";
/// Command-line flag a restarted Resona gets: wait for this process id to exit first.
pub const WAIT_FLAG: &str = "--wait-for";

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    /// The release page, for "What's new".
    pub url: String,
    zip_url: String,
    sha_url: Option<String>,
    size: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Updates don't apply to this copy (a development build, or a preview).
    Disabled(&'static str),
    Idle,
    Checking,
    UpToDate,
    Available(Release),
    Downloading {
        version: String,
        done: u64,
        total: u64,
    },
    /// The new version is in place; it runs after a restart.
    Ready(String),
    Failed(String),
}

impl State {
    pub fn busy(&self) -> bool {
        matches!(self, State::Checking | State::Downloading { .. })
    }
}

#[derive(Clone)]
pub struct Updater {
    state: Arc<Mutex<State>>,
    ctx: egui::Context,
}

impl Updater {
    pub fn new(ctx: egui::Context) -> Self {
        let state = match disabled_reason() {
            Some(why) => State::Disabled(why),
            None => {
                cleanup();
                State::Idle
            }
        };
        Self { state: Arc::new(Mutex::new(state)), ctx }
    }

    pub fn state(&self) -> State {
        self.state.lock().unwrap().clone()
    }

    /// Shows a given state, for layout previews.
    pub fn preview(&self, s: State) {
        self.set(s);
    }

    fn set(&self, s: State) {
        *self.state.lock().unwrap() = s;
        self.ctx.request_repaint();
    }

    /// Look for a newer release; with `install`, download and install it straight away.
    /// Does nothing while busy, disabled, or once an update is waiting for a restart.
    pub fn check(&self, install: bool) {
        if !self.can_start() {
            return;
        }
        self.set(State::Checking);
        let me = self.clone();
        std::thread::Builder::new()
            .name("update-check".into())
            .spawn(move || match latest(VERSION) {
                Ok(Some(r)) if install => me.run_install(r),
                Ok(Some(r)) => me.set(State::Available(r)),
                Ok(None) => me.set(State::UpToDate),
                Err(e) => {
                    log::warn!("update check failed: {e:#}");
                    me.set(State::Failed(format!("Couldn't check for updates: {e}")));
                }
            })
            .ok();
    }

    /// Download and install a release found by `check`.
    pub fn install(&self) {
        let State::Available(r) = self.state() else { return };
        let me = self.clone();
        std::thread::Builder::new().name("update-install".into()).spawn(move || me.run_install(r)).ok();
    }

    fn can_start(&self) -> bool {
        !matches!(self.state(), State::Disabled(_) | State::Ready(_)) && !self.state().busy()
    }

    fn run_install(&self, r: Release) {
        let version = r.version.clone();
        self.set(State::Downloading { version: version.clone(), done: 0, total: r.size });
        let swap = exe().map_err(anyhow::Error::from).and_then(|exe| {
            download_and_swap(&r, &exe, |done, total| {
                self.set(State::Downloading { version: version.clone(), done, total });
            })
        });
        match swap {
            Ok(()) => {
                log::info!("updated to {version}; it runs after a restart");
                note_installed_version(&version);
                self.set(State::Ready(version));
            }
            Err(e) => {
                log::warn!("update to {version} failed: {e:#}");
                self.set(State::Failed(format!("Couldn't install {version}: {e}")));
            }
        }
    }
}

/// The installer's key under Uninstall (its AppId, see installer/resona.iss).
#[cfg(windows)]
const UNINSTALL_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{D9E05330-9B48-4FB9-BBD0-120B39FE3973}_is1";

/// If Resona was installed with its installer, show the new version in Windows' list of apps.
fn note_installed_version(version: &str) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegOpenKeyExW, RegSetValueExW,
        };
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, wide(UNINSTALL_KEY).as_ptr(), 0, KEY_SET_VALUE, &mut key) != 0 {
            return; // not installed with the installer
        }
        let data = wide(version);
        RegSetValueExW(key, wide("DisplayVersion").as_ptr(), 0, REG_SZ, data.as_ptr().cast(), (data.len() * 2) as u32);
        RegCloseKey(key);
    }
    #[cfg(not(windows))]
    let _ = version;
}

/// Where this program was started from. Asking again after an update gives the wrong answer on
/// Linux: it follows the running file, by then renamed to `resona.old`.
static EXE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Called first thing in `main`, before anything can be renamed.
pub fn remember_exe() {
    let _ = exe();
}

fn exe() -> std::io::Result<PathBuf> {
    if let Some(p) = EXE.get() {
        return Ok(p.clone());
    }
    let p = std::env::current_exe()?;
    Ok(EXE.get_or_init(|| p).clone())
}

/// Start the (new) exe and let this one close. The new process waits for this one to exit, so
/// the two never run Spotify's player at the same time.
pub fn restart() -> Result<()> {
    let exe = exe()?;
    std::process::Command::new(exe).arg(WAIT_FLAG).arg(std::process::id().to_string()).spawn()?;
    Ok(())
}

/// Called at startup with the command-line arguments: after a restart, wait (up to 15 s) for
/// the previous process to exit.
pub fn wait_for_previous(args: &[String]) {
    let Some(pid) = args.iter().position(|a| a == WAIT_FLAG).and_then(|i| args.get(i + 1)?.parse::<u32>().ok()) else {
        return;
    };
    #[cfg(not(windows))]
    {
        let proc_dir = std::path::PathBuf::from(format!("/proc/{pid}"));
        let until = std::time::Instant::now() + Duration::from_secs(15);
        while proc_dir.exists() && std::time::Instant::now() < until {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, 15_000);
            CloseHandle(h);
        }
    }
}

/// Why this copy can't update itself, if it can't.
fn disabled_reason() -> Option<&'static str> {
    if std::env::var("RESONA_PREVIEW").is_ok() {
        return Some("Updates are off in preview mode.");
    }
    if cfg!(debug_assertions) {
        return Some("Updates are off in debug builds.");
    }
    let exe = exe().ok()?;
    // Built from a source checkout: updating would overwrite the developer's own build.
    if exe.ancestors().skip(1).any(|d| d.join("Cargo.toml").is_file()) {
        return Some("This copy was built from source; update it with git.");
    }
    // Installed by a package manager (the AUR package, say): it updates Resona, not Resona itself.
    if cfg!(not(windows)) && (exe.starts_with("/usr") || exe.starts_with("/opt")) {
        return Some("Resona was installed by your package manager; it updates Resona too.");
    }
    None
}

fn old_exe(exe: &Path) -> PathBuf {
    let stem = exe.file_stem().and_then(|s| s.to_str()).unwrap_or("resona");
    exe.with_file_name(if cfg!(windows) { format!("{stem}.old.exe") } else { format!("{stem}.old") })
}

fn work_dir() -> PathBuf {
    crate::config::cache_root().join("update")
}

/// Remove what an earlier update left behind.
fn cleanup() {
    if let Ok(exe) = exe() {
        let _ = std::fs::remove_file(old_exe(&exe));
    }
    let _ = std::fs::remove_dir_all(work_dir());
}

fn client() -> Result<reqwest::blocking::Client> {
    Ok(reqwest::blocking::Client::builder()
        .user_agent(format!("Resona/{VERSION}"))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .build()?)
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// The latest release, if it's newer than `current` and has a zip for this platform.
fn latest(current: &str) -> Result<Option<Release>> {
    let rel: GhRelease = client()?
        .get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .send()?
        .error_for_status()?
        .json()?;
    if rel.draft || rel.prerelease {
        return Ok(None);
    }
    let version = rel.tag_name.trim_start_matches('v').to_owned();
    if !newer(&version, current) {
        return Ok(None);
    }
    let Some(zip) = rel.assets.iter().find(|a| a.name.ends_with(ASSET_SUFFIX)) else {
        return Ok(None);
    };
    let sha = rel.assets.iter().find(|a| a.name == format!("{}.sha256", zip.name));
    Ok(Some(Release {
        version,
        url: rel.html_url,
        zip_url: zip.browser_download_url.clone(),
        sha_url: sha.map(|a| a.browser_download_url.clone()),
        size: zip.size,
    }))
}

/// Whether version `a` is newer than `b` (both `major.minor.patch`; anything unparsable is not newer).
fn newer(a: &str, b: &str) -> bool {
    fn parse(v: &str) -> Option<(u64, u64, u64)> {
        let core = v.split(['-', '+']).next()?;
        let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
        Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
    }
    matches!((parse(a), parse(b)), (Some(a), Some(b)) if a > b)
}

/// Download `r`, verify it, and put its program at `exe` (the old file moves aside).
fn download_and_swap(r: &Release, exe: &Path, progress: impl Fn(u64, u64)) -> Result<()> {
    let http = client()?;
    let dir = work_dir();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;

    // Download the zip, hashing it on the way.
    let mut resp = http.get(&r.zip_url).send()?.error_for_status()?;
    let total = resp.content_length().unwrap_or(r.size);
    let mut bytes = Vec::with_capacity(total as usize);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = resp.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        bytes.extend_from_slice(&buf[..n]);
        progress(bytes.len() as u64, total);
    }

    // Check it against the published checksum.
    let Some(sha_url) = &r.sha_url else { bail!("the release has no checksum file") };
    let expected = http.get(sha_url).send()?.error_for_status()?.text()?;
    let expected = expected.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    let actual: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if expected != actual {
        bail!("the download is damaged (checksum mismatch)");
    }

    // Take the program out of the zip.
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).context("not a valid zip")?;
    let new_exe = dir.join(BIN_NAME);
    {
        let name = zip
            .file_names()
            .filter_map(|n| n.ok().map(|n| n.into_owned()))
            .find(|n| n.rsplit(['/', '\\']).next() == Some(BIN_NAME))
            .ok_or_else(|| anyhow!("{BIN_NAME} is missing from the download"))?;
        let mut entry = zip.by_name(&name)?;
        let mut out = std::fs::File::create(&new_exe)?;
        std::io::copy(&mut entry, &mut out)?;
    }

    // Swap: move the running exe aside, put the new one in its place.
    let old = old_exe(exe);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).context("couldn't replace the program file (is the folder read-only?)")?;
    if let Err(e) = std::fs::copy(&new_exe, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(e).context("couldn't write the new version");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(exe, std::fs::Permissions::from_mode(0o755))?;
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Installs the latest published release over a dummy exe. Needs the network:
    /// `cargo test --release -- --ignored`.
    #[test]
    #[ignore]
    fn installs_latest_release() {
        let dir = std::env::temp_dir().join(format!("resona-update-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(BIN_NAME);
        std::fs::write(&exe, b"old build").unwrap();

        let r = latest("0.0.0").unwrap().expect("a published release");
        let seen = std::cell::Cell::new(0u64);
        download_and_swap(&r, &exe, |done, _| seen.set(done)).unwrap();

        assert!(seen.get() > 0, "progress was reported");
        assert_eq!(std::fs::read(old_exe(&exe)).unwrap(), b"old build");
        let new = std::fs::read(&exe).unwrap();
        let magic: &[u8] = if cfg!(windows) { b"MZ" } else { b"\x7fELF" };
        assert!(new.len() > 1_000_000 && new.starts_with(magic), "this platform's program is in place");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn compares_versions() {
        assert!(newer("0.2.0", "0.1.0"));
        assert!(newer("0.10.0", "0.9.9"));
        assert!(newer("1.0", "0.9.9"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("0.1.0", "0.2.0"));
        assert!(!newer("latest", "0.1.0"));
        assert!(!newer("0.1.0-beta", "0.1.0"));
    }
}
