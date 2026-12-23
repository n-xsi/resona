//! What Spotify's own apps show but its public Web API doesn't offer: the home page's shelves,
//! playlists made by Spotify, artist banners and Spotify's lyrics.
//!
//! These come from the services Spotify's desktop app talks to, which only answer to a login made
//! with that app's client ID. That login is separate from the normal one, optional, and only made
//! when the user asks for it (Home or Settings). None of this is documented by Spotify, so every
//! answer is read leniently and the rest of Resona works without it.

use super::proto::{Msg, Out};
use super::*;
use std::{collections::HashSet, sync::atomic::Ordering::Relaxed};

/// Spotify's desktop app.
const CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";
const SCOPES: &[&str] = &[
    "app-remote-control",
    "playlist-read-collaborative",
    "playlist-read-private",
    "streaming",
    "user-follow-read",
    "user-library-read",
    "user-read-email",
    "user-read-playback-state",
    "user-read-private",
    "user-read-recently-played",
    "user-top-read",
];
/// Lists Spotify's API hosts, nearest first.
const RESOLVE: &str = "https://apresolve.spotify.com/v2?type=spclient";
const FALLBACK_HOST: &str = "https://spclient.wg.spotify.com";
const LISTS: &str = "/playlist/spotify.list.v1.ListReadService/GetLists";
const METADATA: &str = "/extended-metadata/v0/extended-metadata";
/// Spotify's "Made For You" page.
const MADE_FOR_YOU: &str = "spotify:genre:0JQ5DAt0tbjZptfcdMSKl3";

/// Kinds of metadata asked for by number.
const ARTIST: u32 = 8;
const ALBUM: u32 = 9;
const TRACK: u32 = 10;
const VISUAL_IDENTITY: u32 = 179;
const REPUTATION: u32 = 185;
/// Things asked for in one metadata request.
const BATCH: usize = 400;

/// List details asked for by number (the same numbers the answers use).
mod attr {
    pub const URI: u32 = 1;
    pub const NAME: u32 = 3;
    pub const OWNER: u32 = 7;
    pub const PICTURE: u32 = 20;
    pub const PICTURES: u32 = 21;
}

const CARDS_PER_SHELF: usize = 20;
/// The shelves change through the day; fetched again at most this often.
pub(crate) const SHELVES_SECS: u64 = 15 * 60;

/// Whether the extra login is there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DesktopState {
    #[default]
    Off,
    /// The browser is open on Spotify's login page.
    Waiting,
    On,
}

/// One titled row of Spotify's home page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf {
    pub title: String,
    pub cards: Vec<Card>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Card {
    /// "playlist:ID", "album:ID", "artist:ID", "liked", or "track:ID" (then `track` is set).
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub image: Option<String>,
    pub track: Option<Track>,
}

impl PartialEq for Card {
    fn eq(&self, o: &Self) -> bool {
        (&self.key, &self.title, &self.subtitle, &self.image) == (&o.key, &o.title, &o.subtitle, &o.image)
    }
}

/// What an artist page shows beyond the Web API's answer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArtistExtra {
    /// Wide picture across the top of their page.
    pub banner: Option<String>,
    pub followers: u64,
    pub monthly_listeners: u64,
}

#[derive(Default)]
struct Login {
    refresh: String,
    access: String,
    expires: Option<Instant>,
}

/// The login and connection, shared by all copies of `Api`.
#[derive(Clone)]
pub(crate) struct Desktop {
    http: reqwest::Client,
    login: Arc<tokio::sync::Mutex<Login>>,
    /// Base addresses of Spotify's API hosts, once looked up.
    hosts: Arc<tokio::sync::Mutex<Vec<String>>>,
    /// The browser is open on Spotify's login page.
    waiting: Arc<std::sync::atomic::AtomicBool>,
    /// Held while the home page is being fetched, so it's fetched once.
    fetching: Arc<tokio::sync::Mutex<()>>,
}

fn login_path() -> std::path::PathBuf {
    config::data_dir().join("desktop.json")
}

