use super::{
    app,
    capture::Capture,
    parts::{icon, Empty, Icon, Segmented, SheetFrame},
};
use crate::{
    app::{App, Sheet},
    store::{Accent, Appearance, AudioFile, Event, Lang, LogEntry, Settings},
};
use leptos::{prelude::*, task::spawn_local};
use maruka_core::Step;

/// `- value +` control.
#[component]
fn Stepper(
    label: &'static str,
    hint: &'static str,
    #[prop(into)] value: Signal<String>,
    on_step: impl Fn(f64) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let app = app();
    view! {
        <div class="setting">
            <span class="info">
                <b>{label}</b>
                <small>{hint}</small>
            </span>
            <span class="stepper" role="group" aria-label=label>
                <button aria-label=app.t("Kurangi", "Decrease") on:click=move |_| on_step(-1.0)>"−"</button>
                <output>{value}</output>
                <button aria-label=app.t("Tambah", "Increase") on:click=move |_| on_step(1.0)>"+"</button>
            </span>
        </div>
    }
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let app = app();
    let get = move |f: fn(&Settings) -> f64| move || app.settings.with(f);
    let seconds =
        move |f: fn(&Settings) -> f64| Signal::derive(move || format!("{:.1} {}", get(f)(), app.t("dtk", "s")));
    view! {
        <h1>{app.t("Pengaturan", "Settings")}</h1>

        <section class="card">
            <label class="field">
                <span>{app.t("Nama stasiun", "Station name")}</span>
                <input
                    type="text"
                    maxlength="60"
                    prop:value=move || app.settings.with(|s| s.station.clone())
                    on:change:target=move |e| {
                        let name = e.target().value().trim().to_owned();
                        if !name.is_empty() {
                            app.settings.update(|s| s.station = name);
                        }
                    }
                />
            </label>
            <button class="setting" role="switch" aria-checked=move || app.safe().to_string()
                on:click=move |_| app.set_safe_mode(!app.safe())>
                <span class="info">
                    <b>{app.t("Mode aman", "Safe mode")}</b>
                    <small>
                        {app.t(
                            "Langkah harus berurutan. Antrean dan posisi lagu terkunci.",
                            "Steps go in order. The queue and song position are locked.",
                        )}
                    </small>
                </span>
                <span class="switch" class:on=move || app.safe()></span>
            </button>
        </section>

        <h2 class="group">{app.t("Rekaman pengumuman", "Announcement recordings")}</h2>
        <section class="card">
            {Step::ALL
                .into_iter()
                .map(|step| {
                    view! {
                        <button class="setting" on:click=move |_| app.sheet.set(Some(Sheet::Recordings(step)))>
                            <span class="node">{step.index() + 1}</span>
                            <span class="info">
                                <b>{app.step_name(step)}</b>
                                <small>
                                    {move || {
                                        app.recordings
                                            .with(|r| r.active(step).map(|r| r.name.clone()))
                                            .unwrap_or_else(|| app.t("Belum ada rekaman", "No recording yet").into())
                                    }}
                                </small>
                            </span>
                            {icon(Icon::ChevronRight)}
                        </button>
                    }
                })
                .collect_view()}
        </section>

        <h2 class="group">{app.t("Musik", "Music")}</h2>
        <section class="card">
            <Stepper
                label=app.t("Lagu serupa otomatis", "Automatic similar songs")
                hint=app.t("Ditambahkan saat antrean hampir habis", "Added when the queue is nearly empty")
                value=Signal::derive(move || match app.settings.with(|s| s.recommendations) {
                    0 => app.t("Mati", "Off").into(),
                    n => n.to_string(),
                })
                on_step=move |d| {
                    app.settings.update(|s| s.recommendations = (s.recommendations as f64 + d).clamp(0.0, 20.0) as usize)
                }
            />
            <Show when=move || crate::bridge::has_native()>
                <button
                    class="setting"
                    role="switch"
                    aria-checked=move || app.settings.with(|s| s.video).to_string()
                    on:click=move |_| app.settings.update(|s| s.video = !s.video)
                >
                    <span class="info">
                        <b>{app.t("Putar video", "Play video")}</b>
                        <small>
                            {app.t(
                                "Mati: hanya audio, tetap berjalan di latar belakang. Nyala: video tampil di pemutar.",
                                "Off: audio only, keeps playing in the background. On: the video shows in the player.",
                            )}
                        </small>
                    </span>
                    <span class="switch" class:on=move || app.settings.with(|s| s.video)></span>
                </button>
            </Show>
            <Stepper
                label="Fade in"
                hint=app.t("Saat musik mulai lagi", "When music comes back")
                value=seconds(|s| s.fade_in)
                on_step=move |d| app.settings.update(|s| s.fade_in = (s.fade_in + d * 0.5).clamp(0.0, 10.0))
            />
            <Stepper
                label="Fade out"
                hint=app.t("Saat musik dijeda atau diganti pengumuman", "When music pauses or an announcement starts")
                value=seconds(|s| s.fade_out)
                on_step=move |d| app.settings.update(|s| s.fade_out = (s.fade_out + d * 0.5).clamp(0.0, 10.0))
            />
        </section>

        <h2 class="group">{app.t("Tampilan", "Appearance")}</h2>
        <section class="card">
            <div class="field">
                <span>{app.t("Mode", "Mode")}</span>
                <Segmented
                    options=vec![
                        (Appearance::Auto, app.t("Otomatis", "Automatic")),
                        (Appearance::Light, app.t("Terang", "Light")),
                        (Appearance::Dark, app.t("Gelap", "Dark")),
                    ]
                    selected=Signal::derive(move || app.settings.with(|s| s.appearance))
                    on_pick=move |a| app.settings.update(|s| s.appearance = a)
                />
            </div>
            <div class="field">
                <span>{app.t("Warna", "Color")}</span>
                <div class="swatches">
                    {Accent::ALL
                        .into_iter()
                        .map(|a| {
                            view! {
                                <button
                                    class="swatch"
                                    data-accent=a.name()
                                    aria-label=a.name()
                                    aria-pressed=move || (app.settings.with(|s| s.accent) == a).to_string()
                                    on:click=move |_| app.settings.update(|s| s.accent = a)
                                >
                                    {icon(Icon::Check)}
                                </button>
                            }
                        })
                        .collect_view()}
                    // Any color: opens the system color picker.
                    <label
                        class="swatch custom"
                        data-accent="custom"
                        style:--c=move || app.settings.with(|s| s.custom_color.clone())
                        aria-pressed=move || (app.settings.with(|s| s.accent) == Accent::Custom).to_string()
                    >
                        <input
                            type="color"
                            aria-label=app.t("Warna pilihan sendiri", "Custom color")
                            prop:value=move || app.settings.with(|s| s.custom_color.clone())
                            on:input:target=move |e| {
                                let v = e.target().value();
                                app.settings
                                    .update(|s| {
                                        s.custom_color = v;
                                        s.accent = Accent::Custom;
                                    });
                            }
                        />
                        {icon(Icon::Check)}
                    </label>
                </div>
            </div>
            <div class="field">
                <span>{app.t("Bahasa", "Language")}</span>
                <Segmented
                    options=vec![(Lang::Id, "Indonesia"), (Lang::En, "English")]
                    selected=Signal::derive(move || app.settings.with(|s| s.lang))
                    on_pick=move |l| app.settings.update(|s| s.lang = l)
                />
            </div>
        </section>

        <section class="card">
            <button class="setting" on:click=move |_| app.sheet.set(Some(Sheet::History))>
                <span class="info">
                    <b>{app.t("Riwayat siaran", "Broadcast history")}</b>
                    <small>{app.t("Pengumuman dan efek suara yang sudah diputar", "Announcements and sounds that were played")}</small>
                </span>
                {icon(Icon::ChevronRight)}
            </button>
        </section>
        <p class="about">
            {icon(Icon::Train)}
            {format!("Maruka Announcer {} · ", env!("CARGO_PKG_VERSION"))}
            {app.t("data tersimpan di perangkat ini", "data stays on this device")}
        </p>
    }
}

