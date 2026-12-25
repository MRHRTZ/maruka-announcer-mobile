//! Application state and every action on it. Views only read signals and call
//! methods on [`App`].

use crate::{bridge, store::*};
use gloo_timers::future::TimeoutFuture;
use leptos::{prelude::*, task::spawn_local};
use maruka_core::{ApiError, Playlist, Queue, Source, Step, Track};
use std::{collections::HashSet, sync::Arc};
use wasm_bindgen::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Broadcast,
    Music,
    Playlists,
    Settings,
}

#[derive(Clone, PartialEq)]
pub enum Sheet {
    /// Results for this search.
    Search(String),
    /// Playlists on YouTube matching this search.
    FindPlaylists(String),
    Player,
    AddSound,
    Recordings(Step),
    Playlist(String),
    History,
}

/// Smaller panels that open on top of a [`Sheet`] or directly on a tab.
#[derive(Clone, PartialEq)]
pub enum Over {
    /// What can be done with a song; `playlist` is the user's own one it was opened from.
    Song {
        track: Track,
        playlist: Option<String>,
    },
    AddToPlaylist(Track),
    /// A name for a new playlist, which starts with the song if there is one.
    NewPlaylist(Option<Track>),
    RenamePlaylist(String),
    /// Song search that puts what is picked into this playlist.
    AddSongs(String),
}

/// A few seconds of a song, outside the queue.
#[derive(Clone, PartialEq)]
pub struct Preview {
    pub track: Track,
    /// The music it interrupted should come back afterwards.
    resume: bool,
}

/// What an audio clip on air is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ClipKind {
    Step(Step),
    Sound(u64),
}

#[derive(Clone, PartialEq)]
pub struct OnAir {
    pub kind: ClipKind,
    pub name: String,
}

type Undo = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
pub struct Toast {
    id: u32,
    pub text: String,
    pub error: bool,
    pub undo: Option<Undo>,
}

#[derive(Clone, Copy)]
pub struct App {
    pub settings: RwSignal<Settings>,
    pub recordings: RwSignal<Recordings>,
    pub sounds: RwSignal<Vec<Sound>>,
    pub playlists: RwSignal<Vec<Playlist>>,
    pub log: RwSignal<Vec<LogEntry>>,
    pub queue: RwSignal<Queue>,
    pub step: RwSignal<Step>,

    pub tab: RwSignal<Tab>,
    pub sheet: RwSignal<Option<Sheet>>,
    pub over: RwSignal<Option<Over>>,
    pub toast: RwSignal<Option<Toast>>,

    /// Clip currently on air; takes precedence over the song on deck.
    pub clip: RwSignal<Option<OnAir>>,
    pub preview: RwSignal<Option<Preview>>,
    pub playing: RwSignal<bool>,
    pub position: RwSignal<f64>,
    pub duration: RwSignal<f64>,
    pub looping: RwSignal<bool>,
    pub stop_after: RwSignal<bool>,
    pub finding_similar: RwSignal<bool>,

    /// Videos YouTube refused to play, skipped until the app restarts. Not kept for
    /// longer because a refusal can be temporary or depend on the site's address.
    unplayable: RwSignal<Vec<String>>,
    /// Video currently loaded in the YouTube player.
    loaded: StoredValue<Option<String>>,
    /// A song was told to play but hasn't started. Loading over a playing song makes YouTube
    /// report a pause for the old one, which must not be taken for somebody pressing pause.
    starting: StoredValue<bool>,
    /// Where the song on deck goes on when the player was needed for a preview.
    deck_at: StoredValue<f64>,
    /// Bumped by every transport action so that stale fades stop themselves.
    epoch: StoredValue<u32>,
    /// A sound effect interrupted the music, which should come back afterwards.
    resume_song: StoredValue<bool>,
    /// Consecutive playback failures, to avoid skipping through the queue forever.
    failures: StoredValue<u32>,
}

const MAX_LOG: usize = 200;
const MAX_FAILURES: u32 = 5;
pub const PREVIEW_SECS: u32 = 30;

pub fn now() -> f64 {
    js_sys::Date::now()
}

