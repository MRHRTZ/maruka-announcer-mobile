// Thin glue over browser-only APIs (YouTube IFrame player, <audio>, IndexedDB,
// microphone, media session). All decisions are made in Rust.

// ---------- Backend: Tauri commands in the app, HTTP on the web ----------
export async function backend(cmd, arg, value) {
  if (window.__TAURI__) {
    try {
      return JSON.stringify(await window.__TAURI__.core.invoke(cmd, { [arg]: value }));
    } catch (e) {
      throw JSON.stringify(typeof e === "string" ? e : "unavailable");
    }
  }
  let res;
  try {
    res = await fetch(`/api/${cmd}?${new URLSearchParams({ [arg]: value })}`);
  } catch {
    throw '"unavailable"';
  }
  const body = await res.text();
  if (!res.ok) throw body;
  return body;
}

// ---------- Song player ----------
// On Android, songs play as audio in the native app (PlaybackService / NativeAudio.kt), which
// keeps going whatever the page is doing. The YouTube embed is only used for showing the video
// (the "Play video" setting) and in a browser. Both report the YouTube player's state numbers:
// 0 ended, 1 playing, 2 paused, 3 buffering, 5 ready and waiting.
let videoOn = false; // the setting: show the video, so use the embed
let cbState = () => {};
let cbError = () => {};
let actionCb = () => {};
let last = null; // the song most recently loaded: { id, start, play }
let nowPlaying = false;
let volume = 100;

const nativeOn = () => !!window.MarukaNative && !videoOn;
export function hasNative() { return !!window.MarukaNative; }
const tell = (cmd) => window.MarukaNative.postMessage(JSON.stringify(cmd));

// Messages from Android: JSON for the player, a plain word for a notification button.
let nTime = 0;
let nDur = 0;
function hook() {
  if (!window.MarukaNative) return;
  window.MarukaNative.onmessage = (e) => {
    if (typeof e.data !== "string" || e.data[0] !== "{") return actionCb(e.data);
    const m = JSON.parse(e.data);
    if (m.e === "time") { nTime = m.t; nDur = m.d; }
    else if (m.e === "state") state(m.s);
    else if (m.e === "error") cbError(m.c);
  };
}
function state(s) {
  if (s === 1) nowPlaying = true;
  else if (s === 0 || s === 2) nowPlaying = false;
  cbState(s);
}

// ---- The YouTube embed ----
let yt = null;
let ytReady = false;
let ytLoading = false;
let queued = null; // load requested before the player was ready

// ---- Background play, embed only ----
// Android's WebView pauses the video the moment the app leaves the screen (the page can't
// stop that). Left alone, the app would read it as "paused from outside", and then pause the
// player again when it resumed by itself. So a pause that lands right after the page was
// hidden, and that we did not ask for, is swallowed and playback is resumed.
let hiddenAt = -1e9;
let askedPauseAt = -1e9;
let wantPlaying = false;
const mark = () => { if (document.hidden) hiddenAt = performance.now(); };
document.addEventListener("visibilitychange", mark);
window.addEventListener("pagehide", () => { hiddenAt = performance.now(); });
window.addEventListener("blur", () => { hiddenAt = performance.now(); });
function systemPause(s) {
  if (s === 1) wantPlaying = true;
  if (s === 0) wantPlaying = false;
  if (s !== 2 || !wantPlaying) return false;
  const now = performance.now();
  if (now - askedPauseAt < 3000 || now - hiddenAt > 3000) return false;
  for (const wait of [0, 300, 1000, 2500]) {
    setTimeout(() => { if (ytReady && wantPlaying && yt.getPlayerState?.() !== 1) yt.playVideo(); }, wait);
  }
  return true;
}

function loadEmbed() {
  if (ytLoading) return;
  ytLoading = true;
  window.onYouTubeIframeAPIReady = () => {
    yt = new YT.Player("yt-player", {
      width: "100%",
      height: "100%",
      playerVars: { playsinline: 1, controls: 0, disablekb: 1, rel: 0, origin: location.origin },
      events: {
        onReady: () => {
          ytReady = true;
          yt.setVolume(volume);
          if (queued) ytLoad(...queued);
        },
        onStateChange: (e) => { if (!nativeOn() && !systemPause(e.data)) state(e.data); },
        onError: (e) => { if (!nativeOn()) cbError(e.data); },
      },
    });
  };
  const load = () => {
    const s = document.createElement("script");
    s.src = "https://www.youtube.com/iframe_api";
    // Started offline: keep trying until the network is back.
    s.onerror = () => { s.remove(); setTimeout(load, 5000); };
    document.head.append(s);
  };
  load();
}

export function ytInit(onState, onError) {
  cbState = onState;
  cbError = onError;
  hook();
  if (!nativeOn()) loadEmbed();
}

