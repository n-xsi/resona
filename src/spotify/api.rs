//! Spotify Web API client: requests, paging, rate-limit backoff, and parsing into `model` types.

use super::*;

pub(crate) const API: &str = "https://api.spotify.com/v1";

/// Concurrent Web API requests.
pub(crate) const API_PARALLEL: usize = 3;

/// Tops and saved albums change slowly; refetch them at most this often.
pub(crate) const HOME_SLOW_SECS: u64 = 6 * 3600;

pub(crate) struct Token {
    pub(crate) client_id: String,
    pub(crate) access: String,
    pub(crate) expires: Instant,
    pub(crate) refresh: String,
}

#[derive(Clone)]
pub(crate) struct Api {
    pub(crate) http: reqwest::Client,
    pub(crate) tok: Arc<tokio::sync::Mutex<Token>>,
    pub(crate) me_id: Arc<Mutex<String>>,
    pub(crate) gate: Arc<tokio::sync::Semaphore>,
    /// While set and in the future, no request is sent (Spotify asked us to back off).
    pub(crate) blocked_until: Arc<Mutex<Option<Instant>>>,
    /// Held per playlist while it's loaded or changed, so a load that began before a change
    /// can't put the old songs back.
    pub(crate) playlist_locks: Arc<Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>>,
    /// Spotify's own services, for what the Web API leaves out.
    pub(crate) desktop: Desktop,
    pub(crate) tx: std::sync::mpsc::Sender<Ev>,
    pub(crate) ctx: egui::Context,
}

impl Api {
    pub(crate) fn emit(&self, ev: Ev) {
        let _ = self.tx.send(ev);
        self.ctx.request_repaint();
    }

    pub(crate) async fn has_web_login(&self) -> bool {
        let t = self.tok.lock().await;
        !t.refresh.is_empty() && !t.client_id.is_empty()
    }

    pub(crate) async fn token(&self) -> Result<String> {
        let mut t = self.tok.lock().await;
        if !t.access.is_empty() && t.expires > Instant::now() + Duration::from_secs(60) {
            return Ok(t.access.clone());
        }
        if t.refresh.is_empty() {
            return Err(anyhow!("not signed in"));
        }
        let client = oauth_client(&t.client_id, WEB_SCOPES, false)?;
        match client.refresh_token_async(&t.refresh).await {
            Ok(n) => {
                t.access = n.access_token;
                t.expires = n.expires_at;
                if !n.refresh_token.is_empty() && n.refresh_token != t.refresh {
                    t.refresh = n.refresh_token;
                    save_web_login(&WebLogin { client_id: t.client_id.clone(), refresh_token: t.refresh.clone() });
                }
                Ok(t.access.clone())
            }
            Err(e) => {
                let msg = e.to_string();
                // A rejected refresh token means the grant is gone (revoked, or the app changed).
                if msg.contains("invalid_grant") || msg.contains("invalid_client") {
                    t.refresh.clear();
                    t.access.clear();
                    let _ = std::fs::remove_file(web_login_path());
                    self.emit(Ev::NeedLogin);
                }
                Err(anyhow!("Couldn't refresh the Spotify login: {msg}"))
            }
        }
    }

    pub(crate) async fn wait_if_blocked(&self) {
        let until = *self.blocked_until.lock().unwrap();
        if let Some(u) = until {
            let now = Instant::now();
            if u > now {
                tokio::time::sleep(u - now).await;
            }
        }
    }