#[component]
pub fn Recordings(step: Step) -> impl IntoView {
    let app = app();
    let items = move || {
        app.recordings.with(|r| {
            let active = r.active[step.index()];
            r.items.iter().rev().filter(|r| r.step == step).map(|r| (r.clone(), r.id == active)).collect::<Vec<_>>()
        })
    };
    view! {
        <SheetFrame title=app.step_name(step)>
            <Show
                when=move || !items().is_empty()
                fallback=move || {
                    view! {
                        <Empty
                            glyph=Icon::Mic
                            title=app.t("Belum ada rekaman", "No recordings yet")
                            hint=app.t("Rekam atau unggah audio di bawah.", "Record or upload audio below.")
                        />
                    }
                }
            >
                <ul class="rows versions">
                    <For each=items key=|(r, active)| (r.id, *active) let((rec, active))>
                        <li class="row">
                            <button
                                class="row-main"
                                aria-pressed=active.to_string()
                                on:click=move |_| app.recordings.update(|r| r.active[step.index()] = rec.id)
                            >
                                <span class="radio" class:on=active></span>
                                <span class="info">
                                    <b>{rec.name.clone()}</b>
                                    <small>
                                        {if active { app.t("Dipakai saat ini", "In use") } else { app.t("Ketuk untuk memakai", "Tap to use") }}
                                    </small>
                                </span>
                            </button>
                            {matches!(rec.file, AudioFile::Stored(_))
                                .then(|| {
                                    view! {
                                        <button
                                            class="ghost round"
                                            aria-label=app.t("Hapus rekaman", "Delete recording")
                                            on:click=move |_| app.delete_recording(rec.id)
                                        >
                                            {icon(Icon::Trash)}
                                        </button>
                                    }
                                })}
                        </li>
                    </For>
                </ul>
            </Show>
            <h3 class="group">{app.t("Rekaman baru", "New recording")}</h3>
            <Capture on_save=move |name, blob| {
                spawn_local(app.add_recording(step, name, blob));
            } />
        </SheetFrame>
    }
}

