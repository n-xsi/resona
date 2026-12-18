//! Lyrics: asked of several services at once, the best answer kept. Lyrics timed word by word
//! beat ones timed line by line, which beat plain text.
//!
//! Each service is sent the song's title, artist, album and length, and Unison and Spotify its
//! Spotify id; nothing else.

use super::proto::Msg;
use super::*;
use futures_util::{FutureExt as _, StreamExt as _, stream::FuturesUnordered};

/// A web link and an email address for whoever publishes this build of Resona, like
/// "https://example.org; me@example.org". lrc.red only wants requests that carry both, so it's
/// left out while this is empty.
const CONTACT: &str = "";

/// Raised when the lookup gets better, so songs saved by an older one are looked up again.
const LOOKUP: u32 = 1;

/// Services in the order they're preferred when their lyrics are equally detailed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Unison,
    LrcRed,
    Spotify,
    Lrclib,
}

/// How good some lyrics are; see `Lyrics::rank`.
type Rank = u8;

fn client() -> &'static reqwest::Client {
    static C: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let contact = if CONTACT.is_empty() { String::new() } else { format!("; {CONTACT}") };
        reqwest::Client::builder()
            .user_agent(format!("Resona/{} (desktop music player{contact})", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(6))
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

/// Letters and digits only, in lowercase, to compare titles and names.
fn fold(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Whether an answer is for this song: the same title and an artist in common.
fn same_song(t: &Track, title: &str, artist: &str) -> bool {
    let (a, b) = (fold(&plain_title(&t.name)), fold(&plain_title(title)));
    let titles = if a.is_empty() || b.is_empty() { t.name.trim() == title.trim() } else { a == b };
    let by = fold(artist);
    let shared = |x: String| by == x || (!x.is_empty() && !by.is_empty() && (by.contains(&x) || x.contains(&by)));
    titles && t.artists.iter().map(|x| fold(&x.name)).any(shared)
}

const LRCLIB_LINK: &[(&str, &str)] = &[("LRCLIB", "https://lrclib.net")];

impl Lyrics {
    /// Lyrics with these timed lines and plain text, found if there's anything in them.
    fn with(lines: Vec<LyricLine>, plain: Vec<String>) -> Self {
        let found = !lines.is_empty() || plain.iter().any(|s| !s.is_empty());
        Lyrics { found, lines, plain, ..Default::default() }
    }

    fn credited(mut self, links: &[(&str, &str)]) -> Self {
        self.credit = links.iter().map(|(name, url)| (name.to_string(), url.to_string())).collect();
        self
    }

    /// Whether there's a time for each word, not just each line.
    pub fn worded(&self) -> bool {
        self.lines.iter().any(|l| !l.main.words.is_empty())
    }

    /// Bring lyrics saved by a version that only knew line times into the current form.
    fn upgraded(mut self) -> Self {
        if self.lines.is_empty() && !self.synced.is_empty() {
            self.lines = timed_lines(std::mem::take(&mut self.synced));
        }
        if self.credit.is_empty() && self.found {
            self = self.credited(LRCLIB_LINK);
        }
        self
    }

    /// How good these are for a song this long; higher is better.
    fn rank(&self, dur_ms: u64) -> Rank {
        if !self.found {
            return 0;
        }
        let Some(last) = self.lines.last() else {
            return if self.plain.iter().any(|s| !s.is_empty()) { 3 } else { 1 };
        };
        // Timed lyrics that stop early may be unfinished, or another version's, so whole ones go
        // first. But the song can also just have a long ending: unless they stop very early,
        // they're still better than plain text.
        let covers = |percent: u64| dur_ms == 0 || last.end.max(last.start) * 100 >= dur_ms * percent;
        match (covers(60), covers(25)) {
            (true, _) => 6 + self.worded() as Rank,
            (_, true) => 4 + self.worded() as Rank,
            _ => 2,
        }
    }
}

impl Lane {
    /// A lane from its timed words; their text, joined, is the line.
    fn of(mut words: Vec<Word>) -> Self {
        words.retain(|w| !w.text.is_empty());
        if let Some(w) = words.last_mut() {
            w.text.truncate(w.text.trim_end().len());
        }
        Lane { text: words.iter().map(|w| w.text.as_str()).collect(), words }
    }

    fn plain(text: &str) -> Self {
        Lane { text: text.trim().to_owned(), words: Vec::new() }
    }
}

// ---- Formats -------------------------------------------------------------------------------

/// "12.34", "1:02.34", "1:02:03.4", "12.3s" or "500ms" in milliseconds.
fn parse_time(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num, scale) = match (s.strip_suffix("ms"), s.strip_suffix('s')) {
        (Some(n), _) => (n, 1.0),
        (_, Some(n)) => (n, 1000.0),
        _ => (s, 1000.0),
    };
    let mut total = 0.0f64;
    for part in num.split(':') {
        let v: f64 = part.trim().parse().ok()?;
        if !v.is_finite() || v < 0.0 {
            return None;
        }
        total = total * 60.0 + v;
    }
    Some((total * scale).round() as u64)
}

/// "[01:02.34] line" (several stamps per line allowed) -> sorted (ms, line).
fn parse_lrc(text: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let tag = &r[..end];
            rest = r[end + 1..].trim_start();
            if tag.contains(':') {
                stamps.extend(parse_time(tag));
            }
        }
        for t in stamps {
            out.push((t, rest.trim().to_owned()));
        }
    }
    out.sort_by_key(|(t, _)| *t);
    out
}