impl Desktop {
    pub(crate) fn load() -> Self {
        let saved: WebLogin = std::fs::read_to_string(login_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .filter(|w: &WebLogin| w.client_id == CLIENT_ID)
            .unwrap_or_default();
        Self::with(saved.refresh_token)
    }

    fn with(refresh: String) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("Resona/", env!("CARGO_PKG_VERSION")))
            // The login must never follow a redirect to somewhere else.
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_default();
        Self {
            http,
            login: Arc::new(tokio::sync::Mutex::new(Login { refresh, ..Default::default() })),
            hosts: Default::default(),
            waiting: Default::default(),
            fetching: Default::default(),
        }
    }

    pub(crate) async fn connected(&self) -> bool {
        !self.login.lock().await.refresh.is_empty()
    }

    /// Forget the login, here and on disk.
    pub(crate) async fn forget(&self) {
        *self.login.lock().await = Login::default();
        let _ = std::fs::remove_file(login_path());
    }

    fn save(refresh: &str) {
        let _ = std::fs::create_dir_all(config::data_dir());
        let w = WebLogin { client_id: CLIENT_ID.into(), refresh_token: refresh.into() };
        if let Ok(s) = serde_json::to_string(&w) {
            let _ = config::write_private(&login_path(), &s);
        }
    }

    /// Sign in through the browser.
    pub(crate) async fn sign_in(&self) -> Result<()> {
        if self.waiting.swap(true, Relaxed) {
            return Err(anyhow!("already signing in"));
        }
        let t = browser_login(CLIENT_ID.into(), SCOPES).await;
        self.waiting.store(false, Relaxed);
        let t = t?;
        if t.refresh_token.is_empty() {
            return Err(anyhow!("Spotify didn't return a login"));
        }
        Self::save(&t.refresh_token);
        *self.login.lock().await =
            Login { refresh: t.refresh_token, access: t.access_token, expires: Some(t.expires_at) };
        Ok(())
    }

    /// Stop a `sign_in` that's still waiting for the browser.
    pub(crate) async fn cancel(&self) {
        if self.waiting.load(Relaxed) {
            stop_waiting().await;
            // Until it has let go of the port, the next login couldn't listen on it.
            for _ in 0..20 {
                if !self.waiting.load(Relaxed) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        }
    }

    async fn token(&self) -> Result<String> {
        let mut l = self.login.lock().await;
        if !l.access.is_empty() && l.expires.is_some_and(|e| e > Instant::now() + Duration::from_secs(60)) {
            return Ok(l.access.clone());
        }
        if l.refresh.is_empty() {
            return Err(anyhow!("not connected"));
        }
        match oauth_client(CLIENT_ID, SCOPES, false)?.refresh_token_async(&l.refresh).await {
            Ok(n) => {
                l.access = n.access_token;
                l.expires = Some(n.expires_at);
                if !n.refresh_token.is_empty() && n.refresh_token != l.refresh {
                    l.refresh = n.refresh_token;
                    Self::save(&l.refresh);
                }
                Ok(l.access.clone())
            }
            Err(e) => {
                let msg = e.to_string();
                if msg.contains("invalid_grant") {
                    *l = Login::default();
                    let _ = std::fs::remove_file(login_path());
                }
                Err(anyhow!("couldn't refresh the login: {msg}"))
            }
        }
    }

    async fn hosts(&self) -> Vec<String> {
        let mut h = self.hosts.lock().await;
        if h.is_empty() {
            let found = async { self.http.get(RESOLVE).send().await?.error_for_status()?.json::<Value>().await };
            match found.await {
                Ok(v) => *h = api_hosts(&v),
                Err(e) => log::warn!("looking up Spotify's hosts: {e}"),
            }
            if h.is_empty() {
                // Not kept, so the next request looks again.
                return vec![FALLBACK_HOST.into()];
            }
        }
        h.clone()
    }

    /// Ask one of Spotify's hosts, moving to the next when one fails. `None` when there's no such
    /// thing.
    async fn call(&self, path: &str, body: Option<Out>) -> Result<Option<Vec<u8>>> {
        let hosts = self.hosts().await;
        let (mut host, mut renewed, mut waited) = (0, false, false);
        let mut last = anyhow!("no answer");
        for _ in 0..5 {
            let url = format!("{}{path}", hosts[host % hosts.len()]);
            let req = match &body {
                Some(b) => self.http.post(url).header("Content-Type", "application/x-protobuf").body(b.0.clone()),
                None => self.http.get(url),
            };
            let sent = req
                .bearer_auth(self.token().await?)
                .header("Accept", "application/x-protobuf")
                .header("Accept-Language", "en")
                .header("App-Platform", "Linux")
                .send()
                .await;
            let resp = match sent {
                Ok(r) => r,
                Err(e) => {
                    last = anyhow!("network error: {}", e.without_url());
                    host += 1;
                    continue;
                }
            };
            let status = resp.status().as_u16();
            last = anyhow!("{status} from Spotify for {}", path.split('?').next().unwrap_or(path));
            match status {
                200..=299 => match resp.bytes().await {
                    Ok(b) => return Ok(Some(b.to_vec())),
                    Err(e) => {
                        last = anyhow!("network error: {}", e.without_url());
                        host += 1;
                    }
                },
                404 | 410 => return Ok(None),
                401 if !renewed => {
                    renewed = true;
                    self.login.lock().await.access.clear();
                }
                429 if !waited => {
                    waited = true;
                    let wait = resp.headers().get("retry-after").and_then(|v| v.to_str().ok()?.trim().parse().ok());
                    let wait: u64 = wait.unwrap_or(2);
                    if wait > 10 {
                        return Err(last);
                    }
                    tokio::time::sleep(Duration::from_secs(wait.max(1))).await;
                }
                500..=599 => host += 1,
                _ => return Err(last),
            }
        }
        Err(last)
    }

    /// Lists (playlists, page sections) by URI, in the order asked; one that can't be read is
    /// `None`. `items` limits how many of each list's entries are sent.
    async fn lists(&self, uris: &[String], items: Option<u32>) -> Result<Vec<Option<List>>> {
        let mut out: Vec<Option<List>> = Vec::new();
        for chunk in uris.chunks(50) {
            // Asking for the same list twice would fail the whole request.
            let mut seen = HashSet::new();
            let asked: Vec<&String> = chunk.iter().filter(|u| seen.insert(u.as_str())).collect();
            let body = asked.iter().fold(Out::default(), |o, u| o.msg(1, list_request(u, items)));
            let answer = self.call(LISTS, Some(body)).await?.unwrap_or_default();
            let got: HashMap<&str, Option<List>> =
                asked.iter().map(|u| u.as_str()).zip(Msg(&answer).msgs(1).map(read_list)).collect();
            out.extend(chunk.iter().map(|u| got.get(u.as_str()).cloned().flatten()));
        }
        Ok(out)
    }

    /// Details by (kind, URI).
    async fn metadata(&self, wanted: &[(u32, String)]) -> Result<HashMap<(u32, String), Vec<u8>>> {
        let mut out = HashMap::new();
        for chunk in wanted.chunks(BATCH) {
            let body = chunk.iter().fold(Out::default(), |o, (kind, uri)| {
                o.msg(2, Out::default().text(1, uri).msg(2, Out::default().int(1, *kind as u64)))
            });
            let answer = self.call(METADATA, Some(body)).await?.unwrap_or_default();
            for group in Msg(&answer).msgs(2) {
                let kind = group.int(2) as u32;
                for e in group.msgs(3) {
                    if let Some(v) = e.msg(3).and_then(|any| any.bytes(2)) {
                        out.insert((kind, e.text(2)), v.to_vec());
                    }
                }
            }
        }
        Ok(out)
    }

    /// Cards for these URIs, keyed by URI. What can't be shown is left out.
    async fn cards(&self, uris: &[String]) -> Result<HashMap<String, Card>> {
        let mut out = HashMap::new();
        let mut seen = HashSet::new();
        let (mut playlists, mut wanted) = (Vec::new(), Vec::new());
        for uri in uris.iter().filter(|u| seen.insert(u.as_str())) {
            match uri.split(':').nth(1) {
                _ if context_key(uri) == "liked" => {
                    let c = Card {
                        key: "liked".into(),
                        title: "Liked Songs".into(),
                        subtitle: "Your library".into(),
                        ..Default::default()
                    };
                    out.insert(uri.clone(), c);
                }
                Some("playlist") => playlists.push(uri.clone()),
                Some("album") => wanted.push((ALBUM, uri.clone())),
                Some("artist") => wanted.push((ARTIST, uri.clone())),
                Some("track") => wanted.push((TRACK, uri.clone())),
                _ => {}
            }
        }
        let (lists, details) = tokio::join!(self.lists(&playlists, Some(0)), self.metadata(&wanted));
        for (uri, l) in playlists.iter().zip(lists?) {
            let Some(l) = l.filter(|l| !l.name.is_empty()) else { continue };
            let card = Card {
                key: format!("playlist:{}", uri_id(uri)),
                title: l.name,
                subtitle: if l.owner == "spotify" { "Playlist · Spotify".into() } else { "Playlist".into() },
                image: pick_picture(&l.pictures, &["default", "large", "xlarge", "small"]),
                track: None,
            };
            out.insert(uri.clone(), card);
        }
        for ((kind, uri), bytes) in details? {
            let m = Msg(&bytes);
            let id = uri_id(&uri);
            let card = match kind {
                ARTIST => Card {
                    key: format!("artist:{id}"),
                    title: m.text(2),
                    subtitle: "Artist".into(),
                    image: model::pick_image(&images(m, 11, 17), 300),
                    track: None,
                },
                ALBUM => {
                    let al = read_album(m);
                    let by = al.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ");
                    let kind = if m.int(4) == 4 { "EP".to_owned() } else { title_case(&al.album_type) };
                    Card {
                        key: format!("album:{id}"),
                        title: al.name.clone(),
                        subtitle: if by.is_empty() { kind } else { format!("{kind} · {by}") },
                        image: model::pick_image(&al.images, 300),
                        track: None,
                    }
                }
                TRACK => {
                    let t = read_track(&uri, m);
                    Card {
                        key: format!("track:{id}"),
                        title: t.name.clone(),
                        subtitle: format!("Song · {}", t.artist_line()),
                        image: t.image(300),
                        track: Some(t),
                    }
                }
                _ => continue,
            };
            if !card.title.is_empty() {
                out.insert(uri, card);
            }
        }
        Ok(out)
    }

    /// Spotify's home page: its shelves in its order, then the rest of "Made For You".
    pub(crate) async fn shelves(&self) -> Result<Vec<Shelf>> {
        let zone = iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into());
        let path = format!("/casita/v1/home/default?timezone={}", urlencode(&zone));
        let (home, made) = tokio::join!(self.call(&path, None), self.page(MADE_FOR_YOU));
        let mut rows = read_home(&home?.unwrap_or_default());
        match made {
            Ok(more) => rows.extend(more),
            Err(e) => log::warn!("Made For You: {e:#}"),
        }
        let uris: Vec<String> =
            rows.iter().flat_map(|(_, uris)| uris.iter().take(CARDS_PER_SHELF * 2).cloned()).collect();
        let cards = self.cards(&uris).await?;
        Ok(build_shelves(rows, &cards))
    }

    /// A page's sections: title and item URIs of each.
    async fn page(&self, uri: &str) -> Result<Vec<(String, Vec<String>)>> {
        let page = self.lists(&[uri.to_owned()], None).await?.pop().flatten().unwrap_or_default();
        let sections: Vec<String> = page.items.into_iter().filter(|u| u.starts_with("spotify:section:")).collect();
        let lists = self.lists(&sections, None).await?;
        Ok(lists.into_iter().flatten().map(|l| (l.name, l.items)).collect())
    }

    /// A playlist with all its songs, for the ones the Web API won't show. `known` is a copy from
    /// before, returned as it is when nothing has changed.
    pub(crate) async fn playlist(&self, id: &str, known: Option<Collection>) -> Result<Collection> {
        let uri = format!("spotify:playlist:{id}");
        let list = self.lists(&[uri.clone()], None).await?.pop().flatten().context("404: no such playlist")?;
        if let Some(k) = known.filter(|k| k.complete && !list.revision.is_empty() && k.snapshot == list.revision) {
            return Ok(k);
        }
        let songs: Vec<(u32, String)> =
            list.items.iter().filter(|u| u.starts_with("spotify:track:")).map(|u| (TRACK, u.clone())).collect();
        let mut seen = HashSet::new();
        let wanted: Vec<_> = songs.iter().filter(|s| seen.insert(s.1.clone())).cloned().collect();
        let details = self.metadata(&wanted).await?;
        let tracks: Vec<Track> = songs
            .iter()
            .filter_map(|s| Some(read_track(&s.1, Msg(details.get(s)?))))
            .filter(|t| !t.name.is_empty())
            .collect();
        if tracks.is_empty() && !songs.is_empty() {
            return Err(anyhow!("Spotify sent no songs for this playlist"));
        }
        Ok(Collection {
            key: format!("playlist:{id}"),
            kind: Some(Kind::Playlist),
            id: id.to_owned(),
            uri,
            snapshot: list.revision,
            title: list.name,
            owner: if list.owner == "spotify" { "Spotify".into() } else { list.owner },
            image: pick_picture(&list.pictures, &["large", "xlarge", "default", "small"]),
            total: tracks.len() as u32,
            tracks,
            complete: true,
            ..Default::default()
        })
    }

    pub(crate) async fn artist(&self, id: &str) -> Result<ArtistExtra> {
        let uri = format!("spotify:artist:{id}");
        let d = self.metadata(&[(VISUAL_IDENTITY, uri.clone()), (REPUTATION, uri.clone())]).await?;
        let mut out = ArtistExtra::default();
        if let Some(b) = d.get(&(VISUAL_IDENTITY, uri.clone())) {
            out.banner = read_banner(Msg(b));
        }
        if let Some(b) = d.get(&(REPUTATION, uri)) {
            out.followers = Msg(b).int(1);
            out.monthly_listeners = Msg(b).int(4);
        }
        Ok(out)
    }

    /// Spotify's own lyrics for a song: the raw answer, for `lyrics::from_spotify`.
    pub(crate) async fn lyrics(&self, track_id: &str) -> Result<Option<Vec<u8>>> {
        self.call(&format!("/color-lyrics/v3/track/{}", urlencode(track_id)), None).await
    }
}

