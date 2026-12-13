//! What plays next, owned by Resona rather than Spotify.
//!
//! Spotify's own queue can't be edited (nothing can be removed, reordered or cleared through
//! the API) and it survives new plays, so Resona never uses it. Instead Resona keeps the play
//! order (`seq`, shuffled or not) and the user's queue here, and hands Spotify one plain list
//! of track URIs: the current track, then the queue, then the rest of `seq`. When the two drift
//! apart (the queue was edited, shuffle toggled), the backend re-sends the list at the end of
//! the current song, so edits never interrupt what's playing.

use crate::model::Track;

/// Most tracks handed to Spotify at once; the list is re-sent as it runs out.
pub const WINDOW: usize = 500;

#[derive(Default)]
pub struct Lineup {
    /// Page the music was started from ("playlist:ID", "liked", ...).
    pub key: String,
    /// The list in its original order (for turning shuffle off).
    orig: Vec<Track>,
    /// Play order.
    seq: Vec<Track>,
    /// Index in `seq` of the latest track played from it.
    pos: usize,
    /// Tracks the user queued; they play before the rest of `seq`.
    pub queue: Vec<Track>,
    /// The current track came from `queue` (so `seq[pos]` is the one before it).
    in_queue: bool,
    /// Started from a single song (search, home): Spotify's autoplay radio follows it.
    pub radio: bool,
    /// False when playback was started somewhere else (another Spotify app).
    pub managed: bool,
    /// The URI list Spotify was last given, and where it is in it.
    sent: Vec<String>,
    sent_pos: usize,
}

/// How a track change relates to the lineup.
#[derive(Debug, PartialEq, Eq)]
pub enum Change {
    /// The next track we expected (or one further along our list).
    Followed,
    /// Went back to an earlier track of ours.
    Back,
    /// Something we didn't send: autoplay, a stale Spotify queue item, or another app.
    Foreign,
}

impl Lineup {
    /// Start `tracks` at `target`. With `shuffle`, the rest is put in a fresh random order.
    pub fn start(&mut self, key: &str, tracks: &[Track], target: &Track, shuffle: bool, radio: bool) {
        let playable: Vec<Track> = tracks.iter().filter(|t| t.playable()).cloned().collect();
        self.key = key.to_owned();
        self.radio = radio;
        self.managed = true;
        self.in_queue = false;
        if radio {
            self.orig = vec![target.clone()];
            self.seq = self.orig.clone();
            self.pos = 0;
            return;
        }
        self.orig = playable;
        if shuffle {
            let mut rest: Vec<Track> = self.orig.iter().filter(|t| t.uri != target.uri).cloned().collect();
            shuffle_in_place(&mut rest);
            self.seq = std::iter::once(target.clone()).chain(rest).collect();
            self.pos = 0;
        } else {
            self.seq = self.orig.clone();
            self.pos = self.seq.iter().position(|t| t.uri == target.uri).unwrap_or(0);
        }
    }

    /// Everything after the current track, in order.
    pub fn upcoming(&self) -> impl Iterator<Item = &Track> {
        self.queue.iter().chain(self.seq.iter().skip(self.pos + 1))
    }

    /// The context part of what's coming (after the queue).
    pub fn rest(&self) -> &[Track] {
        self.seq.get(self.pos + 1..).unwrap_or(&[])
    }

    /// URIs to hand Spotify: `current` first, then what's coming.
    pub fn uris_from(&self, current: &Track) -> Vec<String> {
        std::iter::once(current.uri.clone()).chain(self.upcoming().map(|t| t.uri.clone())).take(WINDOW).collect()
    }

    pub fn sent(&mut self, uris: Vec<String>) {
        self.sent = uris;
        self.sent_pos = 0;
    }

