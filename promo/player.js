// Preview player controller, asset & GPU layer pre-warmer, 16:9 viewport scaling, keyboard shortcuts, and ?render=1 mode.
import { CHAPTERS, DURATION, FORMAT_ICON_URLS } from "./data.js";
import { AudioEngine, BGM_EVENTS, BGM_TRACKS, SFX_EVENTS } from "./sfx.js";
import { initPromoTimeline } from "./timeline.js";

const params = new URLSearchParams(window.location.search);
const isRenderMode = params.get("render") === "1";
const initialBgmTrack = params.get("bgm") === "b" ? "b" : "a";

if (isRenderMode) {
  document.body.classList.add("is-render-mode");
}

const timeline = initPromoTimeline();
const audio = new AudioEngine(initialBgmTrack);

let currentTime = Number(params.get("t")) || 0;

window.DURATION = DURATION;
window.CHAPTERS = CHAPTERS;
window.SFX_EVENTS = SFX_EVENTS;
window.BGM_TRACKS = BGM_TRACKS;
window.BGM_EVENTS = audio.getActiveBgmEvents();
window.setBgmTrack = (track) => {
  audio.setTrack(track);
  window.BGM_EVENTS = audio.getActiveBgmEvents();
  updateTrackBtn();
};
window.renderAudioWavBase64 = (track = "a") => AudioEngine.renderOfflineWavBase64(DURATION, track, 48000);
window.seek = (t) => {
  currentTime = timeline.seek(t);
  updatePlayerUi(currentTime);
  return currentTime;
};
window.getState = () => ({
  time: currentTime,
  duration: DURATION,
  renderMode: isRenderMode,
});

const stageWrap = document.getElementById("stage-wrap");
function fitStage() {
  if (isRenderMode) {
    stageWrap.style.transform = "none";
    return;
  }
  const padY = 92;
  const padX = 24;
  const availW = Math.max(320, window.innerWidth - padX);
  const availH = Math.max(180, window.innerHeight - padY);
  const scale = Math.min(availW / 1920, availH / 1080);
  stageWrap.style.transform = `translateY(-26px) scale(${scale.toFixed(5)})`;
}
window.addEventListener("resize", fitStage);
fitStage();

const playBtn = document.getElementById("btn-play");
const bgmTrackBtn = document.getElementById("btn-bgm-track");
const bgmBtn = document.getElementById("btn-bgm");
const muteBtn = document.getElementById("btn-mute");
const timeReadout = document.getElementById("time-readout");
const scrubWrap = document.getElementById("scrub-track");
const scrubFill = document.getElementById("scrub-fill");
const scrubThumb = document.getElementById("scrub-thumb");
const chaptersRow = document.getElementById("chapter-pills");
const prewarmCover = document.getElementById("prewarm-cover");

const chapBtns = [];
for (const ch of CHAPTERS) {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "chapter-pill";
  btn.textContent = ch.label;
  btn.addEventListener("click", () => {
    setPlayhead(ch.start + 0.02, false);
    if (playing) audio.startFrom(playhead);
  });
  chaptersRow.appendChild(btn);
  chapBtns.push({ ch, btn });
}

function formatTime(sec) {
  const s = Math.max(0, Math.min(DURATION, sec));
  const mins = Math.floor(s / 60);
  const rem = s - mins * 60;
  return `${mins}:${rem < 10 ? "0" : ""}${rem.toFixed(1)}`;
}

function updatePlayerUi(t) {
  if (isRenderMode) return;
  const pct = (t / DURATION) * 100;
  scrubFill.style.width = `${pct.toFixed(3)}%`;
  scrubThumb.style.left = `${pct.toFixed(3)}%`;
  timeReadout.textContent = `${formatTime(t)} / ${formatTime(DURATION)}`;
  for (const { ch, btn } of chapBtns) {
    const active = t >= ch.start && (t < ch.end || (ch.end === DURATION && t <= DURATION));
    btn.classList.toggle("is-active", active);
  }
}

let playing = false;
let playhead = currentTime;
let lastRaf = 0;

function setPlayhead(nextT, fromLoop = false) {
  playhead = Math.max(0, Math.min(DURATION, nextT));
  currentTime = timeline.seek(playhead);
  updatePlayerUi(playhead);
  if (!fromLoop) {
    audio.reset(playhead);
  }
}

function setPlaying(next) {
  if (isRenderMode) return;
  if (next && playhead >= DURATION - 0.02) {
    setPlayhead(0, false);
  }
  playing = next;
  playBtn.textContent = playing ? "暂停" : "播放";
  if (playing) {
    audio.startFrom(playhead);
    lastRaf = performance.now();
    requestAnimationFrame(tick);
  } else {
    audio.stopAll();
  }
}