/// Words timed as `<01:02.34>word <01:02.80>word<01:03.10>`, with the line's end if it has one.
fn timed_words(text: &str) -> Option<(Vec<Word>, u64)> {
    let mut words: Vec<Word> = Vec::new();
    let mut end = 0;
    for piece in text.split('<').skip(1) {
        let (at, word) = piece.split_once('>')?;
        let at = parse_time(at)?;
        if let Some(p) = words.last_mut().filter(|p| p.end == 0) {
            p.end = at;
        }
        if word.is_empty() {
            end = at;
        } else {
            words.push(Word { start: at, end: 0, text: word.to_owned() });
        }
    }
    (!words.is_empty()).then_some((words, end))
}

/// A line that only marks where the one before it ends.
fn is_break(text: &str) -> bool {
    matches!(text.trim(), "" | "♪")
}

/// Let the last line end where the next thing starts, if it hadn't ended yet.
fn end_before(lines: &mut [LyricLine], start: u64) {
    if let Some(p) = lines.last_mut().filter(|p| p.end == 0 || p.end > start) {
        p.end = start;
    }
}

/// Lines from LRC.
fn timed_lines(raw: Vec<(u64, String)>) -> Vec<LyricLine> {
    let mut out: Vec<LyricLine> = Vec::new();
    for (start, text) in raw {
        end_before(&mut out, start);
        if is_break(&text) {
            continue;
        }
        let (main, end) = match timed_words(&text) {
            Some((words, end)) => (Lane::of(words), end),
            None => (Lane::plain(&text), 0),
        };
        out.push(LyricLine { start, end, main, ..Default::default() });
    }
    tidy(out)
}

/// Put lines in order, drop empty ones and fill in the ends of words (and of lines, where the
/// words say).
fn tidy(mut lines: Vec<LyricLine>) -> Vec<LyricLine> {
    lines.retain(|l| !l.main.text.trim().is_empty());
    lines.sort_by_key(|l| l.start);
    let starts: Vec<u64> = lines.iter().map(|l| l.start).collect();
    for (i, l) in lines.iter_mut().enumerate() {
        let next = starts.get(i + 1).copied();
        let line_end = l.end;
        for lane in std::iter::once(&mut l.main).chain(&mut l.back) {
            for k in 0..lane.words.len() {
                let after = lane.words.get(k + 1).map(|w| w.start);
                let w = &mut lane.words[k];
                if w.end <= w.start {
                    // Up to the next word or the end of the line, but not through a long pause.
                    let most = w.start + 1200;
                    let until = after.or((line_end > w.start).then_some(line_end)).or(next).unwrap_or(most);
                    w.end = until.min(most);
                }
                w.end = w.end.max(w.start + 1);
            }
        }
        if l.end <= l.start {
            let lanes = std::iter::once(&l.main).chain(&l.back);
            l.end = lanes.flat_map(|b| &b.words).map(|w| w.end).max().unwrap_or(0);
        }
    }
    lines
}

/// Text and timed words inside a TTML element: `main`, with backing vocals in `back`, and text
/// that has no times of its own in `loose`.
#[derive(Default)]
struct TtmlLine {
    main: Vec<Word>,
    back: Vec<Word>,
    loose: String,
}

impl TtmlLine {
    fn read(&mut self, n: roxmltree::Node) {
        for c in n.children() {
            if c.is_text() {
                let t = c.text().unwrap_or("");
                // Between words it's a space, usually.
                match self.main.last_mut() {
                    Some(w) if t.trim().is_empty() => {
                        if !w.text.ends_with(' ') {
                            w.text.push(' ');
                        }
                    }
                    Some(w) => w.text.push_str(t),
                    None => self.loose.push_str(t),
                }
                continue;
            }
            if !c.is_element() {
                continue;
            }
            let role = ttml_attr(c, "role").unwrap_or("");
            if role == "x-bg" {
                let mut inner = TtmlLine::default();
                inner.read(c);
                self.back.extend(inner.main);
            } else if role.starts_with("x-") {
                // Translations and romanizations.
            } else if let Some(start) = ttml_attr(c, "begin").and_then(parse_time) {
                let end = ttml_attr(c, "end").and_then(parse_time).unwrap_or(0);
                let text = c.descendants().filter(|d| d.is_text()).filter_map(|d| d.text()).collect();
                self.main.push(Word { start, end, text });
            } else {
                self.read(c);
            }
        }
    }
}

