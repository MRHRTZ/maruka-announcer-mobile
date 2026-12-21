//! Parsers for YouTube Music's internal JSON ("InnerTube"). The layout around the
//! interesting nodes shifts often, so we look renderers up by name at any depth
//! instead of hard-coding full paths.

use crate::{Playlist, PlaylistInfo, Track};
use serde_json::Value;

/// Collects every value stored under `key`, in document order.
fn find_all<'a>(v: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match v {
        Value::Object(map) => {
            for (k, child) in map {
                if k == key {
                    out.push(child);
                } else {
                    find_all(child, key, out);
                }
            }
        }
        Value::Array(list) => list.iter().for_each(|c| find_all(c, key, out)),
        _ => {}
    }
}

fn all<'a>(v: &'a Value, key: &str) -> Vec<&'a Value> {
    let mut out = Vec::new();
    find_all(v, key, &mut out);
    out
}

fn first<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    all(v, key).into_iter().next()
}

/// `{"runs":[{"text":..},..]}` → joined text.
fn text(v: &Value) -> String {
    v["runs"].as_array().into_iter().flatten().filter_map(|r| r["text"].as_str()).collect()
}

/// The part of a byline before the first bullet: "Artist & Artist • Album • 3:20".
fn artist(v: &Value) -> String {
    text(v).split('•').next().unwrap_or("").trim().to_owned()
}

pub fn parse_duration(s: &str) -> Option<u32> {
    let parts: Vec<&str> = s.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    parts.iter().try_fold(0u32, |acc, p| Some(acc * 60 + p.parse::<u32>().ok()?))
}

fn thumbnail(renderer: &Value, video_id: &str) -> String {
    let square = first(renderer, "thumbnails")
        .and_then(|t| t.as_array()?.last()?["url"].as_str())
        .filter(|u| u.contains("googleusercontent.com"));
    match square {
        Some(url) => url.to_owned(),
        None => format!("https://i.ytimg.com/vi/{video_id}/mqdefault.jpg"),
    }
}

/// A row in search results or on a playlist page.
fn list_item(r: &Value) -> Option<Track> {
    let video_id = r["playlistItemData"]["videoId"].as_str()?.to_owned();
    let column = |i: usize| &r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"];
    let fixed = text(&r["fixedColumns"][0]["musicResponsiveListItemFixedColumnRenderer"]["text"]);
    let duration =
        parse_duration(&fixed).or_else(|| text(column(1)).split('•').rev().find_map(parse_duration)).unwrap_or(0);
    Some(Track {
        title: text(column(0)),
        artist: artist(column(1)),
        thumbnail: thumbnail(&r["thumbnail"], &video_id),
        duration,
        video_id,
    })
}

fn list_items(v: &Value) -> Vec<Track> {
    all(v, "musicResponsiveListItemRenderer").into_iter().filter_map(list_item).collect()
}

pub fn parse_search(v: &Value) -> Vec<Track> {
    list_items(v)
}

/// Playlists in search results.
pub fn parse_playlist_search(v: &Value) -> Vec<PlaylistInfo> {
    all(v, "musicResponsiveListItemRenderer")
        .into_iter()
        .filter_map(|r| {
            let id = r["navigationEndpoint"]["browseEndpoint"]["browseId"].as_str()?.strip_prefix("VL")?.to_owned();
            let column = |i: usize| &r["flexColumns"][i]["musicResponsiveListItemFlexColumnRenderer"]["text"];
            let thumbnail = first(&r["thumbnail"], "thumbnails").and_then(|t| t.as_array()?.last()?["url"].as_str());
            Some(PlaylistInfo {
                id,
                title: text(column(0)),
                author: artist(column(1)),
                thumbnail: thumbnail.unwrap_or_default().to_owned(),
            })
        })
        .collect()
}

/// Completions for a partly typed search. The response also carries artists and
/// songs, which are left out: only the text ones can be searched for.
pub fn parse_suggestions(v: &Value) -> Vec<String> {
    all(v, "searchSuggestionRenderer").into_iter().map(|r| text(&r["suggestion"])).filter(|s| !s.is_empty()).collect()
}

/// Tracks of a radio / mix, from the `next` endpoint.
pub fn parse_watch_queue(v: &Value) -> Vec<Track> {
    all(v, "playlistPanelVideoRenderer")
        .into_iter()
        .filter_map(|r| {
            let video_id = r["videoId"].as_str()?.to_owned();
            Some(Track {
                title: text(&r["title"]),
                artist: artist(&r["longBylineText"]),
                thumbnail: thumbnail(&r["thumbnail"], &video_id),
                duration: parse_duration(&text(&r["lengthText"])).unwrap_or(0),
                video_id,
            })
        })
        .collect()
}

pub fn parse_watch_title(v: &Value) -> Option<String> {
    first(v, "playlistPanelRenderer").and_then(|p| p["title"].as_str()).map(str::to_owned)
}

