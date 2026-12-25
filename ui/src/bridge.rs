//! Typed bindings to `bridge.js`.

use maruka_core::ApiError;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(module = "/bridge.js")]
extern "C" {
    #[wasm_bindgen(catch, js_name = backend)]
    async fn backend_raw(cmd: &str, arg: &str, value: &str) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = ytInit)]
    pub fn yt_init(on_state: &Closure<dyn FnMut(i32)>, on_error: &Closure<dyn FnMut(i32)>);
    #[wasm_bindgen(js_name = setVideo)]
    pub fn set_video(on: bool);
    #[wasm_bindgen(js_name = hasNative)]
    pub fn has_native() -> bool;
    #[wasm_bindgen(catch, js_name = lyricsFetch)]
    async fn lyrics_raw(artist: &str, title: &str, duration: f64) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_name = lyricsScroll)]
    pub fn lyrics_scroll();
    #[wasm_bindgen(js_name = ytLoad)]
    pub fn yt_load(id: &str, start: f64, play: bool);
    #[wasm_bindgen(js_name = ytPrepare)]
    pub fn yt_prepare(id: &str);
    #[wasm_bindgen(js_name = ytPlay)]
    pub fn yt_play();
    #[wasm_bindgen(js_name = ytPause)]
    pub fn yt_pause();
    #[wasm_bindgen(js_name = ytStop)]
    pub fn yt_stop();
    #[wasm_bindgen(js_name = ytSeek)]
    pub fn yt_seek(t: f64);
    #[wasm_bindgen(js_name = ytVolume)]
    pub fn yt_volume(v: f64);
    #[wasm_bindgen(js_name = ytTime)]
    pub fn yt_time() -> f64;
    #[wasm_bindgen(js_name = ytDuration)]
    pub fn yt_duration() -> f64;

    #[wasm_bindgen(js_name = clipInit)]
    pub fn clip_init(on_end: &Closure<dyn FnMut()>, on_error: &Closure<dyn FnMut()>);
    #[wasm_bindgen(js_name = clipPlay)]
    pub fn clip_play(url: &str, volume: f64);
    #[wasm_bindgen(js_name = clipResume)]
    pub fn clip_resume();
    #[wasm_bindgen(js_name = clipPause)]
    pub fn clip_pause();
    #[wasm_bindgen(js_name = clipStop)]
    pub fn clip_stop();
    #[wasm_bindgen(js_name = clipVolume)]
    pub fn clip_volume(v: f64);
    #[wasm_bindgen(js_name = clipTime)]
    pub fn clip_time() -> f64;
    #[wasm_bindgen(js_name = clipDuration)]
    pub fn clip_duration() -> f64;

    #[wasm_bindgen(catch, js_name = filePut)]
    pub async fn file_put(key: &str, blob: &web_sys::Blob) -> Result<(), JsValue>;
    #[wasm_bindgen(catch, js_name = fileUrl)]
    async fn file_url_raw(key: &str) -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch, js_name = fileGc)]
    pub async fn file_gc(keep: &str) -> Result<(), JsValue>;
    #[wasm_bindgen(js_name = objectUrl)]
    pub fn object_url(blob: &web_sys::Blob) -> String;

    #[wasm_bindgen(catch, js_name = recStart)]
    pub async fn rec_start() -> Result<(), JsValue>;
    #[wasm_bindgen(catch, js_name = recStop)]
    async fn rec_stop_raw() -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_name = mediaInit)]
    pub fn media_init(on_action: &Closure<dyn FnMut(String)>);
    #[wasm_bindgen(js_name = mediaUpdate)]
    pub fn media_update(title: &str, artist: &str, art: &str, playing: bool);
}

pub async fn backend<T: DeserializeOwned>(cmd: &str, arg: &str, value: &str) -> Result<T, ApiError> {
    match backend_raw(cmd, arg, value).await {
        Ok(v) => serde_json::from_str(&v.as_string().unwrap_or_default()).map_err(|_| ApiError::Unavailable),
        Err(e) => Err(serde_json::from_str(&e.as_string().unwrap_or_default()).unwrap_or(ApiError::Unavailable)),
    }
}

/// The words of a song. `synced` lines carry the second they start at.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct Lyrics {
    pub synced: bool,
    pub lines: Vec<(Option<f64>, String)>,
}

/// `Ok(None)`: no lyrics exist for the song. `Err`: the service can't be reached.
pub async fn lyrics(artist: &str, title: &str, duration: f64) -> Result<Option<Lyrics>, ()> {
    let text = lyrics_raw(artist, title, duration).await.map_err(|_| ())?.as_string().unwrap_or_default();
    Ok(serde_json::from_str(&text).ok())
}

pub async fn file_url(key: &str) -> Option<String> {
    file_url_raw(key).await.ok()?.as_string()
}

pub async fn rec_stop() -> Option<web_sys::Blob> {
    rec_stop_raw().await.ok()?.dyn_into().ok()
}