fn ttml_attr<'a>(n: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attributes().find(|a| a.name() == name).map(|a| a.value())
}

/// Apple-style TTML: `<p>` lines with timed `<span>` words, a second voice and backing vocals.
fn parse_ttml(xml: &str) -> Result<Vec<LyricLine>> {
    let doc = roxmltree::Document::parse(xml)?;
    let second = doc
        .descendants()
        .filter(|n| n.tag_name().name() == "agent" && ttml_attr(*n, "type") == Some("person"))
        .filter_map(|n| ttml_attr(n, "id"))
        .nth(1);
    let mut out = Vec::new();
    for p in doc.descendants().filter(|n| n.tag_name().name() == "p") {
        let mut l = TtmlLine::default();
        l.read(p);
        let begin = ttml_attr(p, "begin").and_then(parse_time);
        let Some(start) = begin.or(l.main.first().map(|w| w.start)) else { continue };
        let main = if l.main.is_empty() {
            Lane::plain(&l.loose.split_whitespace().collect::<Vec<_>>().join(" "))
        } else {
            Lane::of(l.main)
        };
        out.push(LyricLine {
            start,
            end: ttml_attr(p, "end").and_then(parse_time).unwrap_or(0),
            main,
            back: (!l.back.is_empty()).then(|| Lane::of(l.back)),
            second: second.is_some() && ttml_attr(p, "agent") == second,
        });
    }
    Ok(tidy(out))
}

/// LRCLIB's word-timed format.
fn parse_lyricsfile(yaml: &str) -> Result<Vec<LyricLine>> {
    #[derive(Deserialize)]
    struct File {
        #[serde(default)]
        lines: Vec<FileLine>,
    }
    #[derive(Deserialize)]
    struct FileLine {
        #[serde(default)]
        text: String,
        start_ms: u64,
        end_ms: Option<u64>,
        words: Option<Vec<FileWord>>,
    }
    #[derive(Deserialize)]
    struct FileWord {
        text: String,
        start_ms: u64,
        end_ms: Option<u64>,
    }
    if yaml.trim().is_empty() {
        return Ok(Vec::new());
    }
    let f: File = serde_saphyr::from_str(yaml).map_err(|e| anyhow!("{e}"))?;
    let lines = f.lines.into_iter().map(|l| {
        let words = l.words.unwrap_or_default().into_iter();
        let words: Vec<Word> =
            words.map(|w| Word { start: w.start_ms, end: w.end_ms.unwrap_or(0), text: w.text }).collect();
        let main = if words.is_empty() { Lane::plain(&l.text) } else { Lane::of(words) };
        LyricLine { start: l.start_ms, end: l.end_ms.unwrap_or(0), main, ..Default::default() }
    });
    Ok(tidy(lines.collect()))
}

/// Spotify's answer (see `Desktop::lyrics`).
fn from_spotify(bytes: &[u8]) -> Lyrics {
    let Some(sheet) = Msg(bytes).msg(1) else { return Lyrics::default() };
    let timed = sheet.int(1) != 0;
    let mut plain = Vec::new();
    let mut lines: Vec<LyricLine> = Vec::new();
    for l in sheet.msgs(2) {
        let text = l.text(3);
        plain.push(if is_break(&text) { String::new() } else { text.trim().to_owned() });
        if !timed {
            continue;
        }
        let start = l.int(1);
        end_before(&mut lines, start);
        if is_break(&text) {
            continue;
        }
        let mut words = Vec::new();
        let mut chars = text.chars();
        for s in l.msgs(4) {
            let part: String = chars.by_ref().take(s.int(3) as usize).collect();
            words.push(Word { start: s.int(1), end: s.int(2), text: part });
        }
        // Anything the timings don't cover goes with the last word.
        if let Some(w) = words.last_mut() {
            w.text.extend(chars);
        }
        let main = if words.is_empty() { Lane::plain(&text) } else { Lane::of(words) };
        lines.push(LyricLine { start, end: l.int(2), main, ..Default::default() });
    }
    Lyrics::with(tidy(lines), plain).credited(&[("Spotify", "https://open.spotify.com")])
}