/// First page of a playlist. `None` when the page holds no playable tracks.
pub fn parse_playlist(id: &str, v: &Value) -> Option<Playlist> {
    // Restrict to the playlist's own shelf: the page may also carry suggestions.
    let shelf = first(v, "musicPlaylistShelfRenderer").or_else(|| first(v, "musicShelfRenderer"))?;
    let tracks = list_items(shelf);
    if tracks.is_empty() {
        return None;
    }
    let header = first(v, "musicResponsiveHeaderRenderer").or_else(|| first(v, "musicDetailHeaderRenderer"));
    let title = header.map(|h| text(&h["title"])).filter(|t| !t.is_empty()).unwrap_or_else(|| id.to_owned());
    let thumbnail = header
        .and_then(|h| first(h, "thumbnails")?.as_array()?.first()?["url"].as_str())
        .map_or_else(|| tracks[0].thumbnail.clone(), str::to_owned);
    Some(Playlist { id: id.to_owned(), title, thumbnail, tracks })
}

/// A follow-up page of playlist rows.
pub fn parse_playlist_page(v: &Value) -> Vec<Track> {
    v.get("onResponseReceivedActions").map(list_items).unwrap_or_default()
}

/// Token for the next page of playlist rows, if there is one.
pub fn parse_continuation(v: &Value) -> Option<String> {
    let scope = first(v, "musicPlaylistShelfRenderer").or_else(|| v.get("onResponseReceivedActions"))?;
    first(scope, "continuationItemRenderer")
        .and_then(|c| first(c, "continuationCommand")?["token"].as_str())
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(id: &str, title: &str, byline: &str, fixed: Option<&str>) -> Value {
        let col = |t: &str| json!({"musicResponsiveListItemFlexColumnRenderer": {"text": {"runs": [{"text": t}]}}});
        let mut r = json!({"flexColumns": [col(title), col(byline)], "playlistItemData": {"videoId": id}});
        if let Some(f) = fixed {
            r["fixedColumns"] =
                json!([{"musicResponsiveListItemFixedColumnRenderer": {"text": {"runs": [{"text": f}]}}}]);
        }
        json!({ "musicResponsiveListItemRenderer": r })
    }

    #[test]
    fn durations() {
        assert_eq!(parse_duration("4:02"), Some(242));
        assert_eq!(parse_duration("1:02:03"), Some(3723));
        assert_eq!(parse_duration("334M plays"), None);
        assert_eq!(parse_duration(""), None);
    }

    #[test]
    fn search_row() {
        let v = json!({"contents": [row("E7kHvjvU6JY", "Hati-Hati di Jalan", "Tulus • Manusia • 4:02", None)]});
        let t = &parse_search(&v)[0];
        assert_eq!((t.title.as_str(), t.artist.as_str(), t.duration), ("Hati-Hati di Jalan", "Tulus", 242));
        assert_eq!(t.thumbnail, "https://i.ytimg.com/vi/E7kHvjvU6JY/mqdefault.jpg");
    }

    #[test]
    fn playlist_search_row() {
        let mut found = row("", "Santai", "Aluna Music • 221M views", None);
        found["musicResponsiveListItemRenderer"]["navigationEndpoint"] =
            json!({"browseEndpoint": {"browseId": "VLPL123"}});
        // An artist in the same results.
        let mut other = found.clone();
        other["musicResponsiveListItemRenderer"]["navigationEndpoint"]["browseEndpoint"]["browseId"] = "UC1".into();
        let all = parse_playlist_search(&json!([found, other]));
        assert_eq!(all.len(), 1);
        assert_eq!(
            (all[0].id.as_str(), all[0].title.as_str(), all[0].author.as_str()),
            ("PL123", "Santai", "Aluna Music")
        );
    }

    #[test]
    fn suggestions_join_highlighted_parts() {
        let v = json!({"contents": [
            {"searchSuggestionRenderer": {"suggestion": {"runs": [{"text": "sheila on", "bold": true}, {"text": " 7"}]}}},
            row("aaa", "Dan...", "Sheila On 7", None),
        ]});
        assert_eq!(parse_suggestions(&v), ["sheila on 7"]);
        assert!(parse_suggestions(&json!({})).is_empty());
    }

    #[test]
    fn playlist_ignores_unplayable_rows_and_suggestions() {
        let mut dead = row("x", "Deleted video", "", None);
        dead["musicResponsiveListItemRenderer"]["playlistItemData"] = json!({});
        let next = json!({"continuationItemRenderer": {"continuationEndpoint":
            {"continuationCommand": {"token": "TOK"}}}});
        let v = json!({
            "header": {"musicResponsiveHeaderRenderer": {"title": {"runs": [{"text": "Peron 1"}]}}},
            "a": {"musicPlaylistShelfRenderer": {"contents": [row("aaa", "A", "X & Y", Some("3:55")), dead, next]}},
            "b": {"musicShelfRenderer": {"contents": [row("bbb", "Suggested", "Z", None)]}}
        });
        let p = parse_playlist("PL1", &v).unwrap();
        assert_eq!((p.title.as_str(), p.tracks.len()), ("Peron 1", 1));
        assert_eq!((p.tracks[0].artist.as_str(), p.tracks[0].duration), ("X & Y", 235));
        assert_eq!(parse_continuation(&v).as_deref(), Some("TOK"));
        assert!(parse_playlist("PL1", &json!({"error": {}})).is_none());
    }
}
