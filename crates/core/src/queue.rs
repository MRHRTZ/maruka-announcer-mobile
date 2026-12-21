//! The play queue: a flat list plus a cursor. Everything before the cursor has
//! been played, the cursor is on deck, everything after it is up next.

use crate::Track;
use serde::{Deserialize, Serialize};

/// How many already-played tracks stay around for "previous".
const KEEP_PLAYED: usize = 30;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Manual,
    Playlist,
    Recommended,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: u64,
    pub track: Track,
    pub source: Source,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Queue {
    items: Vec<QueueItem>,
    cursor: Option<usize>,
    next_id: u64,
}

impl Queue {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn current(&self) -> Option<&QueueItem> {
        self.items.get(self.cursor?)
    }

    fn upcoming_start(&self) -> usize {
        self.cursor.map_or(0, |c| c + 1)
    }

    pub fn upcoming(&self) -> &[QueueItem] {
        &self.items[self.upcoming_start()..]
    }

    /// Adds tracks, skipping those already waiting to be played. Tracks somebody
    /// chose go ahead of automatic recommendations. Returns how many were added.
    pub fn add(&mut self, tracks: impl IntoIterator<Item = Track>, source: Source) -> usize {
        let mut added = 0;
        for track in tracks {
            // Recommendations must not repeat anything, not even played tracks.
            let scope = if source == Source::Recommended { &self.items[..] } else { self.upcoming() };
            if let Some(dup) = scope.iter().find(|i| i.track.video_id == track.video_id) {
                if source == Source::Recommended || dup.source != Source::Recommended {
                    continue;
                }
                // Explicitly requested: promote it out of the recommendations.
                let id = dup.id;
                self.items.retain(|i| i.id != id);
            }
            let at = if source == Source::Recommended {
                self.items.len()
            } else {
                let start = self.upcoming_start();
                self.items[start..]
                    .iter()
                    .position(|i| i.source == Source::Recommended)
                    .map_or(self.items.len(), |p| start + p)
            };
            self.next_id += 1;
            self.items.insert(at, QueueItem { id: self.next_id, track, source });
            added += 1;
        }
        added
    }

    /// Moves the deck to the next track.
    pub fn advance(&mut self) -> Option<&QueueItem> {
        let next = self.upcoming_start();
        if next >= self.items.len() {
            return None;
        }
        let drop = next.saturating_sub(KEEP_PLAYED);
        self.items.drain(..drop);
        self.cursor = Some(next - drop);
        self.current()
    }

    /// Puts a track on deck right away, ahead of everything waiting.
    pub fn play_now(&mut self, track: Track) -> Option<&QueueItem> {
        self.play_next(track);
        self.advance()
    }

    /// Puts a track right after the one on deck, moving it there if it was waiting already.
    pub fn play_next(&mut self, track: Track) {
        let at = self.upcoming_start();
        let waiting = self.items.split_off(at);
        self.items.extend(waiting.into_iter().filter(|i| i.track.video_id != track.video_id));
        self.next_id += 1;
        self.items.insert(at, QueueItem { id: self.next_id, track, source: Source::Manual });
    }

    /// Takes a waiting track out again. Returns whether it was there; recommendations don't count.
    pub fn unqueue(&mut self, video_id: &str) -> bool {
        let found = self.upcoming().iter().find(|i| i.track.video_id == video_id && i.source != Source::Recommended);
        match found.map(|i| i.id) {
            Some(id) => {
                self.remove(id);
                true
            }
            None => false,
        }
    }

    pub fn back(&mut self) -> Option<&QueueItem> {
        self.cursor = Some(self.cursor?.checked_sub(1)?);
        self.current()
    }

    pub fn has_previous(&self) -> bool {
        self.cursor.is_some_and(|c| c > 0)
    }

    pub fn jump_to(&mut self, id: u64) -> Option<&QueueItem> {
        self.cursor = Some(self.items.iter().position(|i| i.id == id)?);
        self.current()
    }

    /// Removes an item. If it was on deck, `advance` afterwards yields the track that followed it.
    pub fn remove(&mut self, id: u64) {
        if let Some(at) = self.items.iter().position(|i| i.id == id) {
            self.items.remove(at);
            if let Some(c) = self.cursor.filter(|c| at <= *c) {
                self.cursor = c.checked_sub(1);
            }
        }
    }

    /// Drops every occurrence of an unplayable video.
    pub fn remove_video(&mut self, video_id: &str) {
        while let Some(id) = self.items.iter().find(|i| i.track.video_id == video_id).map(|i| i.id) {
            self.remove(id);
        }
    }

    /// Reorders within the up-next list; indexes are relative to `upcoming()`.
    pub fn move_upcoming(&mut self, from: usize, to: usize) {
        let start = self.upcoming_start();
        let len = self.items.len() - start;
        if from < len && to < len {
            let item = self.items.remove(start + from);
            self.items.insert(start + to, item);
        }
    }

    /// Clears everything still waiting; the track on deck is left alone.
    pub fn clear_upcoming(&mut self) {
        self.items.truncate(self.upcoming_start());
    }