// ---- Services ------------------------------------------------------------------------------

/// Ask for JSON; `None` when the service has nothing for this song.
async fn ask(url: &str, query: &[(&str, &str)]) -> Result<Option<Value>> {
    let query: Vec<_> = query.iter().filter(|(_, v)| !v.is_empty()).collect();
    let r = client().get(url).query(&query).send().await?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    Ok(Some(r.error_for_status()?.json().await?))
}

fn first_artist(t: &Track) -> &str {
    t.artists.first().map(|a| a.name.as_str()).unwrap_or("")
}

fn album_name(t: &Track) -> &str {
    t.album.as_ref().map(|a| a.name.as_str()).unwrap_or("")
}

async fn lrclib(t: &Track) -> Result<Lyrics> {
    let secs = (t.duration_ms / 1000).to_string();
    let by = first_artist(t);
    let exact = ask(
        "https://lrclib.net/api/get",
        &[("track_name", &t.name), ("artist_name", by), ("album_name", album_name(t)), ("duration", &secs)],
    )
    .await?;
    let exact = exact.map(|v| from_lrclib(&v)).unwrap_or_default();
    if exact.worded() {
        return Ok(exact);
    }
    // Looser search: plain title + artist. The same song is often there several times, and only
    // some of them have times for each word.
    let title = plain_title(&t.name);
    let found = match ask("https://lrclib.net/api/search", &[("track_name", &title), ("artist_name", by)]).await {
        Ok(v) => v.unwrap_or_default(),
        Err(e) if exact.found => {
            log::debug!("LRCLIB search: {e}");
            return Ok(exact);
        }
        Err(e) => return Err(e),
    };
    Ok(pick_entry(t, &found).filter(|l| l.rank(t.duration_ms) > exact.rank(t.duration_ms)).unwrap_or(exact))
}

/// The best of LRCLIB's search results: the most detailed lyrics, then the closest length.
fn pick_entry(t: &Track, found: &Value) -> Option<Lyrics> {
    let want = t.duration_ms as f64 / 1000.0;
    let off = |e: &Value| e["duration"].as_f64().map_or(f64::MAX, |d| (d - want).abs());
    let mut near: Vec<&Value> = found.as_array().into_iter().flatten().filter(|e| off(e) <= 4.0).collect();
    near.sort_by(|a, b| off(a).total_cmp(&off(b)));
    let mut best: Option<Lyrics> = None;
    for l in near.into_iter().map(from_lrclib) {
        if best.as_ref().is_none_or(|b| l.rank(t.duration_ms) > b.rank(t.duration_ms)) {
            best = Some(l);
        }
    }
    best
}

fn from_lrclib(v: &Value) -> Lyrics {
    let text = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("");
    let timed = timed_lines(parse_lrc(text("syncedLyrics")));
    let mut lines = parse_lyricsfile(text("lyricsfile")).unwrap_or_else(|e| {
        log::info!("LRCLIB word times: {e}");
        Vec::new()
    });
    // Some word times were made for another recording: their lines start at other moments.
    if !timed.is_empty() && !lines.is_empty() {
        let mut off: Vec<u64> = lines.iter().zip(&timed).map(|(a, b)| a.start.abs_diff(b.start)).collect();
        off.sort_unstable();
        if off[off.len() / 2] > 1000 {
            lines.clear();
        }
    }
    if !timed.is_empty() && lines.iter().all(|l| l.main.words.is_empty()) {
        lines = timed;
    }
    let plain = text("plainLyrics").lines().map(|s| s.trim().to_owned()).collect();
    let mut l = Lyrics::with(lines, plain).credited(LRCLIB_LINK);
    l.instrumental = v.get("instrumental").and_then(|x| x.as_bool()).unwrap_or(false);
    l.found |= l.instrumental;
    l
}

async fn unison(t: &Track) -> Result<Lyrics> {
    const URL: &str = "https://unison.betterlyrics.org/lyrics";
    let secs = (t.duration_ms / 1000).to_string();
    let id = if t.uri.starts_with("spotify:track:") { t.id.as_str() } else { "" };
    let by_name = [("song", t.name.as_str()), ("artist", first_artist(t)), ("duration", secs.as_str())];
    let asked = ask(URL, &[&by_name[..], &[("spotify", id)]].concat()).await;
    // It answers "unavailable" while it works out which song a Spotify id is.
    let linking = |e: &anyhow::Error| {
        e.downcast_ref::<reqwest::Error>().and_then(|e| e.status()) == Some(reqwest::StatusCode::SERVICE_UNAVAILABLE)
    };
    let v = match asked {
        Err(e) if !id.is_empty() && linking(&e) => ask(URL, &by_name).await?,
        r => r?,
    };
    Ok(v.map(|v| from_unison(t, &v)).unwrap_or_default())
}