/** The "Play video" setting changed: carry on with the same song, in the other player. */
export function setVideo(on) {
  if (on === videoOn) return;
  const at = ytTime();
  const playing = nowPlaying;
  ytStop();
  videoOn = on;
  if (!nativeOn()) loadEmbed();
  if (last) ytLoad(last.id, at, playing);
}

export function ytLoad(id, start, play) {
  last = { id, start, play };
  if (nativeOn()) {
    nTime = start;
    nDur = 0;
    return tell({ cmd: "load", id, start, play });
  }
  queued = ytReady ? null : [id, start, play];
  if (!ytReady) return;
  const what = { videoId: id, startSeconds: start };
  play ? yt.loadVideoById(what) : yt.cueVideoById(what);
}
/** Tells the Android player which song comes next, so that it can look it up ahead of time. */
export function ytPrepare(id) {
  if (window.MarukaNative) tell({ cmd: "prepare", id });
}
export function ytPlay() {
  if (nativeOn()) return tell({ cmd: "play" });
  if (ytReady) yt.playVideo();
  else if (queued) queued[2] = true;
}
export function ytPause() {
  askedPauseAt = performance.now();
  wantPlaying = false;
  if (nativeOn()) return tell({ cmd: "pause" });
  if (ytReady) yt.pauseVideo();
  else if (queued) queued[2] = false;
}
export function ytStop() {
  queued = null;
  nowPlaying = false;
  if (window.MarukaNative) tell({ cmd: "stop" });
  if (ytReady) yt.stopVideo();
}
export function ytSeek(t) {
  if (nativeOn()) { nTime = t; return tell({ cmd: "seek", t }); }
  if (ytReady) yt.seekTo(t, true);
}
export function ytVolume(v) {
  volume = v;
  if (window.MarukaNative) tell({ cmd: "volume", v });
  if (ytReady) yt.setVolume(v);
}
export function ytTime() {
  return nativeOn() ? nTime : (ytReady && yt.getCurrentTime?.()) || 0;
}
export function ytDuration() {
  return nativeOn() ? nDur : (ytReady && yt.getDuration?.()) || 0;
}

// ---------- Announcement clips ----------
const clip = new Audio();
export function clipInit(onEnd, onError) {
  clip.onended = () => onEnd();
  clip.onerror = () => { if (clip.getAttribute("src")) onError(); };
}
export function clipPlay(url, vol) {
  clip.src = url;
  clip.volume = vol / 100;
  clip.play().catch((e) => { if (e.name === "NotAllowedError") clip.onerror(); });
}
export function clipResume() { clip.play().catch(() => {}); }
export function clipPause() { clip.pause(); }
export function clipStop() { clip.pause(); clip.removeAttribute("src"); }
export function clipVolume(v) { clip.volume = v / 100; }
export function clipTime() { return clip.currentTime || 0; }
export function clipDuration() { return Number.isFinite(clip.duration) ? clip.duration : 0; }

// ---------- Audio files (IndexedDB) ----------
let dbPromise = null;
const urls = new Map();
function store(mode, run) {
  dbPromise ??= new Promise((ok, fail) => {
    const r = indexedDB.open("maruka", 1);
    r.onupgradeneeded = () => r.result.createObjectStore("audio");
    r.onsuccess = () => ok(r.result);
    r.onerror = () => fail(r.error);
  });
  return dbPromise.then((db) => new Promise((ok, fail) => {
    const tx = db.transaction("audio", mode);
    const req = run(tx.objectStore("audio"));
    tx.oncomplete = () => ok(req?.result);
    tx.onerror = tx.onabort = () => fail(tx.error);
  }));
}
export async function filePut(key, blob) {
  await store("readwrite", (s) => s.put(blob, key));
  navigator.storage?.persist?.();
}
export async function fileUrl(key) {
  if (!urls.has(key)) {
    const blob = await store("readonly", (s) => s.get(key));
    if (!blob) throw "missing";
    urls.set(key, URL.createObjectURL(blob));
  }
  return urls.get(key);
}
/** Deletes every stored file whose key is not in the comma-separated list. */
export async function fileGc(keep) {
  const live = new Set(keep.split(","));
  const keys = await store("readonly", (s) => s.getAllKeys());
  await store("readwrite", (s) => { keys.filter((k) => !live.has(k)).forEach((k) => s.delete(k)); });
}
export function objectUrl(blob) { return URL.createObjectURL(blob); }

// ---------- Microphone ----------
let rec = null;
export async function recStart() {
  const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  const chunks = [];
  rec = new MediaRecorder(stream);
  rec.ondataavailable = (e) => chunks.push(e.data);
  rec.done = new Promise((ok) => {
    rec.onstop = () => {
      stream.getTracks().forEach((t) => t.stop());
      ok(new Blob(chunks, { type: rec.mimeType }));
    };
  });
  rec.start();
}
export async function recStop() {
  if (!rec) throw "idle";
  const { done } = rec;
  if (rec.state !== "inactive") rec.stop();
  rec = null;
  return done;
}

