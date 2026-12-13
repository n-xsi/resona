//! Synced lyrics from LRCLIB.

use super::*;

pub(crate) fn lrclib_client() -> &'static reqwest::Client {
    static C: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("Resona/", env!("CARGO_PKG_VERSION"), " (desktop music player)"))
            .timeout(Duration::from_secs(12))
            .build()
            .unwrap_or_default()
    })
}

/// "Song - Remastered 2011" / "Song (feat. X)" -> "Song", for a looser second lookup.
pub(crate) fn plain_title(name: &str) -> String {
    let mut n = name;
    for cut in [" - ", " (feat", " (with", " [feat", " (Feat"] {
        if let Some(i) = n.find(cut) {
            n = &n[..i];
        }
    }
    n.trim().to_owned()
}

pub(crate) fn lyrics_from(v: &Value) -> Lyrics {
    let mut l = Lyrics { found: true, ..Default::default() };
    l.instrumental = v.get("instrumental").and_then(|x| x.as_bool()).unwrap_or(false);
    if let Some(sy) = v.get("syncedLyrics").and_then(|x| x.as_str()) {
        l.synced = parse_lrc(sy);
    }
    if let Some(pl) = v.get("plainLyrics").and_then(|x| x.as_str()) {
        l.plain = pl.lines().map(|s| s.trim().to_owned()).collect();
    }
    if l.synced.is_empty() && l.plain.iter().all(|s| s.is_empty()) && !l.instrumental {
        l.found = false;
    }
    l
}

/// "[01:02.34] line" (several stamps per line allowed) -> sorted (ms, line).
pub(crate) fn parse_lrc(text: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let tag = &r[..end];
            rest = r[end + 1..].trim_start();
            let Some((m, sec)) = tag.split_once(':') else { continue };
            if let (Ok(m), Ok(sec)) = (m.trim().parse::<u64>(), sec.trim().parse::<f64>()) {
                stamps.push(m * 60_000 + (sec * 1000.0).round() as u64);
            }
        }
        for t in stamps {
            out.push((t, rest.trim().to_owned()));
        }
    }
    out.sort_by_key(|(t, _)| *t);
    out
}

pub(crate) async fn lrclib(t: &Track) -> Result<Lyrics> {
    let c = lrclib_client();
    let artist = t.artists.first().map(|a| a.name.clone()).unwrap_or_default();
    let album = t.album.as_ref().map(|a| a.name.clone()).unwrap_or_default();
    let secs = (t.duration_ms / 1000).to_string();
    let r = c
        .get("https://lrclib.net/api/get")
        .query(&[
            ("track_name", t.name.as_str()),
            ("artist_name", artist.as_str()),
            ("album_name", album.as_str()),
            ("duration", secs.as_str()),
        ])
        .send()
        .await?;
    if r.status().is_success() {
        let l = lyrics_from(&r.json::<Value>().await?);
        if l.found {
            return Ok(l);
        }
    } else if r.status() != reqwest::StatusCode::NOT_FOUND {
        anyhow::bail!("LRCLIB answered {}", r.status());
    }
    // Looser search: plain title + artist, closest length, timed lyrics preferred.
    let title = plain_title(&t.name);
    let v: Value = c
        .get("https://lrclib.net/api/search")
        .query(&[("track_name", title.as_str()), ("artist_name", artist.as_str())])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let want = t.duration_ms as f64 / 1000.0;
    let best = v
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e.get("duration").and_then(|d| d.as_f64()).is_some_and(|d| (d - want).abs() <= 4.0))
        .max_by_key(|e| e.get("syncedLyrics").and_then(|x| x.as_str()).is_some_and(|x| !x.is_empty()));
    Ok(best.map(lyrics_from).unwrap_or_default())
}

#[cfg(test)]
mod lyric_tests {
    #[test]
    fn parses_lrc() {
        let l = super::parse_lrc("[00:12.50] Hello\n[01:02.00][01:30.10] Chorus\n[ar: x]\n[00:00.00]");
        assert_eq!(l[0], (0, String::new()));
        assert_eq!(l[1], (12_500, "Hello".into()));
        assert_eq!(l[2], (62_000, "Chorus".into()));
        assert_eq!(l[3], (90_100, "Chorus".into()));
        assert_eq!(super::plain_title("Song - Remastered 2011"), "Song");
        assert_eq!(super::plain_title("Song (feat. X)"), "Song");
    }
}