fn from_unison(t: &Track, v: &Value) -> Lyrics {
    let d = &v["data"];
    let text = |k: &str| d[k].as_str().unwrap_or("");
    if !same_song(t, text("song"), text("artist")) {
        return Lyrics::default();
    }
    let body = text("lyrics");
    let l = match text("format") {
        "ttml" => Lyrics::with(parse_ttml(body).unwrap_or_default(), Vec::new()),
        "lrc" => Lyrics::with(timed_lines(parse_lrc(body)), Vec::new()),
        _ => Lyrics::with(Vec::new(), body.lines().map(|s| s.trim().to_owned()).collect()),
    };
    // Its licence asks for a link to the song there, and to who added the lyrics.
    let page = format!("https://unison.betterlyrics.org/song/{}", urlencode(text("videoId")));
    let mut credit = vec![("Unison".to_owned(), page)];
    let by = &d["submitter"];
    if let (Some(name), Some(key)) = (by["displayName"].as_str().filter(|n| !n.is_empty()), by["keyId"].as_str()) {
        credit.push((name.to_owned(), format!("https://unison.betterlyrics.org/curator/{}", urlencode(key))));
    }
    Lyrics { credit, ..l }
}

async fn lrc_red(t: &Track) -> Result<Lyrics> {
    const URL: &str = "https://lrc.red/api/v1";
    let secs = (t.duration_ms / 1000).to_string();
    let base = [("track", t.name.as_str()), ("artist", first_artist(t)), ("duration", secs.as_str())];
    let mut link = None;
    for album in [album_name(t), ""] {
        let v = ask(URL, &[&base[..], &[("album", album)]].concat()).await?.unwrap_or_default();
        link = pick_red(t, &v);
        if link.is_some() || album.is_empty() {
            break;
        }
    }
    let Some(link) = link else { return Ok(Lyrics::default()) };
    let r = client().get(link).send().await?;
    if r.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Lyrics::default());
    }
    let xml = r.error_for_status()?.text().await?;
    Ok(Lyrics::with(parse_ttml(&xml)?, Vec::new()).credited(&[("lrc.red", "https://lrc.red")]))
}

/// The address of the best of lrc.red's results: words before lines, then the closest length.
fn pick_red(t: &Track, v: &Value) -> Option<String> {
    let want = t.duration_ms as f64 / 1000.0;
    v["results"]
        .as_array()?
        .iter()
        .filter(|r| same_song(t, r["track_name"].as_str().unwrap_or(""), r["artist_name"].as_str().unwrap_or("")))
        .filter_map(|r| {
            let off = r["duration"].as_f64().map_or(0.0, |d| (d - want).abs());
            let link = r["lyricsUrl"].as_str().filter(|u| u.starts_with("https://lrc.red/"))?;
            let worded = matches!(r["timing_type"].as_str(), Some("word" | "syllable"));
            (off <= 10.0).then(|| (!worded, off, link.to_owned()))
        })
        .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|r| r.2)
}

// ---- Lookup --------------------------------------------------------------------------------

/// Services that couldn't be asked: some of them, or every one.
struct Failed {
    any: bool,
    all: bool,
}

/// What a lookup has put on screen so far.
struct Shown {
    rank: Option<Rank>,
    from: Option<Source>,
}

impl Api {
    /// Look up lyrics, showing saved ones straight away. Saved ones are looked up again now and
    /// then unless they already have a time for every word.
    pub(crate) async fn lyrics(&self, t: Track) -> Result<()> {
        let key = format!("lyrics-{}", if t.id.is_empty() { &t.uri } else { &t.id });
        let saved = config::load_json::<Lyrics>(&key).map(|l| Lyrics { uri: t.uri.clone(), ..l.upgraded() });
        if let Some(l) = &saved {
            let days = config::json_age(&key).map_or(u64::MAX, |a| a.as_secs() / 86400);
            let fresh = l.lookup == LOOKUP
                && match l {
                    l if l.found && l.worded() => true,
                    l if l.incomplete => days < 1,
                    l if l.found => days < 30,
                    _ => days < 7,
                };
            if l.found || fresh {
                self.emit(Ev::Lyrics(l.clone()));
            }
            if fresh {
                return Ok(());
            }
        }
        let saved = saved.filter(|l| l.found);
        let (better, failed) = self.find_lyrics(&t, saved.as_ref().map(|l| l.rank(t.duration_ms))).await;
        let best = better.or(saved).unwrap_or_else(|| Lyrics { uri: t.uri.clone(), ..Default::default() });
        // With every service failing this PC is probably offline, so it isn't saved as the answer.
        if !failed.all {
            config::save_json(&key, &Lyrics { incomplete: failed.any, lookup: LOOKUP, ..best.clone() });
        }
        if !best.found {
            self.emit(Ev::Lyrics(best));
        }
        Ok(())
    }

