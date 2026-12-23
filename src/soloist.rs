//! Spotify Soloist, the official headless Spotify Connect player, run as a hidden child process.
//! Resona downloads it from Spotify's CDN into its own folder (Spotify asks third parties not to
//! redistribute the binary), keeps it updated (builds expire after 90 days), and talks to it over
//! its local WebSocket API.

use crate::config;
use anyhow::{Result, anyhow};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::{
    collections::VecDeque,
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
    sync::{mpsc::UnboundedSender, oneshot},
};
use tokio_tungstenite::tungstenite::Message;

/// Spotify's build for this platform (listed at developer.spotify.com/documentation/soloist).
#[cfg(windows)]
pub const DOWNLOAD_URL: &str = "https://soloist-builds.spotifycdn.com/soloist_release_windows_x86_64.zip";
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub const DOWNLOAD_URL: &str = "https://soloist-builds.spotifycdn.com/soloist_release_x86_64.tar.gz";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
pub const DOWNLOAD_URL: &str = "https://soloist-builds.spotifycdn.com/soloist_release_arm64.tar.gz";
#[cfg(windows)]
const EXE_NAME: &str = "soloist.exe";
#[cfg(not(windows))]
const EXE_NAME: &str = "soloist";
pub const DEVICE_NAME: &str = "Resona";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Builds stop working 90 days after they're built; refresh a little before that.
const MAX_BUILD_AGE: Duration = Duration::from_secs(80 * 24 * 3600);

pub enum EngineEv {
    Ws(Value),
    WsConnected,
    WsClosed,
    Exited { generation: u64, code: Option<i32>, tail: String },
}

fn root() -> PathBuf {
    config::cache_root().join("soloist")
}
fn bin_dir() -> PathBuf {
    root().join("bin")
}
pub fn exe() -> PathBuf {
    bin_dir().join(EXE_NAME)
}
pub fn data_dir() -> PathBuf {
    root().join("data")
}
pub fn cache_dir() -> PathBuf {
    root().join("cache")
}
fn log_path() -> PathBuf {
    config::cache_root().join("soloist.log")
}

/// A job object that kills everything in it when Resona exits (even on a crash), so Soloist
/// never keeps playing after the window is gone.
#[cfg(windows)]
fn bind_to_app(child: &tokio::process::Child) {
    use std::sync::OnceLock;
    use windows_sys::Win32::System::JobObjects::*;
    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return 0;
        }
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const _,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        job as usize
    });
    if job != 0 {
        if let Some(h) = child.raw_handle() {
            unsafe {
                AssignProcessToJobObject(job as _, h as _);
            }
        }
    }
}

/// Linux: have the kernel stop Soloist when Resona exits (even on a crash).
#[cfg(target_os = "linux")]
fn bind_to_app_on_spawn(cmd: &mut Command) {
    // Safety: prctl is async-signal-safe, as pre_exec requires.
    unsafe {
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
}

fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// "soloist 2.0.0.24 build 1797012125 (20261211) ..." -> ("2.0.0.24", build time)
pub async fn version() -> Option<(String, u64)> {
    let out = hidden(Command::new(exe()).arg("--version")).output().await.ok()?;
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    let mut it = s.split_whitespace();
    let _ = it.next()?;
    let ver = it.next()?.to_owned();
    let build = s.split_whitespace().skip_while(|w| *w != "build").nth(1).and_then(|b| b.parse().ok()).unwrap_or(0);
    Some((ver, build))
}

pub async fn needs_update() -> bool {
    match version().await {
        None => true,
        Some((_, build)) => {
            let now =
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            build > 0 && now.saturating_sub(build) > MAX_BUILD_AGE.as_secs()
        }
    }
}

/// Download the current build for this platform from Spotify and install it in bin/.
pub async fn download(http: &reqwest::Client) -> Result<()> {
    let bytes =
        http.get(DOWNLOAD_URL).timeout(Duration::from_secs(300)).send().await?.error_for_status()?.bytes().await?;
    let stage = root().join("download");
    let _ = tokio::fs::remove_dir_all(&stage).await;
    tokio::fs::create_dir_all(&stage).await?;
    let archive = stage.join(DOWNLOAD_URL.rsplit('/').next().unwrap_or("soloist"));
    tokio::fs::write(&archive, &bytes).await?;
    let x = stage.join("x");
    tokio::fs::create_dir_all(&x).await?;
    #[cfg(windows)]
    let st = {
        let script =
            format!("Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force", archive.display(), x.display());
        hidden(Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &script])).status().await?
    };
    #[cfg(not(windows))]
    let st = Command::new("tar").arg("-xzf").arg(&archive).arg("-C").arg(&x).status().await?;
    if !st.success() {
        return Err(anyhow!("couldn't unpack the Soloist download"));
    }
    let found = find_file(&x, EXE_NAME).ok_or_else(|| anyhow!("{EXE_NAME} missing from the download"))?;
    tokio::fs::create_dir_all(bin_dir()).await?;
    // The old binary may still be running; move it aside rather than overwrite in place.
    let old = bin_dir().join(if cfg!(windows) { "soloist.old.exe" } else { "soloist.old" });
    let _ = tokio::fs::remove_file(&old).await;
    let _ = tokio::fs::rename(exe(), &old).await;
    tokio::fs::copy(&found, exe()).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(exe(), std::fs::Permissions::from_mode(0o755)).await?;
    }
    let _ = tokio::fs::remove_dir_all(&stage).await;
    Ok(())
}