// ---------- System integration ----------
export function mediaInit(onAction) {
  // Android app: buttons of the media notification, see PlaybackService.kt.
  actionCb = onAction;
  hook();
  if (!("mediaSession" in navigator)) return;
  for (const a of ["play", "pause", "nexttrack", "previoustrack"]) {
    try { navigator.mediaSession.setActionHandler(a, () => onAction(a)); } catch {}
  }
}
// A silent loop owned by this page keeps lock-screen controls attached to the app
// rather than to the embedded player. Not in the Android app: it has its own media session, and
// Android turns the native player down ("ducks" it) each time the page starts a sound.
const silence = new Audio("data:audio/wav;base64,UklGRigAAABXQVZFZm10IBAAAAABAAEARKwAAIhYAQACABAAZGF0YQQAAAAAAA==");
silence.loop = true;
let lock = null;
let playing = false;
async function awake() {
  try {
    if (playing && !lock) {
      lock = await navigator.wakeLock.request("screen");
      lock.addEventListener("release", () => { lock = null; });
    } else if (!playing) {
      await lock?.release();
    }
  } catch {}
}
document.addEventListener("visibilitychange", () => { if (!document.hidden) awake(); });
/** An empty title means nothing is on deck. */
export function mediaUpdate(title, artist, art, isPlaying) {
  window.MarukaNative?.postMessage(JSON.stringify({ title, artist, playing: isPlaying, active: !!title }));
  playing = isPlaying;
  awake();
  isPlaying && !window.MarukaNative ? silence.play().catch(() => {}) : silence.pause();
  if (!("mediaSession" in navigator)) return;
  navigator.mediaSession.metadata = new MediaMetadata({
    title: title || "Maruka Announcer", artist, album: "Maruka Announcer", artwork: [{ src: new URL(art || "/icon.png", location.href).href }],
  });
  navigator.mediaSession.playbackState = isPlaying ? "playing" : "paused";
}


// ---------- Lyrics (LRCLIB: free, no key; synced lines when it has them) ----------
const lyricCache = new Map();
const tidy = (s) =>
  s
    .replace(/\s*[(\[][^)\]]*(official|video|audio|lyrics?|visuali[sz]er|\bmv\b|\bhd\b|4k|remaster)[^)\]]*[)\]]/gi, "")
    .replace(/\s*-\s*topic$/i, "")
    .trim();

function parseLrc(text) {
  const lines = [];
  for (const raw of text.split("\n")) {
    const stamps = [...raw.matchAll(/\[(\d+):(\d+(?:\.\d+)?)\]/g)];
    if (!stamps.length) continue;
    const words = raw.replace(/\[[^\]]*\]/g, "").trim();
    for (const m of stamps) lines.push([Number(m[1]) * 60 + Number(m[2]), words]);
  }
  return lines.sort((a, b) => a[0] - b[0]);
}

// Resolves to JSON {synced, lines:[[seconds|null, text]]}, or "" when there are none.
// Rejects when the service can't be reached (so the page can say so, and try again later).
export async function lyricsFetch(artist, title, duration) {
  const a = tidy(artist);
  const t = tidy(title);
  const key = `${a}\n${t}\n${Math.round(duration)}`;
  if (lyricCache.has(key)) return lyricCache.get(key);
  const get = async (path, params) => {
    const r = await fetch(`https://lrclib.net/api/${path}?${new URLSearchParams(params)}`);
    if (r.status === 404) return null;
    if (!r.ok) throw new Error("lyrics");
    return r.json();
  };
  const q = { artist_name: a, track_name: t };
  if (duration > 0) q.duration = Math.round(duration);
  let item = await get("get", q);
  if (!item) {
    const found = (await get("search", { artist_name: a, track_name: t })) || [];
    const near = (x) => !(duration > 0) || Math.abs(x.duration - duration) <= 6;
    item =
      found.find((x) => x.syncedLyrics && near(x)) ||
      found.find((x) => x.plainLyrics && near(x)) ||
      null;
  }
  let out = "";
  if (item && !item.instrumental) {
    const synced = item.syncedLyrics ? parseLrc(item.syncedLyrics) : [];
    if (synced.length) {
      out = JSON.stringify({ synced: true, lines: synced });
    } else if (item.plainLyrics) {
      out = JSON.stringify({ synced: false, lines: item.plainLyrics.split("\n").map((l) => [null, l.trim()]) });
    }
  }
  lyricCache.set(key, out);
  return out;
}

// Keep the line being sung in the middle of the lyrics box.
export function lyricsScroll() {
  setTimeout(() => {
    const box = document.querySelector(".lyrics");
    const on = box && box.querySelector(".on");
    if (on) box.scrollTo({ top: on.offsetTop - box.clientHeight / 2 + on.clientHeight / 2, behavior: "smooth" });
  }, 0);
}
