//! Changing the songs of a playlist: adding, removing and moving them.

use super::*;

/// A change to a playlist's songs.
#[derive(Clone)]
pub enum Edit {
    /// Add this song at the end.
    Add(Track),
    /// Take this song out, every copy of it (Spotify removes songs by URI, not by position).
    Remove(Track),
    /// Move the song at `from`, which is `uri`, so that it ends up at `to`.
    Move { uri: String, from: usize, to: usize },
}

impl Edit {
    /// Make the same change to our copy of the playlist. A copy that's still loading is left
    /// alone: the change shows up when the playlist is sent again.
    pub fn apply(&self, c: &mut Collection) {
        if !c.complete {
            return;
        }
        match self {
            Edit::Add(t) => {
                c.tracks.push(t.clone());
                c.total += 1;
            }
            Edit::Remove(t) => {
                let before = c.tracks.len();
                c.tracks.retain(|x| x.uri != t.uri);
                c.total = c.total.saturating_sub((before - c.tracks.len()) as u32);
            }
            Edit::Move { from, to, .. } => {
                if self.fits(c) {
                    let t = c.tracks.remove(*from);
                    c.tracks.insert(*to, t);
                }
            }
        }
    }

    /// Whether a move still makes sense: the song is where it was when the move was asked for.
    fn fits(&self, c: &Collection) -> bool {
        match self {
            Edit::Move { uri, from, to } => *to < c.tracks.len() && c.tracks.get(*from).is_some_and(|t| t.uri == *uri),
            _ => true,
        }
    }
}

pub(crate) struct Job {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) edit: Edit,
}

/// Spotify's `insert_before` for moving a song from `from` to `to`: it counts positions as they
/// are before the move.
fn insert_before(from: usize, to: usize) -> usize {
    if to > from { to + 1 } else { to }
}

impl Api {
    /// Makes playlist changes in the order they come. The UI shows each one right away; once
    /// there are no more waiting, it's sent the playlists as they really are.
    pub(crate) async fn edit_playlists(self, mut jobs: UnboundedReceiver<Job>) {
        let mut touched: Vec<String> = Vec::new();
        while let Some(job) = jobs.recv().await {
            if let Err(e) = self.edit_playlist(&job).await {
                log::warn!("playlist change: {e:#}");
                self.emit(Ev::Toast(short_err(&e)));
            }
            touched.push(job.id);
            if jobs.is_empty() {
                touched.sort();
                touched.dedup();
                for id in touched.drain(..) {
                    if let Some(c) = config::load_json::<Collection>(&format!("playlist:{id}")) {
                        self.emit(Ev::Collection(c));
                    }
                }
            }
        }
    }

    async fn edit_playlist(&self, job: &Job) -> Result<()> {
        let Job { id, title, edit } = job;
        let key = format!("playlist:{id}");
        let url = format!("/playlists/{id}/items");
        let lock = self.playlist_lock(id);
        let _held = lock.lock().await;

        // Positions count in the playlist as it is now, and the cached copy can only take the
        // change if it was up to date before it. Adding to a playlist that was never opened
        // needs neither.
        let opened = config::load_json::<Collection>(&key).is_some();
        let mut coll = match edit {
            Edit::Add(_) if !opened => None,
            _ => Some(self.load_playlist(id).await?),
        };

        let done = match (edit, &coll) {
            (Edit::Add(t), _) => {
                let v = self.request(reqwest::Method::POST, &url, Some(json!({ "uris": [t.uri] }))).await?;
                self.emit(Ev::Toast(format!("Added \"{}\" to {title}", t.name)));
                v
            }
            (Edit::Remove(t), _) => {
                let body = json!({ "items": [{ "uri": t.uri }] });
                let v = self.request(reqwest::Method::DELETE, &url, Some(body)).await?;
                self.emit(Ev::Toast(format!("Removed \"{}\" from {title}", t.name)));
                v
            }
            (Edit::Move { from, to, .. }, Some(c)) if edit.fits(c) => {
                let (from, to) = if c.total as usize == c.tracks.len() {
                    (*from, *to)
                } else {
                    let at = self.playlist_positions(id).await?;
                    if at.len() != c.tracks.len() {
                        return Err(anyhow!("Couldn't work out where that song is in the playlist."));
                    }
                    (at[*from], at[*to])
                };
                let body = json!({
                    "range_start": from,
                    "range_length": 1,
                    "insert_before": insert_before(from, to),
                    "snapshot_id": c.snapshot,
                });
                self.request(reqwest::Method::PUT, &url, Some(body)).await?
            }
            (Edit::Move { .. }, _) => return Err(anyhow!("This playlist was changed somewhere else. Try again.")),
        };

        if let Some(c) = &mut coll {
            let copies = match edit {
                Edit::Remove(t) => c.tracks.iter().filter(|x| x.uri == t.uri).count(),
                _ => 1,
            };
            if copies != 1 {
                // See what Spotify made of it rather than assume every copy went.
                self.load_playlist(id).await?;
                return Ok(());
            }
            edit.apply(c);
            // Without a new snapshot id the playlist is simply loaded again next time.
            c.snapshot = done.get("snapshot_id").and_then(|s| s.as_str()).unwrap_or_default().to_owned();
            config::save_json(&key, c);
        }
        Ok(())
    }

