//! Name + audio form, used for both sound effects and announcement recordings.
//! Audio comes from a file or straight from the microphone.

use super::{
    app,
    parts::{clock, icon, Icon},
};
use crate::{app::now, bridge};
use leptos::{prelude::*, task::spawn_local};
use std::time::Duration;
use web_sys::Blob;

const MAX_BYTES: f64 = 20.0 * 1024.0 * 1024.0;

#[component]
pub fn Capture(on_save: impl Fn(String, Blob) + Copy + Send + Sync + 'static) -> impl IntoView {
    let app = app();
    let name = RwSignal::new(String::new());
    let audio = RwSignal::new_local(None::<Blob>);
    // Start time while the microphone is running.
    let since = RwSignal::new(None::<f64>);
    let elapsed = RwSignal::new(0.0);
    let file_input = NodeRef::<leptos::html::Input>::new();

    if let Ok(timer) = set_interval_with_handle(
        move || {
            if let Some(t) = since.get_untracked() {
                elapsed.set((now() - t) / 1000.0);
            }
        },
        Duration::from_millis(250),
    ) {
        on_cleanup(move || timer.clear());
    }
    // Closing the sheet mid-recording must release the microphone.
    on_cleanup(move || {
        if since.get_untracked().is_some() {
            spawn_local(async { drop(bridge::rec_stop().await) });
        }
    });

    let record = move |_| {
        spawn_local(async move {
            if since.get_untracked().is_some() {
                let blob = bridge::rec_stop().await;
                since.set(None);
                audio.set(blob);
            } else if bridge::rec_start().await.is_ok() {
                audio.set(None);
                elapsed.set(0.0);
                since.set(Some(now()));
            } else {
                app.error(app.t(
                    "Mikrofon tidak bisa dibuka. Izinkan akses mikrofon untuk aplikasi ini.",
                    "Can't open the microphone. Allow microphone access for this app.",
                ));
            }
        });
    };
    let pick = move |_| {
        let Some(file) = file_input.get_untracked().and_then(|i| i.files()?.get(0)) else { return };
        if !file.type_().starts_with("audio/") {
            return app.error(app.t("Pilih berkas audio (MP3, WAV, OGG)", "Choose an audio file (MP3, WAV, OGG)"));
        }
        if file.size() > MAX_BYTES {
            return app.error(app.t("Berkas terlalu besar, maksimal 20 MB", "That file is too big, 20 MB at most"));
        }
        if name.with_untracked(String::is_empty) {
            let stem = file.name();
            name.set(stem.rsplit_once('.').map_or(stem.as_str(), |(s, _)| s).to_owned());
        }
        audio.set(Some(file.into()));
    };

    view! {
        <label class="field">
            <span>{app.t("Nama", "Name")}</span>
            <input
                type="text"
                maxlength="60"
                placeholder=app.t("Contoh: Bel masuk", "e.g. Arrival chime")
                bind:value=name
            />
        </label>
        <div class="capture">
            <button type="button" class="source" class:live=move || since.get().is_some() on:click=record>
                {move || icon(if since.get().is_some() { Icon::Stop } else { Icon::Mic })}
                <b>
                    {move || {
                        if since.get().is_some() {
                            clock(elapsed.get())
                        } else {
                            app.t("Rekam", "Record").into()
                        }
                    }}
                </b>
                <small>
                    {move || {
                        if since.get().is_some() {
                            app.t("Ketuk untuk berhenti", "Tap to stop")
                        } else {
                            app.t("Dari mikrofon", "From the microphone")
                        }
                    }}
                </small>
            </button>
            <label class="source" class:off=move || since.get().is_some()>
                {icon(Icon::Upload)}
                <b>{app.t("Unggah", "Upload")}</b>
                <small>{app.t("MP3, WAV, OGG", "MP3, WAV, OGG")}</small>
                <input node_ref=file_input type="file" accept="audio/*" on:change=pick />
            </label>
        </div>
        {move || {
            audio
                .get()
                .map(|blob| view! { <audio class="preview" controls src=bridge::object_url(&blob)></audio> })
        }}
        <button
            class="primary wide"
            disabled=move || audio.with(Option::is_none) || name.with(|n| n.trim().is_empty())
            on:click=move |_| {
                if let Some(blob) = audio.get_untracked() {
                    on_save(name.get_untracked().trim().to_owned(), blob);
                    name.set(String::new());
                    audio.set(None);
                }
            }
        >
            {app.t("Simpan", "Save")}
        </button>
    }
}