function tick(now) {
  if (!playing) return;
  const dt = Math.min(0.05, (now - lastRaf) / 1000);
  lastRaf = now;
  playhead += dt;
  if (playhead >= DURATION) {
    setPlayhead(DURATION, true);
    audio.update(DURATION, true);
    setPlaying(false);
    return;
  }
  currentTime = timeline.seek(playhead);
  updatePlayerUi(playhead);
  audio.update(playhead, true);
  requestAnimationFrame(tick);
}

playBtn.addEventListener("click", () => setPlaying(!playing));

function updateTrackBtn() {
  if (!bgmTrackBtn) return;
  bgmTrackBtn.textContent = audio.getTrack() === "b" ? "配乐 B（温润）" : "配乐 A（原版）";
}
updateTrackBtn();

if (bgmTrackBtn) {
  bgmTrackBtn.addEventListener("click", () => {
    const next = audio.getTrack() === "b" ? "a" : "b";
    audio.setTrack(next);
    window.BGM_EVENTS = audio.getActiveBgmEvents();
    updateTrackBtn();
    if (playing) audio.startFrom(playhead);
  });
}

let bgmMuted = false;
bgmBtn.addEventListener("click", () => {
  bgmMuted = !bgmMuted;
  audio.setBgmMuted(bgmMuted);
  bgmBtn.textContent = bgmMuted ? "音乐关" : "音乐开";
});

let muted = false;
muteBtn.addEventListener("click", () => {
  muted = !muted;
  audio.setMuted(muted);
  muteBtn.textContent = muted ? "已静音" : "声音开";
});

let scrubbing = false;
function scrubFromEvent(e) {
  const rect = scrubWrap.getBoundingClientRect();
  const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
  setPlayhead(ratio * DURATION, false);
}

scrubWrap.addEventListener("pointerdown", (e) => {
  scrubbing = true;
  scrubWrap.setPointerCapture(e.pointerId);
  scrubFromEvent(e);
});
scrubWrap.addEventListener("pointermove", (e) => {
  if (scrubbing) scrubFromEvent(e);
});
scrubWrap.addEventListener("pointerup", () => {
  scrubbing = false;
  if (playing) audio.startFrom(playhead);
});
scrubWrap.addEventListener("pointercancel", () => {
  scrubbing = false;
});

window.addEventListener("keydown", (e) => {
  if (isRenderMode) return;
  if (e.code === "Space") {
    e.preventDefault();
    setPlaying(!playing);
  } else if (e.code === "ArrowRight") {
    e.preventDefault();
    setPlayhead(playhead + 0.5, false);
    if (playing) audio.startFrom(playhead);
  } else if (e.code === "ArrowLeft") {
    e.preventDefault();
    setPlayhead(playhead - 0.5, false);
    if (playing) audio.startFrom(playhead);
  } else if (e.key === "m" || e.key === "M") {
    muted = !muted;
    audio.setMuted(muted);
    muteBtn.textContent = muted ? "已静音" : "声音开";
  }
});

// Preload all format PNGs, await font loading, and pre-rasterize every scene behind prewarm-cover
// so the very first playback has zero blank frames or lazy-decode flashes.
async function warmUpStage() {
  const withTimeout = (p, ms) => Promise.race([p, new Promise((r) => setTimeout(r, ms))]);
  const imgs = Array.from(document.querySelectorAll("#stage img"));
  const preloadUrls = FORMAT_ICON_URLS.map(
    (url) =>
      new Promise((resolve) => {
        const im = new Image();
        im.onload = () => (im.decode ? im.decode().then(resolve, resolve) : resolve());
        im.onerror = resolve;
        im.src = url;
      }),
  );
  const domImgDecodes = imgs.map((im) =>
    im.complete
      ? im.decode
        ? im.decode().catch(() => {})
        : Promise.resolve()
      : new Promise((resolve) => {
          im.addEventListener("load", () => (im.decode ? im.decode().then(resolve, resolve) : resolve()), { once: true });
          im.addEventListener("error", resolve, { once: true });
        }),
  );
  await withTimeout(
    Promise.all([...preloadUrls, ...domImgDecodes, document.fonts ? document.fonts.ready.catch(() => {}) : Promise.resolve()]),
    1500,
  );

  // Refresh multilingual glyph tiles once all system/custom fonts are ready
  timeline.rebuildGlyphBackdrop();

  // Step through representative frames of every scene & view mode to force glyph shaping and GPU texture upload
  const warmSamples = [5.8, 7.6, 10.6, 15.5, 16.5, 18.8, 22.2, 26.0, 27.2, 29.0, 35.5, 44.0, 50.8, 52.0, 53.1, 57.8, 60.5, 64.5, 67.0, 70.5, 74.0, 79.5, 84.5];
  for (const sampleT of warmSamples) {
    timeline.seek(sampleT);
    void stageWrap.offsetHeight;
  }

  // Restore exact initial frame
  setPlayhead(playhead, false);
  if (!isRenderMode) {
    await withTimeout(new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))), 200);
  }
  if (prewarmCover) {
    prewarmCover.classList.add("is-done");
  }
  window.__promoReady = true;
}

window.readyPromise = warmUpStage();
