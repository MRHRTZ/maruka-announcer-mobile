//! Small building blocks shared by the screens.

use super::app;
use gloo_timers::future::TimeoutFuture;
use leptos::{prelude::*, task::spawn_local};
use maruka_core::Track;
use web_sys::TouchEvent;

#[derive(Clone, Copy)]
pub enum Icon {
    Alert,
    Bell,
    Broadcast,
    Check,
    ChevronRight,
    Close,
    Down,
    Grip,
    Info,
    Lyrics,
    List,
    Lock,
    Mic,
    More,
    Music,
    Next,
    Pause,
    Play,
    Plus,
    Previous,
    Refresh,
    Repeat,
    Search,
    Shuffle,
    Sliders,
    Sparkles,
    Stop,
    StopAfter,
    Train,
    Trash,
    Unlock,
    Upload,
    Video,
    Volume,
}

pub fn icon(i: Icon) -> impl IntoView {
    let body = match i {
        Icon::Alert => r#"<path d="M12 4 2.8 19.5h18.4z"/><path d="M12 10v4M12 17v.01"/>"#,
        Icon::Bell => r#"<path d="M6 9a6 6 0 0 1 12 0c0 6 2.5 7 2.5 7h-17S6 15 6 9M10 20a2.2 2.2 0 0 0 4 0"/>"#,
        Icon::Broadcast => {
            r#"<circle cx="12" cy="12" r="2"/><path d="M8 16a5.7 5.7 0 0 1 0-8M16 8a5.7 5.7 0 0 1 0 8M5 19A10 10 0 0 1 5 5M19 5a10 10 0 0 1 0 14"/>"#
        }
        Icon::Check => r#"<path d="m5 12.5 4.5 4.5L19 7.5"/>"#,
        Icon::ChevronRight => r#"<path d="m9 6 6 6-6 6"/>"#,
        Icon::Close => r#"<path d="M6 6l12 12M18 6 6 18"/>"#,
        Icon::Down => r#"<path d="m6 9 6 6 6-6"/>"#,
        Icon::Grip => r#"<path d="M5 9h14M5 15h14"/>"#,
        Icon::Info => r#"<circle cx="12" cy="12" r="9"/><path d="M12 11v5M12 8v.01"/>"#,
        Icon::List => r#"<path d="M4 6h16M4 12h9M4 18h9M17 11.500v7l5-3.500z"/>"#,
        Icon::Lock => r#"<rect x="5" y="11" width="14" height="9" rx="2.500"/><path d="M8 11V8a4 4 0 0 1 8 0v3"/>"#,
        Icon::Mic => {
            r#"<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.500 11.500a6.500 6.500 0 0 0 13 0M12 18v3"/>"#
        }
        Icon::More => {
            r#"<g fill="currentColor" stroke="none"><circle cx="12" cy="5.500" r="1.900"/><circle cx="12" cy="12" r="1.900"/><circle cx="12" cy="18.500" r="1.900"/></g>"#
        }
        Icon::Music => r#"<circle cx="7" cy="18" r="3"/><circle cx="17" cy="16" r="3"/><path d="M10 18V6l10-2v12"/>"#,
        Icon::Next => r#"<path fill="currentColor" d="M6 5.500v13l10-6.500z"/><path d="M18.500 5.500v13"/>"#,
        Icon::Pause => r#"<path fill="currentColor" stroke="none" d="M7 5h3.500v14H7zM13.500 5H17v14h-3.500z"/>"#,
        Icon::Play => r#"<path fill="currentColor" d="M8 5.500v13l10.500-6.500z"/>"#,
        Icon::Plus => r#"<path d="M12 5v14M5 12h14"/>"#,
        Icon::Previous => r#"<path fill="currentColor" d="M18 5.500v13L8 12z"/><path d="M5.500 5.500v13"/>"#,
        Icon::Refresh => {
            r#"<path d="M20 11a8 8 0 0 0-14.500-4L4 8.500M4 4v4.500h4.500M4 13a8 8 0 0 0 14.500 4l1.500-1.500M20 20v-4.500h-4.500"/>"#
        }
        Icon::Repeat => {
            r#"<path d="m17 3 3.500 3.500L17 10M3.500 11V9.500a3 3 0 0 1 3-3h14M7 21l-3.500-3.500L7 14M20.500 13v1.500a3 3 0 0 1-3 3h-14"/>"#
        }
        Icon::Search => r#"<circle cx="11" cy="11" r="6.500"/><path d="m16 16 4.500 4.500"/>"#,
        Icon::Shuffle => {
            r#"<path d="m17 4 3.500 3.500L17 11M17 13l3.500 3.500L17 20M3.500 7.500H7c5 0 5 9 10 9h3.500M3.500 16.500H7c1.500 0 2.600-.8 3.500-2M13.500 9.500c.9-1.200 2-2 3.500-2h3.500"/>"#
        }
        Icon::Sliders => {
            r#"<path d="M4 8h9M19 8h1M4 16h1M11 16h9"/><circle cx="16" cy="8" r="2.700"/><circle cx="8" cy="16" r="2.700"/>"#
        }
        Icon::Sparkles => {
            r#"<path d="M11 4c.8 5 2.200 6.400 7 7.200-4.800.8-6.200 2.200-7 7.200-.8-5-2.200-6.400-7-7.200 4.800-.8 6.200-2.200 7-7.200M19 16v5M16.500 18.500h5"/>"#
        }
        Icon::Video => r#"<rect x="3" y="6" width="13" height="12" rx="2.500"/><path d="m16 10.500 5-3v9l-5-3"/>"#,
        Icon::Lyrics => r#"<path d="M4 6.500h16M4 12h9M4 17.500h13"/>"#,
        Icon::Stop => r#"<rect fill="currentColor" x="6" y="6" width="12" height="12" rx="2"/>"#,
        Icon::StopAfter => {
            r#"<path d="M3.500 6h17M3.500 12H10M3.500 18H10"/><rect fill="currentColor" x="14" y="12" width="6.500" height="6.500" rx="1"/>"#
        }
        Icon::Train => {
            r#"<rect x="5" y="3.500" width="14" height="13" rx="3"/><path d="M5 11h14M12 3.500V11M8 20.500l2-4M16 20.500l-2-4M8.500 13.800v.01M15.500 13.800v.01"/>"#
        }
        Icon::Trash => r#"<path d="M4 7h16M9 7V4.500h6V7M6.500 7l.8 12.500h9.400L17.500 7M10 11v5M14 11v5"/>"#,
        Icon::Unlock => r#"<rect x="5" y="11" width="14" height="9" rx="2.500"/><path d="M8 11V8a4 4 0 0 1 7.500-2"/>"#,
        Icon::Upload => r#"<path d="M12 16V5M7.500 9 12 4.500 16.500 9M4.500 15v4.500h15V15"/>"#,
        Icon::Volume => {
            r#"<path d="M4 9.500v5h3.500L12 18.500v-13L7.500 9.500zM15.500 9a4.200 4.200 0 0 1 0 6M18 6.500a8 8 0 0 1 0 11"/>"#
        }
    };
    view! { <svg class="icon" viewBox="0 0 24 24" aria-hidden="true" inner_html=body></svg> }
}

pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u32;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Artwork, title, duration and artist: the left part of every song row.
#[component]
pub fn TrackInfo(track: Track, #[prop(optional)] note: Option<&'static str>) -> impl IntoView {
    view! {
        <img
            class="art"
            src=track.thumbnail
            alt=""
            loading="lazy"
            // Google's image host answers 4xx when a referrer is sent.
            referrerpolicy="no-referrer"
            // Leave a plain tile instead of the browser's broken-image mark.
            on:error:target=|e| drop(e.target().remove_attribute("src"))
        />
        <span class="info">
            <b>{track.title}</b>
            <small>
                {note.map(|n| view! { <em>{n}</em> })}
                // First, so that a long artist name can't push it out of sight.
                {(track.duration > 0)
                    .then(|| {
                        let separator = if track.artist.is_empty() { "" } else { " · " };
                        format!("{}{separator}", clock(track.duration.into()))
                    })}
                {track.artist}
            </small>
        </span>
    }
}

/// Panel over the current screen, which stays visible but darkened behind it.
/// A `full` one covers the whole screen; one that opens `over` a sheet closes back to it.
/// Both can also be swiped down to close.
#[component]
pub fn SheetFrame(
    #[prop(into)] title: String,
    #[prop(optional)] full: bool,
    #[prop(optional)] over: bool,
    children: Children,
) -> impl IntoView {
    let app = app();
    let dismiss = move || {
        if over {
            app.over.set(None)
        } else {
            app.sheet.set(None)
        }
    };
    let close = move |_| dismiss();
    let swipes = full || over;
    let label = title.clone();
    let body = NodeRef::<leptos::html::Div>::new();
    let swipe = RwSignal::new(Swipe::None);

    let touch_start = move |e: TouchEvent| {
        // A second finger, or a sheet already on its way out, is not a new swipe.
        if !swipes || e.touches().length() != 1 || swipe.get_untracked() == Swipe::Closing {
            return;
        }
        // While the list is scrolled down, pulling scrolls it back up instead.
        let in_list = body
            .get_untracked()
            .is_some_and(|b| b.contains(Some(&event_target::<web_sys::Node>(&e))) && b.scroll_top() > 0);
        if let Some(t) = e.touches().get(0).filter(|_| !in_list) {
            swipe.set(Swipe::Touched { x: t.client_x(), y: t.client_y() });
        }
    };
    let touch_move = move |e: TouchEvent| {
        let Some(t) = e.touches().get(0) else { return };
        let from = match swipe.get_untracked() {
            Swipe::Touched { x, y } => {
                let (dx, dy) = (t.client_x() - x, t.client_y() - y);
                if dy <= dx.abs() {
                    // Going up or sideways: leave it to the list.
                    return swipe.set(Swipe::None);
                }
                y
            }
            Swipe::Dragging { from, .. } => from,
            _ => return,
        };
        // Keeps the browser from treating the same movement as scrolling.
        if e.cancelable() {
            e.prevent_default();
        }
        swipe.set(Swipe::Dragging { from, by: (t.client_y() - from).max(0) });
    };
    let started = StoredValue::new(0.0);
    let touch_end = move |e: TouchEvent| {
        let Swipe::Dragging { by, .. } = swipe.get_untracked() else {
            if swipe.get_untracked() != Swipe::Closing {
                swipe.set(Swipe::None);
            }
            return;
        };
        let speed = f64::from(by) / (e.time_stamp() - started.get_value()).max(1.0);
        if by < 140 && !(by > 40 && speed > 0.5) {
            return swipe.set(Swipe::None);
        }
        swipe.set(Swipe::Closing);
        spawn_local(async move {
            TimeoutFuture::new(200).await;
            // Unless it was closed some other way, and maybe another one opened, meanwhile.
            if swipe.try_get_untracked().is_some() {
                dismiss();
            }
        });
    };
    view! {
        <div class="scrim" class:over=over on:click=close></div>
        <section
            class="sheet"
            class:full=full
            class:over=over
            class:swipes=swipes
            class:dragging=move || matches!(swipe.get(), Swipe::Dragging { .. })
            style:transform=move || match swipe.get() {
                Swipe::Dragging { by, .. } => format!("translateY({by}px)"),
                Swipe::Closing => "translateY(100%)".into(),
                _ => String::new(),
            }
            role="dialog"
            aria-modal="true"
            aria-label=label
            on:touchstart=move |e| {
                started.set_value(e.time_stamp());
                touch_start(e)
            }
            on:touchmove=touch_move
            on:touchend=touch_end
            on:touchcancel=move |_| swipe.set(Swipe::None)
        >
            {swipes.then(|| view! { <div class="handle"></div> })}
            <header class="sheet-head">
                <h2>{title}</h2>
                <button class="ghost round" aria-label=app.t("Tutup", "Close") on:click=close>
                    {icon(Icon::Close)}
                </button>
            </header>
            <div class="sheet-body" node_ref=body>
                {children()}
            </div>
        </section>
    }
}

/// Progress of swiping a sheet away.
#[derive(Clone, Copy, PartialEq)]
enum Swipe {
    None,
    /// Finger down, direction not known yet.
    Touched {
        x: i32,
        y: i32,
    },
    Dragging {
        from: i32,
        by: i32,
    },
    Closing,
}

#[component]
pub fn Empty(glyph: Icon, title: &'static str, hint: &'static str) -> impl IntoView {
    view! {
        <div class="empty">
            {icon(glyph)} <b>{title}</b> <p>{hint}</p>
        </div>
    }
}

/// A row of mutually exclusive options.
#[component]
pub fn Segmented<T>(
    options: Vec<(T, &'static str)>,
    #[prop(into)] selected: Signal<T>,
    on_pick: impl Fn(T) + Copy + Send + Sync + 'static,
) -> impl IntoView
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    view! {
        <div class="segmented">
            {options
                .into_iter()
                .map(|(value, label)| {
                    view! {
                        <button
                            type="button"
                            class:on=move || selected.get() == value
                            aria-pressed=move || (selected.get() == value).to_string()
                            on:click=move |_| on_pick(value)
                        >
                            {label}
                        </button>
                    }
                })
                .collect_view()}
        </div>
    }
}