    /// True when what Spotify will play next no longer matches the lineup.
    pub fn needs_sync(&self) -> bool {
        if !self.managed || self.sent.is_empty() {
            return false;
        }
        let ahead = self.sent.get(self.sent_pos + 1..).unwrap_or(&[]);
        let up: Vec<&str> = self.upcoming().take(64).map(|t| t.uri.as_str()).collect();
        let n = ahead.len().min(up.len());
        if ahead.iter().zip(&up).take(n).any(|(a, b)| a != b) {
            return true;
        }
        if up.len() < 64 && ahead.len() != up.len() {
            return true; // something was added or removed at the end
        }
        // The window Spotify has is about to run out but we have more.
        ahead.len() < 3 && up.len() > ahead.len()
    }

    /// Track the lineup to a track change reported by Spotify.
    pub fn on_track(&mut self, uri: &str) -> Change {
        if !self.managed {
            return Change::Foreign;
        }
        if let Some(i) = self.sent.iter().skip(self.sent_pos + 1).position(|u| u == uri) {
            self.sent_pos += 1 + i;
        } else if let Some(i) = self.sent.iter().take(self.sent_pos).rposition(|u| u == uri) {
            self.sent_pos = i;
        }
        if self.queue.first().is_some_and(|t| t.uri == uri) {
            self.queue.remove(0);
            self.in_queue = true;
            return Change::Followed;
        }
        if self.seq.get(self.pos + 1).is_some_and(|t| t.uri == uri) {
            self.pos += 1;
            self.in_queue = false;
            return Change::Followed;
        }
        if self.seq.get(self.pos).is_some_and(|t| t.uri == uri) {
            self.in_queue = false;
            return Change::Back;
        }
        if self.pos > 0 && self.seq[self.pos - 1].uri == uri {
            self.pos -= 1;
            self.in_queue = false;
            return Change::Back;
        }
        if let Some(j) = self.seq.iter().position(|t| t.uri == uri) {
            let back = j < self.pos;
            self.pos = j;
            self.in_queue = false;
            return if back { Change::Back } else { Change::Followed };
        }
        Change::Foreign
    }

    /// Radio: add songs to the end of the list (ones already in it are skipped).
    pub fn extend(&mut self, tracks: Vec<Track>) {
        for t in tracks {
            if t.playable() && !self.seq.iter().any(|s| s.uri == t.uri) {
                self.orig.push(t.clone());
                self.seq.push(t);
            }
        }
    }

    /// How many songs are left after the current one (queue included).
    pub fn left(&self) -> usize {
        self.queue.len() + self.seq.len().saturating_sub(self.pos + 1)
    }

    /// Every URI the list has played or will play.
    pub fn all_uris(&self) -> std::collections::HashSet<String> {
        self.seq.iter().chain(&self.queue).map(|t| t.uri.clone()).collect()
    }

    /// Move to the next track; returns it.
    pub fn advance(&mut self) -> Option<Track> {
        if !self.queue.is_empty() {
            self.in_queue = true;
            return Some(self.queue.remove(0));
        }
        if self.pos + 1 < self.seq.len() {
            self.pos += 1;
            self.in_queue = false;
            return self.seq.get(self.pos).cloned();
        }
        None
    }

    /// Step back; returns the track to play.
    pub fn back(&mut self) -> Option<Track> {
        if self.in_queue {
            self.in_queue = false;
            return self.seq.get(self.pos).cloned();
        }
        if self.pos > 0 {
            self.pos -= 1;
            return self.seq.get(self.pos).cloned();
        }
        None
    }

    /// Play queue item `i` now (the items before it stay queued).
    pub fn jump_queue(&mut self, i: usize) -> Option<Track> {
        if i >= self.queue.len() {
            return None;
        }
        self.in_queue = true;
        Some(self.queue.remove(i))
    }

    /// Play the `j`-th track of `rest()` now, skipping the ones before it.
    pub fn jump_rest(&mut self, j: usize) -> Option<Track> {
        let k = self.pos + 1 + j;
        if k >= self.seq.len() {
            return None;
        }
        self.pos = k;
        self.in_queue = false;
        self.seq.get(k).cloned()
    }