/// Addresses of Spotify's API hosts from the lookup's answer. Anything that isn't Spotify's is
/// dropped: the login is sent to these.
fn api_hosts(v: &Value) -> Vec<String> {
    let sp = &v["spclient"];
    let lists = [&sp["regional"], &sp["global"], sp];
    let mut out: Vec<String> = Vec::new();
    for a in lists.iter().filter_map(|l| l.as_array()).flatten().filter_map(|a| a.as_str()) {
        let (host, port) = a.rsplit_once(':').unwrap_or((a, "443"));
        let plain = host.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
        if port == "443" && plain && host.ends_with(".spotify.com") {
            let base = format!("https://{host}");
            if !out.contains(&base) {
                out.push(base);
            }
        }
    }
    out
}

#[derive(Clone, Debug, Default)]
struct List {
    name: String,
    owner: String,
    /// (size name, address)
    pictures: Vec<(String, String)>,
    revision: String,
    items: Vec<String>,
}

fn list_request(uri: &str, items: Option<u32>) -> Out {
    let attrs = |a: &[u32]| Out::default().packed(1, a);
    let entity = Out::default()
        .msg(1, attrs(&[attr::NAME, attr::OWNER, attr::PICTURE, attr::PICTURES]))
        .msg(2, Out::default().msg(2, attrs(&[attr::URI])));
    let fields = Out::default().msg(2, Out::default().msg(1, entity));
    let mut options = Out::default().msg(4, fields);
    if let Some(n) = items {
        options = options.msg(6, Out::default().int(1, n as u64));
    }
    Out::default().msg(1, Out::default().text(1, uri)).msg(2, options)
}