impl App {
    pub fn new() -> Self {
        Self {
            settings: RwSignal::new(load("settings")),
            recordings: RwSignal::new(load("recordings")),
            sounds: RwSignal::new(load("sounds")),
            playlists: RwSignal::new(load("playlists")),
            log: RwSignal::new(load("log")),
            queue: RwSignal::new(load("queue")),
            step: RwSignal::new(load("step")),
            tab: RwSignal::new(Tab::Broadcast),
            sheet: RwSignal::new(None),
            over: RwSignal::new(None),
            toast: RwSignal::new(None),
            clip: RwSignal::new(None),
            preview: RwSignal::new(None),
            playing: RwSignal::new(false),
            position: RwSignal::new(load("position")),
            duration: RwSignal::new(0.0),
            looping: RwSignal::new(false),
            stop_after: RwSignal::new(false),
            finding_similar: RwSignal::new(false),
            unplayable: RwSignal::new(Vec::new()),
            loaded: StoredValue::new(None),
            deck_at: StoredValue::new(0.0),
            starting: StoredValue::new(false),
            epoch: StoredValue::new(0),
            resume_song: StoredValue::new(false),
            failures: StoredValue::new(0),
        }
    }

    /// Wires up persistence, the players, and system events. Call once.
    pub fn start(self) {
        self.persist("settings", self.settings);
        self.persist("recordings", self.recordings);
        self.persist("sounds", self.sounds);
        self.persist("playlists", self.playlists);
        self.persist("log", self.log);
        self.persist("queue", self.queue);
        self.persist("step", self.step);

        let on_state = Closure::new(move |s| self.on_song_state(s));
        let on_error = Closure::new(move |code| self.on_song_error(code));
        bridge::yt_init(&on_state, &on_error);
        on_state.forget();
        on_error.forget();
        Effect::new(move |_| bridge::set_video(self.settings.with(|s| s.video)));
        bridge::yt_volume(self.settings.get_untracked().volume);

        let on_end = Closure::new(move || self.on_clip_end());
        let on_error = Closure::new(move || {
            self.error(self.t("Audio gagal diputar", "That audio couldn't be played"));
            self.on_clip_end();
        });
        bridge::clip_init(&on_end, &on_error);
        on_end.forget();
        on_error.forget();

        let on_action = Closure::new(move |a: String| match a.as_str() {
            "nexttrack" => self.next(),
            "previoustrack" => self.previous(),
            // Ignore a late press for what is already the case.
            "play" if self.playing.get_untracked() => {}
            "pause" if !self.playing.get_untracked() => {}
            _ => self.toggle(),
        });
        bridge::media_init(&on_action);
        on_action.forget();

        Effect::new(move |_| {
            let playing = self.playing.get();
            let song = self.preview.get().map(|p| p.track);
            let song = song.or_else(|| self.queue.with(|q| q.current().map(|i| i.track.clone())));
            let (title, artist, art) = match (self.clip.get(), song) {
                (Some(c), _) => (c.name, self.settings.with_untracked(|s| s.station.clone()), String::new()),
                (None, Some(t)) => (t.title, t.artist, t.thumbnail),
                (None, None) => return bridge::media_update("", "", "", false),
            };
            bridge::media_update(&title, &artist, &art, playing);
        });

        // Put the song from last time back on deck, paused where it was.
        if let Some(item) = self.queue.with_untracked(|q| q.current().cloned()) {
            self.load_song(&item.track, self.position.get_untracked(), false);
        }

        // The YouTube embed, used while the video is shown, does its own loading.
        let up_next = Memo::new(move |_| {
            let native = !self.show_video();
            self.queue.with(|q| q.upcoming().first().filter(|_| native).map(|i| i.track.video_id.clone()))
        });
        Effect::new(move |_| {
            if let Some(id) = up_next.get() {
                bridge::yt_prepare(&id);
            }
        });

        set_interval(move || self.tick(), std::time::Duration::from_millis(500));

        // Deleted recordings stay on disk until the next launch so that deletes can be undone.
        let keep: Vec<String> = self
            .recordings
            .with_untracked(|r| r.items.iter().map(|r| r.file.clone()).collect::<Vec<_>>())
            .into_iter()
            .chain(self.sounds.with_untracked(|s| s.iter().map(|s| s.file.clone()).collect::<Vec<_>>()))
            .filter_map(|f| match f {
                AudioFile::Stored(key) => Some(key),
                AudioFile::Bundled(_) => None,
            })
            .collect();
        spawn_local(async move {
            let _ = bridge::file_gc(&keep.join(",")).await;
        });
    }