    /// Ask every service at once. The first good answer is shown after a short wait for the
    /// others, and replaced if a more detailed one arrives. Returns the best answer, if it beats
    /// what's on screen already (`shown`).
    async fn find_lyrics(&self, t: &Track, shown: Option<Rank>) -> (Option<Lyrics>, Failed) {
        let mut asked = FuturesUnordered::new();
        asked.push(unison(t).map(|r| (Source::Unison, r)).boxed());
        asked.push(lrclib(t).map(|r| (Source::Lrclib, r)).boxed());
        if !CONTACT.is_empty() {
            asked.push(lrc_red(t).map(|r| (Source::LrcRed, r)).boxed());
        }
        if t.uri.starts_with("spotify:track:") && self.desktop.connected().await {
            let get = async { Ok(self.desktop.lyrics(&t.id).await?.map(|b| from_spotify(&b)).unwrap_or_default()) };
            asked.push(get.map(|r| (Source::Spotify, r)).boxed());
        }
        let total = asked.len();
        let before = shown;
        let mut shown = Shown { rank: shown, from: None };
        let mut failures = 0;
        let mut best: Option<(Source, Lyrics)> = None;
        // When to stop holding back the first answer.
        let mut hold: Option<tokio::time::Instant> = None;
        let mut held = false;
        loop {
            let until = hold.unwrap_or_else(tokio::time::Instant::now);
            tokio::select! {
                answer = asked.next() => match answer {
                    None => break,
                    Some((from, Ok(l))) => {
                        log::info!("lyrics from {from:?}: {:?}", l.rank(t.duration_ms));
                        let r = l.rank(t.duration_ms);
                        let better = best.as_ref().is_none_or(|(s, b)| {
                            let b = b.rank(t.duration_ms);
                            r > b || (r == b && from < *s)
                        });
                        if l.found && better {
                            best = Some((from, Lyrics { uri: t.uri.clone(), ..l }));
                            if hold.is_none() && !held {
                                hold = Some(tokio::time::Instant::now() + Duration::from_millis(1200));
                            }
                        }
                    }
                    Some((from, Err(e))) => {
                        log::warn!("lyrics from {from:?}: {e:#}");
                        failures += 1;
                    }
                },
                _ = tokio::time::sleep_until(until), if hold.is_some() => {
                    hold = None;
                    held = true;
                }
            }
            if held {
                self.show_lyrics(t, &best, &mut shown);
            }
        }
        self.show_lyrics(t, &best, &mut shown);
        let best = best.map(|b| b.1).filter(|l| before.is_none_or(|b| l.rank(t.duration_ms) > b));
        (best, Failed { any: failures > 0, all: failures == total })
    }

    /// Send the best answer so far to the UI if it's more detailed than what it shows.
    fn show_lyrics(&self, t: &Track, best: &Option<(Source, Lyrics)>, shown: &mut Shown) {
        let Some((from, l)) = best else { return };
        let r = l.rank(t.duration_ms);
        if shown.from != Some(*from) && shown.rank.is_none_or(|s| r > s) {
            *shown = Shown { rank: Some(r), from: Some(*from) };
            self.emit(Ev::Lyrics(l.clone()));
        }
    }
}

#[cfg(test)]
mod lyric_tests {
    use super::super::proto::Out;
    use super::*;

    fn song(name: &str, artist: &str, secs: u64) -> Track {
        Track {
            name: name.into(),
            duration_ms: secs * 1000,
            artists: vec![ArtistRef { id: String::new(), name: artist.into() }],
            ..Default::default()
        }
    }
    fn words(l: &Lane) -> Vec<(u64, u64, &str)> {
        l.words.iter().map(|w| (w.start, w.end, w.text.as_str())).collect()
    }

    #[test]
    fn parses_lrc() {
        let l = parse_lrc("[00:12.50] Hello\n[01:02.00][01:30.10] Chorus\n[ar: x]\n[00:00.00]");
        assert_eq!(l[0], (0, String::new()));
        assert_eq!(l[1], (12_500, "Hello".into()));
        assert_eq!(l[2], (62_000, "Chorus".into()));
        assert_eq!(l[3], (90_100, "Chorus".into()));
        assert_eq!(plain_title("Song - Remastered 2011"), "Song");
        assert_eq!(plain_title("Song (feat. X)"), "Song");
    }

