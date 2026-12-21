//! Home screen: the three announcement steps, emergency stop, and sound effects.

use super::{
    app,
    capture::Capture,
    parts::{icon, Empty, Icon, Segmented, SheetFrame},
};
use crate::{
    app::{App, ClipKind, Sheet},
    store::{Category, Sound},
};
use leptos::{prelude::*, task::spawn_local};
use maruka_core::Step;
use std::time::Duration;

#[component]
pub fn Broadcast() -> impl IntoView {
    let app = app();
    view! {
        <header class="home-head">
            <div>
                <p class="station">{move || app.settings.with(|s| s.station.clone())}</p>
                <Clock />
            </div>
            <SafeModeSwitch />
        </header>

        <ol class="route" class:locked=move || app.safe()>
            {Step::ALL.into_iter().map(|step| view! { <StepButton step /> }).collect_view()}
        </ol>

        <button class="emergency" on:click=move |_| app.emergency_stop()>
            {icon(Icon::Stop)}
            {app.t("Stop darurat", "Emergency stop")}
        </button>

        <Sounds />
    }
}

#[component]
fn Clock() -> impl IntoView {
    let read = || {
        let d = js_sys::Date::new_0();
        (d.get_hours(), d.get_minutes())
    };
    let time = RwSignal::new(read());
    if let Ok(timer) = set_interval_with_handle(
        move || {
            if time.get_untracked() != read() {
                time.set(read());
            }
        },
        Duration::from_secs(1),
    ) {
        on_cleanup(move || timer.clear());
    }
    view! { <p class="clock">{move || format!("{:02}:{:02}", time.get().0, time.get().1)}</p> }
}

#[component]
fn SafeModeSwitch() -> impl IntoView {
    let app = app();
    view! {
        <button
            class="safe"
            class:on=move || app.safe()
            role="switch"
            aria-checked=move || app.safe().to_string()
            on:click=move |_| {
                let on = !app.safe();
                app.set_safe_mode(on);
                app.say(
                    if on {
                        app.t("Mode aman aktif: langkah harus berurutan", "Safe mode on: steps go in order")
                    } else {
                        app.t("Mode aman mati: semua langkah terbuka", "Safe mode off: every step is open")
                    },
                );
            }
        >
            {move || icon(if app.safe() { Icon::Lock } else { Icon::Unlock })}
            {app.t("Mode aman", "Safe mode")}
        </button>
    }
}

#[component]
fn StepButton(step: Step) -> impl IntoView {
    let app = app();
    let on_air = Memo::new(move |_| app.clip.with(|c| c.as_ref().is_some_and(|c| c.kind == ClipKind::Step(step))));
    let open = Memo::new(move |_| !app.safe() || app.step.get() == step);
    let progress = move || {
        if on_air.get() && app.duration.get() > 0.0 {
            app.position.get() / app.duration.get() * 100.0
        } else {
            0.0
        }
    };
    view! {
        <li class="stop" class:open=move || open.get() class:air=move || on_air.get()>
            <span class="node">{step.index() + 1}</span>
            <button
                class="step"
                aria-disabled=move || (!open.get()).to_string()
                on:click=move |_| {
                    if open.get_untracked() {
                        app.announce(step);
                    } else {
                        app.say(app.t("Ikuti urutan langkah, atau matikan mode aman", "Follow the order, or turn safe mode off"));
                    }
                }
            >
                <span class="fill" style:width=move || format!("{}%", progress())></span>
                <span class="step-text">
                    <b>{app.step_name(step)}</b>
                    <small>
                        {move || {
                            if on_air.get() {
                                app.t("Sedang mengudara", "On air").to_string()
                            } else {
                                app.recordings
                                    .with(|r| r.active(step).map(|r| r.name.clone()))
                                    .unwrap_or_else(|| app.t("Belum ada rekaman", "No recording yet").into())
                            }
                        }}
                    </small>
                </span>
                {move || icon(
                    if on_air.get() {
                        Icon::Broadcast
                    } else if open.get() {
                        Icon::Play
                    } else {
                        Icon::Lock
                    },
                )}
            </button>
        </li>
    }
}