fn read_list(m: Msg) -> Option<List> {
    let info = m.msg(2).unwrap_or_default();
    if let Some(e) = info.msg(1) {
        log::info!("Spotify list: {}", e.text(6));
        return None;
    }
    let entity = m.msg(1)?;
    let a = entity.msg(attr::URI).unwrap_or_default();
    let mut pictures: Vec<(String, String)> = a
        .msg(attr::PICTURES)
        .map(|p| p.msgs(1).filter_map(|s| Some((s.text(1), picture_url(&s.text(2))?))).collect())
        .unwrap_or_default();
    if let Some(b) = a.bytes(attr::PICTURE).filter(|b| !b.is_empty() && pictures.is_empty()) {
        // Either the picture's id in binary or its address as text.
        let url = match std::str::from_utf8(b) {
            Ok(s) if s.starts_with("spotify:") => picture_url(s),
            _ if b.len() == 20 => Some(image_address(b)),
            _ => None,
        };
        pictures.extend(url.map(|u| ("default".to_owned(), u)));
    }
    Some(List {
        name: a.text(attr::NAME),
        owner: a.text(attr::OWNER),
        pictures,
        revision: info.bytes(7).map(hex).unwrap_or_default(),
        items: entity.msgs(2).filter_map(|i| i.msg(2)).map(|i| i.text(attr::URI)).filter(|u| !u.is_empty()).collect(),
    })
}