    #[test]
    fn empty_lrc_lines_end_the_one_before() {
        let l = timed_lines(parse_lrc("[00:01.00]One\n[00:03.00]\n[00:20.00]Two\n[00:22.00]Three"));
        let got: Vec<_> = l.iter().map(|l| (l.start, l.end, l.main.text.as_str())).collect();
        assert_eq!(got, [(1000, 3000, "One"), (20_000, 22_000, "Two"), (22_000, 0, "Three")]);
    }

    #[test]
    fn lrc_with_word_times() {
        let l = timed_lines(parse_lrc("[00:01.00]<00:01.00>One <00:01.50>two<00:02.00>\n[00:05.00]a < b"));
        assert_eq!(l[0].main.text, "One two");
        assert_eq!(words(&l[0].main), [(1000, 1500, "One "), (1500, 2000, "two")]);
        // Not a time: just text.
        assert_eq!((l[1].main.text.as_str(), l[1].main.words.len()), ("a < b", 0));
    }

    #[test]
    fn times() {
        for (s, ms) in [("12.34", 12_340), ("1:02.5", 62_500), ("1:00:01", 3_601_000), ("3.5s", 3500), ("250ms", 250)] {
            assert_eq!(parse_time(s), Some(ms), "{s}");
        }
        for s in ["", "x", "-1", "1:x", "nan"] {
            assert_eq!(parse_time(s), None, "{s}");
        }
    }

    #[test]
    fn ttml_words_voices_and_backing() {
        let xml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata">
          <head><metadata><ttm:agent type="person" xml:id="v1"/><ttm:agent type="person" xml:id="v2"/><ttm:agent type="group" xml:id="v3"/></metadata></head>
          <body><div><p begin="1.000" end="3.200" ttm:agent="v1"><span begin="1.000" end="1.400">Hol</span><span begin="1.400" end="1.800">ding</span> <span begin="1.800" end="2.500">on</span><span ttm:role="x-bg"><span begin="2.500" end="2.800">(to</span> <span begin="2.800" end="3.200">me)</span></span><span ttm:role="x-translation">nope</span></p><p begin="4.0" end="5.0" ttm:agent="v2"><span begin="4.0" end="5.0">Yes</span></p><p begin="6.0" end="7.0" ttm:agent="v3">All  of us</p></div></body></tt>"#;
        let l = parse_ttml(xml).unwrap();
        assert_eq!(l[0].main.text, "Holding on");
        assert_eq!(words(&l[0].main), [(1000, 1400, "Hol"), (1400, 1800, "ding "), (1800, 2500, "on")]);
        assert_eq!(l[0].back.as_ref().unwrap().text, "(to me)");
        assert_eq!((l[0].start, l[0].end, l[0].second), (1000, 3200, false));
        assert!(l[1].second);
        assert_eq!((l[2].main.text.as_str(), l[2].main.words.len(), l[2].second), ("All of us", 0, false));
        assert!(parse_ttml("not xml").is_err());
    }

    #[test]
    fn lrclib_word_times() {
        let v = json!({
            "syncedLyrics": "[00:13.14] Yeah\n[00:27.10] I've been tryna call",
            "plainLyrics": "Yeah\nI've been tryna call",
            "lyricsfile": "version: '1.0'\nlines:\n- text: Yeah\n  start_ms: 13140\n  end_ms: 14571\n  words:\n  - text: Yeah\n    start_ms: 13179\n- text: I've been tryna call\n  start_ms: 27100\n  end_ms: 28198\n  words:\n  - text: 'I''ve '\n    start_ms: 27139\n  - text: 'been '\n    start_ms: 27528\n  - text: 'tryna '\n    start_ms: 27819\n  - text: call\n    start_ms: 28130\n"
        });
        let l = from_lrclib(&v);
        assert!(l.worded());
        assert_eq!(l.lines[1].main.text, "I've been tryna call");
        assert_eq!(words(&l.lines[1].main)[0], (27_139, 27_528, "I've "));
        assert_eq!(words(&l.lines[1].main)[3], (28_130, 28_198, "call"));
        // Word times from another recording are dropped for the line times.
        let mut off = v.clone();
        off["syncedLyrics"] = json!("[00:03.14] Yeah\n[00:17.10] I've been tryna call");
        let l = from_lrclib(&off);
        assert!(!l.worded());
        assert_eq!(l.lines[0].start, 3140);
    }