    /// The position on Spotify of each song we list. They differ when a playlist has entries
    /// that can't be shown (removed from Spotify), which still count there.
    async fn playlist_positions(&self, id: &str) -> Result<Vec<usize>> {
        let mut url = format!("/playlists/{id}/items?limit=50");
        let (mut at, mut n) = (Vec::new(), 0);
        loop {
            let v = self.get(&url).await?;
            for e in v.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
                if model::entry::<Track>(e, Some("track")).is_some() {
                    at.push(n);
                }
                n += 1;
            }
            match v.get("next").and_then(|x| x.as_str()) {
                Some(next) => url = next.to_owned(),
                None => return Ok(at),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playlist(names: &str) -> Collection {
        let tracks: Vec<Track> =
            names.chars().map(|c| Track { uri: c.to_string(), name: c.to_string(), ..Default::default() }).collect();
        Collection { total: tracks.len() as u32, tracks, complete: true, ..Default::default() }
    }

    fn names(c: &Collection) -> String {
        c.tracks.iter().map(|t| t.name.as_str()).collect()
    }

    fn mv(uri: &str, from: usize, to: usize) -> Edit {
        Edit::Move { uri: uri.into(), from, to }
    }

    /// What Spotify does with `range_start` and `insert_before`.
    fn spotify_reorder(list: &str, start: usize, before: usize) -> String {
        let mut v: Vec<Option<char>> = list.chars().map(Some).collect();
        let moved = v[start].take();
        v.insert(before, moved);
        v.into_iter().flatten().collect()
    }

    #[test]
    fn moves_match_spotify() {
        for from in 0..5 {
            for to in 0..5 {
                let mut c = playlist("abcde");
                let uri = c.tracks[from].uri.clone();
                mv(&uri, from, to).apply(&mut c);
                assert_eq!(c.tracks[to].uri, uri);
                assert_eq!(names(&c), spotify_reorder("abcde", from, insert_before(from, to)), "{from} -> {to}");
            }
        }
    }

    #[test]
    fn stale_moves_are_ignored() {
        let mut c = playlist("abc");
        mv("b", 0, 2).apply(&mut c);
        mv("c", 2, 3).apply(&mut c);
        mv("a", 7, 0).apply(&mut c);
        assert_eq!(names(&c), "abc");
    }

    #[test]
    fn adding_and_removing_keep_the_count() {
        let mut c = playlist("abac");
        // Two more entries on Spotify that can't be shown.
        c.total = 6;
        let a = c.tracks[0].clone();
        Edit::Remove(a.clone()).apply(&mut c);
        assert_eq!((names(&c).as_str(), c.total), ("bc", 4));
        Edit::Add(a).apply(&mut c);
        assert_eq!((names(&c).as_str(), c.total), ("bca", 5));
    }

    #[test]
    fn a_playlist_still_loading_is_left_alone() {
        let mut c = playlist("ab");
        c.complete = false;
        let a = c.tracks[0].clone();
        Edit::Remove(a.clone()).apply(&mut c);
        Edit::Add(a).apply(&mut c);
        assert_eq!((names(&c).as_str(), c.total), ("ab", 2));
    }
}