    pub(crate) async fn request(&self, method: reqwest::Method, url: &str, body: Option<Value>) -> Result<Value> {
        let full = if url.starts_with("http") { url.to_owned() } else { format!("{API}{url}") };
        let _permit = self.gate.acquire().await.map_err(|_| anyhow!("shutting down"))?;
        let mut tries = 0;
        loop {
            tries += 1;
            self.wait_if_blocked().await;
            let token = self.token().await?;
            let mut req = self.http.request(method.clone(), &full).bearer_auth(token);
            if let Some(b) = &body {
                req = req.json(b);
            } else if method != reqwest::Method::GET {
                req = req.header("Content-Length", "0");
            }
            let resp = match req.send().await {
                Ok(r) => r,
                Err(e) if tries < 3 => {
                    log::warn!("network error on {url}: {e}");
                    tokio::time::sleep(Duration::from_millis(600 * tries)).await;
                    continue;
                }
                Err(e) => return Err(e).context("network error"),
            };
            let status = resp.status().as_u16();
            if status == 429 {
                let wait = resp
                    .headers()
                    .get("retry-after")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok())
                    .unwrap_or(5)
                    .max(1);
                log::warn!("429 on {url}, retry after {wait}s");
                {
                    let mut b = self.blocked_until.lock().unwrap();
                    let until = Instant::now() + Duration::from_secs(wait);
                    if b.is_none_or(|x| x < until) {
                        *b = Some(until);
                    }
                }
                if wait > 120 || tries >= 6 {
                    if wait > 120 {
                        return Err(anyhow!(
                            "rate limited: Spotify's API quota for your developer app is used up; try again in {} min",
                            wait / 60 + 1
                        ));
                    }
                    return Err(anyhow!("rate limited: Spotify asked to wait {wait}s"));
                }
                if wait >= 10 && tries == 1 {
                    self.emit(Ev::Toast(format!("Spotify asked us to slow down. Retrying in {wait}s.")));
                }
                continue;
            }
            if matches!(status, 500 | 502 | 503 | 504) && tries < 4 {
                tokio::time::sleep(Duration::from_millis(500 * tries)).await;
                continue;
            }
            if status == 401 && tries < 2 {
                self.tok.lock().await.access.clear();
                continue;
            }
            if !(200..300).contains(&status) {
                let text = resp.text().await.unwrap_or_default();
                return Err(anyhow!("{status} {url}: {}", text.chars().take(200).collect::<String>()));
            }
            let text = resp.text().await.unwrap_or_default();
            if text.trim().is_empty() {
                return Ok(Value::Null);
            }
            return Ok(serde_json::from_str(&text).unwrap_or(Value::Null));
        }
    }

    pub(crate) async fn get(&self, url: &str) -> Result<Value> {
        self.request(reqwest::Method::GET, url, None).await
    }

    /// Follow `next` links, calling `each` per page, up to `max` items.
    pub(crate) async fn pages<T: for<'de> serde::Deserialize<'de>>(
        &self,
        mut url: String,
        wrap: Option<&str>,
        max: usize,
        mut each: impl FnMut(Vec<T>, bool),
    ) -> Result<()> {
        let mut seen = 0;
        loop {
            let v = self.get(&url).await?;
            let p = model::page::<T>(&v, wrap);
            seen += p.items.len();
            let done = p.next.is_none() || seen >= max;
            each(p.items, done);
            match p.next {
                Some(n) if !done => url = n,
                _ => return Ok(()),
            }
        }
    }

    pub(crate) async fn me(&self) -> Result<()> {
        let me: Me = serde_json::from_value(self.get("/me").await?)?;
        if !me.product.is_empty() && me.product != "premium" {
            self.emit(Ev::Toast("Streaming needs Spotify Premium. Browsing still works.".into()));
        }
        *self.me_id.lock().unwrap() = me.id.clone();
        config::save_json("me", &me);
        self.emit(Ev::Ready(me));
        Ok(())
    }

    pub(crate) async fn library(&self) -> Result<()> {
        let mut all = Vec::new();
        self.pages::<Playlist>("/me/playlists?limit=50".into(), None, 5000, |items, _| all.extend(items)).await?;
        config::save_json("library", &all);
        self.emit(Ev::Library(all));

        // Saved albums and followed artists; a failure keeps what was cached.
        let mut more = LibraryMore::default();
        let albums = self
            .pages::<Album>("/me/albums?limit=50".into(), Some("album"), 1000, |items, _| more.albums.extend(items))
            .await;
        let mut url = "/me/following?type=artist&limit=50".to_string();
        let mut artists_ok = true;
        for _ in 0..20 {
            match self.get(&url).await {
                Ok(v) => {
                    let p = model::page::<Artist>(&v["artists"], None);
                    more.artists.extend(p.items);
                    match p.next {
                        Some(n) => url = n,
                        None => break,
                    }
                }
                Err(e) => {
                    log::warn!("followed artists: {e}");
                    artists_ok = false;
                    break;
                }
            }
        }
        let prev: LibraryMore = config::load_json("library-more").unwrap_or_default();
        if albums.is_err() {
            more.albums = prev.albums;
        }
        if !artists_ok {
            more.artists = prev.artists;
        }
        config::save_json("library-more", &more);
        self.emit(Ev::LibraryMore(more));
        Ok(())
    }

    pub(crate) async fn home(&self) -> Result<()> {
        let prev: Home = config::load_json("home").unwrap_or_default();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let slow = prev.slow_at == 0 || now.saturating_sub(prev.slow_at) > HOME_SLOW_SECS;
        let mut home = Home { slow_at: prev.slow_at, ..Default::default() };

        let recent_f = self.get("/me/player/recently-played?limit=50");
        let mut recent_v = None;
        if slow {
            let (recent, top_t, top_a, albums, all) = tokio::join!(
                recent_f,
                self.get("/me/top/tracks?limit=20&time_range=short_term"),
                self.get("/me/top/artists?limit=20&time_range=medium_term"),
                self.get("/me/albums?limit=20"),
                self.get("/me/top/tracks?limit=30&time_range=long_term"),
            );
            recent_v = recent.ok();
            let ok = top_t.is_ok() && top_a.is_ok();
            home.top_tracks = top_t.map(|v| model::page::<Track>(&v, None).items).unwrap_or(prev.top_tracks.clone());
            home.top_artists = top_a.map(|v| model::page::<Artist>(&v, None).items).unwrap_or(prev.top_artists.clone());
            home.albums = albums.map(|v| model::page::<Album>(&v, Some("album")).items).unwrap_or(prev.albums.clone());
            home.all_time = all.map(|v| model::page::<Track>(&v, None).items).unwrap_or(prev.all_time.clone());
            if ok {
                home.slow_at = now;
            }
        } else {
            if let Ok(v) = recent_f.await {
                recent_v = Some(v);
            }
            home.top_tracks = prev.top_tracks.clone();
            home.top_artists = prev.top_artists.clone();
            home.albums = prev.albums.clone();
            home.all_time = prev.all_time.clone();
        }

        match recent_v {
            Some(v) => {
                let mut seen = std::collections::HashSet::new();
                home.recent = model::page::<Track>(&v, Some("track"))
                    .items
                    .into_iter()
                    .filter(|t| seen.insert(t.id.clone()))
                    .collect();
                home.jump = self.jump_back_in(&v, &prev.jump).await;
            }
            None => {
                home.recent = prev.recent.clone();
                home.jump = prev.jump.clone();
            }
        }
        config::save_json("home", &home);
        self.emit(Ev::Home(home));
        Ok(())
    }

    /// Distinct albums / playlists / artists from recently played. Albums come with the tracks;
    /// playlists and artists are looked up (reusing what the last home load found).
    pub(crate) async fn jump_back_in(&self, recent: &Value, prev: &[Shortcut]) -> Vec<Shortcut> {
        const MAX: usize = 8;
        let items = recent.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default();
        let mut out: Vec<Shortcut> = Vec::new();
        let mut need_artists: Vec<String> = Vec::new();
        for it in &items {
            if out.len() >= MAX {
                break;
            }
            let Some(uri) = it.pointer("/context/uri").and_then(|u| u.as_str()) else { continue };
            let key = context_key(uri);
            if key.is_empty() || out.iter().any(|s| s.key == key) {
                continue;
            }
            if let Some(p) = prev.iter().find(|s| s.key == key) {
                out.push(p.clone());
                continue;
            }
            if key == "liked" {
                out.push(Shortcut { key, title: "Liked Songs".into(), subtitle: "Your library".into(), image: None });
            } else if key.starts_with("album:") {
                let Some(al) =
                    it.get("track").and_then(|t| serde_json::from_value::<Track>(t.clone()).ok()).and_then(|t| t.album)
                else {
                    continue;
                };
                let by = al.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
                out.push(Shortcut {
                    key,
                    title: al.name.clone(),
                    subtitle: by,
                    image: model::pick_image(&al.images, 120),
                });
            } else if let Some(id) = key.strip_prefix("playlist:") {
                let url = format!("/playlists/{id}?fields=name,images,owner(display_name)");
                // Spotify's own editorial playlists can't be read by personal apps: skip those.
                if let Ok(v) = self.get(&url).await {
                    let pl: Playlist = serde_json::from_value(v).unwrap_or_default();
                    if !pl.name.is_empty() {
                        let sub = format!("Playlist · {}", pl.owner.display_name);
                        out.push(Shortcut {
                            key,
                            title: pl.name,
                            subtitle: sub,
                            image: model::pick_image(&pl.images, 120),
                        });
                    }
                }
            } else if let Some(id) = key.strip_prefix("artist:") {
                need_artists.push(id.to_owned());
                out.push(Shortcut { key, subtitle: "Artist".into(), ..Default::default() });
            }
        }
        if !need_artists.is_empty() {
            if let Ok(v) = self.get(&format!("/artists?ids={}", need_artists.join(","))).await {
                for a in model::list::<Artist>(v.get("artists")) {
                    if let Some(s) = out.iter_mut().find(|s| s.key == format!("artist:{}", a.id)) {
                        s.title = a.name.clone();
                        s.image = model::pick_image(&a.images, 120);
                    }
                }
            }
        }
        out.retain(|s| !s.title.is_empty());
        out
    }

    /// Fetch remaining pages into `coll`. Streams them to the UI unless `quiet`
    /// (used when a cached copy is already on screen, to avoid the list shrinking and regrowing).
    pub(crate) async fn fill(
        &self,
        coll: &mut Collection,
        next: Option<String>,
        wrap: Option<&str>,
        quiet: bool,
        album: Option<&Album>,
    ) -> Result<()> {
        if !quiet {
            self.emit(Ev::Collection(coll.clone()));
        }
        if let Some(n) = next {
            let key = coll.key.clone();
            let mut acc = Vec::new();
            self.pages::<Track>(n, wrap, 20_000, |mut items, done| {
                if let Some(al) = album {
                    for t in &mut items {
                        t.album.get_or_insert_with(|| al.clone());
                    }
                }
                acc.extend(items.iter().cloned());
                if !quiet {
                    self.emit(Ev::CollectionMore { key: key.clone(), tracks: items, complete: done });
                }
            })
            .await?;
            coll.tracks.extend(acc);
        }
        coll.complete = true;
        if quiet {
            self.emit(Ev::Collection(coll.clone()));
        }
        config::save_json(&coll.key, coll);
        Ok(())
    }

    pub(crate) async fn liked(&self) -> Result<()> {
        let key = "liked".to_string();
        let cached: Option<Collection> = config::load_json(&key);
        if let Some(c) = &cached {
            self.emit(Ev::Collection(c.clone()));
        }
        let v = self.get("/me/tracks?limit=50").await?;
        let p = model::page::<Track>(&v, Some("track"));
        if let Some(c) = &cached {
            let same = c.complete
                && c.total == p.total
                && c.tracks.iter().take(p.items.len()).map(|t| &t.id).eq(p.items.iter().map(|t| &t.id));
            if same {
                return Ok(());
            }
        }
        let mut coll = Collection {
            key,
            kind: Some(Kind::Liked),
            title: "Liked Songs".into(),
            total: p.total,
            tracks: p.items,
            complete: p.next.is_none(),
            ..Default::default()
        };
        self.fill(&mut coll, p.next, Some("track"), cached.is_some(), None).await
    }

    pub(crate) async fn playlist(&self, id: &str, known_snapshot: Option<String>) -> Result<()> {
        let key = format!("playlist:{id}");
        let cached: Option<Collection> = config::load_json(&key);
        if let Some(c) = &cached {
            self.emit(Ev::Collection(c.clone()));
            if c.complete && !c.snapshot.is_empty() && known_snapshot.as_deref() == Some(c.snapshot.as_str()) {
                return Ok(());
            }
        }
        let lock = self.playlist_lock(id);
        let _held = lock.lock().await;
        self.load_playlist(id).await.map(|_| ())
    }

    pub(crate) fn playlist_lock(&self, id: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.playlist_locks.lock().unwrap().entry(id.to_owned()).or_default().clone()
    }

    /// A playlist as it is on Spotify now: the cached copy if nothing changed, else loaded again
    /// (and sent to the UI). Call with its `playlist_lock` held.
    pub(crate) async fn load_playlist(&self, id: &str) -> Result<Collection> {
        let key = format!("playlist:{id}");
        let cached: Option<Collection> = config::load_json(&key);
        let quiet = cached.is_some();
        // The Web API doesn't show playlists made by Spotify (their ids all start the same).
        let theirs = id.starts_with("37i9dQZ") && self.desktop.connected().await;
        let v = if theirs { Err(anyhow!("404")) } else { self.get(&format!("/playlists/{id}")).await };
        let v = match v {
            Ok(v) => v,
            Err(e) if e.to_string().starts_with("404") && self.desktop.connected().await => {
                let coll = self.desktop.playlist(id, cached).await;
                self.check_desktop().await;
                let coll = coll?;
                config::save_json(&coll.key, &coll);
                self.emit(Ev::Collection(coll.clone()));
                return Ok(coll);
            }
            Err(_) if id.starts_with("37i9dQZ") => {
                return Err(anyhow!(
                    "Spotify made this playlist. Connect it under Settings > Account to open it here."
                ));
            }
            Err(e) => return Err(e),
        };
        let pl: Playlist = serde_json::from_value(v.clone()).unwrap_or_default();
        if let Some(c) = cached {
            if c.complete && !pl.snapshot_id.is_empty() && c.snapshot == pl.snapshot_id {
                return Ok(c);
            }
        }
        let embedded = v.get("tracks").or_else(|| v.get("items")).cloned().unwrap_or(Value::Null);
        let p = model::page::<Track>(&embedded, Some("track"));
        let mut coll = Collection {
            key,
            kind: Some(Kind::Playlist),
            id: id.to_owned(),
            uri: pl.uri.clone(),
            snapshot: pl.snapshot_id.clone(),
            title: pl.name.clone(),
            description: model::clean_html(&pl.description),
            owner: pl.owner.display_name.clone(),
            image: model::pick_image(&pl.images, 300),
            total: p.total.max(pl.total()),
            tracks: p.items,
            complete: p.next.is_none(),
            ..Default::default()
        };
        self.fill(&mut coll, p.next, Some("track"), quiet, None).await?;
        Ok(coll)
    }

    pub(crate) async fn album(&self, id: &str) -> Result<()> {
        let key = format!("album:{id}");
        if let Some(c) = config::load_json::<Collection>(&key).filter(|c| c.complete) {
            // Albums don't change; the cached copy is final.
            self.emit(Ev::Collection(c));
            return Ok(());
        }
        let v = self.get(&format!("/albums/{id}")).await?;
        let mut al: Album = serde_json::from_value(v.clone()).unwrap_or_default();
        let p = model::page::<Track>(v.get("tracks").unwrap_or(&Value::Null), None);
        al.artists.truncate(4);
        let mut tracks = p.items;
        for t in &mut tracks {
            t.album.get_or_insert_with(|| al.clone());
        }
        let mut coll = Collection {
            key,
            kind: Some(Kind::Album),
            id: id.to_owned(),
            uri: al.uri.clone(),
            title: al.name.clone(),
            artists: al.artists.clone(),
            year: al.year().to_owned(),
            image: model::pick_image(&al.images, 300),
            total: p.total.max(al.total_tracks),
            tracks,
            complete: p.next.is_none(),
            ..Default::default()
        };
        self.fill(&mut coll, p.next, None, false, Some(&al)).await
    }

    pub(crate) async fn artist(&self, id: &str) -> Result<()> {
        let key = format!("artist:{id}");
        let mut known = ArtistExtra::default();
        if let Some(mut a) = config::load_json::<ArtistPage>(&key) {
            known = a.extra.clone();
            model::dedupe_by_name(&mut a.top);
            // Pages saved before releases were grouped are refreshed straight away.
            let grouped = a.albums.iter().all(|al| !al.album_group.is_empty());
            self.emit(Ev::Artist(a.clone()));
            if grouped && config::json_age(&key).is_some_and(|d| d < Duration::from_secs(12 * 3600)) {
                // Saved before the extra sign-in was there: only what that adds is missing.
                if a.extra == ArtistExtra::default() {
                    a.extra = self.artist_extra(id).await;
                    if a.extra != ArtistExtra::default() {
                        config::update_json(&key, &a);
                        self.emit(Ev::Artist(a));
                    }
                }
                return Ok(());
            }
        }
        let (u1, u2) = (format!("/artists/{id}"), format!("/artists/{id}/top-tracks?market=from_token"));
        let (a, top, albums, extra) =
            tokio::join!(self.get(&u1), self.get(&u2), self.discography(id), self.artist_extra(id));
        let artist: Artist = serde_json::from_value(a?).unwrap_or_default();
        let mut top_tracks = top.map(|v| model::list::<Track>(v.get("tracks"))).unwrap_or_default();
        if top_tracks.is_empty() && !artist.name.is_empty() {
            // GET /artists/{id}/top-tracks was removed in 2026; search by artist instead.
            let q = format!("artist:\"{}\"", artist.name);
            if let Ok(v) = self.get(&format!("/search?type=track&limit=10&q={}", urlencode(&q))).await {
                top_tracks = model::page::<Track>(v.get("tracks").unwrap_or(&Value::Null), None)
                    .items
                    .into_iter()
                    .filter(|t| t.artists.iter().any(|a| a.id == artist.id))
                    .collect();
            }
        }
        model::dedupe_by_name(&mut top_tracks);
        // A banner that couldn't be loaded this time is kept from before.
        let extra = if extra == ArtistExtra::default() { known } else { extra };
        let page = ArtistPage { artist, top: top_tracks, albums, extra };
        config::save_json(&key, &page);
        self.emit(Ev::Artist(page));
        Ok(())
    }

    /// An artist's banner and listener numbers, if the extra sign-in is there.
    pub(crate) async fn artist_extra(&self, id: &str) -> ArtistExtra {
        if !self.desktop.connected().await {
            return ArtistExtra::default();
        }
        // The page waits for this, so not for long.
        let extra = tokio::time::timeout(Duration::from_secs(6), self.desktop.artist(id)).await;
        self.check_desktop().await;
        extra.unwrap_or_else(|_| Err(anyhow!("no answer"))).unwrap_or_else(|e| {
            log::warn!("artist banner: {e:#}");
            ArtistExtra::default()
        })
    }

    /// All of an artist's releases (albums, singles, compilations, appearances), newest first
    /// within each group. Pages of 10, fetched together once the total is known.
    pub(crate) async fn discography(&self, id: &str) -> Vec<Album> {
        const MAX: u64 = 200;
        let url = |offset: u64| {
            format!("/artists/{id}/albums?include_groups=album,single,compilation,appears_on&limit=10&offset={offset}")
        };
        let Ok(first) = self.get(&url(0)).await else { return Vec::new() };
        let total = first.get("total").and_then(|t| t.as_u64()).unwrap_or(0).min(MAX);
        let mut out = model::page::<Album>(&first, None).items;
        let rest = futures_util::future::join_all((10..total).step_by(10).map(|o| {
            let u = url(o);
            async move { self.get(&u).await }
        }))
        .await;
        for v in rest.into_iter().flatten() {
            out.extend(model::page::<Album>(&v, None).items);
        }
        let mut seen = std::collections::HashSet::new();
        out.retain(|a| seen.insert(a.id.clone()));
        out
    }

    /// Every song the artist is credited on, from all their releases: newest release first,
    /// each song once.
    pub(crate) async fn artist_songs(&self, id: &str) -> Result<()> {
        let key = format!("artist-songs:{id}");
        if let Some(t) = config::load_json::<Vec<Track>>(&key) {
            self.emit(Ev::ArtistSongs(id.to_owned(), t));
            if config::json_age(&key).is_some_and(|d| d < Duration::from_secs(24 * 3600)) {
                return Ok(());
            }
        }
        let mut releases = match config::load_json::<ArtistPage>(&format!("artist:{id}")) {
            Some(p) if !p.albums.is_empty() => p.albums,
            _ => self.discography(id).await,
        };
        releases.sort_by(|a, b| b.release_date.cmp(&a.release_date));
        let ids: Vec<String> = releases.iter().map(|a| a.id.clone()).collect();
        let pages = futures_util::future::join_all(ids.chunks(20).map(|c| {
            let u = format!("/albums?ids={}", c.join(","));
            async move { self.get(&u).await }
        }))
        .await;
        let mut full: HashMap<String, Value> = HashMap::new();
        for v in pages.into_iter().flatten() {
            for al in v.get("albums").and_then(|a| a.as_array()).into_iter().flatten() {
                if let Some(i) = al.get("id").and_then(|i| i.as_str()) {
                    full.insert(i.to_owned(), al.clone());
                }
            }
        }
        let mut seen = std::collections::HashSet::new();
        let mut songs = Vec::new();
        for rel in &releases {
            let Some(v) = full.get(&rel.id) else { continue };
            let items = v.get("tracks").map(|t| model::page::<Track>(t, None).items).unwrap_or_default();
            for mut t in items {
                if !t.artists.iter().any(|a| a.id == id) {
                    continue;
                }
                // One copy of each song: the newest release's (deluxe and single versions repeat).
                if !seen.insert(t.name.to_lowercase()) {
                    continue;
                }
                t.album = Some(rel.clone());
                songs.push(t);
            }
        }
        log::info!("artist songs: {} from {} releases", songs.len(), releases.len());
        config::save_json(&key, &songs);
        self.emit(Ev::ArtistSongs(id.to_owned(), songs));
        Ok(())
    }

    pub(crate) async fn search(&self, q: &str) -> Result<()> {
        let v = self.get(&format!("/search?type=track,artist,album,playlist&limit=10&q={}", urlencode(q))).await?;
        let sec = |k: &str| v.get(k).cloned().unwrap_or(Value::Null);
        self.emit(Ev::Search(SearchResults {
            query: q.to_owned(),
            tracks: model::page(&sec("tracks"), None).items,
            artists: model::page(&sec("artists"), None).items,
            albums: model::page(&sec("albums"), None).items,
            playlists: model::page(&sec("playlists"), None).items,
        }));
        Ok(())
    }

    /// Soloist's id in the user's Spotify Connect device list.
    pub(crate) async fn device_id(&self) -> Option<String> {
        let v = self.get("/me/player/devices").await.ok()?;
        v.get("devices")?.as_array()?.iter().find_map(|d| {
            (d.get("name")?.as_str()? == crate::soloist::DEVICE_NAME)
                .then(|| d.get("id")?.as_str().map(|s| s.to_owned()))?
        })
    }

    /// The device playing, if any and if it isn't Resona's.
    pub(crate) async fn playing_device(&self) -> Result<Option<Device>> {
        let v = self.get("/me/player").await?;
        let Some(d) = v.get("device") else { return Ok(None) };
        let text = |k: &str| d.get(k).and_then(|x| x.as_str()).unwrap_or("").to_owned();
        let name = text("name");
        if name.is_empty() || name == crate::soloist::DEVICE_NAME {
            return Ok(None);
        }
        Ok(Some(Device { name, kind: text("type").to_lowercase() }))
    }

    /// Start playback on Soloist through the Web API, which (unlike Soloist's own `play`)
    /// can start a context at a given track.
    pub(crate) async fn start_playback(&self, device: Option<&str>, body: Value) -> Result<()> {
        let url = match device {
            Some(d) => format!("/me/player/play?device_id={}", urlencode(d)),
            None => "/me/player/play".into(),
        };
        self.request(reqwest::Method::PUT, &url, Some(body)).await.map(|_| ())
    }

    pub(crate) async fn track(&self, id: &str) -> Result<Track> {
        Ok(serde_json::from_value(self.get(&format!("/tracks/{id}")).await?)?)
    }

    pub(crate) async fn check_saved(&self, id: &str) -> Result<()> {
        let v = self.get(&format!("/me/library/contains?uris={}", urlencode(&format!("spotify:track:{id}")))).await?;
        let saved = v.get(0).and_then(|b| b.as_bool()).unwrap_or(false);
        self.emit(Ev::Saved(id.to_owned(), saved));
        Ok(())
    }

    pub(crate) async fn set_saved(&self, id: &str, save: bool) -> Result<()> {
        let m = if save { reqwest::Method::PUT } else { reqwest::Method::DELETE };
        self.request(m, &format!("/me/library?uris={}", urlencode(&format!("spotify:track:{id}"))), None).await?;
        self.emit(Ev::Saved(id.to_owned(), save));
        self.emit(Ev::Toast(if save { "Added to Liked Songs".into() } else { "Removed from Liked Songs".into() }));
        Ok(())
    }
}

