//! The strip above the tab bar and the full-screen player it opens.

use super::{
    app,
    parts::{clock, icon, Icon, TrackInfo},
};
use crate::app::{App, Sheet};
use crate::bridge::{self, Lyrics};
use leptos::{prelude::*, task::spawn_local};

#[derive(Clone, PartialEq)]
enum Words {
    Loading,
    Missing,
    Offline,
    Got(Lyrics),
}

#[derive(Clone, PartialEq)]
struct Now {
    title: String,
    subtitle: String,
    art: String,
    is_clip: bool,
}

fn now_playing(app: App) -> Memo<Option<Now>> {
    Memo::new(move |_| {
        if let Some(c) = app.clip.get() {
            let subtitle = app.t("Sedang mengudara", "On air").into();
            return Some(Now { title: c.name, subtitle, art: String::new(), is_clip: true });
        }
        if let Some(p) = app.preview.get() {
            let subtitle = app.t("Cuplikan", "Preview").into();
            return Some(Now { title: p.track.title, subtitle, art: p.track.thumbnail, is_clip: false });
        }
        // Before anything was played, offer the first song that's waiting.
        let item = app.queue.with(|q| q.current().or_else(|| q.upcoming().first()).cloned())?;
        let t = item.track;
        Some(Now { title: t.title, subtitle: t.artist, art: t.thumbnail, is_clip: false })
    })
}

fn percent(app: App) -> f64 {
    let d = app.duration.get();
    if d > 0.0 {
        (app.position.get() / d * 100.0).min(100.0)
    } else {
        0.0
    }
}

#[component]
pub fn MiniPlayer() -> impl IntoView {
    let app = app();
    let now = now_playing(app);
    view! {
        {move || {
            now.get()
                .map(|n| {
                    view! {
                        <div class="mini" class:air=n.is_clip>
                            <button
                                class="mini-main"
                                aria-label=app.t("Buka pemutar", "Open player")
                                on:click=move |_| app.sheet.set(Some(Sheet::Player))
                            >
                                {if n.art.is_empty() {
                                    view! { <span class="art glyph">{icon(Icon::Broadcast)}</span> }.into_any()
                                } else {
                                    view! { <img class="art" src=n.art alt="" referrerpolicy="no-referrer" /> }.into_any()
                                }}
                                <span class="info">
                                    <b>{n.title}</b>
                                    <small>{n.subtitle}</small>
                                </span>
                            </button>
                            <PlayButton />
                            <Show when=move || app.clip.with(Option::is_none)>
                                <button
                                    class="ghost round"
                                    aria-label=app.t("Lagu berikutnya", "Next song")
                                    on:click=move |_| app.next()
                                >
                                    {icon(Icon::Next)}
                                </button>
                            </Show>
                            <span class="mini-bar" style:width=move || format!("{}%", percent(app))></span>
                        </div>
                    }
                })
        }}
    }
}

#[component]
fn PlayButton() -> impl IntoView {
    let app = app();
    view! {
        <button
            class="play round"
            aria-label=move || if app.playing.get() { app.t("Jeda", "Pause") } else { app.t("Putar", "Play") }
            on:click=move |_| app.toggle()
        >
            {move || icon(if app.playing.get() { Icon::Pause } else { Icon::Play })}
        </button>
    }
}

