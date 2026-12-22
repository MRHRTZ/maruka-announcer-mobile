mod broadcast;
mod capture;
mod music;
mod parts;
mod player;
mod playlists;
mod settings;
mod songs;

use crate::{
    app::{App, Over, Sheet, Tab},
    store::Appearance,
};
use leptos::{ev, prelude::*};
use maruka_core::Step;
use parts::{icon, Icon};

pub fn app() -> App {
    expect_context::<App>()
}

#[component]
pub fn Root() -> impl IntoView {
    let app = App::new();
    provide_context(app);
    app.start();
    apply_theme(app);
    system_back_closes_sheets(app);
    keyboard_shortcuts(app);

    let lang = Memo::new(move |_| app.settings.with(|s| s.lang));
    move || {
        lang.get();
        view! { <Shell /> }
    }
}

#[component]
fn Shell() -> impl IntoView {
    let app = app();
    view! {
        <main class="page">
            {move || match app.tab.get() {
                Tab::Broadcast => view! { <broadcast::Broadcast /> }.into_any(),
                Tab::Music => view! { <music::Music /> }.into_any(),
                Tab::Playlists => view! { <playlists::Playlists /> }.into_any(),
                Tab::Settings => view! { <settings::SettingsPage /> }.into_any(),
            }}
        </main>
        <div class="dock">
            <player::MiniPlayer />
            <nav class="tabs">
                {[
                    (Tab::Broadcast, Icon::Broadcast, app.t("Siaran", "Announce")),
                    (Tab::Music, Icon::Music, app.t("Musik", "Music")),
                    (Tab::Playlists, Icon::List, "Playlist"),
                    (Tab::Settings, Icon::Sliders, app.t("Pengaturan", "Settings")),
                ]
                    .into_iter()
                    .map(|(tab, glyph, label)| {
                        view! {
                            <button
                                class="tab"
                                class:on=move || app.tab.get() == tab
                                aria-current=move || (app.tab.get() == tab).then_some("page")
                                on:click=move |_| {
                                    app.tab.set(tab);
                                    window().scroll_to_with_x_and_y(0.0, 0.0);
                                }
                            >
                                {icon(glyph)}
                                <span>{label}</span>
                            </button>
                        }
                    })
                    .collect_view()}
            </nav>
        </div>
        {move || {
            app.sheet
                .get()
                .map(|s| match s {
                    Sheet::Search(query) => view! { <music::SearchSheet query /> }.into_any(),
                    Sheet::FindPlaylists(query) => view! { <playlists::FindPlaylists query /> }.into_any(),
                    Sheet::Player => view! { <player::PlayerSheet /> }.into_any(),
                    Sheet::AddSound => view! { <broadcast::AddSound /> }.into_any(),
                    Sheet::Recordings(step) => view! { <settings::Recordings step /> }.into_any(),
                    Sheet::Playlist(id) => view! { <playlists::PlaylistSheet id /> }.into_any(),
                    Sheet::History => view! { <settings::History /> }.into_any(),
                })
        }}
        {move || {
            app.over
                .get()
                .map(|o| match o {
                    Over::Song { track, playlist } => view! { <songs::SongMenu track playlist /> }.into_any(),
                    Over::AddToPlaylist(track) => view! { <songs::AddToPlaylist track /> }.into_any(),
                    Over::NewPlaylist(track) => view! { <songs::NewPlaylist track /> }.into_any(),
                    Over::RenamePlaylist(id) => view! { <songs::RenamePlaylist id /> }.into_any(),
                    Over::AddSongs(id) => view! { <songs::AddSongs id /> }.into_any(),
                })
        }}
        <div class="toasts" role="status" aria-live="polite">
            {move || {
                app.preview
                    .get()
                    .map(|p| {
                        view! {
                            <div class="toast">
                                {icon(Icon::Volume)}
                                <span>{format!("{}: {}", app.t("Cuplikan", "Preview"), p.track.title)}</span>
                                <button on:click=move |_| app.end_preview(true)>{app.t("Berhenti", "Stop")}</button>
                            </div>
                        }
                    })
            }}
            {move || {
                app.toast
                    .get()
                    .map(|t| {
                        view! {
                            <div class="toast" class:error=t.error>
                                <span>{t.text}</span>
                                {t
                                    .undo
                                    .map(|undo| {
                                        view! {
                                            <button on:click=move |_| {
                                                undo();
                                                app.toast.set(None);
                                            }>{app.t("Urungkan", "Undo")}</button>
                                        }
                                    })}
                            </div>
                        }
                    })
            }}
        </div>
    }
}

