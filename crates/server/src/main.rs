//! Serves the web build and the stateless YouTube Music endpoints it needs.
//! There are no accounts and no database: each phone keeps its own data.
//!
//! `MARUKA_ADDR` (default 127.0.0.1:8080) and `MARUKA_DIST` (default ui/dist) configure it.

use axum::{
    extract::{Query, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use maruka_core::{ApiError, Playlist, PlaylistInfo, Track};
use maruka_youtube::YouTube;
use serde::Deserialize;
use std::sync::Arc;
use tower_http::{compression::CompressionLayer, services::ServeDir, set_header::SetResponseHeaderLayer};

type Yt = State<Arc<YouTube>>;

struct Failure(ApiError);

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let status = match self.0 {
            ApiError::InvalidPlaylist => StatusCode::BAD_REQUEST,
            ApiError::NotFound => StatusCode::NOT_FOUND,
            ApiError::Unavailable => StatusCode::BAD_GATEWAY,
        };
        (status, Json(self.0)).into_response()
    }
}

#[derive(Deserialize)]
struct SearchQuery {
    query: String,
}
#[derive(Deserialize)]
struct PlaylistQuery {
    link: String,
}
#[derive(Deserialize)]
struct RadioQuery {
    video: String,
}

async fn search(State(yt): Yt, Query(q): Query<SearchQuery>) -> Result<Json<Vec<Track>>, Failure> {
    yt.search(&q.query).await.map(Json).map_err(Failure)
}

async fn find_playlists(State(yt): Yt, Query(q): Query<SearchQuery>) -> Result<Json<Vec<PlaylistInfo>>, Failure> {
    yt.find_playlists(&q.query).await.map(Json).map_err(Failure)
}

#[derive(Deserialize)]
struct SuggestQuery {
    input: String,
}

async fn suggest(State(yt): Yt, Query(q): Query<SuggestQuery>) -> Result<Json<Vec<String>>, Failure> {
    yt.suggest(&q.input).await.map(Json).map_err(Failure)
}

async fn playlist(State(yt): Yt, Query(q): Query<PlaylistQuery>) -> Result<Json<Playlist>, Failure> {
    yt.playlist(&q.link).await.map(Json).map_err(Failure)
}

async fn radio(State(yt): Yt, Query(q): Query<RadioQuery>) -> Result<Json<Vec<Track>>, Failure> {
    yt.radio(&q.video).await.map(Json).map_err(Failure)
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let addr = std::env::var("MARUKA_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let dist = std::env::var("MARUKA_DIST").unwrap_or_else(|_| "ui/dist".into());

    let app = Router::new()
        .route("/api/search", get(search))
        .route("/api/suggest", get(suggest))
        .route("/api/find_playlists", get(find_playlists))
        .route("/api/playlist", get(playlist))
        .route("/api/radio", get(radio))
        .with_state(Arc::new(YouTube::new()))
        .fallback_service(ServeDir::new(dist))
        // Revalidate, so phones pick up a new deployment on the next visit.
        .layer(SetResponseHeaderLayer::if_not_present(header::CACHE_CONTROL, HeaderValue::from_static("no-cache")))
        // YouTube refuses to embed (error 153) when no referrer is sent.
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(CompressionLayer::new());

    let listener = tokio::net::TcpListener::bind(&addr).await?;
    log::info!("Maruka Announcer on http://{}", addr.replace("127.0.0.1", "localhost"));
    axum::serve(listener, app).with_graceful_shutdown(async { drop(tokio::signal::ctrl_c().await) }).await
}