fn category_icon(c: Category) -> Icon {
    match c {
        Category::Information => Icon::Info,
        Category::Warning => Icon::Alert,
        Category::Announcement => Icon::Bell,
        Category::Custom => Icon::Mic,
    }
}

fn category_name(app: App, c: Category) -> &'static str {
    match c {
        Category::Information => app.t("Informasi", "Information"),
        Category::Warning => app.t("Peringatan", "Warning"),
        Category::Announcement => app.t("Pengumuman", "Announcement"),
        Category::Custom => app.t("Lainnya", "Custom"),
    }
}

#[component]
fn Sounds() -> impl IntoView {
    let app = app();
    let editing = RwSignal::new(false);
    let filter = RwSignal::new(None::<Category>);
    let shown = move || {
        let f = filter.get();
        app.sounds.with(|all| all.iter().filter(|s| f.is_none_or(|f| s.category == f)).cloned().collect::<Vec<_>>())
    };
    let none_yet = Memo::new(move |_| app.sounds.with(Vec::is_empty));
    view! {
        <section class="block">
            <header class="block-head">
                <h2>{app.t("Efek suara", "Sound effects")}</h2>
                <Show when=move || !none_yet.get()>
                    <button class="text" on:click=move |_| editing.update(|e| *e = !*e)>
                        {move || if editing.get() { app.t("Selesai", "Done") } else { app.t("Ubah", "Edit") }}
                    </button>
                </Show>
                <button class="tonal small" on:click=move |_| app.sheet.set(Some(Sheet::AddSound))>
                    {icon(Icon::Plus)}
                    {app.t("Tambah", "Add")}
                </button>
            </header>
            <Show
                when=move || !none_yet.get()
                fallback=move || {
                    view! {
                        <Empty
                            glyph=Icon::Bell
                            title=app.t("Belum ada efek suara", "No sound effects yet")
                            hint=app.t("Rekam suara atau unggah bel, lalu putar dengan satu ketukan.", "Record your voice or upload a chime, then play it with one tap.")
                        />
                    }
                }
            >
                <div class="chips">
                    {std::iter::once(None)
                        .chain(Category::ALL.into_iter().map(Some))
                        .map(|c| {
                            view! {
                                <button class="chip" class:on=move || filter.get() == c on:click=move |_| filter.set(c)>
                                    {c.map_or_else(|| app.t("Semua", "All"), |c| category_name(app, c))}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>
                <div class="sounds">
                    <For each=shown key=|s| s.id let(sound)>
                        <SoundTile sound editing />
                    </For>
                </div>
            </Show>
        </section>
    }
}

#[component]
fn SoundTile(sound: Sound, editing: RwSignal<bool>) -> impl IntoView {
    let app = app();
    let id = sound.id;
    let on_air = move || app.clip.with(|c| c.as_ref().is_some_and(|c| c.kind == ClipKind::Sound(id)));
    let name = sound.name.clone();
    let glyph = category_icon(sound.category);
    view! {
        <button
            class="sound"
            class:air=on_air
            class:editing=move || editing.get()
            on:click=move |_| {
                if editing.get_untracked() { app.delete_sound(id) } else { app.play_sound(sound.clone()) }
            }
        >
            {move || icon(if editing.get() { Icon::Trash } else { glyph })}
            <span>{name}</span>
        </button>
    }
}

#[component]
pub fn AddSound() -> impl IntoView {
    let app = app();
    let category = RwSignal::new(Category::Custom);
    view! {
        <SheetFrame title=app.t("Tambah efek suara", "Add sound effect")>
            <div class="field">
                <span>{app.t("Kategori", "Category")}</span>
                <Segmented
                    options=Category::ALL.into_iter().map(|c| (c, category_name(app, c))).collect()
                    selected=category
                    on_pick=move |c| category.set(c)
                />
            </div>
            <Capture on_save=move |name, blob| {
                spawn_local(async move {
                    if app.add_sound(name, category.get_untracked(), blob).await {
                        app.sheet.set(None);
                    }
                })
            } />
        </SheetFrame>
    }
}