pub(crate) fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub(crate) fn image_url(v: &Value) -> Option<model::Image> {
    let (url, width) = match v {
        Value::String(s) => (s.clone(), 0),
        Value::Object(_) => (
            v.get("url").or_else(|| v.get("uri")).and_then(|u| u.as_str())?.to_owned(),
            v.get("width").and_then(|w| w.as_u64()).unwrap_or(0) as u32,
        ),
        _ => return None,
    };
    let url = match url.strip_prefix("spotify:image:") {
        Some(id) => format!("https://i.scdn.co/image/{id}"),
        None => url,
    };
    if !url.starts_with("http") {
        return None;
    }
    let mut img = model::Image { url, width };
    if img.px() == 0 {
        // Soloist names its sizes instead of giving widths.
        img.width = match v.get("size").and_then(|s| s.as_str()) {
            Some("small") => 64,
            Some("default" | "medium") => 300,
            Some("large") => 640,
            Some("xlarge") => 1000,
            _ => 0,
        };
    }
    Some(img)
}

pub(crate) fn entity_name(v: &Value) -> String {
    v.pointer("/decorations/identity/name").or_else(|| v.get("name")).and_then(|n| n.as_str()).unwrap_or("").to_owned()
}

pub(crate) fn uri_id(uri: &str) -> String {
    // Some URIs carry a query, like `spotify:playlist:ID?sessionId=..&mode=enhanced`.
    let id = uri.rsplit(':').next().unwrap_or("");
    id.split(['?', '#']).next().unwrap_or("").to_owned()
}

