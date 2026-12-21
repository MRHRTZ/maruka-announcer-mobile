//! Song rows outside the queue, and the panels opened from them.

use super::{
    app,
    parts::{icon, Empty, Icon, SheetFrame, TrackInfo},
};
use crate::{
    app::{Over, Sheet, PREVIEW_SECS},
    bridge,
};
use leptos::{ev::SubmitEvent, prelude::*, task::spawn_local};
use maruka_core::{ApiError, Track};
use std::collections::HashSet;

/// Tap to put the song in the queue, tap again to take it out. `playlist` is the user's
/// own playlist the row is shown in, if any.
#[component]
pub fn SongRow(
    track: Track,
    queued: Memo<HashSet<String>>,
    #[prop(optional_no_strip)] playlist: Option<String>,
) -> impl IntoView {
    let app = app();
    let on = {
        let id = track.video_id.clone();
        Memo::new(move |_| queued.with(|q| q.contains(&id)))
    };
    let (for_row, for_menu) = (track.clone(), track.clone());
    view! {
        <li class="row">
            <button
                class="row-main"
                aria-pressed=move || on.get().to_string()
                on:click=move |_| app.toggle_queued(for_row.clone())
            >
                <TrackInfo track />
                <Tick on />
            </button>
            <button
                class="ghost round"
                aria-label=app.t("Pilihan lagu", "Song options")
                on:click=move |_| {
                    app.over.set(Some(Over::Song { track: for_menu.clone(), playlist: playlist.clone() }))
                }
            >
                {icon(Icon::More)}
            </button>
        </li>
    }
}

/// Plus when off, check mark when on.
#[component]
fn Tick(on: Memo<bool>) -> impl IntoView {
    view! {
        <span class="add" class:done=move || on.get()>
            {move || icon(if on.get() { Icon::Check } else { Icon::Plus })}
        </span>
    }
}

/// Outcome of a search: placeholders while waiting, then rows or an explanation.
#[component]
pub fn Found<T: Clone + Send + Sync + 'static, V: IntoView + 'static>(
    #[prop(into)] results: Signal<Option<Result<Vec<T>, ApiError>>>,
    row: impl Fn(T) -> V + Send + Sync + 'static,
) -> impl IntoView {
    let app = app();
    move || match results.get() {
        None => view! {
            <div class="skeletons" aria-busy="true">
                {(0..7).map(|_| view! { <div class="skeleton"></div> }).collect_view()}
            </div>
        }
        .into_any(),
        Some(Err(e)) => view! { <p class="notice">{app.api_error(e)}</p> }.into_any(),
        Some(Ok(items)) if items.is_empty() => view! {
            <Empty
                glyph=Icon::Search
                title=app.t("Tidak ada hasil", "No results")
                hint=app.t("Coba ejaan atau kata lain.", "Try another spelling or other words.")
            />
        }
        .into_any(),
        Some(Ok(items)) => view! { <ul class="rows">{items.into_iter().map(&row).collect_view()}</ul> }.into_any(),
    }
}