    #[test]
    fn spotify_lines_and_syllables() {
        let line = |start, end, text: &str, sy: &[(u64, u64, u64)]| {
            sy.iter().fold(Out::default().int(1, start).int(2, end).text(3, text), |o, s| {
                o.msg(4, Out::default().int(1, s.0).int(2, s.1).int(3, s.2))
            })
        };
        let sheet = Out::default()
            .int(1, 2)
            .msg(2, line(1000, 0, "Hé you", &[(1000, 1300, 3), (1300, 2000, 3)]))
            .msg(2, line(2500, 0, "♪", &[]))
            .msg(2, line(9000, 0, "Bye", &[]));
        let l = from_spotify(&Out::default().msg(1, sheet).0);
        assert_eq!(words(&l.lines[0].main), [(1000, 1300, "Hé "), (1300, 2000, "you")]);
        assert_eq!((l.lines[0].end, l.lines.len()), (2500, 2));
        assert_eq!(l.plain, ["Hé you", "", "Bye"]);
        // Without times, only the text is used.
        let l = from_spotify(&Out::default().msg(1, Out::default().msg(2, line(0, 0, "Hey", &[]))).0);
        assert!(l.found && l.lines.is_empty());
        assert!(!from_spotify(&[]).found);
    }

    #[test]
    fn unison_answers_are_checked_and_credited() {
        let t = song("Night Drive (feat. Someone)", "Nova Lane", 200);
        let v = json!({"data": {"videoId": "ab c", "song": "Night drive", "artist": "Nova Lane & Friends",
            "format": "lrc", "lyrics": "[00:01.00]Hi\n[02:50.00]Bye",
            "submitter": {"keyId": "k1", "displayName": "Sam"}}});
        let l = from_unison(&t, &v);
        assert_eq!(l.lines.len(), 2);
        assert_eq!(l.credit[0], ("Unison".into(), "https://unison.betterlyrics.org/song/ab%20c".into()));
        assert_eq!(l.credit[1], ("Sam".into(), "https://unison.betterlyrics.org/curator/k1".into()));
        assert!(!from_unison(&song("Day Drive", "Nova Lane", 200), &v).found);
        assert!(!from_unison(&song("Night Drive", "Iris Vale", 200), &v).found);
    }

    #[test]
    fn lrc_red_prefers_words_then_length() {
        let t = song("Song", "Nova Lane", 200);
        let r = |kind: &str, dur: f64, url: &str| json!({"track_name": "Song", "artist_name": "Nova Lane", "duration": dur, "timing_type": kind, "lyricsUrl": url});
        let u = |n: u32| format!("https://lrc.red/l/{n}");
        let v = json!({"results": [r("line", 200.0, &u(1)), r("word", 204.0, &u(2)), r("word", 201.0, &u(3)), r("word", 260.0, &u(4))]});
        assert_eq!(pick_red(&t, &v), Some(u(3)));
        // Only ever followed to lrc.red itself.
        assert_eq!(pick_red(&t, &json!({"results": [r("word", 200.0, "https://example.org/l")]})), None);
    }

    #[test]
    fn detail_and_length_decide() {
        let line = |start, worded: bool| LyricLine {
            start,
            end: start + 1000,
            main: if worded {
                Lane::of(vec![Word { start, end: start + 500, text: "a".into() }])
            } else {
                Lane::plain("a")
            },
            ..Default::default()
        };
        let words = Lyrics::with(vec![line(0, true), line(180_000, true)], Vec::new());
        let lines = Lyrics::with(vec![line(0, false), line(180_000, false)], Vec::new());
        let short = Lyrics::with(vec![line(0, true), line(30_000, true)], Vec::new());
        let half = Lyrics::with(vec![line(0, true), line(100_000, true)], Vec::new());
        let plain = Lyrics::with(Vec::new(), vec!["a".into()]);
        let order = [Lyrics::default(), short, plain, half, lines, words].map(|l| l.rank(200_000));
        assert!(order.is_sorted_by(|a, b| a < b), "{order:?}");
    }

    #[test]
    fn old_saved_lyrics_still_read() {
        let old = r#"{"uri":"u","found":true,"instrumental":false,"synced":[[1000,"Hi"],[3000,""]],"plain":["Hi"]}"#;
        let l = serde_json::from_str::<Lyrics>(old).unwrap().upgraded();
        assert_eq!((l.lines[0].start, l.lines[0].end, l.lookup), (1000, 3000, 0));
        assert_eq!(l.credit[0].0, "LRCLIB");
    }

    /// Asks LRCLIB for real: `cargo test --release live_lrclib -- --ignored --nocapture`
    #[test]
    #[ignore = "uses the network"]
    fn live_lrclib() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let l = rt.block_on(lrclib(&song("Blinding Lights", "The Weeknd", 200))).unwrap();
        println!("{} lines, words: {}", l.lines.len(), l.worded());
        assert!(l.worded() && l.lines.len() > 20);
    }
}