pub(crate) fn entity_track(v: &Value) -> Option<Track> {
    let v = v.get("item").filter(|i| i.is_object()).unwrap_or(v);
    let uri = v.get("uri")?.as_str()?.to_owned();
    let images: Vec<model::Image> = v
        .pointer("/decorations/visual_identity/cover")
        .or_else(|| v.pointer("/decorations/visual_identity/images"))
        .and_then(|c| c.as_array())
        .map(|a| a.iter().filter_map(image_url).collect())
        .unwrap_or_default();
    let artists = v
        .pointer("/decorations/creators")
        .and_then(|c| c.as_array())
        .map(|a| {
            a.iter()
                .map(|c| {
                    let e = c.get("entity").unwrap_or(c);
                    ArtistRef {
                        id: e.get("uri").and_then(|u| u.as_str()).map(uri_id).unwrap_or_default(),
                        name: entity_name(e),
                    }
                })
                .filter(|a| !a.name.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let parent = v.pointer("/decorations/parent/entity").or_else(|| v.pointer("/decorations/parent"));
    let album = parent.map(|p| {
        let puri = p.get("uri").and_then(|u| u.as_str()).unwrap_or("").to_owned();
        Album { id: uri_id(&puri), uri: puri, name: entity_name(p), images: images.clone(), ..Default::default() }
    });
    let album = match album {
        Some(a) => Some(a),
        None if !images.is_empty() => Some(Album { images, ..Default::default() }),
        None => None,
    };
    Some(Track {
        id: uri_id(&uri),
        name: entity_name(v),
        duration_ms: v.pointer("/decorations/playback/duration_ms").and_then(|d| d.as_u64()).unwrap_or(0),
        artists,
        album,
        kind: v.get("entity_type").and_then(|t| t.as_str()).unwrap_or("track").to_owned(),
        uri,
        ..Default::default()
    })
}

/// Soloist/Spotify context URI -> the key Resona uses for that page.
pub(crate) fn context_key(uri: &str) -> String {
    if uri.ends_with(":collection") || uri.contains(":collection:") {
        return "liked".into();
    }
    match uri.split(':').collect::<Vec<_>>().as_slice() {
        ["spotify", "playlist", id] => format!("playlist:{id}"),
        ["spotify", "album", id] => format!("album:{id}"),
        ["spotify", "artist", id] => format!("artist:{id}"),
        _ => uri.to_owned(),
    }
}

#[cfg(test)]
mod uri_tests {
    #[test]
    fn ids_drop_the_query() {
        assert_eq!(
            super::uri_id("spotify:playlist:0KKM40010KXCDqNsLu4DB6?sessionId=1&mode=enhanced"),
            "0KKM40010KXCDqNsLu4DB6"
        );
        assert_eq!(super::uri_id("spotify:album:abc"), "abc");
    }

    #[test]
    fn named_sizes_become_widths() {
        let w = |v: serde_json::Value| super::image_url(&v).map(|i| i.px());
        assert_eq!(w(serde_json::json!({ "url": "https://x/a", "size": "small" })), Some(64));
        assert_eq!(w(serde_json::json!({ "url": "https://x/a", "size": "default" })), Some(300));
        assert_eq!(w(serde_json::json!({ "url": "https://x/a", "size": "large" })), Some(640));
        assert_eq!(w(serde_json::json!({ "url": "https://x/a", "width": 500, "size": "small" })), Some(500));
        let cover = "https://i.scdn.co/image/ab67616d0000b2730123456789abcdef01234567";
        assert_eq!(w(serde_json::json!({ "url": cover, "size": "xlarge" })), Some(640));
        assert_eq!(w(serde_json::json!("spotify:image:ab67616d00004851aaaa")), Some(64));
    }

    // A song as Soloist describes it: covers smallest first, sizes named, no widths.
    #[test]
    fn songs_from_soloist_get_a_big_enough_cover() {
        for host in ["https://i.scdn.co/image/", "https://example.org/"] {
            let c = |code: &str, size: &str| serde_json::json!({ "url": format!("{host}{code}0123456789abcdef01234567"), "size": size });
            let item = serde_json::json!({ "item": { "uri": "spotify:track:abc", "decorations": { "visual_identity": {
                "cover": [c("ab67616d00004851", "small"), c("ab67616d00001e02", "default"),
                          c("ab67616d0000b273", "large"), c("ab67616d0000b274", "xlarge")]
            } } } });
            let t = super::entity_track(&item).unwrap();
            let pick = |px| t.image(px).unwrap();
            assert!(pick(64).contains("ab67616d00004851"), "{host}");
            assert!(pick(224).contains("ab67616d00001e02"), "{host}");
            assert!(pick(560).contains("ab67616d0000b273"), "{host}");
        }
    }
}