/// Everything that can be done with one song.
#[component]
pub fn SongMenu(track: Track, playlist: Option<String>) -> impl IntoView {
    let app = app();
    let item = move |glyph: Icon, label: String, locks: bool, act: Box<dyn Fn() + Send + Sync>| {
        view! {
            <li>
                <button
                    disabled=move || locks && !app.may_interrupt()
                    on:click=move |_| {
                        app.over.set(None);
                        act();
                    }
                >
                    {icon(glyph)}
                    <span>{label}</span>
                </button>
            </li>
        }
    };
    let (preview, now, next, add) = (track.clone(), track.clone(), track.clone(), track.clone());
    let remove = playlist.map(|id| {
        let track = track.clone();
        item(
            Icon::Trash,
            app.t("Hapus dari playlist ini", "Remove from this playlist").into(),
            false,
            Box::new(move || app.toggle_in_playlist(&id, &track, true)),
        )
    });
    view! {
        <SheetFrame title=track.title over=true>
            <ul class="menu">
                {item(
                    Icon::Volume,
                    format!("{} ({PREVIEW_SECS} {})", app.t("Putar cuplikan", "Play preview"), app.t("detik", "seconds")),
                    true,
                    Box::new(move || app.start_preview(preview.clone())),
                )}
                {item(
                    Icon::Play,
                    app.t("Putar sekarang", "Play now").into(),
                    true,
                    Box::new(move || app.play_now(now.clone())),
                )}
                {item(
                    Icon::Next,
                    app.t("Putar berikutnya", "Play next").into(),
                    true,
                    Box::new(move || app.play_next(next.clone())),
                )}
                {item(
                    Icon::List,
                    app.t("Tambahkan ke playlist", "Add to playlist").into(),
                    false,
                    Box::new(move || app.over.set(Some(Over::AddToPlaylist(add.clone())))),
                )}
                {remove}
            </ul>
            <Show when=move || !app.may_interrupt()>
                <p class="lock-note">
                    {icon(Icon::Lock)}
                    <span>
                        {app.t("Mode aman melindungi musik yang sedang diputar.", "Safe mode protects the music that's playing.")}
                    </span>
                    <button class="text" on:click=move |_| app.set_safe_mode(false)>
                        {app.t("Buka", "Unlock")}
                    </button>
                </p>
            </Show>
        </SheetFrame>
    }
}

/// The user's own playlists, ticked when the song is in them.
#[component]
pub fn AddToPlaylist(track: Track) -> impl IntoView {
    let app = app();
    let own = Memo::new(move |_| {
        app.playlists.with(|all| {
            let own = all.iter().filter(|p| p.is_own());
            own.map(|p| (p.id.clone(), p.title.clone(), p.cover().to_owned())).collect::<Vec<_>>()
        })
    });
    let for_new = track.clone();
    view! {
        <SheetFrame title=app.t("Tambahkan ke playlist", "Add to playlist") over=true>
            <button class="tonal wide" on:click=move |_| app.over.set(Some(Over::NewPlaylist(Some(for_new.clone()))))>
                {icon(Icon::Plus)}
                {app.t("Playlist baru", "New playlist")}
            </button>
            <ul class="rows">
                <For each=move || own.get() key=|p| p.clone() let((id, title, cover))>
                    {
                        let track = track.clone();
                        let on = {
                            let (id, video) = (id.clone(), track.video_id.clone());
                            Memo::new(move |_| {
                                app.playlists.with(|all| all.iter().any(|p| p.id == id && p.contains(&video)))
                            })
                        };
                        view! {
                            <li class="row">
                                <button
                                    class="row-main"
                                    aria-pressed=move || on.get().to_string()
                                    on:click=move |_| app.toggle_in_playlist(&id, &track, false)
                                >
                                    <Cover src=cover />
                                    <span class="info">
                                        <b>{title}</b>
                                    </span>
                                    <Tick on />
                                </button>
                            </li>
                        }
                    }
                </For>
            </ul>
        </SheetFrame>
    }
}

/// Playlist artwork, or an icon for one that is still empty.
#[component]
pub fn Cover(src: String) -> impl IntoView {
    if src.is_empty() {
        view! { <span class="art glyph">{icon(Icon::Music)}</span> }.into_any()
    } else {
        view! { <img class="art" src=src alt="" loading="lazy" referrerpolicy="no-referrer" /> }.into_any()
    }
}

/// Asks for a playlist name.
#[component]
fn NameForm(
    title: &'static str,
    #[prop(into)] initial: String,
    action: &'static str,
    on_done: impl Fn(String) + Send + Sync + 'static,
) -> impl IntoView {
    let app = app();
    let name = RwSignal::new(initial);
    let input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(i) = input.get() {
            let _ = i.focus();
        }
    });
    let submit = move |e: SubmitEvent| {
        e.prevent_default();
        let name = name.get_untracked().trim().to_owned();
        if !name.is_empty() {
            on_done(name);
        }
    };
    view! {
        <SheetFrame title over=true>
            <form class="name-form" on:submit=submit>
                <input
                    node_ref=input
                    type="text"
                    maxlength="80"
                    enterkeyhint="done"
                    autocomplete="off"
                    aria-label=app.t("Nama playlist", "Playlist name")
                    placeholder=app.t("Nama playlist", "Playlist name")
                    bind:value=name
                />
                <button class="primary" disabled=move || name.with(|n| n.trim().is_empty())>
                    {action}
                </button>
            </form>
        </SheetFrame>
    }
}

