//! Spotify Web API objects, parsed leniently: missing or null fields fall back to defaults,
//! and list entries that fail to parse are skipped instead of failing the whole page.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

fn nd<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Image {
    #[serde(default, deserialize_with = "nd")]
    pub url: String,
    #[serde(default, deserialize_with = "nd")]
    pub width: u32,
}

/// Smallest image at least `min` px wide, else the largest available.
pub fn pick_image(images: &[Image], min: u32) -> Option<String> {
    let mut sorted: Vec<&Image> = images.iter().filter(|i| !i.url.is_empty()).collect();
    sorted.sort_by_key(|i| i.width);
    sorted.iter().find(|i| i.width == 0 || i.width >= min).or(sorted.last()).map(|i| i.url.clone())
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct ArtistRef {
    #[serde(default, deserialize_with = "nd")]
    pub id: String,
    #[serde(default, deserialize_with = "nd")]
    pub name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Album {
    #[serde(default, deserialize_with = "nd")]
    pub id: String,
    #[serde(default, deserialize_with = "nd")]
    pub uri: String,
    #[serde(default, deserialize_with = "nd")]
    pub name: String,
    #[serde(default, deserialize_with = "nd")]
    pub album_type: String,
    #[serde(default, deserialize_with = "nd")]
    pub release_date: String,
    #[serde(default, deserialize_with = "nd")]
    pub images: Vec<Image>,
    #[serde(default, deserialize_with = "nd")]
    pub artists: Vec<ArtistRef>,
    #[serde(default, deserialize_with = "nd")]
    pub total_tracks: u32,
    #[serde(default, deserialize_with = "nd")]
    pub label: String,
    /// On an artist's release list: album, single, compilation or appears_on.
    #[serde(default, deserialize_with = "nd")]
    pub album_group: String,
}

impl Album {
    pub fn year(&self) -> &str {
        self.release_date.get(..4).unwrap_or("")
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Track {
    #[serde(default, deserialize_with = "nd")]
    pub id: String,
    #[serde(default, deserialize_with = "nd")]
    pub uri: String,
    #[serde(default, deserialize_with = "nd")]
    pub name: String,
    #[serde(default, deserialize_with = "nd")]
    pub duration_ms: u64,
    #[serde(default, deserialize_with = "nd")]
    pub artists: Vec<ArtistRef>,
    #[serde(default)]
    pub album: Option<Album>,
    #[serde(default, deserialize_with = "nd")]
    pub explicit: bool,
    #[serde(default, deserialize_with = "nd")]
    pub is_local: bool,
    #[serde(default, rename = "type", deserialize_with = "nd")]
    pub kind: String,
}

impl Track {
    pub fn artist_line(&self) -> String {
        self.artists.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")
    }
    pub fn image(&self, min: u32) -> Option<String> {
        self.album.as_ref().and_then(|a| pick_image(&a.images, min))
    }
    pub fn playable(&self) -> bool {
        !self.uri.is_empty() && !self.is_local && (self.kind.is_empty() || self.kind == "track")
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Owner {
    #[serde(default, deserialize_with = "nd")]
    pub id: String,
    #[serde(default, deserialize_with = "nd")]
    pub display_name: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Total {
    #[serde(default, deserialize_with = "nd")]
    pub total: u32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Playlist {
    #[serde(default, deserialize_with = "nd")]
    pub id: String,
    #[serde(default, deserialize_with = "nd")]
    pub uri: String,
    #[serde(default, deserialize_with = "nd")]
    pub name: String,
    #[serde(default, deserialize_with = "nd")]
    pub description: String,
    #[serde(default, deserialize_with = "nd")]
    pub images: Vec<Image>,
    #[serde(default, deserialize_with = "nd")]
    pub owner: Owner,
    #[serde(default, deserialize_with = "nd")]
    pub snapshot_id: String,
    #[serde(default, deserialize_with = "nd")]
    pub collaborative: bool,
    #[serde(default, alias = "items")]
    pub tracks: Option<Value>,
}

impl Playlist {
    pub fn total(&self) -> u32 {
        self.tracks.as_ref().and_then(|t| t.get("total")).and_then(|t| t.as_u64()).unwrap_or(0) as u32
    }
    /// Whether this user may change its songs: the owner, or anyone if it's collaborative.
    pub fn editable_by(&self, user: &str) -> bool {
        self.collaborative || (!user.is_empty() && self.owner.id == user)
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Artist {
    #[serde(default, deserialize_with = "nd")]
    pub id: String,
    #[serde(default, deserialize_with = "nd")]
    pub uri: String,
    #[serde(default, deserialize_with = "nd")]
    pub name: String,
    #[serde(default, deserialize_with = "nd")]
    pub images: Vec<Image>,
    #[serde(default, deserialize_with = "nd")]
    pub genres: Vec<String>,
    #[serde(default, deserialize_with = "nd")]
    pub followers: Total,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Me {
    #[serde(default, deserialize_with = "nd")]
    pub id: String,
    #[serde(default, deserialize_with = "nd")]
    pub display_name: String,
    #[serde(default, deserialize_with = "nd")]
    pub images: Vec<Image>,
    #[serde(default, deserialize_with = "nd")]
    pub product: String,
    #[serde(default, deserialize_with = "nd")]
    pub country: String,
}

/// A paging object reduced to what we use: parsed items, the next URL and the total.
pub struct Page<T> {
    pub items: Vec<T>,
    pub next: Option<String>,
    pub total: u32,
}

/// Drop repeats of a song (Spotify lists the single and album versions separately), by
/// lowercase name, keeping the first.
pub fn dedupe_by_name(tracks: &mut Vec<Track>) {
    let mut seen = std::collections::HashSet::new();
    tracks.retain(|t| seen.insert(t.name.to_lowercase()));
}

/// One entry of a paging object, or none if there's nothing usable in it (see `page`).
pub fn entry<T: for<'de> Deserialize<'de>>(e: &Value, wrap: Option<&str>) -> Option<T> {
    let inner = match wrap {
        Some(k) => e.get(k).or_else(|| e.get("item"))?,
        None => e,
    };
    if inner.is_null() {
        return None;
    }
    serde_json::from_value(inner.clone()).ok()
}

/// Parse a paging object. `wrap` names the key that holds the real object in each entry
/// ("track" for playlist and saved-track entries; newer responses use "item").
pub fn page<T: for<'de> Deserialize<'de>>(v: &Value, wrap: Option<&str>) -> Page<T> {
    let items = v
        .get("items")
        .and_then(|i| i.as_array())
        .map(|arr| arr.iter().filter_map(|e| entry(e, wrap)).collect())
        .unwrap_or_default();
    Page {
        items,
        next: v.get("next").and_then(|n| n.as_str()).map(|s| s.to_owned()),
        total: v.get("total").and_then(|t| t.as_u64()).unwrap_or(0) as u32,
    }
}

pub fn list<T: for<'de> Deserialize<'de>>(v: Option<&Value>) -> Vec<T> {
    v.and_then(|a| a.as_array())
        .map(|arr| arr.iter().filter(|e| !e.is_null()).filter_map(|e| serde_json::from_value(e.clone()).ok()).collect())
        .unwrap_or_default()
}

pub fn fmt_ms(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

pub fn fmt_total(ms: u64) -> String {
    let m = ms / 60_000;
    if m >= 60 { format!("{} hr {} min", m / 60, m % 60) } else { format!("{} min {} sec", m, (ms / 1000) % 60) }
}

/// Spotify playlist descriptions arrive with HTML entities and anchor tags.
pub fn clean_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#x2F;", "/")
}
