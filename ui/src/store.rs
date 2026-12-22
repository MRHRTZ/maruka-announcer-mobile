//! Everything the app remembers. It all lives on the device: small records in
//! localStorage, audio files in IndexedDB.

use maruka_core::Step;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    Id,
    En,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Appearance {
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    Ocean,
    Emerald,
    Sunset,
    Violet,
    /// The color picked in Settings (`Settings::custom_color`).
    Custom,
}

impl Accent {
    pub const ALL: [Accent; 4] = [Accent::Ocean, Accent::Emerald, Accent::Sunset, Accent::Violet];

    pub fn name(self) -> &'static str {
        match self {
            Accent::Ocean => "ocean",
            Accent::Emerald => "emerald",
            Accent::Sunset => "sunset",
            Accent::Violet => "violet",
            Accent::Custom => "custom",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub station: String,
    pub lang: Lang,
    pub appearance: Appearance,
    pub accent: Accent,
    pub safe_mode: bool,
    /// Similar songs added when the queue runs low; 0 turns it off.
    pub recommendations: usize,
    pub fade_in: f64,
    pub fade_out: f64,
    pub volume: f64,
    /// Show the song's video in the player. Off: audio only, which is what the phone plays in
    /// the background.
    pub video: bool,
    /// Show the lyrics in the player instead of the cover.
    pub lyrics: bool,
    /// `#rrggbb`, used when the accent is `Custom`.
    pub custom_color: String,
}

impl Default for Settings {
    fn default() -> Self {
        let indonesian = web_sys::window()
            .and_then(|w| w.navigator().language())
            .is_some_and(|l| l.starts_with("id") || l.starts_with("in"));
        Self {
            station: "Maruka Central Station".into(),
            lang: if indonesian { Lang::Id } else { Lang::En },
            appearance: Appearance::Auto,
            accent: Accent::Ocean,
            safe_mode: true,
            recommendations: 5,
            fade_in: 2.0,
            fade_out: 2.0,
            volume: 100.0,
            video: false,
            lyrics: false,
            custom_color: "#e0457b".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioFile {
    /// Shipped with the app; the value is its path.
    Bundled(String),
    /// Added by the user; the value is its IndexedDB key.
    Stored(String),
}

/// One recorded version of an announcement step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recording {
    pub id: u64,
    pub step: Step,
    pub name: String,
    pub file: AudioFile,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recordings {
    pub items: Vec<Recording>,
    /// Active recording id per step.
    pub active: [u64; 3],
}

impl Default for Recordings {
    fn default() -> Self {
        let bundled = |id, step, name: &str, file: &str| Recording {
            id,
            step,
            name: name.into(),
            file: AudioFile::Bundled(format!("/audio/{file}.mp3")),
        };
        Self {
            items: vec![
                bundled(1, Step::Start, "Start Announce v1", "start"),
                bundled(2, Step::End, "End Announce v1", "end"),
                bundled(3, Step::Departure, "Departure v1", "departure"),
            ],
            active: [1, 2, 3],
        }
    }
}

impl Recordings {
    pub fn active(&self, step: Step) -> Option<&Recording> {
        self.items.iter().find(|r| r.id == self.active[step.index()])
    }

    pub fn add(&mut self, r: Recording) {
        self.active[r.step.index()] = r.id;
        self.items.push(r);
    }

    /// Removing the active version falls back to the most recent other one.
    pub fn remove(&mut self, id: u64) {
        let Some(at) = self.items.iter().position(|r| r.id == id) else { return };
        let step = self.items.remove(at).step;
        if self.active[step.index()] == id {
            self.active[step.index()] = self.items.iter().rev().find(|r| r.step == step).map_or(0, |r| r.id);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Category {
    Information,
    Warning,
    Announcement,
    Custom,
}

impl Category {
    pub const ALL: [Category; 4] = [Category::Information, Category::Warning, Category::Announcement, Category::Custom];
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    pub id: u64,
    pub name: String,
    pub category: Category,
    pub file: AudioFile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Announced(Step),
    Sound,
    Emergency,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Unix time in milliseconds.
    pub at: f64,
    pub event: Event,
    pub name: String,
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub fn load<T: DeserializeOwned + Default>(key: &str) -> T {
    storage()
        .and_then(|s| s.get_item(&format!("maruka.{key}")).ok()?)
        .and_then(|json| serde_json::from_str(&json).ok())
        .unwrap_or_default()
}

/// Returns false when the browser refused, e.g. because storage is full.
pub fn save<T: Serialize>(key: &str, value: &T) -> bool {
    let Ok(json) = serde_json::to_string(value) else { return false };
    storage().is_some_and(|s| s.set_item(&format!("maruka.{key}"), &json).is_ok())
}
