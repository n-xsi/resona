//! Listening history: songs played in Resona on this PC, newest first. A song counts once it has
//! played for 30 seconds (or half of it, for short ones), as Spotify counts a play.

use serde::{Deserialize, Serialize};

use crate::model::Track;

/// Entries kept; the oldest go first.
const MAX: usize = 3000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Played {
    pub track: Track,
    /// When it started, in Unix seconds.
    pub at: u64,
    /// What it was played from (a playlist, album, ... key), if anything.
    pub context: Option<String>,
}

fn path() -> std::path::PathBuf {
    crate::config::data_dir().join("history.json")
}

pub fn load() -> Vec<Played> {
    std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save(list: &[Played]) {
    if let Ok(b) = serde_json::to_vec(list) {
        let p = path();
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, b).is_ok() {
            let _ = std::fs::rename(tmp, p);
        }
    }
}

/// Add a play to the front, dropping the oldest past the limit.
pub fn push(list: &mut Vec<Played>, p: Played) {
    list.insert(0, p);
    list.truncate(MAX);
}

/// Add plays from elsewhere (Spotify's recently played), skipping ones already here: the same
/// song within 15 minutes of a play we have.
pub fn merge(list: &mut Vec<Played>, more: Vec<Played>) -> bool {
    let mut added = false;
    for p in more {
        let dup = list.iter().any(|q| q.track.uri == p.track.uri && q.at.abs_diff(p.at) < 15 * 60);
        if !dup && !p.track.uri.is_empty() {
            list.push(p);
            added = true;
        }
    }
    if added {
        list.sort_by(|a, b| b.at.cmp(&a.at));
        list.truncate(MAX);
    }
    added
}

/// Plays in a `/me/player/recently-played` answer.
pub fn from_spotify(v: &serde_json::Value) -> Vec<Played> {
    let Some(items) = v.get("items").and_then(|i| i.as_array()) else { return Vec::new() };
    items
        .iter()
        .filter_map(|e| {
            let track: Track = serde_json::from_value(e.get("track")?.clone()).ok()?;
            let at = parse_time(e.get("played_at")?.as_str()?)?;
            let context = e.pointer("/context/uri").and_then(|u| u.as_str()).and_then(|u| {
                let mut it = u.split(':');
                let (_, kind, id) = (it.next()?, it.next()?, it.next()?);
                matches!(kind, "playlist" | "album" | "artist").then(|| format!("{kind}:{id}"))
            });
            Some(Played { track, at, context })
        })
        .collect()
}

/// Unix seconds of an RFC 3339 time such as `2026-12-13T17:00:41.123Z`.
fn parse_time(s: &str) -> Option<u64> {
    chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp().max(0) as u64)
}

/// How long a song must play to count: 30 seconds, or half of a shorter song.
pub fn counts_after(duration_ms: u64) -> u64 {
    if duration_ms == 0 { 30_000 } else { 30_000.min(duration_ms / 2) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_songs_count_after_half() {
        assert_eq!(counts_after(200_000), 30_000);
        assert_eq!(counts_after(40_000), 20_000);
        assert_eq!(counts_after(0), 30_000);
    }

    #[test]
    fn merges_without_duplicates() {
        let t = |u: &str| Track { uri: u.into(), ..Default::default() };
        let mut l = vec![Played { track: t("a"), at: 1000, context: None }];
        let more = vec![
            Played { track: t("a"), at: 1200, context: None },
            Played { track: t("b"), at: 900, context: None },
            Played { track: t("a"), at: 10_000, context: None },
        ];
        assert!(merge(&mut l, more));
        let ats: Vec<u64> = l.iter().map(|p| p.at).collect();
        assert_eq!(ats, vec![10_000, 1000, 900]);
        assert_eq!(parse_time("1970-01-01T00:01:40.500Z"), Some(100));
    }

    #[test]
    fn keeps_newest_first_within_the_limit() {
        let mut l = Vec::new();
        for i in 0..(MAX as u64 + 5) {
            push(&mut l, Played { at: i, ..Default::default() });
        }
        assert_eq!(l.len(), MAX);
        assert_eq!(l[0].at, MAX as u64 + 4);
    }
}
