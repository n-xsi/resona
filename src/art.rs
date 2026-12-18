//! Cover art loader. Art URIs carry the size they're drawn at ("https://...#resona=96"). Worker
//! threads read the original from the disk cache (or download it), decode it and scale it to
//! that size, so the GPU never has to shrink a big cover (wgpu has no mipmaps here, and shrunk
//! textures shimmer while they scroll). The UI thread never touches the disk or the network,
//! and the newest request is served first, so what's on screen loads before what scrolled past.
//!
//! Memory: decoded pixels are handed over once and dropped (egui keeps only the GPU texture),
//! and covers that haven't been drawn for a while are forgotten (see `evict_unused`); they're
//! decoded again from the disk cache if they come back into view.

use crate::config::{hash_name, image_dir, trim_dir};
use eframe::egui::{
    self, ColorImage, SizeHint,
    load::{ImageLoadResult, ImageLoader, ImagePoll, LoadError},
    mutex::Mutex,
};
use std::{collections::HashMap, sync::Arc, task::Poll};

type Entry = Poll<Result<Arc<ColorImage>, String>>;

/// When each art URI was last drawn.
fn last_used() -> &'static std::sync::Mutex<HashMap<String, std::time::Instant>> {
    static USED: std::sync::OnceLock<std::sync::Mutex<HashMap<String, std::time::Instant>>> =
        std::sync::OnceLock::new();
    USED.get_or_init(Default::default)
}

/// Note that `uri` is on screen (or about to be).
pub fn touch(uri: &str) {
    let now = std::time::Instant::now();
    let mut m = last_used().lock().unwrap();
    match m.get_mut(uri) {
        Some(t) => *t = now,
        None => {
            m.insert(uri.to_owned(), now);
        }
    }
}

/// Free the textures of art not drawn in the last `max_age` (their GPU memory, and egui's
/// bookkeeping). Cheap; call it every few seconds.
pub fn evict_unused(ctx: &egui::Context, max_age: std::time::Duration) {
    let now = std::time::Instant::now();
    let old: Vec<String> = {
        let mut m = last_used().lock().unwrap();
        let old: Vec<String> =
            m.iter().filter(|(_, t)| now.duration_since(**t) > max_age).map(|(u, _)| u.clone()).collect();
        for u in &old {
            m.remove(u);
        }
        old
    };
    for u in &old {
        ctx.forget_image(u);
    }
    if !old.is_empty() {
        log::debug!("art: freed {} covers", old.len());
    }
}

struct Jobs {
    queue: std::sync::Mutex<Vec<String>>,
    ready: std::sync::Condvar,
}

pub struct ArtLoader {
    cache: Arc<Mutex<HashMap<String, Entry>>>,
    jobs: Arc<Jobs>,
}

/// URI for drawing `url` at `points` wide: the pixel size is rounded up to a few buckets so
/// the same cover isn't decoded at many sizes.
pub fn art_uri(url: &str, px: f32) -> String {
    let sizes = [48u32, 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536];
    let px = sizes.into_iter().find(|b| *b as f32 >= px).unwrap_or(2048);
    format!("{url}#resona={px}")
}

impl ArtLoader {
    pub const ID: &'static str = egui::generate_loader_id!(ArtLoader);
    const WORKERS: usize = 4;

    pub fn install(ctx: &egui::Context) {
        let _ = std::fs::create_dir_all(image_dir());
        // Keep cover art under 400 MB; runs off the UI thread.
        std::thread::spawn(|| trim_dir(&image_dir(), 400 * 1024 * 1024));
        let loader = ArtLoader {
            cache: Default::default(),
            jobs: Arc::new(Jobs { queue: std::sync::Mutex::new(Vec::new()), ready: std::sync::Condvar::new() }),
        };
        for _ in 0..Self::WORKERS {
            let jobs = loader.jobs.clone();
            let cache = loader.cache.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                loop {
                    let uri = {
                        let mut q = jobs.queue.lock().unwrap();
                        loop {
                            if let Some(u) = q.pop() {
                                break u;
                            }
                            q = jobs.ready.wait(q).unwrap();
                        }
                    };
                    let result = load_art(&uri);
                    if let Some(e) = cache.lock().get_mut(&uri) {
                        *e = Poll::Ready(result);
                    }
                    ctx.request_repaint();
                }
            });
        }
        ctx.add_image_loader(Arc::new(loader));
    }
}

fn original_bytes(url: &str) -> Result<Vec<u8>, String> {
    if let Some(path) = url.strip_prefix("file://") {
        return std::fs::read(path).map_err(|e| e.to_string());
    }
    let path = image_dir().join(hash_name(url));
    if let Ok(bytes) = std::fs::read(&path) {
        return Ok(bytes);
    }
    match ehttp::fetch_blocking(&ehttp::Request::get(url)) {
        Ok(r) if r.ok => {
            let _ = std::fs::write(&path, &r.bytes);
            Ok(r.bytes)
        }
        Ok(r) => Err(format!("{} {}", r.status, r.status_text)),
        Err(e) => Err(e),
    }
}

fn load_art(uri: &str) -> Result<Arc<ColorImage>, String> {
    let (url, px) = match uri.rsplit_once("#resona=") {
        Some((u, n)) => (u, n.parse::<u32>().ok()),
        None => (uri, None),
    };
    let bytes = original_bytes(url)?;
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let img = match px {
        Some(px) if img.width().max(img.height()) > px + px / 8 => {
            let (w, h) = (img.width() as f32, img.height() as f32);
            let s = px as f32 / w.max(h);
            img.resize_exact(
                ((w * s).round() as u32).max(1),
                ((h * s).round() as u32).max(1),
                image::imageops::FilterType::CatmullRom,
            )
        }
        _ => img,
    };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(Arc::new(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw())))
}

impl ImageLoader for ArtLoader {
    fn id(&self) -> &str {
        Self::ID
    }

    fn load(&self, _ctx: &egui::Context, uri: &str, _: SizeHint) -> ImageLoadResult {
        if !(uri.starts_with("https://") || uri.starts_with("http://") || uri.starts_with("file://")) {
            return Err(LoadError::NotSupported);
        }
        let mut cache = self.cache.lock();
        if let Some(entry) = cache.get(uri) {
            return match entry {
                // Handed over once: egui turns it into a texture (or the caller keeps what it
                // needs), so the pixels aren't kept here too. Asked again, it's decoded again.
                Poll::Ready(Ok(_)) => match cache.remove(uri) {
                    Some(Poll::Ready(Ok(image))) => Ok(ImagePoll::Ready { image }),
                    _ => Ok(ImagePoll::Pending { size: None }),
                },
                Poll::Ready(Err(e)) => Err(LoadError::Loading(e.clone())),
                Poll::Pending => Ok(ImagePoll::Pending { size: None }),
            };
        }
        cache.insert(uri.to_owned(), Poll::Pending);
        drop(cache);
        self.jobs.queue.lock().unwrap().push(uri.to_owned());
        self.jobs.ready.notify_one();
        Ok(ImagePoll::Pending { size: None })
    }

    fn forget(&self, uri: &str) {
        self.cache.lock().remove(uri);
    }

    fn forget_all(&self) {
        self.cache.lock().clear();
    }

    fn byte_size(&self) -> usize {
        self.cache
            .lock()
            .values()
            .map(|e| match e {
                Poll::Ready(Ok(i)) => i.pixels().len() * 4,
                _ => 0,
            })
            .sum()
    }

    fn has_pending(&self) -> bool {
        self.cache.lock().values().any(|e| e.is_pending())
    }
}
