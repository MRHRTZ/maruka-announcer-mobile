//! Playlists: made in the app, found by searching, or imported by link or id. No account needed.

use super::{
    app,
    parts::{icon, Empty, Icon, SheetFrame},
    songs::{Cover, Found, SongRow},
};
use crate::{
    app::{Over, Sheet},
    bridge,
};
use leptos::{ev::SubmitEvent, prelude::*, task::spawn_local};
use maruka_core::{looks_like_link, parse_playlist_id, ApiError, PlaylistIdError, PlaylistInfo};

#[component]
pub fn Playlists() -> impl IntoView {
    let app = app();
    let link = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let problem = RwSignal::new(None::<&'static str>);

    let submit = move |e: SubmitEvent| {
        e.prevent_default();
        // Catch mistakes before going to the network.
        let id =
            match parse_playlist_id(&link.get_untracked()) {
                Ok(id) => id,
                Err(PlaylistIdError::Unrecognised) if !looks_like_link(&link.get_untracked()) => {
                    let words = link.get_untracked().trim().to_owned();
                    return app.sheet.set(Some(Sheet::FindPlaylists(words)));
                }
                Err(e) => {
                    return problem.set(Some(match e {
                        PlaylistIdError::Empty => app
                            .t("Tulis nama playlist atau tempel link-nya.", "Type a playlist name or paste its link."),
                        PlaylistIdError::VideoOnly => app.t(
                            "Itu link satu video. Buka playlist-nya, lalu salin link dari sana.",
                            "That's a link to a single video. Open the playlist and copy its link instead.",
                        ),
                        PlaylistIdError::Personal => app.t(
                            "Playlist pribadi seperti Tonton Nanti tidak bisa dibuka tanpa login.",
                            "Personal lists like Watch Later can't be opened without signing in.",
                        ),
                        PlaylistIdError::Unrecognised => app
                            .t("Itu bukan link atau ID playlist YouTube.", "That isn't a YouTube playlist link or ID."),
                    }))
                }
            };
        problem.set(None);
        busy.set(true);
        spawn_local(async move {
            match app.import_playlist(&id).await {
                Ok(id) => {
                    let _ = link.try_set(String::new());
                    app.sheet.set(Some(Sheet::Playlist(id)));
                }
                Err(e) => {
                    let _ = problem.try_set(Some(app.api_error(e)));
                }
            }
            let _ = busy.try_set(false);
        });
    };

    view! {
        <h1>"Playlist"</h1>
        <form class="import" on:submit=submit>
            <label for="playlist-link">{app.t("Cari playlist, atau tempel link / ID", "Search playlists, or paste a link / ID")}</label>
            <div class="import-row">
                <div class="search">
                    {icon(Icon::Search)}
                    <input
                        id="playlist-link"
                        type="text"
                        enterkeyhint="search"
                        autocomplete="off"
                        autocapitalize="off"
                        spellcheck="false"
                        placeholder=app.t("Lagu santai, pop 90an…", "Chill songs, 90s pop…")
                        aria-invalid=move || problem.get().is_some().to_string()
                        prop:value=link
                        on:input:target=move |e| {
                            link.set(e.target().value());
                            problem.set(None);
                        }
                    />
                </div>
                <button class="primary" disabled=move || busy.get()>
                    {move || if busy.get() { app.t("Memuat…", "Loading…") } else { app.t("Cari", "Search") }}
                </button>
            </div>
            {move || match problem.get() {
                Some(p) => view! { <p class="problem" role="alert">{p}</p> }.into_any(),
                None => {
                    view! {
                        <p class="hint">
                            {app.t("Playlist dari link harus Publik atau Tidak Publik.", "A playlist added by link has to be Public or Unlisted.")}
                        </p>
                    }
                        .into_any()
                }
            }}
        </form>
        <header class="block-head">
            <h2>{app.t("Playlist saya", "My playlists")}</h2>
            <button class="text" on:click=move |_| app.over.set(Some(Over::NewPlaylist(None)))>
                {icon(Icon::Plus)}
                {app.t("Buat baru", "New")}
            </button>
        </header>
        <Show
            when=move || !app.playlists.with(Vec::is_empty)
            fallback=move || {
                view! {
                    <Empty
                        glyph=Icon::List
                        title=app.t("Belum ada playlist", "No playlists yet")
                        hint=app.t("Buat sendiri, atau cari playlist YouTube di atas.", "Make your own, or search for a YouTube playlist above.")
                    />
                }
            }
        >
            <ul class="rows">
                <For
                    each={move || app.playlists.with(|p| p.iter().map(|p| (p.id.clone(), p.title.clone(), p.cover().to_owned(), p.tracks.len())).collect::<Vec<_>>())}
                    key=|p| p.clone()
                    let((id, title, thumbnail, count))
                >
                    <li class="row tall">
                        <button class="row-main" on:click={
                            let id = id.clone();
                            move |_| app.sheet.set(Some(Sheet::Playlist(id.clone())))
                        }>
                            <Cover src=thumbnail />
                            <span class="info">
                                <b>{title}</b>
                                <small>{format!("{count} {}", app.t("lagu", "songs"))}</small>
                            </span>
                            {icon(Icon::ChevronRight)}
                        </button>
                    </li>
                </For>
            </ul>
        </Show>
    }
}

/// Playlists on YouTube matching some words. Tap one to add it, tap again to open it.
#[component]
pub fn FindPlaylists(query: String) -> impl IntoView {
    let found = RwSignal::new(None::<Result<Vec<PlaylistInfo>, ApiError>>);
    let q = query.clone();
    spawn_local(async move {
        let answer = bridge::backend("find_playlists", "query", &q).await;
        // The sheet may have been closed meanwhile.
        let _ = found.try_set(Some(answer));
    });
    view! {
        <SheetFrame title=query full=true>
            <Found results=found row=move |info| view! { <FoundPlaylist info /> } />
        </SheetFrame>
    }
}

#[component]
fn FoundPlaylist(info: PlaylistInfo) -> impl IntoView {
    let app = app();
    let busy = RwSignal::new(false);
    let id = StoredValue::new(info.id);
    let added = Memo::new(move |_| app.playlists.with(|all| id.with_value(|id| all.iter().any(|p| &p.id == id))));
    let tap = move |_| {
        if added.get_untracked() {
            return app.sheet.set(Some(Sheet::Playlist(id.get_value())));
        }
        busy.set(true);
        spawn_local(async move {
            match app.import_playlist(&id.get_value()).await {
                Ok(_) => app.say(
                    app.t("Playlist ditambahkan. Ketuk lagi untuk membuka.", "Playlist added. Tap again to open it."),
                ),
                Err(e) => app.error(app.api_error(e)),
            }
            let _ = busy.try_set(false);
        });
    };
    view! {
        <li class="row tall">
            <button class="row-main" disabled=move || busy.get() on:click=tap>
                <Cover src=info.thumbnail />
                <span class="info">
                    <b>{info.title}</b>
                    <small>{info.author}</small>
                </span>
                <span class="add" class:done=move || added.get() class:busy=move || busy.get()>
                    {move || {
                        icon(
                            if busy.get() {
                                Icon::Refresh
                            } else if added.get() {
                                Icon::Check
                            } else {
                                Icon::Plus
                            },
                        )
                    }}
                </span>
            </button>
        </li>
    }
}

#[component]
pub fn PlaylistSheet(id: String) -> impl IntoView {
    let app = app();
    let busy = RwSignal::new(false);
    let id = StoredValue::new(id);
    let playlist =
        Memo::new(move |_| app.playlists.with(|all| id.with_value(|id| all.iter().find(|p| &p.id == id).cloned())));
    let may_play = move || app.may_interrupt() && playlist.with(|p| p.as_ref().is_some_and(|p| !p.tracks.is_empty()));
    let filter = RwSignal::new(String::new());
    let queued = app.queued();
    let play = move |shuffle| {
        if let Some(p) = playlist.get_untracked() {
            app.play_playlist(&p, shuffle);
            app.sheet.set(None);
        }
    };
    let refresh = move |_| {
        busy.set(true);
        spawn_local(async move {
            match app.import_playlist(&id.get_value()).await {
                Ok(_) => app.say(app.t("Playlist diperbarui", "Playlist refreshed")),
                Err(e) => app.error(app.api_error(e)),
            }
            let _ = busy.try_set(false);
        });
    };
    view! {
        <SheetFrame title="Playlist">
            {move || {
                playlist
                    .get()
                    .map(|p| {
                        let count = p.tracks.len();
                        let own = p.is_own();
                        let own_id = own.then(|| p.id.clone());
                        let cover = p.cover().to_owned();
                        view! {
                            <div class="cover">
                                <Cover src=cover />
                                <div>
                                    <h3>{p.title}</h3>
                                    <p>{format!("{count} {}", app.t("lagu", "songs"))}</p>
                                </div>
                            </div>
                            <div class="actions">
                                <button class="primary" disabled=move || !may_play() on:click=move |_| play(false)>
                                    {icon(Icon::Play)}
                                    {app.t("Putar", "Play")}
                                </button>
                                <button class="tonal" disabled=move || !may_play() on:click=move |_| play(true)>
                                    {icon(Icon::Shuffle)}
                                    {app.t("Acak", "Shuffle")}
                                </button>
                            </div>
                            {own
                                .then(|| {
                                    view! {
                                        <button
                                            class="tonal"
                                            on:click=move |_| app.over.set(Some(Over::AddSongs(id.get_value())))
                                        >
                                            {icon(Icon::Search)}
                                            {app.t("Tambah lagu", "Add songs")}
                                        </button>
                                    }
                                })}
                            <div class="actions quiet">
                                <button class="text" on:click=move |_| {
                                    if let Some(p) = playlist.get_untracked() {
                                        app.enqueue_playlist(&p);
                                    }
                                }>{icon(Icon::Plus)} {app.t("Ke antrean", "To queue")}</button>
                                {if own {
                                    view! {
                                        <button class="text" on:click=move |_| {
                                            app.over.set(Some(Over::RenamePlaylist(id.get_value())))
                                        }>{app.t("Ganti nama", "Rename")}</button>
                                    }
                                        .into_any()
                                } else {
                                    view! {
                                <button class="text" disabled=move || busy.get() on:click=refresh>
                                    {icon(Icon::Refresh)}
                                    {move || if busy.get() { app.t("Memuat…", "Loading…") } else { app.t("Perbarui", "Refresh") }}
                                </button>
                                    }
                                        .into_any()
                                }}
                                <button class="text danger" on:click=move |_| {
                                    app.sheet.set(None);
                                    app.delete_playlist(&id.get_value());
                                }>{icon(Icon::Trash)} {app.t("Hapus", "Delete")}</button>
                            </div>
                            {(count > 8)
                                .then(|| {
                                    view! {
                                        <div class="search">
                                            {icon(Icon::Search)}
                                            <input
                                                type="search"
                                                autocomplete="off"
                                                placeholder=app.t("Cari di playlist ini", "Search in this playlist")
                                                aria-label=app.t("Cari di playlist ini", "Search in this playlist")
                                                bind:value=filter
                                            />
                                        </div>
                                    }
                                })}
                            <ul class="rows">
                                {move || {
                                    let words = filter.with(|f| f.trim().to_lowercase());
                                    p.tracks
                                        .iter()
                                        .filter(|t| {
                                            words.is_empty() || t.title.to_lowercase().contains(&words)
                                                || t.artist.to_lowercase().contains(&words)
                                        })
                                        .cloned()
                                        .map(|track| view! { <SongRow track queued playlist=own_id.clone() /> })
                                        .collect_view()
                                }}
                            </ul>
                        }
                    })
            }}
        </SheetFrame>
    }
}