/// A playlist picture's web address.
fn picture_url(s: &str) -> Option<String> {
    let hash = |id: &str| id.len() == 40 && id.bytes().all(|b| b.is_ascii_hexdigit());
    if let Some(id) = s.strip_prefix("spotify:image:") {
        return hash(id).then(|| format!("https://i.scdn.co/image/{id}"));
    }
    if let Some(ids) = s.strip_prefix("spotify:mosaic:") {
        let ids: Vec<&str> = ids.split(':').collect();
        return (ids.len() == 4 && ids.iter().all(|i| hash(i)))
            .then(|| format!("https://mosaic.scdn.co/640/{}", ids.concat()));
    }
    s.starts_with("https://").then(|| s.to_owned())
}

fn pick_picture(all: &[(String, String)], order: &[&str]) -> Option<String> {
    order.iter().find_map(|n| all.iter().find(|p| p.0 == *n)).or(all.last()).map(|p| p.1.clone())
}

/// Titles and item URIs of the home page's shelves.
fn read_home(bytes: &[u8]) -> Vec<(String, Vec<String>)> {
    let Some(page) = Msg(bytes).msg(1) else { return Vec::new() };
    let mut out = Vec::new();
    for section in page.msgs(1) {
        if let Some(shelf) = section.msg(3) {
            let items = shelf.msg(2).and_then(|p| p.msg(1)).map(|i| i.msgs(1).map(|x| x.text(1)).collect());
            out.push((shelf.msg(1).map(heading).unwrap_or_default(), items.unwrap_or_default()));
        } else if let Some(one) = section.msg(12) {
            let items = one.msgs(2).map(|x| x.text(1)).collect();
            out.push((one.msg(1).map(heading).unwrap_or_default(), items));
        }
    }
    out
}

/// A shelf's title, in any of the forms Spotify sends it.
fn heading(h: Msg) -> String {
    if let Some(t) = h.msg(3) {
        // "More like {0}", with the names to put in.
        let mut s = t.text(1);
        for (i, e) in t.msgs(2).enumerate() {
            s = s.replace(&format!("{{{i}}}"), &e.text(1));
        }
        if !s.is_empty() && !s.contains("{0}") {
            return s;
        }
    }
    [2, 5, 6].into_iter().filter_map(|n| h.msg(n)).map(|t| t.text(1)).find(|s| !s.is_empty()).unwrap_or_default()
}