/// Stop process `pid` if it's a Soloist; true if it was.
#[cfg(windows)]
async fn kill_if_soloist(pid: u32) -> bool {
    let filter = format!("PID eq {pid}");
    let out = hidden(Command::new("tasklist").args(["/FI", &filter, "/FO", "CSV", "/NH"])).output().await;
    if !out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains("soloist")) {
        return false;
    }
    let _ = hidden(Command::new("taskkill").args(["/PID", &pid.to_string(), "/F"])).status().await;
    true
}

#[cfg(not(windows))]
async fn kill_if_soloist(pid: u32) -> bool {
    let name = tokio::fs::read_to_string(format!("/proc/{pid}/comm")).await.unwrap_or_default();
    if !name.trim().starts_with("soloist") {
        return false;
    }
    // Safety: plain kill(2) on a process we've just identified.
    unsafe { libc::kill(pid as i32, libc::SIGKILL) };
    true
}

fn find_file(dir: &std::path::Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    None
}

/// Store the API key in Soloist's data dir (Soloist reads it from stdin and saves it itself).
pub async fn save_key(key: &str) -> Result<()> {
    tokio::fs::create_dir_all(data_dir()).await?;
    let mut child = hidden(
        Command::new(exe())
            .arg("setup-api-key")
            .arg("--data-dir")
            .arg(data_dir())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped()),
    )
    .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(key.trim().as_bytes()).await?;
        stdin.write_all(b"\n").await?;
    }
    let out = child.wait_with_output().await?;
    if out.status.success() {
        Ok(())
    } else {
        let msg = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(anyhow!(if msg.is_empty() { "Soloist didn't accept the key".to_string() } else { msg }))
    }
}

/// Run Soloist's pairing mode: it replaces the stored Connect session once the user picks
/// "Resona" in a Spotify app, then exits. The daemon must not be running.
pub async fn pair() -> Result<()> {
    let mut cmd = Command::new(exe());
    #[cfg(target_os = "linux")]
    bind_to_app_on_spawn(&mut cmd);
    let mut child = hidden(
        cmd.args(["--device-name", DEVICE_NAME, "--pair", "--data-dir"])
            .arg(data_dir())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true),
    )
    .spawn()?;
    #[cfg(windows)]
    bind_to_app(&child);
    match tokio::time::timeout(Duration::from_secs(300), child.wait()).await {
        Ok(Ok(st)) if st.success() => Ok(()),
        Ok(Ok(st)) => Err(anyhow!("pairing failed (exit {})", st.code().unwrap_or(-1))),
        Ok(Err(e)) => Err(e.into()),
        Err(_) => Err(anyhow!("pairing timed out")),
    }
}

pub struct Engine {
    ev: UnboundedSender<EngineEv>,
    generation: u64,
    kill: Option<oneshot::Sender<()>>,
    ws: Option<UnboundedSender<String>>,
    tail: Arc<Mutex<VecDeque<String>>>,
}

impl Engine {
    pub fn new(ev: UnboundedSender<EngineEv>) -> Self {
        Self { ev, generation: 0, kill: None, ws: None, tail: Arc::new(Mutex::new(VecDeque::new())) }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn running(&self) -> bool {
        self.kill.is_some()
    }

    pub fn send(&self, cmd: Value) -> bool {
        match &self.ws {
            Some(tx) => tx.send(cmd.to_string()).is_ok(),
            None => false,
        }
    }

    pub fn command(&self, name: &str, extra: Value) -> bool {
        let mut v = serde_json::json!({ "type": "command", "command": name });
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            for (k, x) in e {
                o.insert(k.clone(), x.clone());
            }
        }
        self.send(v)
    }

