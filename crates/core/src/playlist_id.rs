//! Turns whatever a user pastes (link or bare id) into a playlist id.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaylistIdError {
    Empty,
    /// A link to a single video, with no playlist attached.
    VideoOnly,
    /// "Liked videos" / "Watch later" can only be read by their signed-in owner.
    Personal,
    Unrecognised,
}

/// Prefixes YouTube uses for playlist ids. `RD*` covers mixes and YT Music editorial lists.
const PREFIXES: [&str; 8] = ["PL", "OLAK5uy_", "RD", "UU", "FL", "LL", "WL", "LM"];

pub fn parse_playlist_id(input: &str) -> Result<String, PlaylistIdError> {
    let input = input.trim();
    if input.is_empty() {
        return Err(PlaylistIdError::Empty);
    }

    let candidate = if let Some(id) = query_param(input, "list") {
        id
    } else if let Some((_, rest)) = input.split_once("/browse/") {
        rest
    } else if input.contains(['/', '.', '?']) {
        let is_video = ["watch?", "youtu.be/", "/shorts/", "/live/"].iter().any(|p| input.contains(p));
        return Err(if is_video { PlaylistIdError::VideoOnly } else { PlaylistIdError::Unrecognised });
    } else {
        input
    };

    let id: &str = candidate.split(['?', '&', '#', '/']).next().unwrap_or("");
    // Browse ids are the playlist id with a "VL" prefix.
    let id = id.strip_prefix("VL").unwrap_or(id);

    if matches!(id, "LL" | "WL" | "LM") {
        return Err(PlaylistIdError::Personal);
    }
    let well_formed = id.len() >= 12
        && id.len() <= 128
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        && PREFIXES.iter().any(|p| id.starts_with(p));
    if well_formed {
        Ok(id.to_owned())
    } else {
        Err(PlaylistIdError::Unrecognised)
    }
}

/// Whether the input is meant as a link, as opposed to words to search for.
pub fn looks_like_link(input: &str) -> bool {
    ["://", "youtube.com", "youtu.be", "www."].iter().any(|p| input.contains(p))
}

fn query_param<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    url.split(['?', '&', '#'])
        .skip(1)
        .find_map(|pair| pair.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v))
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "PLFgquLnL59alCl_2TQvOiD5Vgm1hCaGSI";

    #[test]
    fn accepts_every_common_form() {
        for input in [
            ID.to_string(),
            format!("  {ID}\n"),
            format!("VL{ID}"),
            format!("https://music.youtube.com/playlist?list={ID}"),
            format!("https://www.youtube.com/playlist?list={ID}&si=AbC_123"),
            format!("https://www.youtube.com/watch?v=dQw4w9WgXcQ&list={ID}&index=3"),
            format!("https://youtu.be/dQw4w9WgXcQ?si=x&list={ID}"),
            format!("youtube.com/playlist?list={ID}#top"),
            format!("https://music.youtube.com/browse/VL{ID}?x=1"),
        ] {
            assert_eq!(parse_playlist_id(&input).as_deref(), Ok(ID), "{input}");
        }
    }

    #[test]
    fn accepts_albums_and_mixes() {
        assert!(parse_playlist_id("OLAK5uy_kxZcWmDzVqP2tQm3m3q1q1q1q1q1q1q1q").is_ok());
        assert!(parse_playlist_id("RDAMVMdQw4w9WgXcQ").is_ok());
    }

    #[test]
    fn tells_links_from_words() {
        for link in ["https://example.com/", "youtu.be/dQw4w9WgXcQ", "music.youtube.com/x"] {
            assert!(looks_like_link(link), "{link}");
        }
        for words in ["lagu santai", "AC/DC", "80s hits?"] {
            assert!(!looks_like_link(words), "{words}");
        }
    }

    #[test]
    fn explains_what_is_wrong() {
        use PlaylistIdError::*;
        assert_eq!(parse_playlist_id("   "), Err(Empty));
        assert_eq!(parse_playlist_id("https://www.youtube.com/watch?v=dQw4w9WgXcQ"), Err(VideoOnly));
        assert_eq!(parse_playlist_id("https://youtu.be/dQw4w9WgXcQ"), Err(VideoOnly));
        assert_eq!(parse_playlist_id("https://www.youtube.com/playlist?list=WL"), Err(Personal));
        assert_eq!(parse_playlist_id("https://example.com/"), Err(Unrecognised));
        assert_eq!(parse_playlist_id("hello world"), Err(Unrecognised));
        assert_eq!(parse_playlist_id("PL<script>alert(1)"), Err(Unrecognised));
    }
}
