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

// ---------- YouTube ----------
let yt = null;
let ytReady = false;
let queued = null; // load requested before the player was ready
let volume = 100;

export function ytInit(onState, onError) {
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
        onStateChange: (e) => onState(e.data),
        onError: (e) => onError(e.data),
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
export function ytLoad(id, start, play) {
  queued = ytReady ? null : [id, start, play];
  if (!ytReady) return;
  const what = { videoId: id, startSeconds: start };
  play ? yt.loadVideoById(what) : yt.cueVideoById(what);
}
export function ytPlay() {
  if (ytReady) yt.playVideo();
  else if (queued) queued[2] = true;
}
export function ytPause() {
  if (ytReady) yt.pauseVideo();
  else if (queued) queued[2] = false;
}
export function ytStop() {
  queued = null;
  if (ytReady) yt.stopVideo();
}
export function ytSeek(t) { if (ytReady) yt.seekTo(t, true); }
export function ytVolume(v) { volume = v; if (ytReady) yt.setVolume(v); }
export function ytTime() { return (ytReady && yt.getCurrentTime?.()) || 0; }
export function ytDuration() { return (ytReady && yt.getDuration?.()) || 0; }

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
  if (window.MarukaNative) window.MarukaNative.onmessage = (e) => onAction(e.data);
  if (!("mediaSession" in navigator)) return;
  for (const a of ["play", "pause", "nexttrack", "previoustrack"]) {
    try { navigator.mediaSession.setActionHandler(a, () => onAction(a)); } catch {}
  }
}
// A silent loop owned by this page keeps lock-screen controls attached to the app
// rather than to the embedded player.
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
  isPlaying ? silence.play().catch(() => {}) : silence.pause();
  if (!("mediaSession" in navigator)) return;
  navigator.mediaSession.metadata = new MediaMetadata({
    title: title || "Maruka Announcer", artist, album: "Maruka Announcer", artwork: [{ src: new URL(art || "/icon.png", location.href).href }],
  });
  navigator.mediaSession.playbackState = isPlaying ? "playing" : "paused";
}
