//! Domain logic shared by every target (WASM UI, Android shell, web server).
//! Nothing in here performs I/O, so all of it is unit-testable on the host.

pub mod model;
pub mod playlist_id;
pub mod queue;
pub mod ytmusic;

pub use model::*;
pub use playlist_id::{looks_like_link, parse_playlist_id, PlaylistIdError};
pub use queue::{Queue, QueueItem, Source};