    fn persist<T: serde::Serialize + Send + Sync + 'static>(self, key: &'static str, signal: RwSignal<T>) {
        Effect::new(move |previous: Option<()>| {
            let saved = signal.with(|v| previous.is_none() || save(key, v));
            if !saved {
                self.error(self.t(
                    "Penyimpanan penuh. Hapus playlist yang tidak dipakai.",
                    "Storage is full. Delete playlists you don't use.",
                ));
            }
        });
    }

    // ---------- Language and messages ----------

    /// Picks the active language. The whole UI is rebuilt when it changes, so this isn't reactive.
    pub fn t(self, id: &'static str, en: &'static str) -> &'static str {
        match self.settings.with_untracked(|s| s.lang) {
            Lang::Id => id,
            Lang::En => en,
        }
    }

    fn show(self, text: String, error: bool, undo: Option<Undo>) {
        let id = self.toast.with_untracked(|t| t.as_ref().map_or(0, |t| t.id)) + 1;
        let millis = if undo.is_some() || error { 6000 } else { 3000 };
        self.toast.set(Some(Toast { id, text, error, undo }));
        spawn_local(async move {
            TimeoutFuture::new(millis).await;
            if self.toast.with_untracked(|t| t.as_ref().is_some_and(|t| t.id == id)) {
                self.toast.set(None);
            }
        });
    }

    pub fn say(self, text: impl Into<String>) {
        self.show(text.into(), false, None);
    }

    pub fn error(self, text: impl Into<String>) {
        self.show(text.into(), true, None);
    }

    pub fn say_undo(self, text: impl Into<String>, undo: impl Fn() + Send + Sync + 'static) {
        self.show(text.into(), false, Some(Arc::new(undo)));
    }

    pub fn api_error(self, e: ApiError) -> &'static str {
        match e {
            ApiError::InvalidPlaylist => {
                self.t("Itu bukan link atau ID playlist YouTube.", "That isn't a YouTube playlist link or ID.")
            }
            ApiError::NotFound => self.t(
                "Playlist tidak ditemukan. Pastikan playlist bersifat Publik atau Tidak Publik, bukan Pribadi.",
                "Playlist not found. Make sure it's Public or Unlisted, not Private.",
            ),
            ApiError::Unavailable => self.t(
                "YouTube Music tidak bisa dihubungi. Periksa internet lalu coba lagi.",
                "Can't reach YouTube Music. Check your internet and try again.",
            ),
        }
    }

    pub fn step_name(self, step: Step) -> &'static str {
        match step {
            Step::Start => self.t("Mulai Announce", "Start announcement"),
            Step::End => self.t("Selesai Announce", "End announcement"),
            Step::Departure => self.t("Keberangkatan", "Departure"),
        }
    }

    pub fn safe(self) -> bool {
        self.settings.with(|s| s.safe_mode)
    }

    pub fn set_safe_mode(self, on: bool) {
        self.settings.update(|s| s.safe_mode = on);
        if on {
            self.step.set(Step::Start);
        }
    }

    fn record(self, event: Event, name: String) {
        self.log.update(|l| {
            l.insert(0, LogEntry { at: now(), event, name });
            l.truncate(MAX_LOG);
        });
    }

    // ---------- Transport ----------

    fn new_epoch(self) -> u32 {
        self.epoch.update_value(|e| *e += 1);
        self.epoch.get_value()
    }

    /// Ramps the song volume between two fractions of the user's level.
    /// Returns false when another action took over meanwhile.
    async fn fade(self, epoch: u32, from: f64, to: f64, secs: f64) -> bool {
        const STEP_MS: f64 = 50.0;
        let steps = (secs * 1000.0 / STEP_MS).round().max(1.0) as u32;
        for i in 1..=steps {
            let level = from + (to - from) * f64::from(i) / f64::from(steps);
            bridge::yt_volume((self.settings.with_untracked(|s| s.volume) * level).round());
            if secs > 0.0 {
                TimeoutFuture::new(STEP_MS as u32).await;
            }
            if self.epoch.get_value() != epoch {
                return false;
            }
        }
        true
    }

    /// Whether the song's video is shown. Without the Android app there is nothing else to play it.
    pub fn show_video(self) -> bool {
        self.settings.with(|s| s.video) || !bridge::has_native()
    }

    fn load_song(self, track: &Track, at: f64, play: bool) {
        self.loaded.set_value(Some(track.video_id.clone()));
        self.position.set(at);
        self.duration.set(track.duration.into());
        self.starting.set_value(play);
        bridge::yt_load(&track.video_id, at, play);
    }

    fn end_clip(self) {
        if self.clip.with_untracked(Option::is_some) {
            bridge::clip_stop();
            self.clip.set(None);
        }
        self.resume_song.set_value(false);
    }

    /// Plays the song on deck from its beginning.
    fn play_deck(self) {
        self.new_epoch();
        self.end_clip();
        self.preview.set(None);
        self.deck_at.set_value(0.0);
        let Some(item) = self.queue.with_untracked(|q| q.current().cloned()) else { return };
        bridge::yt_volume(self.settings.with_untracked(|s| s.volume));
        self.load_song(&item.track, 0.0, true);
        self.playing.set(true);
        self.top_up();
    }

    /// Continues the song on deck, fading in.
    fn resume_deck(self) {
        let Some(item) = self.queue.with_untracked(|q| q.current().cloned()) else { return };
        let epoch = self.new_epoch();
        bridge::yt_volume(0.0);
        if self.loaded.get_value().as_ref() == Some(&item.track.video_id) {
            bridge::yt_play();
        } else {
            self.load_song(&item.track, self.deck_at.get_value(), true);
        }
        self.deck_at.set_value(0.0);
        self.playing.set(true);
        self.top_up();
        spawn_local(async move {
            self.fade(epoch, 0.0, 1.0, self.settings.with_untracked(|s| s.fade_in)).await;
        });
    }

    pub fn toggle(self) {
        let playing = self.playing.get_untracked();
        if self.preview.with_untracked(Option::is_some) {
            self.end_preview(false);
        } else if self.clip.with_untracked(Option::is_some) {
            if playing {
                bridge::clip_pause()
            } else {
                bridge::clip_resume()
            }
            self.playing.set(!playing);
        } else if playing {
            let epoch = self.new_epoch();
            self.playing.set(false);
            spawn_local(async move {
                if self.fade(epoch, 1.0, 0.0, self.settings.with_untracked(|s| s.fade_out)).await {
                    bridge::yt_pause();
                }
            });
        } else if self.queue.with_untracked(|q| q.current().is_some()) {
            self.resume_deck();
        } else {
            self.next();
        }
    }

    /// Whether music may be started or replaced: in safe mode only while nothing is playing.
    pub fn may_interrupt(self) -> bool {
        !self.safe() || !self.playing.get()
    }

    pub fn start_preview(self, track: Track) {
        if self.clip.with_untracked(Option::is_some) {
            return self.say(self.t("Tunggu sampai siaran selesai", "Wait until the announcement is over"));
        }
        let audible = self.playing.get_untracked();
        let resume = match self.preview.get_untracked() {
            Some(p) => p.resume,
            None => {
                self.deck_at.set_value(self.position.get_untracked());
                audible
            }
        };
        let epoch = self.new_epoch();
        self.preview.set(Some(Preview { track: track.clone(), resume }));
        self.playing.set(true);
        spawn_local(async move {
            if audible && !self.fade(epoch, 1.0, 0.0, self.settings.with_untracked(|s| s.fade_out)).await {
                return;
            }
            bridge::yt_volume(self.settings.with_untracked(|s| s.volume));
            self.load_song(&track, 0.0, true);
            TimeoutFuture::new(PREVIEW_SECS * 1000).await;
            if self.epoch.get_value() == epoch {
                self.end_preview(true);
            }
        });
    }

    /// Goes back to the song on deck; `resume` lets it play on if the preview interrupted it.
    pub fn end_preview(self, resume: bool) {
        let Some(preview) = self.preview.get_untracked() else { return };
        self.leave_preview();
        let epoch = self.new_epoch();
        self.playing.set(false);
        spawn_local(async move {
            if !self.fade(epoch, 1.0, 0.0, self.settings.with_untracked(|s| s.fade_out)).await {
                return;
            }
            if resume && preview.resume {
                return self.resume_deck();
            }
            match self.queue.with_untracked(|q| q.current().cloned()) {
                Some(i) => self.load_song(&i.track, self.deck_at.get_value(), false),
                None => bridge::yt_stop(),
            }
        });
    }

    /// The player holds the previewed song, so the one on deck has to be loaded again.
    fn leave_preview(self) {
        self.preview.set(None);
        self.loaded.set_value(None);
        self.position.set(self.deck_at.get_value());
        self.duration.set(self.queue.with_untracked(|q| q.current().map_or(0, |i| i.track.duration)).into());
    }

    pub fn next(self) {
        let mut moved = false;
        self.queue.update(|q| moved = q.advance().is_some());
        if moved {
            self.play_deck();
        } else {
            self.say(self.t("Antrean sudah habis", "The queue is finished"));
            self.top_up();
        }
    }

    pub fn previous(self) {
        let mut moved = false;
        self.queue.update(|q| moved = q.back().is_some());
        if moved {
            self.play_deck();
        }
    }

    pub fn seek(self, to: f64) {
        self.position.set(to);
        bridge::yt_seek(to);
    }

    pub fn set_volume(self, v: f64) {
        self.settings.update(|s| s.volume = v);
        bridge::yt_volume(v);
        bridge::clip_volume(v);
    }

    fn tick(self) {
        let on_clip = self.clip.with_untracked(Option::is_some);
        let (pos, dur) = if on_clip {
            (bridge::clip_time(), bridge::clip_duration())
        } else if self.playing.get_untracked() {
            (bridge::yt_time(), bridge::yt_duration())
        } else {
            return;
        };
        self.position.set(pos);
        if dur > 0.0 {
            self.duration.set(dur);
        }
        if on_clip || self.preview.with_untracked(Option::is_some) {
            return;
        }
        save("position", &pos);
        // Some tracks arrive without a length; learn it from the player.
        let unknown = self.queue.with_untracked(|q| q.current().filter(|i| i.track.duration == 0).cloned());
        if let Some(i) = unknown.filter(|_| dur >= 1.0) {
            self.queue.update(|q| q.set_duration(&i.track.video_id, dur as u32));
        }
    }

    fn on_song_state(self, state: i32) {
        const ENDED: i32 = 0;
        const PLAYING: i32 = 1;
        const PAUSED: i32 = 2;
        let on_clip = self.clip.with_untracked(Option::is_some);
        if state == PLAYING {
            self.starting.set_value(false);
        }
        match state {
            PAUSED if self.starting.get_value() => {}
            // The song finished loading only after an announcement had started.
            PLAYING if on_clip => bridge::yt_pause(),
            PLAYING if self.playing.get_untracked() => self.failures.set_value(0),
            // Started by tapping the video itself.
            PLAYING if self.sheet.with_untracked(|s| *s == Some(Sheet::Player)) => {
                self.new_epoch();
                bridge::yt_volume(self.settings.with_untracked(|s| s.volume));
                self.playing.set(true);
            }
            PLAYING => bridge::yt_pause(),
            PAUSED | ENDED if self.preview.with_untracked(Option::is_some) => self.end_preview(state == ENDED),
            // Paused from outside: a headset, a phone call, or a tap on the video.
            PAUSED if !on_clip => self.playing.set(false),
            ENDED if !on_clip => self.on_song_end(),
            _ => {}
        }
    }

    fn on_song_end(self) {
        if self.stop_after.get_untracked() {
            self.stop_after.set(false);
            self.new_epoch();
            self.playing.set(false);
            self.queue.update(|q| {
                q.advance();
            });
            if let Some(i) = self.queue.with_untracked(|q| q.current().cloned()) {
                self.load_song(&i.track, 0.0, false);
            }
            self.top_up();
        } else if self.looping.get_untracked() {
            bridge::yt_seek(0.0);
            bridge::yt_play();
            self.playing.set(true);
        } else {
            self.playing.set(false);
            self.next();
        }
    }

    fn on_song_error(self, code: i32) {
        if let Some(p) = self.preview.get_untracked() {
            self.end_preview(true);
            return self.error(format!(
                "{}: {}",
                self.t("Tidak tersedia di YouTube", "Not available on YouTube"),
                p.track.title
            ));
        }
        let Some(item) = self.queue.with_untracked(|q| q.current().cloned()) else { return };
        let was_playing = self.playing.get_untracked();
        self.playing.set(false);
        self.failures.update_value(|f| *f += 1);
        // 100: removed or private, 101/150: owner disallows playback in other apps.
        if !matches!(code, 100 | 101 | 150) || self.failures.get_value() > MAX_FAILURES {
            return self.error(format!(
                "{} ({code})",
                self.t("YouTube gagal memutar lagu ini", "YouTube couldn't play this song")
            ));
        }
        let id = item.track.video_id;
        self.unplayable.update(|u| u.push(id.clone()));
        self.queue.update(|q| q.remove_video(&id));
        self.error(format!(
            "{}: {}",
            self.t("Dilewati, tidak tersedia di YouTube", "Skipped, not available on YouTube"),
            item.track.title
        ));
        if was_playing && self.queue.with_untracked(|q| !q.upcoming().is_empty()) {
            self.next();
        }
    }

    // ---------- Announcements and sound effects ----------

    pub fn announce(self, step: Step) {
        if self.safe_untracked() && self.step.get_untracked() != step {
            return;
        }
        let Some(rec) = self.recordings.with_untracked(|r| r.active(step).cloned()) else {
            self.error(self.t("Belum ada rekaman untuk langkah ini", "There's no recording for this step yet"));
            return self.sheet.set(Some(Sheet::Recordings(step)));
        };
        if self.safe_untracked() {
            self.step.set(step.next());
        }
        self.record(Event::Announced(step), rec.name);
        self.play_clip(ClipKind::Step(step), self.step_name(step).into(), rec.file);
    }

    fn safe_untracked(self) -> bool {
        self.settings.with_untracked(|s| s.safe_mode)
    }

    pub fn play_sound(self, sound: Sound) {
        self.record(Event::Sound, sound.name.clone());
        self.play_clip(ClipKind::Sound(sound.id), sound.name, sound.file);
    }

    fn play_clip(self, kind: ClipKind, name: String, file: AudioFile) {
        let epoch = self.new_epoch();
        let song_was_on = self.clip.with_untracked(Option::is_none) && self.playing.get_untracked();
        let preview = self.preview.get_untracked();
        if preview.is_some() {
            self.leave_preview();
        }
        // Only what the queue was playing counts as music to come back to.
        let deck_was_on = preview.map_or(song_was_on, |p| p.resume);
        // Music comes back by itself after a sound effect, but stays off after an
        // announcement because the operator may be about to speak.
        let resume = matches!(kind, ClipKind::Sound(_)) && (deck_was_on || self.resume_song.get_value());
        self.resume_song.set_value(resume);

        bridge::clip_stop();
        self.clip.set(Some(OnAir { kind, name }));
        self.playing.set(true);
        self.position.set(0.0);
        self.duration.set(0.0);

        spawn_local(async move {
            let url = match file {
                AudioFile::Bundled(path) => Some(path),
                AudioFile::Stored(key) => bridge::file_url(&key).await,
            };
            if song_was_on && !self.fade(epoch, 1.0, 0.0, self.settings.with_untracked(|s| s.fade_out)).await {
                return;
            }
            if self.epoch.get_value() != epoch {
                return;
            }
            bridge::yt_pause();
            let volume = self.settings.with_untracked(|s| s.volume);
            match url {
                Some(url) => bridge::clip_play(&url, volume),
                None => {
                    self.error(self.t("Berkas audio hilang", "The audio file is missing"));
                    self.on_clip_end();
                }
            }
        });
    }

    fn on_clip_end(self) {
        let resume = self.resume_song.get_value();
        self.end_clip();
        self.playing.set(false);
        let deck = self.queue.with_untracked(|q| q.current().map(|i| i.track.clone()));
        let on_deck = deck.as_ref().is_some_and(|t| self.loaded.get_value().as_ref() == Some(&t.video_id));
        self.position.set(if on_deck { bridge::yt_time() } else { self.deck_at.get_value() });
        self.duration.set(deck.map_or(0, |t| t.duration).into());
        if resume {
            self.resume_deck();
        }
    }

    pub fn emergency_stop(self) {
        self.new_epoch();
        bridge::yt_stop();
        self.end_clip();
        self.preview.set(None);
        self.deck_at.set_value(0.0);
        self.loaded.set_value(None);
        self.playing.set(false);
        self.stop_after.set(false);
        self.position.set(0.0);
        let (queue, step) = (self.queue.get_untracked(), self.step.get_untracked());
        self.queue.set(Queue::default());
        self.step.set(Step::Start);
        self.record(Event::Emergency, String::new());

        let text = self.t("Semua audio dihentikan", "All audio stopped");
        if queue.is_empty() {
            self.say(text);
        } else {
            self.say_undo(
                self.t("Semua audio dihentikan, antrean dikosongkan", "All audio stopped, queue cleared"),
                move || {
                    self.queue.set(queue.clone());
                    self.step.set(step);
                },
            );
        }
    }

    // ---------- Queue ----------

    /// Videos somebody chose that are still waiting to be played.
    pub fn queued(self) -> Memo<HashSet<String>> {
        Memo::new(move |_| {
            self.queue.with(|q| {
                let chosen = q.upcoming().iter().filter(|i| i.source != Source::Recommended);
                chosen.map(|i| i.track.video_id.clone()).collect()
            })
        })
    }

    /// Adds the song to the queue, or takes it out if it was waiting there.
    pub fn toggle_queued(self, track: Track) {
        let title = track.title.clone();
        let waiting = self.queue.with_untracked(|q| {
            q.upcoming().iter().any(|i| i.track.video_id == track.video_id && i.source != Source::Recommended)
        });
        if waiting && self.safe_untracked() {
            return self.say(self.t("Mode aman mengunci antrean", "Safe mode locks the queue"));
        }
        self.queue.update(|q| {
            if !q.unqueue(&track.video_id) {
                q.add([track], Source::Manual);
            }
        });
        let what = if waiting {
            self.t("Dihapus dari antrean", "Removed from queue")
        } else {
            self.top_up();
            self.t("Masuk antrean", "Added to queue")
        };
        self.say(format!("{what}: {title}"));
    }

    pub fn play_next(self, track: Track) {
        self.say(format!("{}: {}", self.t("Diputar berikutnya", "Playing next"), track.title));
        self.queue.update(|q| q.play_next(track));
        self.top_up();
    }

    pub fn play_now(self, track: Track) {
        self.queue.update(|q| {
            q.play_now(track);
        });
        self.play_deck();
    }

    pub fn jump_to(self, id: u64) {
        self.queue.update(|q| {
            q.jump_to(id);
        });
        self.play_deck();
    }

    pub fn enqueue_playlist(self, playlist: &Playlist) {
        let tracks = self.playable(&playlist.tracks);
        let mut added = 0;
        self.queue.update(|q| added = q.add(tracks, Source::Playlist));
        self.say(format!("{added} {}", self.t("lagu masuk antrean", "songs added to queue")));
    }

    /// Replaces what's waiting with the playlist and starts it.
    pub fn play_playlist(self, playlist: &Playlist, shuffle: bool) {
        let mut tracks = self.playable(&playlist.tracks);
        if shuffle {
            for i in (1..tracks.len()).rev() {
                tracks.swap(i, (js_sys::Math::random() * (i + 1) as f64) as usize);
            }
        }
        self.queue.update(|q| {
            q.clear_upcoming();
            q.add(tracks, Source::Playlist);
        });
        self.next();
    }

    fn playable(self, tracks: &[Track]) -> Vec<Track> {
        self.unplayable.with_untracked(|u| tracks.iter().filter(|t| !u.contains(&t.video_id)).cloned().collect())
    }

    pub fn clear_queue(self) {
        let before = self.queue.get_untracked();
        self.queue.update(Queue::clear_upcoming);
        self.say_undo(self.t("Antrean dikosongkan", "Queue cleared"), move || self.queue.set(before.clone()));
    }

    /// Adds similar songs once fewer than two are waiting.
    fn top_up(self) {
        if let Some(seed) = self.queue.with_untracked(|q| q.recommendation_seed().map(str::to_owned)) {
            if self.settings.with_untracked(|s| s.recommendations) > 0 {
                self.add_similar(seed, false);
            }
        }
    }

    pub fn more_like_this(self) {
        if let Some(seed) = self.queue.with_untracked(|q| q.last_video().map(str::to_owned)) {
            self.add_similar(seed, true);
        }
    }

    fn add_similar(self, seed: String, asked: bool) {
        if self.finding_similar.get_untracked() {
            return;
        }
        self.finding_similar.set(true);
        spawn_local(async move {
            let found = bridge::backend::<Vec<Track>>("radio", "video", &seed).await;
            self.finding_similar.set(false);
            // The queue was cleared or replaced while we were waiting.
            if self.queue.with_untracked(|q| q.last_video() != Some(seed.as_str())) {
                return;
            }
            let wanted = self.settings.with_untracked(|s| s.recommendations).max(1);
            let mut added = 0;
            match found {
                Ok(tracks) => self.queue.update(|q| {
                    for t in self.playable(&tracks) {
                        if added < wanted {
                            added += q.add([t], Source::Recommended);
                        }
                    }
                }),
                Err(e) if asked => return self.error(self.api_error(e)),
                Err(_) => return,
            }
            if asked {
                self.say(format!("{added} {}", self.t("lagu serupa ditambahkan", "similar songs added")));
            }
        });
    }

    // ---------- Playlists ----------

    /// Imports or refreshes a playlist and returns its id.
    pub async fn import_playlist(self, link: &str) -> Result<String, ApiError> {
        let fresh: Playlist = bridge::backend("playlist", "link", link).await?;
        let id = fresh.id.clone();
        self.playlists.update(|all| match all.iter_mut().find(|p| p.id == fresh.id) {
            Some(existing) => *existing = fresh,
            None => all.insert(0, fresh),
        });
        Ok(id)
    }

    /// Makes an empty playlist and returns its id.
    pub fn create_playlist(self, title: String) -> String {
        let playlist = Playlist::new_own(now() as u64, title);
        let id = playlist.id.clone();
        self.playlists.update(|all| all.insert(0, playlist));
        id
    }

    pub fn rename_playlist(self, id: &str, title: String) {
        self.playlists.update(|all| {
            if let Some(p) = all.iter_mut().find(|p| p.id == id) {
                p.title = title;
            }
        });
    }

    /// Adds the song to one of the user's own playlists, or takes it out if it is in there.
    /// `tell` shows a message, for places where no tick shows the outcome.
    pub fn toggle_in_playlist(self, id: &str, track: &Track, tell: bool) {
        let mut done = None;
        self.playlists.update(|all| {
            if let Some(p) = all.iter_mut().find(|p| p.id == id && p.is_own()) {
                done = Some((p.toggle(track), p.title.clone()));
            }
        });
        if let Some((added, title)) = done.filter(|_| tell) {
            let what =
                if added { self.t("Ditambahkan ke", "Added to") } else { self.t("Dihapus dari", "Removed from") };
            self.say(format!("{what} {title}"));
        }
    }

    pub fn delete_playlist(self, id: &str) {
        let before = self.playlists.get_untracked();
        self.playlists.update(|all| all.retain(|p| p.id != id));
        self.say_undo(self.t("Playlist dihapus", "Playlist deleted"), move || self.playlists.set(before.clone()));
    }

    // ---------- Audio library ----------

    async fn store_audio(self, blob: &web_sys::Blob) -> Option<(u64, AudioFile)> {
        let id = now() as u64;
        let key = format!("audio-{id}");
        if bridge::file_put(&key, blob).await.is_err() {
            self.error(
                self.t(
                    "Gagal menyimpan audio, penyimpanan mungkin penuh",
                    "Couldn't save the audio, storage may be full",
                ),
            );
            return None;
        }
        Some((id, AudioFile::Stored(key)))
    }

    pub async fn add_recording(self, step: Step, name: String, blob: web_sys::Blob) {
        if let Some((id, file)) = self.store_audio(&blob).await {
            self.recordings.update(|r| r.add(Recording { id, step, name, file }));
            self.say(self.t("Rekaman disimpan dan aktif", "Recording saved and active"));
        }
    }

    pub fn delete_recording(self, id: u64) {
        let before = self.recordings.get_untracked();
        self.recordings.update(|r| r.remove(id));
        self.say_undo(self.t("Rekaman dihapus", "Recording deleted"), move || self.recordings.set(before.clone()));
    }

    pub async fn add_sound(self, name: String, category: Category, blob: web_sys::Blob) -> bool {
        let Some((id, file)) = self.store_audio(&blob).await else { return false };
        self.sounds.update(|s| {
            s.push(Sound { id, name, category, file });
            s.sort_by_key(|s| s.name.to_lowercase());
        });
        self.say(self.t("Efek suara disimpan", "Sound effect saved"));
        true
    }

    pub fn delete_sound(self, id: u64) {
        let before = self.sounds.get_untracked();
        self.sounds.update(|s| s.retain(|s| s.id != id));
        self.say_undo(self.t("Efek suara dihapus", "Sound effect deleted"), move || self.sounds.set(before.clone()));
    }
}