    pub fn add(&mut self, t: Track) {
        self.queue.push(t);
    }

    pub fn play_next(&mut self, t: Track) {
        self.queue.insert(0, t);
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.queue.len() {
            self.queue.remove(i);
        }
    }

    /// Remove the `j`-th track of `rest()` from this run of the list.
    pub fn remove_rest(&mut self, j: usize) {
        let k = self.pos + 1 + j;
        if k < self.seq.len() {
            self.seq.remove(k);
        }
    }

    pub fn move_to_top(&mut self, i: usize) {
        if i < self.queue.len() && i > 0 {
            let t = self.queue.remove(i);
            self.queue.insert(0, t);
        }
    }

    pub fn move_by(&mut self, i: usize, down: bool) {
        let j = if down { i + 1 } else { i.wrapping_sub(1) };
        if i < self.queue.len() && j < self.queue.len() {
            self.queue.swap(i, j);
        }
    }

    /// Move queue item `from` so it ends up at position `to` (both of the queue as it is now).
    pub fn move_to(&mut self, from: usize, to: usize) {
        if from < self.queue.len() && from != to {
            let t = self.queue.remove(from);
            self.queue.insert(to.min(self.queue.len()), t);
        }
    }

    /// Move the `j`-th track of `rest()` into the queue, to play next.
    pub fn rest_to_queue(&mut self, j: usize) {
        let k = self.pos + 1 + j;
        if k < self.seq.len() {
            let t = self.seq.remove(k);
            self.queue.insert(0, t);
        }
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// Reorder what's left of the list; the current track keeps playing.
    pub fn set_shuffle(&mut self, on: bool) {
        if self.radio || self.seq.is_empty() {
            return;
        }
        let cur = self.seq[self.pos].clone();
        if on {
            // Like Spotify: everything except the current song, in a fresh random order.
            let mut rest: Vec<Track> = self.orig.iter().filter(|t| t.uri != cur.uri).cloned().collect();
            shuffle_in_place(&mut rest);
            self.seq = std::iter::once(cur).chain(rest).collect();
            self.pos = 0;
        } else {
            self.seq = self.orig.clone();
            self.pos = self.seq.iter().position(|t| t.uri == cur.uri).unwrap_or(0);
        }
    }

    /// Playback moved somewhere Resona didn't start (another Spotify app).
    pub fn release(&mut self) {
        self.managed = false;
        self.sent.clear();
        self.sent_pos = 0;
    }
}

/// Fresh random seed per call (std's RandomState is randomly keyed), mixed with the clock.
fn seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.finish() | 1
}

