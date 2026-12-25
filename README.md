# Maruka Announcer

Station announcements and waiting music on a phone. A Rust rewrite of the Laravel
`maruka-announcer`, designed for mobile. No login, no database, no server needed for
the Android app.

## What it does

- **Announce**: the three steps (start, end, departure). Music fades out and pauses
  before a clip airs. *Safe mode* enforces the order and locks the queue and song
  position. *Emergency stop* silences everything and clears the queue, with an undo.
- **Sound effects**: record or upload clips and play them with one tap. Music comes back
  by itself afterwards. After an announcement it stays paused, in case the operator
  is about to speak.
- **Music**: search YouTube Music with suggestions as you type. Tap a result to queue it,
  tap again to take it out; the ⋮ menu has a 30-second preview, play now, play next and
  add to playlist. Swipe the results down to close them. Reorder the queue by dragging,
  and have similar songs added when it runs low.
- **Playlists**: make your own, search YouTube's by text, or paste a link or ID (it must
  be Public or Unlisted).
- **Settings**: station name, recordings and their versions, fades, light/dark, color,
  Indonesian/English, broadcast history.

On Android, a media notification (`PlaybackService.kt`) keeps the app running with the
screen off or another app open, with play/pause and next buttons. Announcements and sound
effects are ordinary audio. On Android, songs play as audio only through a native ExoPlayer
(`NativeAudio.kt`), which keeps going in the background and with the screen off. The stream is
found with NewPipeExtractor and fetched the way YouTube's own clients do (per-client headers,
`range=` in the link). The **Play video** switch (Settings, or the camera button in the player)
shows YouTube's embedded player instead. That one pauses when the app is out of sight:
`MainActivity.kt` makes its frames report "visible", and `bridge.js` resumes the pause
Android's WebView forces (pauses you ask for still apply). In a browser, the video is always on.

The player can show lyrics (button in its header), fetched from [LRCLIB](https://lrclib.net): timed lines follow the song when available. Settings → Appearance also takes any color from a color picker.

All data stays on the device (localStorage, and IndexedDB for audio). Uninstalling the app
or clearing the browser's site data erases it.

Keyboard shortcuts on a computer: `F1` `F2` `F3` for the steps, `Esc` for emergency stop.

## Status

Version 2.0.1. The interface is tested in a phone-sized browser. Still to be checked on a
real phone: microphone recording, the on-screen keyboard and swiping. Background playback
was tested on a real phone.

## Layout

| Path | Contents |
| --- | --- |
| `crates/core` | Queue, playlist-link parsing, YouTube Music response parsing. No I/O |
| `crates/youtube` | YouTube Music client |
| `crates/server` | Small web server for the browser version |
| `ui` | Interface: Leptos, compiled to WebAssembly. `bridge.js` is the only JavaScript |
| `src-tauri` | Android (and desktop) app. `gen/android` is the Gradle project |

## Requirements

[Rust](https://rustup.rs), then:

```powershell
rustup target add wasm32-unknown-unknown aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install trunk tauri-cli --locked
```

For Android also JDK 17, the Android SDK and NDK, with `ANDROID_HOME` and `NDK_HOME` set.

## Android app

```powershell
cargo tauri android build --apk --target aarch64
```

The APK is written to
`src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release.apk`.

Without a signing key the build is signed with the local debug key: fine for installing
directly, not accepted by Google Play. To use your own key, create
`src-tauri/gen/android/keystore.properties` (ignored by git):

```properties
storeFile=C:/path/to/release.jks
keyAlias=maruka
password=...
```

An app signed with a different key can't update an installed one, and uninstalling erases
its data, so settle on a key before handing the app out.

## Browser version

```powershell
cd ui; trunk build --release; cd ..
cargo run --release -p maruka-server
```

Then open http://localhost:8080. Settings are environment variables:

- `MARUKA_ADDR`: address to listen on, default `127.0.0.1:8080`
- `MARUKA_DIST`: folder with the web build, default `ui/dist`
- `HTTPS_PROXY`: proxy for YouTube Music, if the server's IP is blocked

To use it from phones, put it behind a domain name with HTTPS. Opening it by IP address
(`http://192.168.1.5:8080`) doesn't work well: YouTube blocks many songs on such pages
(error 150), and browsers only allow the microphone over HTTPS. The Android app has
neither limit.

## Tests

```powershell
cargo test
cargo test -p maruka-youtube -- --ignored   # talks to the real YouTube Music
```

The YouTube Music endpoints are unofficial. If search or playlists stop working, run the
second command first: it tells you whether their format changed.