    pub async fn stop(&mut self) {
        self.ws = None;
        if let Some(k) = self.kill.take() {
            let _ = k.send(());
        }
        // Give it a moment to release the data dir.
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    /// Kill a daemon left behind by a previous Resona run (it would hold the data dir lock).
    async fn kill_stale() {
        let pid_file = data_dir().join("soloist.pid");
        if let Ok(s) = tokio::fs::read_to_string(&pid_file).await {
            if let Ok(pid) = s.trim().parse::<u32>() {
                if kill_if_soloist(pid).await {
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
            }
        }
        let _ = tokio::fs::remove_file(data_dir().join("ws.port")).await;
        let _ = tokio::fs::remove_file(data_dir().join("ws.addr")).await;
    }

    pub async fn start(&mut self, cache_mb: u32, volume: u8) -> Result<()> {
        self.stop().await;
        Self::kill_stale().await;
        tokio::fs::create_dir_all(data_dir()).await?;
        tokio::fs::create_dir_all(cache_dir()).await?;
        self.generation += 1;
        let generation = self.generation;
        self.tail.lock().unwrap().clear();

        let mut cmd = Command::new(exe());
        #[cfg(target_os = "linux")]
        bind_to_app_on_spawn(&mut cmd);
        let mut child = hidden(
            cmd.args(["--device-name", DEVICE_NAME, "--ws", "127.0.0.1:0"])
                .arg("--data-dir")
                .arg(data_dir())
                .arg("--cache-dir")
                .arg(cache_dir())
                .args(["--cache-size", &cache_mb.max(100).to_string()])
                .args(["--initial-volume", &volume.min(100).to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .kill_on_drop(true),
        )
        .spawn()
        .map_err(|e| anyhow!("couldn't start Soloist: {e}"))?;
        #[cfg(windows)]
        bind_to_app(&child);

        // Mirror output to soloist.log and keep the last lines for error messages.
        let log = Arc::new(tokio::sync::Mutex::new(
            tokio::fs::OpenOptions::new().create(true).append(true).open(log_path()).await.ok(),
        ));
        for pipe in [
            child.stdout.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
            child.stderr.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
        ]
        .into_iter()
        .flatten()
        {
            let tail = self.tail.clone();
            let log = log.clone();
            tokio::spawn(async move {
                let mut lines = BufReader::new(pipe).lines();
                while let Ok(Some(l)) = lines.next_line().await {
                    if let Some(f) = log.lock().await.as_mut() {
                        let _ = f.write_all(format!("{l}\n").as_bytes()).await;
                    }
                    let mut t = tail.lock().unwrap();
                    t.push_back(l);
                    while t.len() > 12 {
                        t.pop_front();
                    }
                }
            });
        }

        let (kill_tx, kill_rx) = oneshot::channel();
        self.kill = Some(kill_tx);
        let ev = self.ev.clone();
        let tail = self.tail.clone();
        tokio::spawn(async move {
            let code = tokio::select! {
                st = child.wait() => st.ok().and_then(|s| s.code()),
                _ = kill_rx => {
                    let _ = child.kill().await;
                    return;
                }
            };
            tokio::time::sleep(Duration::from_millis(200)).await;
            let tail = tail.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n");
            let _ = ev.send(EngineEv::Exited { generation, code, tail });
        });

        // Wait for the WebSocket port file.
        let port_file = data_dir().join("ws.port");
        let mut port = None;
        for _ in 0..100 {
            if let Ok(s) = tokio::fs::read_to_string(&port_file).await {
                if let Ok(p) = s.trim().parse::<u16>() {
                    port = Some(p);
                    break;
                }
            }
            if self.generation != generation || self.kill.as_ref().is_some_and(|k| k.is_closed()) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        let port = port.ok_or_else(|| {
            let t = self.tail.lock().unwrap().iter().cloned().collect::<Vec<_>>().join("\n");
            anyhow!("Soloist didn't open its control port. {t}")
        })?;
        self.connect_ws(port).await
    }

    async fn connect_ws(&mut self, port: u16) -> Result<()> {
        let url = format!("ws://127.0.0.1:{port}");
        let mut last = None;
        for _ in 0..20 {
            match tokio_tungstenite::connect_async(&url).await {
                Ok((stream, _)) => {
                    let (mut sink, mut rx) = stream.split();
                    let (tx, mut out) = tokio::sync::mpsc::unbounded_channel::<String>();
                    tokio::spawn(async move {
                        while let Some(s) = out.recv().await {
                            if sink.send(Message::Text(s.into())).await.is_err() {
                                break;
                            }
                        }
                    });
                    let ev = self.ev.clone();
                    tokio::spawn(async move {
                        while let Some(Ok(m)) = rx.next().await {
                            if let Message::Text(t) = m {
                                if let Ok(v) = serde_json::from_str::<Value>(&t) {
                                    let _ = ev.send(EngineEv::Ws(v));
                                }
                            }
                        }
                        let _ = ev.send(EngineEv::WsClosed);
                    });
                    self.ws = Some(tx);
                    let _ = self.ev.send(EngineEv::WsConnected);
                    return Ok(());
                }
                Err(e) => last = Some(e),
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        Err(anyhow!("couldn't connect to Soloist: {}", last.map(|e| e.to_string()).unwrap_or_default()))
    }
}