/// Fill the rows with cards. Rows without a title or cards are dropped, and so are repeats: a
/// title already used, or a row whose cards were all on an earlier one.
fn build_shelves(rows: Vec<(String, Vec<String>)>, cards: &HashMap<String, Card>) -> Vec<Shelf> {
    let mut titles = HashSet::new();
    let mut shown: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for (title, uris) in rows {
        let mut here = HashSet::new();
        let row: Vec<Card> = uris
            .iter()
            .filter_map(|u| cards.get(u))
            .filter(|c| here.insert(c.key.clone()))
            .take(CARDS_PER_SHELF)
            .cloned()
            .collect();
        if title.trim().is_empty() || row.iter().all(|c| shown.contains(&c.key)) || !titles.insert(title.to_lowercase())
        {
            continue;
        }
        shown.extend(here);
        out.push(Shelf { title, cards: row });
    }
    out
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn image_address(id: &[u8]) -> String {
    format!("https://i.scdn.co/image/{}", hex(id))
}

/// Spotify's 16-byte id as it's written in links.
fn base62(gid: &[u8]) -> String {
    const DIGITS: &[u8; 62] = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let Ok(b) = <[u8; 16]>::try_from(gid) else { return String::new() };
    let mut n = u128::from_be_bytes(b);
    let mut out = [b'0'; 22];
    for d in out.iter_mut().rev() {
        *d = DIGITS[(n % 62) as usize];
        n /= 62;
    }
    out.iter().map(|c| *c as char).collect()
}

/// Pictures listed in field `list`, or in field 1 of the group in field `group`.
fn images(m: Msg, list: u32, group: u32) -> Vec<model::Image> {
    let grouped = m.msg(group).map(|g| g.msgs(1).collect::<Vec<_>>()).unwrap_or_default();
    let all = if grouped.is_empty() { m.msgs(list).collect() } else { grouped };
    all.into_iter()
        .filter_map(|i| {
            let id = i.bytes(1).filter(|b| b.len() == 20)?;
            let width = match i.sint(3) {
                w if w > 0 => w as u32,
                _ => [300, 64, 640, 1000].get(i.int(2) as usize).copied().unwrap_or(300),
            };
            Some(model::Image { url: image_address(id), width })
        })
        .collect()
}

fn artist_refs(m: Msg, n: u32) -> Vec<ArtistRef> {
    m.msgs(n).map(|a| ArtistRef { id: base62(a.bytes(1).unwrap_or(&[])), name: a.text(2) }).collect()
}

fn read_album(m: Msg) -> Album {
    let id = base62(m.bytes(1).unwrap_or(&[]));
    let kind = ["album", "album", "single", "compilation", "single"].get(m.int(4) as usize).copied().unwrap_or("album");
    let d = m.msg(6).unwrap_or_default();
    let date: Vec<String> = [(1, 4), (2, 2), (3, 2)]
        .into_iter()
        .map(|(n, w)| (d.sint(n), w))
        .take_while(|(v, _)| *v > 0)
        .map(|(v, w)| format!("{v:0w$}"))
        .collect();
    Album {
        uri: if id.is_empty() { String::new() } else { format!("spotify:album:{id}") },
        id,
        name: m.text(2),
        album_type: kind.into(),
        release_date: date.join("-"),
        images: images(m, 9, 17),
        artists: artist_refs(m, 3),
        ..Default::default()
    }
}

fn read_track(uri: &str, m: Msg) -> Track {
    Track {
        id: uri_id(uri),
        uri: uri.to_owned(),
        name: m.text(2),
        duration_ms: m.sint(7).max(0) as u64,
        artists: artist_refs(m, 4),
        album: m.msg(3).map(read_album),
        explicit: m.int(9) == 1,
        kind: "track".into(),
        ..Default::default()
    }
}

/// The largest wide picture.
fn read_banner(m: Msg) -> Option<String> {
    let all: Vec<(u64, String)> =
        m.msg(6)?.msgs(1).filter_map(|i| Some((i.int(2), picture_url(&i.msg(1)?.text(1))?))).collect();
    // Sizes are 0 default, 1 small, 2 large, 3 extra large.
    all.into_iter().max_by_key(|(size, _)| if *size == 0 { 1 } else { *size * 2 }).map(|(_, u)| u)
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

impl Api {
    /// Show Spotify's shelves: the ones from last time, then fresh ones when those are old.
    pub(crate) async fn home_shelves(&self) -> Result<()> {
        if !self.desktop.connected().await {
            return Ok(());
        }
        let _one = self.desktop.fetching.lock().await;
        let had = config::load_json::<Vec<Shelf>>("shelves");
        if let Some(s) = &had {
            self.emit(Ev::Shelves(s.clone()));
        }
        if had.is_some() && config::json_age("shelves").is_some_and(|a| a.as_secs() < SHELVES_SECS) {
            return Ok(());
        }
        let shelves = self.desktop.shelves().await;
        self.check_desktop().await;
        let shelves = shelves.context("Spotify's home page")?;
        log::info!("home: {} shelves from Spotify", shelves.len());
        if !shelves.is_empty() {
            config::save_json("shelves", &shelves);
            self.emit(Ev::Shelves(shelves));
        } else if had.is_none() {
            self.emit(Ev::Shelves(Vec::new()));
        }
        Ok(())
    }

    /// Tell the UI if Spotify ended the extra login.
    pub(crate) async fn check_desktop(&self) {
        if !self.desktop.connected().await {
            self.emit(Ev::Desktop(DesktopState::Off));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    fn pic(n: u8) -> Out {
        Out::default().bytes(1, &[n; 20]).int(2, 0)
    }
    fn gid(n: u8) -> [u8; 16] {
        let mut g = [0; 16];
        g[15] = n;
        g
    }
    fn artist(n: u8, name: &str) -> Out {
        Out::default().bytes(1, &gid(n)).text(2, name)
    }
    fn list(name: &str, owner: &str, items: &[&str]) -> Out {
        let a = Out::default().text(attr::NAME, name).text(attr::OWNER, owner);
        let a = a.msg(
            attr::PICTURES,
            Out::default().msg(1, Out::default().text(1, "default").text(2, "https://example.org/p.jpg")),
        );
        let e = items
            .iter()
            .fold(Out::default().msg(1, a), |o, u| o.msg(2, Out::default().msg(2, Out::default().text(1, u))));
        Out::default().msg(1, e).msg(2, Out::default().bytes(7, &[1, 2]))
    }
    fn shelf(title: &str, items: &[&str]) -> Out {
        let items = items.iter().fold(Out::default(), |o, u| o.msg(1, Out::default().text(1, u)));
        let head = Out::default().msg(2, Out::default().text(1, title));
        Out::default().msg(3, Out::default().msg(1, head).msg(2, Out::default().msg(1, items)))
    }

    /// Answers one request the way Spotify's services would, from made-up data.
    fn answer(path: &str, body: &[u8]) -> Option<Out> {
        if path.starts_with("/casita/v1/home/") {
            let page = Out::default()
                .msg(1, shelf("Jump back in", &["spotify:album:al1", "spotify:artist:ar1", "spotify:nonsense:x"]))
                .msg(1, shelf("", &["spotify:album:al1"]))
                .msg(1, shelf("New for you", &["spotify:track:tr1", "spotify:playlist:gone"]));
            return Some(Out::default().msg(1, page));
        }
        if path == LISTS {
            let one = |uri: &str| match uri {
                MADE_FOR_YOU => list("Made For You", "spotify", &["spotify:section:a", "spotify:section:b"]),
                "spotify:section:a" => {
                    list("Your mixes", "spotify", &["spotify:playlist:mix1", "spotify:playlist:mix2"])
                }
                "spotify:section:b" => list("jump back in", "spotify", &["spotify:playlist:mix1"]),
                "spotify:playlist:mix1" => {
                    list("Daily Mix 1", "spotify", &["spotify:track:tr1", "spotify:track:tr2", "spotify:track:tr1"])
                }
                "spotify:playlist:mix2" => list("Daily Mix 2", "someone", &[]),
                _ => Out::default().msg(2, Out::default().msg(1, Out::default().text(6, "not found"))),
            };
            return Some(
                Msg(body).msgs(1).fold(Out::default(), |o, r| o.msg(1, one(&r.msg(1).unwrap_or_default().text(1)))),
            );
        }
        if path == METADATA {
            return Some(Msg(body).msgs(2).fold(Out::default(), |o, r| {
                let (uri, kind) = (r.text(1), r.msg(2).unwrap_or_default().int(1));
                let album = || {
                    let date = Out::default().int(1, 2 * 2024).int(2, 2 * 3);
                    let al = Out::default().bytes(1, &gid(7)).text(2, "First Light").msg(3, artist(9, "Nova Lane"));
                    al.int(4, 2).msg(6, date).msg(9, pic(3))
                };
                let v = match kind as u32 {
                    ARTIST => artist(9, "Nova Lane").msg(11, pic(1)),
                    ALBUM => album(),
                    TRACK => {
                        let t = Out::default().bytes(1, &gid(8)).text(2, &format!("Song {uri}")).msg(3, album());
                        t.msg(4, artist(9, "Nova Lane")).int(7, 2 * 181_000)
                    }
                    VISUAL_IDENTITY => {
                        let i = |size, id: &str| Out::default().msg(1, Out::default().text(1, id)).int(2, size);
                        let (s, l) =
                            (format!("spotify:image:{}", "a".repeat(40)), format!("spotify:image:{}", "b".repeat(40)));
                        Out::default().msg(6, Out::default().msg(1, i(1, &s)).msg(1, i(3, &l)))
                    }
                    REPUTATION => Out::default().int(1, 1200).int(4, 34_000),
                    _ => Out::default(),
                };
                let entry = Out::default().text(2, &uri).msg(3, Out::default().text(1, "type").bytes(2, &v.0));
                o.msg(2, Out::default().int(2, kind).msg(3, entry))
            }));
        }
        None
    }

    /// A server on this PC standing in for Spotify's; returns its address. `fail` makes it answer
    /// every request with an error.
    async fn serve(fail: bool) -> String {
        let l = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let at = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                tokio::spawn(async move {
                    let mut got = Vec::new();
                    let mut buf = [0; 4096];
                    let (head, len) = loop {
                        let n = s.read(&mut buf).await.unwrap();
                        assert!(n > 0, "request ended early");
                        got.extend_from_slice(&buf[..n]);
                        if let Some(i) = got.windows(4).position(|w| w == b"\r\n\r\n") {
                            let head = String::from_utf8_lossy(&got[..i]).into_owned();
                            let len = head.lines().find_map(|l| {
                                let (k, v) = l.split_once(':')?;
                                k.eq_ignore_ascii_case("content-length").then(|| v.trim().parse::<usize>().ok())?
                            });
                            break (head, i + 4 + len.unwrap_or(0));
                        }
                    };
                    while got.len() < len {
                        let n = s.read(&mut buf).await.unwrap();
                        got.extend_from_slice(&buf[..n]);
                    }
                    assert!(head.to_lowercase().contains("authorization: bearer test"));
                    let body = head.len() + 4;
                    let path = head.split(' ').nth(1).unwrap_or("");
                    let (code, out) = match answer(path, &got[body..]) {
                        _ if fail => ("503 Unavailable", Vec::new()),
                        Some(o) => ("200 OK", o.0),
                        None => ("404 Not Found", Vec::new()),
                    };
                    let head = format!("HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", out.len());
                    s.write_all(head.as_bytes()).await.unwrap();
                    s.write_all(&out).await.unwrap();
                });
            }
        });
        at
    }

    async fn connected_to(hosts: Vec<String>) -> Desktop {
        let d = Desktop::with("refresh".into());
        let expires = Some(Instant::now() + Duration::from_secs(3600));
        *d.login.lock().await = Login { refresh: "refresh".into(), access: "test".into(), expires };
        *d.hosts.lock().await = hosts;
        d
    }

    #[tokio::test]
    async fn home_shelves_from_the_services() {
        // The first host is down: the next one is asked.
        let d = connected_to(vec![serve(true).await, serve(false).await]).await;
        let shelves = d.shelves().await.unwrap();
        let titles: Vec<&str> = shelves.iter().map(|s| s.title.as_str()).collect();
        // No untitled shelf, and no second "Jump back in" from the Made For You page.
        assert_eq!(titles, ["Jump back in", "New for you", "Your mixes"]);
        let keys = |i: usize| shelves[i].cards.iter().map(|c: &Card| c.key.as_str()).collect::<Vec<_>>();
        assert_eq!(keys(0), ["album:al1", "artist:ar1"]);
        assert_eq!(keys(1), ["track:tr1"]);
        assert_eq!(keys(2), ["playlist:mix1", "playlist:mix2"]);
        let al = &shelves[0].cards[0];
        assert_eq!((al.title.as_str(), al.subtitle.as_str()), ("First Light", "Single · Nova Lane"));
        assert_eq!(al.image.as_deref(), Some(format!("https://i.scdn.co/image/{}", "03".repeat(20)).as_str()));
        assert_eq!(shelves[2].cards[0].subtitle, "Playlist · Spotify");
        assert_eq!(shelves[2].cards[1].subtitle, "Playlist");
        let t = shelves[1].cards[0].track.as_ref().unwrap();
        assert_eq!((t.uri.as_str(), t.duration_ms), ("spotify:track:tr1", 181_000));
        assert_eq!(t.album.as_ref().unwrap().release_date, "2024-03");
    }

    #[tokio::test]
    async fn playlists_and_artists_from_the_services() {
        let d = connected_to(vec![serve(false).await]).await;
        let c = d.playlist("mix1", None).await.unwrap();
        assert_eq!((c.title.as_str(), c.owner.as_str(), c.snapshot.as_str()), ("Daily Mix 1", "Spotify", "0102"));
        // A song that's on it twice stays twice.
        let songs: Vec<&str> = c.tracks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(songs, ["tr1", "tr2", "tr1"]);
        assert!(c.complete && c.image.is_some());
        // Unchanged since: the copy from before is used.
        let known = Collection { title: "from before".into(), ..c };
        assert_eq!(d.playlist("mix1", Some(known)).await.unwrap().title, "from before");
        let gone = d.playlist("gone", None).await.err().unwrap();
        assert!(gone.to_string().starts_with("404"));

        let a = d.artist("ar1").await.unwrap();
        assert_eq!(a.banner, Some(format!("https://i.scdn.co/image/{}", "b".repeat(40))));
        assert_eq!((a.followers, a.monthly_listeners), (1200, 34_000));
        assert!(d.lyrics("tr1").await.unwrap().is_none());
    }

    #[test]
    fn ids() {
        let gid: Vec<u8> = (0..16)
            .map(|i| u8::from_str_radix(&"b39fe8081e1f4c54be38e8d6f9f12bb9"[i * 2..i * 2 + 2], 16).unwrap())
            .collect();
        assert_eq!(base62(&gid), "5sWHDYs0csV6RS48xBl0tH");
        assert_eq!(base62(&[0; 16]), "0".repeat(22));
        assert_eq!(base62(&[1, 2]), "");
    }

    #[test]
    fn only_spotify_hosts_get_the_login() {
        let v = json!({"spclient": {"regional": ["gew4-spclient.spotify.com:443", "evil.example:443"],
            "global": ["spclient.wg.spotify.com:443", "x.spotify.com:80", "a/b.spotify.com:443", "evilspotify.com:443"]}});
        assert_eq!(api_hosts(&v), ["https://gew4-spclient.spotify.com", "https://spclient.wg.spotify.com"]);
        assert_eq!(api_hosts(&json!({"spclient": ["a.spotify.com:443"]})), ["https://a.spotify.com"]);
    }

    #[test]
    fn pictures_and_titles() {
        let id = "0a".repeat(20);
        assert_eq!(picture_url(&format!("spotify:image:{id}")), Some(format!("https://i.scdn.co/image/{id}")));
        let m = format!("spotify:mosaic:{id}:{id}:{id}:{id}");
        assert_eq!(picture_url(&m), Some(format!("https://mosaic.scdn.co/640/{}", id.repeat(4))));
        for bad in ["spotify:image:../x", "http://example.org/a.jpg", "spotify:mosaic:1:2", ""] {
            assert_eq!(picture_url(bad), None, "{bad}");
        }
        let with = Out::default().text(1, "More like {0}").msg(2, Out::default().text(1, "Nova Lane"));
        assert_eq!(heading(Msg(&Out::default().msg(3, with).0)), "More like Nova Lane");
        assert_eq!(heading(Msg(&Out::default().msg(5, Out::default().text(1, "Today")).0)), "Today");
        assert_eq!(heading(Msg(&[])), "");
    }
}
