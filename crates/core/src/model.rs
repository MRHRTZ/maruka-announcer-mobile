use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Track {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub thumbnail: String,
    /// Seconds; 0 when unknown.
    #[serde(default)]
    pub duration: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Playlist {
    /// YouTube playlist id.
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub thumbnail: String,
    pub tracks: Vec<Track>,
}

impl Playlist {
    /// Marks playlists made in the app; no YouTube id starts like this.
    const OWN: &str = "own-";

    pub fn new_own(key: u64, title: String) -> Self {
        Self { id: format!("{}{key}", Self::OWN), title, thumbnail: String::new(), tracks: Vec::new() }
    }

    /// Made in the app, so its songs can be changed. The others mirror YouTube.
    pub fn is_own(&self) -> bool {
        self.id.starts_with(Self::OWN)
    }

    pub fn contains(&self, video_id: &str) -> bool {
        self.tracks.iter().any(|t| t.video_id == video_id)
    }

    /// Adds the song, or takes it out if it is already there. Returns whether it is in now.
    pub fn toggle(&mut self, track: &Track) -> bool {
        let before = self.tracks.len();
        self.tracks.retain(|t| t.video_id != track.video_id);
        if self.tracks.len() < before {
            return false;
        }
        self.tracks.push(track.clone());
        true
    }

    pub fn cover(&self) -> &str {
        match self.tracks.first() {
            Some(t) if self.thumbnail.is_empty() => &t.thumbnail,
            _ => &self.thumbnail,
        }
    }
}

/// A playlist found by searching, without its songs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaylistInfo {
    pub id: String,
    pub title: String,
    pub author: String,
    pub thumbnail: String,
}

/// Failure reported by the YouTube Music backend to the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiError {
    InvalidPlaylist,
    /// Private, deleted, empty, or simply non-existent.
    NotFound,
    /// YouTube Music could not be reached or refused the request.
    Unavailable,
}

/// The three stages of a platform announcement, in broadcast order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    #[default]
    Start,
    End,
    Departure,
}

impl Step {
    pub const ALL: [Step; 3] = [Step::Start, Step::End, Step::Departure];

    pub fn next(self) -> Step {
        match self {
            Step::Start => Step::End,
            Step::End => Step::Departure,
            Step::Departure => Step::Start,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_playlists_toggle_songs() {
        let song = |id: &str| Track {
            video_id: id.into(),
            title: id.into(),
            artist: String::new(),
            thumbnail: format!("{id}.jpg"),
            duration: 0,
        };
        let mut p = Playlist::new_own(7, "Pagi".into());
        assert!(p.is_own() && crate::parse_playlist_id(&p.id).is_err());
        assert_eq!(p.cover(), "");
        assert!(p.toggle(&song("a")) && p.toggle(&song("b")));
        assert_eq!(p.cover(), "a.jpg");
        assert!(!p.toggle(&song("a")));
        assert!(!p.contains("a") && p.contains("b"));
    }

    #[test]
    fn steps_cycle_in_broadcast_order() {
        assert_eq!(Step::default(), Step::Start);
        assert_eq!(Step::Start.next(), Step::End);
        assert_eq!(Step::End.next(), Step::Departure);
        assert_eq!(Step::Departure.next(), Step::Start);
    }
}