    pub fn set_duration(&mut self, video_id: &str, secs: u32) {
        for i in self.items.iter_mut().filter(|i| i.track.video_id == video_id) {
            i.track.duration = secs;
        }
    }

    /// Video to base recommendations on, when the queue is about to run dry.
    pub fn recommendation_seed(&self) -> Option<&str> {
        if self.upcoming().len() > 1 {
            return None;
        }
        self.last_video()
    }

    pub fn last_video(&self) -> Option<&str> {
        self.items.last().map(|i| i.track.video_id.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(id: &str) -> Track {
        Track { video_id: id.into(), title: id.into(), artist: String::new(), thumbnail: String::new(), duration: 0 }
    }
    fn ids(q: &Queue) -> Vec<&str> {
        q.upcoming().iter().map(|i| i.track.video_id.as_str()).collect()
    }
    fn queue(ids: &[&str]) -> Queue {
        let mut q = Queue::default();
        q.add(ids.iter().map(|i| t(i)), Source::Playlist);
        q
    }
    fn deck(q: &Queue) -> Option<&str> {
        q.current().map(|i| i.track.video_id.as_str())
    }

    #[test]
    fn plays_forward_and_back() {
        let mut q = queue(&["a", "b"]);
        assert_eq!(deck(&q), None);
        q.advance();
        assert_eq!((deck(&q), q.has_previous()), (Some("a"), false));
        assert!(q.back().is_none());
        assert_eq!(deck(&q), Some("a"));
        q.advance();
        assert_eq!(deck(&q), Some("b"));
        assert!(q.advance().is_none());
        q.back();
        assert_eq!(deck(&q), Some("a"));
    }

    #[test]
    fn skips_duplicates_but_allows_replaying_played_tracks() {
        let mut q = queue(&["a", "b"]);
        assert_eq!(q.add([t("a")], Source::Manual), 0);
        q.advance();
        assert_eq!(q.add([t("a")], Source::Manual), 1);
        assert_eq!(q.add([t("a"), t("b"), t("c")], Source::Recommended), 1);
        assert_eq!(ids(&q), ["b", "a", "c"]);
    }

    #[test]
    fn chosen_tracks_go_before_recommendations() {
        let mut q = queue(&["a"]);
        q.add([t("r1"), t("r2")], Source::Recommended);
        q.add([t("b")], Source::Manual);
        assert_eq!(ids(&q), ["a", "b", "r1", "r2"]);
        assert_eq!(q.add([t("r2")], Source::Manual), 1);
        assert_eq!(ids(&q), ["a", "b", "r2", "r1"]);
    }

    #[test]
    fn removing_the_deck_continues_with_its_successor() {
        let mut q = queue(&["a", "b", "c"]);
        q.advance();
        let id = q.current().unwrap().id;
        q.remove(id);
        q.advance();
        assert_eq!(deck(&q), Some("b"));
        q.remove_video("b");
        assert_eq!(ids(&q), ["c"]);
    }

    #[test]
    fn removing_other_items_keeps_the_deck() {
        let mut q = queue(&["a", "b", "c"]);
        q.advance();
        q.advance();
        q.remove_video("a");
        assert_eq!(deck(&q), Some("b"));
        q.remove_video("c");
        assert_eq!(deck(&q), Some("b"));
        assert!(q.upcoming().is_empty());
    }

    #[test]
    fn reorders_only_upcoming() {
        let mut q = queue(&["a", "b", "c", "d"]);
        q.advance();
        q.move_upcoming(2, 0);
        assert_eq!(ids(&q), ["d", "b", "c"]);
        q.move_upcoming(0, 9);
        assert_eq!(ids(&q), ["d", "b", "c"]);
        assert_eq!(deck(&q), Some("a"));
        q.clear_upcoming();
        assert_eq!((deck(&q), q.upcoming().len()), (Some("a"), 0));
    }

    #[test]
    fn play_now_keeps_what_was_waiting() {
        let mut q = queue(&["a", "b"]);
        q.advance();
        q.play_now(t("x"));
        assert_eq!((deck(&q), ids(&q)), (Some("x"), vec!["b"]));
        q.play_now(t("b"));
        assert_eq!((deck(&q), ids(&q)), (Some("b"), vec![]));
        q.back();
        q.back();
        assert_eq!(deck(&q), Some("a"));
    }

    #[test]
    fn asks_for_recommendations_only_when_running_dry() {
        assert_eq!(Queue::default().recommendation_seed(), None);
        let mut q = queue(&["a", "b"]);
        assert_eq!(q.recommendation_seed(), None);
        q.advance();
        assert_eq!(q.recommendation_seed(), Some("b"));
    }

    #[test]
    fn forgets_old_history() {
        let names: Vec<String> = (0..100).map(|i| i.to_string()).collect();
        let mut q = queue(&names.iter().map(String::as_str).collect::<Vec<_>>());
        while q.advance().is_some() {}
        assert_eq!(deck(&q), Some("99"));
        assert_eq!(q.items.len(), KEEP_PLAYED + 1);
    }
}
