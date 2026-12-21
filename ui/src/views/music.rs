//! Song search and the play queue.

use super::{
    app,
    parts::{icon, Empty, Icon, SheetFrame, TrackInfo},
    songs::{Found, SongRow},
};
use crate::{
    app::{App, Sheet},
    bridge,
};
use gloo_timers::future::TimeoutFuture;
use leptos::{ev::SubmitEvent, prelude::*, task::spawn_local};
use maruka_core::{ApiError, QueueItem, Source, Track};
use wasm_bindgen::JsCast;

#[component]
pub fn Music() -> impl IntoView {
    let app = app();
    let query = RwSignal::new(String::new());
    // Completions for the text so far, shown in place of the queue while typing.
    let suggestions = RwSignal::new(None::<Vec<String>>);
    let input = NodeRef::<leptos::html::Input>::new();

    // Bumped on every keystroke and search, so that late answers can be told apart.
    let turn = StoredValue::new(0u32);

    let run = move || {
        turn.update_value(|t| *t += 1);
        let q = query.get_untracked().trim().to_owned();
        if q.chars().count() < 2 {
            return;
        }
        // Hides the on-screen keyboard so the results are visible.
        if let Some(i) = input.get_untracked() {
            let _ = i.blur();
        }
        suggestions.set(None);
        app.sheet.set(Some(Sheet::Search(q)));
    };
    let submit = move |e: SubmitEvent| {
        e.prevent_default();
        run();
    };
    let typed = move |_| {
        turn.update_value(|t| *t += 1);
        let mine = turn.get_value();
        let text = query.get_untracked().trim().to_owned();
        if text.is_empty() {
            return suggestions.set(None);
        }
        spawn_local(async move {
            // Wait for a pause in typing instead of asking at every key.
            TimeoutFuture::new(180).await;
            if turn.try_get_value() != Some(mine) {
                return;
            }
            // Suggestions are a convenience; if they fail, searching still works.
            let found: Vec<String> = bridge::backend("suggest", "input", &text).await.unwrap_or_default();
            if turn.try_get_value() == Some(mine) {
                suggestions.set(Some(found).filter(|f| !f.is_empty()));
            }
        });
    };
    let clear = move |_| {
        turn.update_value(|t| *t += 1);
        query.set(String::new());
        suggestions.set(None);
    };

    view! {
        <h1>{app.t("Musik", "Music")}</h1>
        <form class="search" role="search" on:submit=submit>
            {icon(Icon::Search)}
            <input
                node_ref=input
                type="search"
                enterkeyhint="search"
                autocomplete="off"
                placeholder=app.t("Cari judul atau artis", "Search songs or artists")
                aria-label=app.t("Cari lagu", "Search songs")
                bind:value=query
                on:input=typed
            />
            <Show when=move || !query.with(String::is_empty)>
                <button type="button" class="ghost round" aria-label=app.t("Hapus pencarian", "Clear search") on:click=clear>
                    {icon(Icon::Close)}
                </button>
            </Show>
        </form>
        {move || match suggestions.get() {
            None => view! { <QueueList /> }.into_any(),
            Some(found) => {
                let text = query.get_untracked().trim().to_lowercase();
                view! {
                    <ul class="suggestions" aria-label=app.t("Saran pencarian", "Search suggestions")>
                        {found
                            .into_iter()
                            .map(|s| {
                                // Emphasise what the suggestion adds to the typed text.
                                let typed = if s.starts_with(&text) { text.len() } else { 0 };
                                let (same, added) = (s[..typed].to_owned(), s[typed..].to_owned());
                                view! {
                                    <li>
                                        <button on:click=move |_| {
                                            query.set(s.clone());
                                            run();
                                        }>{icon(Icon::Search)} <span>{same} <b>{added}</b></span></button>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                    .into_any()
            }
        }}
    }
}

/// Search results over the whole screen. Closing them leads back to the queue.
#[component]
pub fn SearchSheet(query: String) -> impl IntoView {
    let app = app();
    let found = RwSignal::new(None::<Result<Vec<Track>, ApiError>>);
    let queued = app.queued();
    let q = query.clone();
    spawn_local(async move {
        let answer = bridge::backend("search", "query", &q).await;
        // The sheet may have been closed meanwhile.
        let _ = found.try_set(Some(answer));
    });
    view! {
        <SheetFrame title=query full=true>
            <Found results=found row=move |track| view! { <SongRow track queued /> } />
        </SheetFrame>
    }
}

/// Must match `.queue .row` in the stylesheet.
const ROW_HEIGHT: f64 = 64.0;

#[derive(Clone, Copy, PartialEq)]
struct Drag {
    from: usize,
    start_y: f64,
    dy: f64,
}

impl Drag {
    fn target(self, len: usize) -> usize {
        let to = self.from as f64 + (self.dy / ROW_HEIGHT).round();
        to.clamp(0.0, len.saturating_sub(1) as f64) as usize
    }
}

#[component]
fn QueueList() -> impl IntoView {
    let app = app();
    let drag = RwSignal::new(None::<Drag>);
    let upcoming = Memo::new(move |_| app.queue.with(|q| q.upcoming().to_vec()));
    let len = Memo::new(move |_| upcoming.with(Vec::len));
    let current = Memo::new(move |_| app.queue.with(|q| q.current().cloned()));

    view! {
        {move || {
            current
                .get()
                .map(|i| {
                    view! {
                        <section class="deck">
                            <TrackInfo
                                track=i.track
                                note=if app.playing.get() && app.clip.with(Option::is_none) {
                                    app.t("Diputar", "Playing")
                                } else {
                                    app.t("Dijeda", "Paused")
                                }
                            />
                        </section>
                    }
                })
        }}
        <section class="block">
            <header class="block-head">
                <h2>
                    {app.t("Berikutnya", "Up next")}
                    <Show when={move || len.get() > 0}>
                        <span class="count">{move || len.get()}</span>
                    </Show>
                </h2>
                <Show when=move || (len.get() > 0) && !app.safe()>
                    <button class="text" on:click=move |_| app.clear_queue()>
                        {app.t("Kosongkan", "Clear")}
                    </button>
                </Show>
            </header>
            <Show when=move || (len.get() > 0) && app.safe()>
                <p class="lock-note">
                    {icon(Icon::Lock)}
                    <span>
                        {app.t("Mode aman mengunci urutan antrean.", "Safe mode locks the queue order.")}
                    </span>
                    <button class="text" on:click=move |_| app.set_safe_mode(false)>
                        {app.t("Buka", "Unlock")}
                    </button>
                </p>
            </Show>
            <Show
                when={move || len.get() > 0}
                fallback=move || {
                    view! {
                        <Empty
                            glyph=Icon::Music
                            title=app.t("Antrean kosong", "The queue is empty")
                            hint=app.t("Cari lagu di atas atau putar sebuah playlist.", "Search for a song above or play a playlist.")
                        />
                    }
                }
            >
                <ul class="rows queue" class:dragging=move || drag.get().is_some()>
                    <For
                        each={move || upcoming.get().into_iter().enumerate().collect::<Vec<_>>()}
                        key=|(at, i)| (*at, i.id, i.source as u8)
                        let((at, item))
                    >
                        <QueueRow at item drag len />
                    </For>
                </ul>
            </Show>
            <Show when=move || !app.queue.with(|q| q.is_empty())>
                <button
                    class="tonal wide"
                    disabled=move || app.finding_similar.get()
                    on:click=move |_| app.more_like_this()
                >
                    {icon(Icon::Sparkles)}
                    {move || {
                        if app.finding_similar.get() {
                            app.t("Mencari lagu serupa…", "Finding similar songs…")
                        } else {
                            app.t("Tambah lagu serupa", "Add similar songs")
                        }
                    }}
                </button>
            </Show>
        </section>
    }
}

#[component]
fn QueueRow(at: usize, item: QueueItem, drag: RwSignal<Option<Drag>>, len: Memo<usize>) -> impl IntoView {
    let app: App = app();
    let id = item.id;
    // The dragged row follows the finger; the rows it passes step aside.
    let shift = move || {
        let Some(d) = drag.get() else { return 0.0 };
        let to = d.target(len.get());
        if at == d.from {
            d.dy
        } else if (d.from + 1..=to).contains(&at) {
            -ROW_HEIGHT
        } else if (to..d.from).contains(&at) {
            ROW_HEIGHT
        } else {
            0.0
        }
    };
    let drop_row = move |_| {
        if let Some(d) = drag.get_untracked() {
            drag.set(None);
            let to = d.target(len.get_untracked());
            if to != d.from {
                app.queue.update(|q| q.move_upcoming(d.from, to));
            }
        }
    };
    let note = (item.source == Source::Recommended).then(|| app.t("Serupa", "Similar"));
    view! {
        <li
            class="row"
            class:held=move || drag.get().is_some_and(|d| d.from == at)
            style:transform=move || format!("translateY({}px)", shift())
        >
            <Show when=move || !app.safe()>
                <span
                    class="grip"
                    on:pointerdown=move |e| {
                        if let Some(el) = e.current_target().and_then(|t| t.dyn_into::<web_sys::Element>().ok()) {
                            let _ = el.set_pointer_capture(e.pointer_id());
                        }
                        drag.set(Some(Drag { from: at, start_y: e.client_y().into(), dy: 0.0 }));
                    }
                    on:pointermove=move |e| {
                        if drag.with_untracked(Option::is_some) {
                            let y = f64::from(e.client_y());
                            drag.update(|d| if let Some(d) = d { d.dy = y - d.start_y });
                        }
                    }
                    on:pointerup=drop_row
                    on:pointercancel=move |_| drag.set(None)
                >
                    {icon(Icon::Grip)}
                </span>
            </Show>
            <button
                class="row-main"
                disabled=move || app.safe()
                on:click=move |_| app.jump_to(id)
            >
                {match note {
                    Some(note) => view! { <TrackInfo track=item.track note /> }.into_any(),
                    None => view! { <TrackInfo track=item.track /> }.into_any(),
                }}
            </button>
            <Show when=move || !app.safe()>
                <button
                    class="ghost round"
                    aria-label=app.t("Hapus dari antrean", "Remove from queue")
                    on:click=move |_| app.queue.update(|q| q.remove(id))
                >
                    {icon(Icon::Close)}
                </button>
            </Show>
        </li>
    }
}
