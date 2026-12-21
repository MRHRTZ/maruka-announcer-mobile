//! Talks to the real YouTube Music. Run with `cargo test -p maruka-youtube -- --ignored`.

use maruka_core::ApiError;
use maruka_youtube::YouTube;

#[tokio::test]
#[ignore = "needs network"]
async fn search_and_radio() {
    let yt = YouTube::new();
    let songs = yt.search("tulus hati-hati di jalan").await.unwrap();
    assert!(songs.len() > 5);
    assert!(songs.iter().all(|t| t.duration > 0 && !t.title.is_empty() && !t.artist.is_empty()));

    let radio = yt.radio(&songs[0].video_id).await.unwrap();
    assert!(radio.len() > 10);
    assert!(radio.iter().all(|t| t.video_id != songs[0].video_id));
}

#[tokio::test]
#[ignore = "needs network"]
async fn suggestions() {
    let found = YouTube::new().suggest("sheila on").await.unwrap();
    assert!(found.iter().any(|s| s == "sheila on 7"), "{found:?}");
}

#[tokio::test]
#[ignore = "needs network"]
async fn playlists_found_by_text_can_be_opened() {
    let yt = YouTube::new();
    let found = yt.find_playlists("lagu indonesia santai").await.unwrap();
    assert!(found.len() > 5);
    assert!(found.iter().all(|p| !p.title.is_empty() && !p.author.is_empty() && !p.thumbnail.is_empty()));
    assert!(!yt.playlist(&found[0].id).await.unwrap().tracks.is_empty());
}

#[tokio::test]
#[ignore = "needs network"]
async fn long_playlist_is_read_past_the_first_page() {
    let p = YouTube::new()
        .playlist("https://www.youtube.com/playlist?list=PLFgquLnL59alCl_2TQvOiD5Vgm1hCaGSI")
        .await
        .unwrap();
    println!("{} — {} tracks, art {}", p.title, p.tracks.len(), p.thumbnail);
    assert!(p.tracks.len() > 100);
    let mut ids: Vec<_> = p.tracks.iter().map(|t| &t.video_id).collect();
    ids.sort();
    ids.dedup();
    assert!(ids.len() > 100);
}

#[tokio::test]
#[ignore = "needs network"]
async fn mix_playlist() {
    let p = YouTube::new().playlist("RDAMVMdQw4w9WgXcQ").await.unwrap();
    println!("{} — {}", p.title, p.tracks.len());
    assert!(p.tracks.len() > 10);
}

#[tokio::test]
#[ignore = "needs network"]
async fn missing_playlist_is_reported() {
    let r = YouTube::new().playlist("PLthisplaylistdoesnotexist0000000").await;
    assert_eq!(r.unwrap_err(), ApiError::NotFound);
}