fn describe(app: App, e: &LogEntry) -> (Icon, String, String) {
    match e.event {
        Event::Announced(step) => (Icon::Broadcast, app.step_name(step).into(), e.name.clone()),
        Event::Sound => (Icon::Bell, e.name.clone(), app.t("Efek suara", "Sound effect").into()),
        Event::Emergency => (Icon::Stop, app.t("Stop darurat", "Emergency stop").into(), String::new()),
    }
}

#[component]
pub fn History() -> impl IntoView {
    let app = app();
    let locale = app.t("id-ID", "en-GB");
    let format = move |at: f64, options: &str| {
        let date = js_sys::Date::new(&at.into());
        let options = js_sys::JSON::parse(options).unwrap_or_default();
        String::from(date.to_locale_string(locale, &options))
    };
    view! {
        <SheetFrame title=app.t("Riwayat siaran", "Broadcast history")>
            {move || {
                let entries = app.log.get();
                if entries.is_empty() {
                    return view! {
                        <Empty
                            glyph=Icon::Broadcast
                            title=app.t("Belum ada siaran", "Nothing broadcast yet")
                            hint=app.t("Pengumuman yang diputar akan tercatat di sini.", "Announcements you play are listed here.")
                        />
                    }
                        .into_any();
                }
                let mut last_day = String::new();
                view! {
                    <ul class="rows log">
                        {entries
                            .iter()
                            .map(|e| {
                                let day = format(e.at, r#"{"weekday":"long","day":"numeric","month":"long"}"#);
                                let new_day = (day != last_day).then(|| day.clone());
                                last_day = day;
                                let (glyph, title, detail) = describe(app, e);
                                view! {
                                    {new_day.map(|d| view! { <li class="day">{d}</li> })}
                                    <li class="row">
                                        <span class="art glyph" class:danger=e.event == Event::Emergency>{icon(glyph)}</span>
                                        <span class="info">
                                            <b>{title}</b>
                                            <small>{detail}</small>
                                        </span>
                                        <time>{format(e.at, r#"{"hour":"2-digit","minute":"2-digit"}"#)}</time>
                                    </li>
                                }
                            })
                            .collect_view()}
                    </ul>
                }
                    .into_any()
            }}
        </SheetFrame>
    }
}