/// `#rrggbb` as its three parts.
fn hex_rgb(s: &str) -> Option<(u8, u8, u8)> {
    let h = s.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let part = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((part(0)?, part(2)?, part(4)?))
}

fn apply_theme(app: App) {
    Effect::new(move |_| {
        let (look, accent, lang) = app.settings.with(|s| (s.appearance, s.accent, s.lang));
        let custom = app.settings.with(|s| s.custom_color.clone());
        let player_open = app.sheet.with(|s| *s == Some(Sheet::Player));
        // A browser has no native player, so there the video is always what plays.
        let show_video = app.show_video();
        let any_open = open_panels(app) > 0;
        let Some(root) = document().document_element() else { return };
        let look = match look {
            Appearance::Auto => "auto",
            Appearance::Light => "light",
            Appearance::Dark => "dark",
        };
        // A picked color is handed to the stylesheet, with white or black text on top of it
        // depending on how light it is.
        let style = match (accent, hex_rgb(&custom)) {
            (crate::store::Accent::Custom, Some((r, g, b))) => {
                let light = 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b) > 160.0;
                format!("--c:{custom};--on-accent:{}", if light { "#111" } else { "#fff" })
            }
            _ => String::new(),
        };
        if style.is_empty() {
            let _ = root.remove_attribute("style");
        } else {
            let _ = root.set_attribute("style", &style);
        }
        for (name, value) in [
            ("data-look", look),
            ("data-accent", accent.name()),
            ("lang", if lang == crate::store::Lang::Id { "id" } else { "en" }),
            // The video element lives outside the app tree and follows the player sheet.
            ("data-player", if player_open { "open" } else { "closed" }),
            ("data-sheet", if any_open { "open" } else { "closed" }),
            // Lyrics cover the video, which keeps playing out of sight.
            ("data-video", if show_video && !app.settings.with(|s| s.lyrics) { "on" } else { "off" }),
        ] {
            let _ = root.set_attribute(name, value);
        }
    });
}

fn open_panels(app: App) -> usize {
    usize::from(app.sheet.with(Option::is_some)) + usize::from(app.over.with(Option::is_some))
}

fn close_top(app: App) {
    if app.over.with_untracked(Option::is_some) {
        app.over.set(None);
    } else {
        app.sheet.set(None);
    }
}

/// Android's back gesture (and the browser's) closes the topmost panel instead of leaving
/// the app. Each open panel has one history entry.
fn system_back_closes_sheets(app: App) {
    let entries = StoredValue::new(0usize);
    // Our own `history.go` calls also arrive as events, one each.
    let expected = StoredValue::new(0usize);
    Effect::new(move |_| {
        let open = open_panels(app);
        let Ok(history) = window().history() else { return };
        while entries.get_value() < open && history.push_state(&wasm_bindgen::JsValue::NULL, "").is_ok() {
            entries.update_value(|n| *n += 1);
        }
        let extra = entries.get_value().saturating_sub(open);
        if extra > 0 && history.go_with_delta(-(extra as i32)).is_ok() {
            entries.set_value(open);
            expected.update_value(|n| *n += 1);
        }
    });
    window_event_listener(ev::popstate, move |_| {
        if expected.get_value() > 0 {
            expected.update_value(|n| *n -= 1);
        } else if entries.get_value() > 0 {
            entries.update_value(|n| *n -= 1);
            close_top(app);
        }
    });
}

/// Same keys as the desktop version: F1–F3 for the steps, Esc for emergency stop.
fn keyboard_shortcuts(app: App) {
    window_event_listener(ev::keydown, move |e| {
        let step = match e.key().as_str() {
            "F1" => Step::Start,
            "F2" => Step::End,
            "F3" => Step::Departure,
            "Escape" => {
                if untrack(|| open_panels(app)) > 0 {
                    close_top(app);
                } else {
                    app.emergency_stop();
                }
                return;
            }
            _ => return,
        };
        e.prevent_default();
        if !e.repeat() {
            app.announce(step);
        }
    });
}
