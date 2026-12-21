//! Native shell for Android (and desktop): hosts the UI and talks to YouTube Music
//! directly, so the app needs no server.

use maruka_core::{ApiError, Playlist, PlaylistInfo, Track};
use maruka_youtube::YouTube;
use tauri::State;

#[tauri::command]
async fn search(yt: State<'_, YouTube>, query: String) -> Result<Vec<Track>, ApiError> {
    yt.search(&query).await
}

#[tauri::command]
async fn find_playlists(yt: State<'_, YouTube>, query: String) -> Result<Vec<PlaylistInfo>, ApiError> {
    yt.find_playlists(&query).await
}

#[tauri::command]
async fn suggest(yt: State<'_, YouTube>, input: String) -> Result<Vec<String>, ApiError> {
    yt.suggest(&input).await
}

#[tauri::command]
async fn playlist(yt: State<'_, YouTube>, link: String) -> Result<Playlist, ApiError> {
    yt.playlist(&link).await
}

#[tauri::command]
async fn radio(yt: State<'_, YouTube>, video: String) -> Result<Vec<Track>, ApiError> {
    yt.radio(&video).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(YouTube::new())
        .invoke_handler(tauri::generate_handler![search, find_playlists, suggest, playlist, radio])
        .run(tauri::generate_context!())
        .expect("failed to start Maruka Announcer");
}