#[component]
pub fn NewPlaylist(track: Option<Track>) -> impl IntoView {
    let app = app();
    view! {
        <NameForm
            title=app.t("Playlist baru", "New playlist")
            initial=""
            action=app.t("Buat", "Create")
            on_done=move |name| {
                let id = app.create_playlist(name);
                app.over.set(None);
                match &track {
                    Some(track) => app.toggle_in_playlist(&id, track, true),
                    None => app.sheet.set(Some(Sheet::Playlist(id))),
                }
            }
        />
    }
}

#[component]
pub fn RenamePlaylist(id: String) -> impl IntoView {
    let app = app();
    let now = app.playlists.with_untracked(|all| all.iter().find(|p| p.id == id).map(|p| p.title.clone()));
    view! {
        <NameForm
            title=app.t("Ganti nama playlist", "Rename playlist")
            initial=now.unwrap_or_default()
            action=app.t("Simpan", "Save")
            on_done=move |name| {
                app.rename_playlist(&id, name);
                app.over.set(None);
            }
        />
    }
}

/// Song search whose results go into one playlist.
#[component]
pub fn AddSongs(id: String) -> impl IntoView {
    let app = app();
    let title = app.playlists.with_untracked(|all| all.iter().find(|p| p.id == id).map(|p| p.title.clone()));
    let inside = {
        let id = id.clone();
        Memo::new(move |_| {
            app.playlists.with(|all| {
                let songs = all.iter().filter(|p| p.id == id).flat_map(|p| &p.tracks);
                songs.map(|t| t.video_id.clone()).collect::<HashSet<_>>()
            })
        })
    };
    let query = RwSignal::new(String::new());
    let asked = RwSignal::new(false);
    let found = RwSignal::new(None::<Result<Vec<Track>, ApiError>>);
    let turn = StoredValue::new(0u32);
    let input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(i) = input.get() {
            let _ = i.focus();
        }
    });
    let submit = move |e: SubmitEvent| {
        e.prevent_default();
        let q = query.get_untracked().trim().to_owned();
        if q.chars().count() < 2 {
            return;
        }
        if let Some(i) = input.get_untracked() {
            let _ = i.blur();
        }
        turn.update_value(|t| *t += 1);
        let mine = turn.get_value();
        asked.set(true);
        found.set(None);
        spawn_local(async move {
            let answer = bridge::backend("search", "query", &q).await;
            if turn.try_get_value() == Some(mine) {
                found.set(Some(answer));
            }
        });
    };
    let id = StoredValue::new(id);
    view! {
        <SheetFrame title=title.unwrap_or_default() full=true over=true>
            <form class="search" role="search" on:submit=submit>
                {icon(Icon::Search)}
                <input
                    node_ref=input
                    type="search"
                    enterkeyhint="search"
                    autocomplete="off"
                    placeholder=app.t("Cari lagu untuk ditambahkan", "Search songs to add")
                    aria-label=app.t("Cari lagu untuk ditambahkan", "Search songs to add")
                    bind:value=query
                />
            </form>
            <Show when=move || asked.get()>
                <Found
                    results=found
                    row=move |track: Track| {
                        let video = track.video_id.clone();
                        let on = Memo::new(move |_| inside.with(|s| s.contains(&video)));
                        let picked = track.clone();
                        view! {
                            <li class="row">
                                <button
                                    class="row-main"
                                    aria-pressed=move || on.get().to_string()
                                    on:click=move |_| id.with_value(|id| app.toggle_in_playlist(id, &picked, false))
                                >
                                    <TrackInfo track />
                                    <Tick on />
                                </button>
                            </li>
                        }
                    }
                />
            </Show>
        </SheetFrame>
    }
}
