//! Login-free YouTube Music client: song search, playlists, and radio.

use maruka_core::{parse_playlist_id, ytmusic, ApiError, Playlist, PlaylistInfo, Track};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const BASE: &str = "https://music.youtube.com/youtubei/v1";
/// Server-side filter meaning "songs only".
const SONGS_ONLY: &str = "EgWKAQIIAWoMEA4QChADEAQQCRAF";
/// The same for playlists made by users and channels.
const PLAYLISTS_ONLY: &str = "EgeKAQQoAEABagoQAxAEEAoQCRAF";
const CACHE_TTL: Duration = Duration::from_secs(15 * 60);
const CACHE_MAX: usize = 200;
const MAX_PLAYLIST_TRACKS: usize = 2000;
const ATTEMPTS: u32 = 2;

pub struct YouTube {
    http: reqwest::Client,
    searches: Mutex<HashMap<String, (Instant, Vec<Track>)>>,
}

impl Default for YouTube {
    fn default() -> Self {
        Self::new()
    }
}

impl YouTube {
    /// Honours the standard `HTTPS_PROXY` environment variable.
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(10))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36")
            .build()
            .expect("static HTTP client configuration is valid");
        Self { http, searches: Mutex::default() }
    }

    async fn call(&self, endpoint: &str, mut body: Value) -> Result<Value, ApiError> {
        body["context"] = json!({"client": {
            "clientName": "WEB_REMIX", "clientVersion": "1.20261201.01.00", "hl": "en", "gl": "ID"
        }});
        let url = format!("{BASE}/{endpoint}?prettyPrint=false");
        for attempt in 1..=ATTEMPTS {
            let sent = self.http.post(&url).header("Origin", "https://music.youtube.com").json(&body).send().await;
            match sent {
                Ok(res) if res.status().is_success() => match res.json().await {
                    Ok(v) => return Ok(v),
                    Err(e) => log::warn!("{endpoint}: unreadable response: {e}"),
                },
                // InnerTube answers 400/404 for ids that don't exist; retrying is pointless.
                Ok(res) if matches!(res.status().as_u16(), 400 | 404) => return Err(ApiError::NotFound),
                Ok(res) => log::warn!("{endpoint}: HTTP {}", res.status()),
                Err(e) => log::warn!("{endpoint}: {e}"),
            }
            if attempt < ATTEMPTS {
                tokio::time::sleep(Duration::from_millis(400)).await;
            }
        }
        Err(ApiError::Unavailable)
    }

    pub async fn search(&self, query: &str) -> Result<Vec<Track>, ApiError> {
        let key = query.trim().to_lowercase();
        if let Some((at, hit)) = self.searches.lock().unwrap().get(&key) {
            if at.elapsed() < CACHE_TTL {
                return Ok(hit.clone());
            }
        }
        let v = self.call("search", json!({"query": key, "params": SONGS_ONLY})).await?;
        let tracks = ytmusic::parse_search(&v);
        if !tracks.is_empty() {
            let mut cache = self.searches.lock().unwrap();
            if cache.len() >= CACHE_MAX {
                cache.clear();
            }
            cache.insert(key, (Instant::now(), tracks.clone()));
        }
        Ok(tracks)
    }

    pub async fn find_playlists(&self, query: &str) -> Result<Vec<PlaylistInfo>, ApiError> {
        let v = self.call("search", json!({"query": query.trim(), "params": PLAYLISTS_ONLY})).await?;
        Ok(ytmusic::parse_playlist_search(&v))
    }

    /// Completions for a partly typed search.
    pub async fn suggest(&self, input: &str) -> Result<Vec<String>, ApiError> {
        let v = self.call("music/get_search_suggestions", json!({"input": input})).await?;
        Ok(ytmusic::parse_suggestions(&v))
    }

    /// Songs similar to `video_id`, excluding itself.
    pub async fn radio(&self, video_id: &str) -> Result<Vec<Track>, ApiError> {
        let v = self.watch(json!({"videoId": video_id, "playlistId": format!("RDAMVM{video_id}")})).await?;
        let mut tracks = ytmusic::parse_watch_queue(&v);
        tracks.retain(|t| t.video_id != video_id);
        Ok(tracks)
    }

    async fn watch(&self, mut body: Value) -> Result<Value, ApiError> {
        body["isAudioOnly"] = true.into();
        body["enablePersistentPlaylistPanel"] = true.into();
        self.call("next", body).await
    }

    /// Accepts a playlist link or a bare id.
    pub async fn playlist(&self, link_or_id: &str) -> Result<Playlist, ApiError> {
        let id = parse_playlist_id(link_or_id).map_err(|_| ApiError::InvalidPlaylist)?;

        // Mixes have no page of their own, only a watch queue (editorial RDCLAK lists do).
        if id.starts_with("RD") && !id.starts_with("RDCLAK") {
            let v = self.watch(json!({"playlistId": id})).await?;
            let tracks = ytmusic::parse_watch_queue(&v);
            let thumbnail = tracks.first().ok_or(ApiError::NotFound)?.thumbnail.clone();
            let title = ytmusic::parse_watch_title(&v).unwrap_or_else(|| format!("Mix · {}", tracks[0].title));
            return Ok(Playlist { id, title, thumbnail, tracks });
        }

        let mut page = self.call("browse", json!({"browseId": format!("VL{id}")})).await?;
        let mut playlist = ytmusic::parse_playlist(&id, &page).ok_or(ApiError::NotFound)?;
        while playlist.tracks.len() < MAX_PLAYLIST_TRACKS {
            let Some(token) = ytmusic::parse_continuation(&page) else { break };
            page = self.call("browse", json!({"continuation": token})).await?;
            let more = ytmusic::parse_playlist_page(&page);
            if more.is_empty() {
                break;
            }
            playlist.tracks.extend(more);
        }
        Ok(playlist)
    }
}