/// Fisher–Yates with xorshift64*.
pub fn shuffle_in_place<T>(v: &mut [T]) {
    let mut x = seed();
    for i in (1..v.len()).rev() {
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        let r = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
        v.swap(i, (r % (i as u64 + 1)) as usize);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(n: usize) -> Track {
        Track {
            id: format!("{n}"),
            uri: format!("spotify:track:{n}"),
            name: format!("T{n}"),
            kind: "track".into(),
            ..Default::default()
        }
    }
    fn list(n: usize) -> Vec<Track> {
        (0..n).map(t).collect()
    }
    fn uris(l: &Lineup) -> Vec<String> {
        l.upcoming().map(|t| t.uri.clone()).collect()
    }
    fn send(l: &mut Lineup, cur: &Track) {
        let u = l.uris_from(cur);
        l.sent(u);
    }

    #[test]
    fn plays_in_order_from_target() {
        let mut l = Lineup::default();
        let ts = list(5);
        l.start("playlist:x", &ts, &ts[2], false, false);
        assert_eq!(uris(&l), vec!["spotify:track:3", "spotify:track:4"]);
    }

    #[test]
    fn shuffle_differs_between_runs_and_keeps_target_first() {
        let ts = list(60);
        let mut orders = std::collections::HashSet::new();
        for _ in 0..5 {
            let mut l = Lineup::default();
            l.start("liked", &ts, &ts[7], true, false);
            let cur = l.seq[0].clone();
            assert_eq!(cur.uri, ts[7].uri);
            assert_eq!(l.upcoming().count(), 59);
            orders.insert(uris(&l));
        }
        assert!(orders.len() > 1, "shuffle produced the same order every time");
    }

    #[test]
    fn radio_has_nothing_queued_after_it() {
        let mut l = Lineup::default();
        let ts = list(6);
        l.start("search", &ts, &ts[3], true, true);
        assert_eq!(l.upcoming().count(), 0);
        send(&mut l, &ts[3]);
        assert!(!l.needs_sync());
    }

    #[test]
    fn queue_plays_first_then_continues_the_list() {
        let mut l = Lineup::default();
        let ts = list(5);
        l.start("album:a", &ts, &ts[0], false, false);
        send(&mut l, &ts[0]);
        l.add(t(100));
        assert!(l.needs_sync(), "an added track must be sent to Spotify");
        send(&mut l, &ts[0]);
        assert!(!l.needs_sync());
        assert_eq!(l.on_track("spotify:track:100"), Change::Followed);
        assert!(l.queue.is_empty());
        assert_eq!(l.on_track("spotify:track:1"), Change::Followed);
        assert_eq!(l.rest().first().map(|t| t.uri.as_str()), Some("spotify:track:2"));
    }

    #[test]
    fn removing_and_clearing_queue_needs_sync() {
        let mut l = Lineup::default();
        let ts = list(4);
        l.start("album:a", &ts, &ts[0], false, false);
        l.add(t(100));
        l.add(t(101));
        send(&mut l, &ts[0]);
        l.remove(0);
        assert!(l.needs_sync());
        send(&mut l, &ts[0]);
        l.clear();
        assert!(l.needs_sync());
    }

    #[test]
    fn advance_and_jumps() {
        let mut l = Lineup::default();
        let ts = list(6);
        l.start("album:a", &ts, &ts[0], false, false);
        l.add(t(100));
        assert_eq!(l.advance().unwrap().uri, "spotify:track:100");
        assert_eq!(l.advance().unwrap().uri, "spotify:track:1");
        assert_eq!(l.jump_rest(2).unwrap().uri, "spotify:track:4");
        assert_eq!(l.back().unwrap().uri, "spotify:track:3");
    }

    #[test]
    fn foreign_tracks_are_reported() {
        let mut l = Lineup::default();
        let ts = list(3);
        l.start("album:a", &ts, &ts[0], false, false);
        send(&mut l, &ts[0]);
        assert_eq!(l.on_track("spotify:track:999"), Change::Foreign);
    }

    #[test]
    fn shuffle_toggle_keeps_current_and_unshuffle_restores_order() {
        let mut l = Lineup::default();
        let ts = list(20);
        l.start("playlist:p", &ts, &ts[5], false, false);
        l.set_shuffle(true);
        assert_eq!(l.seq[l.pos].uri, ts[5].uri);
        assert_eq!(l.rest().len(), 19);
        l.set_shuffle(false);
        assert_eq!(l.seq[l.pos].uri, ts[5].uri);
        assert_eq!(l.rest().first().unwrap().uri, ts[6].uri);
    }

    #[test]
    fn long_lists_are_sent_in_windows() {
        let mut l = Lineup::default();
        let ts = list(WINDOW + 50);
        l.start("liked", &ts, &ts[0], false, false);
        send(&mut l, &ts[0]);
        assert_eq!(l.sent.len(), WINDOW);
        for i in 1..WINDOW - 2 {
            l.on_track(&ts[i].uri);
        }
        assert!(l.needs_sync(), "window nearly used up, more to send");
    }
}