#[component]
pub fn PlayerSheet() -> impl IntoView {
    let app = app();
    let now = now_playing(app);
    // While a finger is on the slider, show its value instead of the real position.
    let scrub = RwSignal::new(None::<f64>);
    let shown = move || scrub.get().unwrap_or_else(|| app.position.get());
    let can_seek = move || !app.safe() && app.clip.with(Option::is_none) && app.duration.get() > 0.0;
    let has_previous = move || app.queue.with(|q| q.has_previous());
    let lyrics_on = move || app.settings.with(|s| s.lyrics);

    // The song shown in the player, and its lyrics (looked up only while they're showing).
    let song = Memo::new(move |_| {
        if app.clip.with(Option::is_some) {
            return None;
        }
        app.preview
            .with(|p| p.as_ref().map(|p| p.track.clone()))
            .or_else(|| app.queue.with(|q| q.current().or_else(|| q.upcoming().first()).map(|i| i.track.clone())))
    });
    let words = RwSignal::new(Words::Loading);
    Effect::new(move |_| {
        let (on, current) = (lyrics_on(), song.get());
        let Some(t) = current.filter(|_| on) else { return };
        words.set(Words::Loading);
        spawn_local(async move {
            let found = bridge::lyrics(&t.artist, &t.title, f64::from(t.duration)).await;
            if song_is(&t, song.get_untracked()) {
                words.set(match found {
                    Ok(Some(l)) => Words::Got(l),
                    Ok(None) => Words::Missing,
                    Err(()) => Words::Offline,
                });
            }
        });
    });
    // The line being sung: the last one that has started.
    let active = Memo::new(move |_| match words.get() {
        Words::Got(l) if l.synced => {
            let at = app.position.get() + 0.3;
            l.lines.iter().rposition(|(t, _)| t.is_some_and(|t| t <= at))
        }
        _ => None,
    });
    Effect::new(move |_| {
        active.track();
        bridge::lyrics_scroll();
    });

    view! {
        <section class="player" role="dialog" aria-modal="true" aria-label=app.t("Pemutar", "Player")>
            <header class="sheet-head">
                <button class="ghost round" aria-label=app.t("Tutup", "Close") on:click=move |_| app.sheet.set(None)>
                    {icon(Icon::Down)}
                </button>
                <span>{move || app.settings.with(|s| s.station.clone())}</span>
                <div class="head-actions">
                <button
                    class="ghost round"
                    class:on=lyrics_on
                    aria-pressed=move || lyrics_on().to_string()
                    aria-label=app.t("Lirik", "Lyrics")
                    on:click=move |_| app.settings.update(|s| s.lyrics = !s.lyrics)
                >
                    {icon(Icon::Lyrics)}
                </button>
                // Video or audio only for this player (the same switch as in Settings).
                // Without the Android app the video is all there is, so there's nothing to switch.
                {if crate::bridge::has_native() {
                    view! {
                        <button
                            class="ghost round"
                            class:on=move || app.settings.with(|s| s.video)
                            aria-pressed=move || app.settings.with(|s| s.video).to_string()
                            aria-label=app.t("Putar video", "Play video")
                            on:click=move |_| {
                                app.settings.update(|s| s.video = !s.video);
                                app.say(
                                    if app.settings.with_untracked(|s| s.video) {
                                        app.t("Video nyala", "Video on")
                                    } else {
                                        app.t("Hanya audio", "Audio only")
                                    },
                                );
                            }
                        >
                            {icon(Icon::Video)}
                        </button>
                    }
                        .into_any()
                } else {
                    ().into_any()
                }}
                </div>
            </header>

            // With "Play video" on, the video itself (#yt) is positioned over this slot.
            // Otherwise the slot shows the cover.
            <Show when=lyrics_on>
                <div class="lyrics">
                    {move || match words.get() {
                        Words::Loading => view! { <p class="note">{app.t("Memuat lirik…", "Loading lyrics…")}</p> }.into_any(),
                        Words::Missing => {
                            view! { <p class="note">{app.t("Lirik tidak ditemukan", "No lyrics found")}</p> }.into_any()
                        }
                        Words::Offline => {
                            view! { <p class="note">{app.t("Lirik tidak bisa dimuat", "Couldn't load the lyrics")}</p> }
                                .into_any()
                        }
                        Words::Got(l) => {
                            let synced = l.synced;
                            l.lines
                                .into_iter()
                                .enumerate()
                                .map(|(i, (t, text))| {
                                    let text = if text.is_empty() { "♪".to_string() } else { text };
                                    view! {
                                        <p
                                            class:on=move || active.get() == Some(i)
                                            class:tap=synced
                                            on:click=move |_| {
                                                if let (Some(t), true) = (t, can_seek()) {
                                                    app.seek(t);
                                                }
                                            }
                                        >
                                            {text}
                                        </p>
                                    }
                                })
                                .collect_view()
                                .into_any()
                        }
                    }}
                </div>
            </Show>
            <div class="stage" class:hidden=lyrics_on>
                {move || {
                    now.get()
                        .map(|n| {
                            if n.is_clip {
                                view! { <div class="on-air">{icon(Icon::Broadcast)}</div> }.into_any()
                            } else if !app.show_video() && !n.art.is_empty() {
                                view! { <img class="cover" src=n.art alt="" referrerpolicy="no-referrer" /> }.into_any()
                            } else {
                                ().into_any()
                            }
                        })
                }}
            </div>

            <div class="player-title">
                <h2>
                    {move || now.get().map_or_else(|| app.t("Tidak ada yang diputar", "Nothing playing").into(), |n| n.title)}
                </h2>
                <p>{move || now.get().map(|n| n.subtitle)}</p>
            </div>

            <div class="seek">
                <input
                    type="range"
                    min="0"
                    max=move || app.duration.get().max(1.0)
                    step="1"
                    aria-label=app.t("Posisi lagu", "Song position")
                    disabled=move || !can_seek()
                    prop:value=shown
                    style:--at=move || {
                        let d = app.duration.get();
                        format!("{}%", if d > 0.0 { shown() / d * 100.0 } else { 0.0 })
                    }
                    on:input:target=move |e| scrub.set(e.target().value().parse().ok())
                    on:change:target=move |e| {
                        scrub.set(None);
                        if let Ok(t) = e.target().value().parse() {
                            app.seek(t);
                        }
                    }
                />
                <div class="times">
                    <span>{move || clock(shown())}</span>
                    <span>{move || clock(app.duration.get())}</span>
                </div>
            </div>

            <div class="transport">
                <button
                    class="ghost round"
                    class:on=move || app.looping.get()
                    aria-pressed=move || app.looping.get().to_string()
                    aria-label=app.t("Ulangi lagu ini", "Repeat this song")
                    on:click=move |_| {
                        app.looping.update(|l| *l = !*l);
                        app.say(
                            if app.looping.get_untracked() {
                                app.t("Lagu ini akan diulang", "This song will repeat")
                            } else {
                                app.t("Ulangi dimatikan", "Repeat off")
                            },
                        );
                    }
                >
                    {icon(Icon::Repeat)}
                </button>
                <button
                    class="ghost round big"
                    aria-label=app.t("Lagu sebelumnya", "Previous song")
                    disabled=move || !has_previous()
                    on:click=move |_| app.previous()
                >
                    {icon(Icon::Previous)}
                </button>
                <PlayButton />
                <button class="ghost round big" aria-label=app.t("Lagu berikutnya", "Next song") on:click=move |_| app.next()>
                    {icon(Icon::Next)}
                </button>
                <button
                    class="ghost round"
                    class:on=move || app.stop_after.get()
                    aria-pressed=move || app.stop_after.get().to_string()
                    aria-label=app.t("Berhenti setelah lagu ini", "Stop after this song")
                    on:click=move |_| {
                        app.stop_after.update(|s| *s = !*s);
                        app.say(
                            if app.stop_after.get_untracked() {
                                app.t("Musik berhenti setelah lagu ini", "Music stops after this song")
                            } else {
                                app.t("Musik lanjut terus", "Music keeps going")
                            },
                        );
                    }
                >
                    {icon(Icon::StopAfter)}
                </button>
            </div>

            <label class="volume">
                {icon(Icon::Volume)}
                <input
                    type="range"
                    min="0"
                    max="100"
                    aria-label="Volume"
                    prop:value=move || app.settings.with(|s| s.volume)
                    style:--at=move || format!("{}%", app.settings.with(|s| s.volume))
                    on:input:target=move |e| {
                        if let Ok(v) = e.target().value().parse() {
                            app.set_volume(v);
                        }
                    }
                />
            </label>

            {move || {
                let next = app.queue.with(|q| q.current().and(q.upcoming().first()).cloned());
                next.map(|i| {
                    view! {
                        <div class="up-next">
                            <h3>{app.t("Berikutnya", "Up next")}</h3>
                            <div>
                                <TrackInfo track=i.track />
                            </div>
                        </div>
                    }
                })
            }}
        </section>
    }
}

/// Whether `now` (read again after waiting) is still the song the lookup was for.
fn song_is(asked: &maruka_core::Track, now: Option<maruka_core::Track>) -> bool {
    now.as_ref() == Some(asked)
}
