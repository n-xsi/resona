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

impl Image {
    /// Width in pixels: as given, or read from the address, which for Spotify's own pictures
    /// tells the size. 0 when unknown.
    pub fn px(&self) -> u32 {
        if self.width > 0 { self.width } else { width_from_url(&self.url) }
    }
}

/// The size a Spotify picture address names: a code at the start of the picture id
/// (`i.scdn.co/image/ab67616d00001e02…` is a 300 px album cover), or the first folder of a
/// playlist mosaic (`mosaic.scdn.co/640/…`).
fn width_from_url(url: &str) -> u32 {
    if let Some(id) = url.strip_prefix("https://i.scdn.co/image/") {
        return match id.get(..16) {
            Some("ab67616d00004851") => 64,
            Some("ab67616d00001e02") => 300,
            Some("ab67616d0000b273") => 640,
            Some("ab6761610000f178") => 160,
            Some("ab67616100005174") => 320,
            Some("ab6761610000e5eb") => 640,
            _ => 0,
        };
    }
    let size = url.strip_prefix("https://mosaic.scdn.co/").and_then(|r| r.split('/').next());
    size.and_then(|n| n.parse().ok()).unwrap_or(0)
}

/// Smallest image at least `min` px wide. Failing that, one of unknown size (it may be big
/// enough), else the largest available.
pub fn pick_image(images: &[Image], min: u32) -> Option<String> {
    let mut sized: Vec<(u32, &Image)> = images.iter().filter(|i| !i.url.is_empty()).map(|i| (i.px(), i)).collect();
    sized.sort_by_key(|(w, _)| *w);
    let fits = sized.iter().find(|(w, _)| *w > 0 && *w >= min);
    fits.or_else(|| sized.iter().find(|(w, _)| *w == 0)).or(sized.last()).map(|(_, i)| i.url.clone())
}

#[cfg(test)]
mod image_tests {
    use super::{Image, pick_image};

    fn img(url: &str, width: u32) -> Image {
        Image { url: url.into(), width }
    }

    // How Soloist lists a cover: smallest first, sizes named but no widths.
    fn soloist() -> Vec<Image> {
        ["ab67616d00004851", "ab67616d00001e02", "ab67616d0000b273", "ab67616d0000b273"]
            .iter()
            .map(|c| img(&format!("https://i.scdn.co/image/{c}0123456789abcdef01234567"), 0))
            .collect()
    }

    #[test]
    fn spotify_addresses_tell_the_size() {
        let s = soloist();
        assert_eq!(pick_image(&s, 64), Some(s[0].url.clone()));
        assert_eq!(pick_image(&s, 120), Some(s[1].url.clone()));
        assert_eq!(pick_image(&s, 300), Some(s[1].url.clone()));
        assert_eq!(pick_image(&s, 640), Some(s[2].url.clone()));
        assert_eq!(pick_image(&s, 2000), Some(s[2].url.clone()));
        assert_eq!(img("https://mosaic.scdn.co/300/abc/def", 0).px(), 300);
    }

    #[test]
    fn known_widths_win_and_unknown_ones_beat_too_small() {
        // The Web API lists largest first, with widths.
        let web = vec![img("https://x/640", 640), img("https://x/300", 300), img("https://x/64", 64)];
        assert_eq!(pick_image(&web, 120).as_deref(), Some("https://x/300"));
        assert_eq!(pick_image(&web, 1000).as_deref(), Some("https://x/640"));
        let mixed = vec![img("https://x/unknown", 0), img("https://x/300", 300)];
        assert_eq!(pick_image(&mixed, 120).as_deref(), Some("https://x/300"));
        assert_eq!(pick_image(&mixed, 640).as_deref(), Some("https://x/unknown"));
        assert_eq!(pick_image(&[img("https://x/only", 0)], 640).as_deref(), Some("https://x/only"));
        assert_eq!(pick_image(&[], 64), None);
    }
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
