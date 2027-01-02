// Crisp, upbeat, tactile 120 BPM (36 exact 2.0s bars = 72.0s) Marimba + Kalimba + Tight Funk Bass + Dry Percussion score & SFX.
// Shared deterministic event tables for Web Audio preview and Stage 2 48kHz WAV export.

// Live-typing soft keycap ticks for "FontFox 设计排版" (12 keystrokes starting at 18.15s, 0.095s apart)
const TYPING_SFX = Array.from({ length: 12 }, (_, i) => ({
  id: `s1-key-${i + 1}`,
  time: Number((18.15 + i * 0.095).toFixed(3)),
  type: "detent",
  gain: i === 7 ? 0.14 : 0.2,
  bright: 0.96 + (i % 4) * 0.055,
}));

// Live-typing soft keycap ticks for "FontFox 2026" inside Dark Viewer (12 keystrokes starting at 64.65s, 0.085s apart)
const VIEWER_TYPING_SFX = Array.from({ length: 12 }, (_, i) => ({
  id: `s4-key-${i + 1}`,
  time: Number((64.65 + i * 0.085).toFixed(3)),
  type: "detent",
  gain: i === 7 ? 0.14 : 0.2,
  bright: 0.98 + (i % 4) * 0.055,
}));

export const SFX_EVENTS = [
  // Intro (0.0 - 4.0s)
  { id: "intro-line", time: 0.36, type: "air", gain: 0.18 },

  // Legacy Windows Hook (4.0 - 8.5s)
  { id: "legacy-wipe", time: 4.0, type: "air", gain: 0.22 },
  { id: "legacy-c1", time: 4.26, type: "detent", gain: 0.19, bright: 0.95 },
  { id: "legacy-c2", time: 4.56, type: "detent", gain: 0.19, bright: 1.05 },
  { id: "legacy-pivot", time: 7.0, type: "whoosh", gain: 0.24 },

  // Trio Positioning Act (8.5 - 13.0s)
  { id: "trio-wipe", time: 8.5, type: "air", gain: 0.24 },
  { id: "trio-c1", time: 8.76, type: "detent", gain: 0.2, bright: 0.96 },
  { id: "trio-c2", time: 8.87, type: "detent", gain: 0.2, bright: 1.06 },
  { id: "trio-c3", time: 8.98, type: "detent", gain: 0.2, bright: 1.16 },
  { id: "trio-m-sw", time: 9.85, type: "detent", gain: 0.22, bright: 0.94 },
  { id: "trio-f2", time: 10.55, type: "detent", gain: 0.18, bright: 1.08 },
  { id: "trio-f3", time: 11.75, type: "detent", gain: 0.18, bright: 1.18 },

  // Beat Card 01 (13.0s) + Act I Fast 3-Views -> Typing -> Search -> Batch Delete (14.5 - 30.5s)
  { id: "beat-01", time: 13.0, type: "air", gain: 0.22 },
  { id: "s1-preview", time: 15.2, type: "click", gain: 0.44, bright: 1.06 },
  { id: "s1-grid", time: 16.1, type: "click", gain: 0.44, bright: 1.14 },
  { id: "s1-preview-back", time: 17.35, type: "click", gain: 0.42, bright: 1.04 },
  { id: "s1-text-open", time: 17.95, type: "click", gain: 0.4, bright: 1.12 },
  ...TYPING_SFX,
  { id: "s1-text-close", time: 20.18, type: "click", gain: 0.24, bright: 0.92 },
  { id: "s1-search-focus", time: 21.1, type: "click", gain: 0.36, bright: 1.06 },
  { id: "s1-search-k1", time: 21.3, type: "detent", gain: 0.22, bright: 1.02 },
  { id: "s1-search-k2", time: 21.48, type: "detent", gain: 0.22, bright: 1.1 },
  { id: "s1-search-clear", time: 23.85, type: "click", gain: 0.36, bright: 0.98 },
  { id: "s1-batch-1", time: 24.65, type: "detent", gain: 0.24, bright: 1.0 },
  { id: "s1-batch-2", time: 24.92, type: "detent", gain: 0.24, bright: 1.08 },
  { id: "s1-batch-3", time: 25.18, type: "detent", gain: 0.24, bright: 1.16 },
  { id: "s1-batch-menu", time: 25.55, type: "click", gain: 0.42, bright: 1.08 },
  { id: "s1-batch-del-open", time: 26.4, type: "click", gain: 0.42, bright: 0.98 },
  { id: "s1-batch-del-confirm", time: 27.88, type: "click", gain: 0.46, bright: 1.12 },
  { id: "s1-batch-del-done", time: 28.05, type: "done", gain: 0.3 },

  // Beat Card 02 (30.5s) + Act II Open Detail -> Rapid 3-Font Preview -> Scroll -> Variable Font Focus (32.0 - 41.5s)
  { id: "beat-02", time: 29.5, type: "air", gain: 0.24 },
  { id: "s2-panel", time: 31.5, type: "click", gain: 0.42, bright: 1.04 },
  { id: "s2-pick-1", time: 32.35, type: "click", gain: 0.36, bright: 1.02 },
  { id: "s2-pick-2", time: 32.75, type: "click", gain: 0.36, bright: 1.08 },
  { id: "s2-pick-3", time: 33.15, type: "click", gain: 0.38, bright: 1.14 },
  { id: "s2-axes-open", time: 34.65, type: "click", gain: 0.4, bright: 1.1 },
  { id: "s2-d1", time: 35.25, type: "detent", gain: 0.2, bright: 0.98 },
  { id: "s2-d2", time: 35.55, type: "detent", gain: 0.2, bright: 1.05 },
  { id: "s2-d3", time: 35.9, type: "detent", gain: 0.2, bright: 1.12 },
  { id: "s2-d4", time: 36.5, type: "detent", gain: 0.19, bright: 1.06 },
  { id: "s2-d5", time: 36.85, type: "detent", gain: 0.19, bright: 0.98 },
  { id: "s2-d6", time: 37.15, type: "detent", gain: 0.19, bright: 0.92 },
  { id: "s2-d7", time: 37.75, type: "detent", gain: 0.2, bright: 1.04 },
  { id: "s2-d8", time: 38.15, type: "detent", gain: 0.2, bright: 1.12 },

  // Beat Card 03 (39.5s) + Act III Quick Toggle: 2 Singles + 1 Family (41.0 - 47.5s)
  { id: "beat-03", time: 39.5, type: "air", gain: 0.22 },
  { id: "s3-t1", time: 41.85, type: "switch-off", gain: 0.46 },
  { id: "s3-t2", time: 42.55, type: "switch-off", gain: 0.46 },
  { id: "s3-t3", time: 43.55, type: "switch-off", gain: 0.48 },

  // Beat Card 04 (47.5s) + Act IV Unhurried Drag (+1.0s) -> Visible List -> Explicit Click 安装 -> Progress -> Done (49.0 - 55.0s)
  { id: "beat-04", time: 47.5, type: "air", gain: 0.22 },
  { id: "s5-drop", time: 51.05, type: "click", gain: 0.4, bright: 0.98 },
  { id: "s5-launch", time: 51.07, type: "whoosh", gain: 0.24 },
  { id: "s5-install", time: 52.55, type: "click", gain: 0.46, bright: 1.08 },
  { id: "s5-done", time: 53.68, type: "done", gain: 0.34 },

  // Beat Card 05 Dark Mode Climax (55.0s) + Act V (57.0 - 76.0s)
  { id: "beat-05", time: 55.0, type: "whoosh", gain: 0.26 },
  { id: "s4-assoc", time: 58.4, type: "click", gain: 0.44, bright: 1.1 },
  { id: "s4-c1", time: 58.44, type: "detent", gain: 0.22, bright: 1.04 },
  { id: "s4-c2", time: 58.55, type: "detent", gain: 0.22, bright: 1.12 },
  { id: "s4-c3", time: 58.66, type: "detent", gain: 0.22, bright: 1.2 },
  { id: "s4-fmt-1", time: 60.5, type: "detent", gain: 0.16, bright: 0.96 },
  { id: "s4-fmt-2", time: 60.77, type: "detent", gain: 0.16, bright: 1.02 },
  { id: "s4-fmt-3", time: 61.04, type: "detent", gain: 0.16, bright: 1.08 },
  { id: "s4-fmt-4", time: 61.31, type: "detent", gain: 0.16, bright: 1.14 },
  { id: "s4-fmt-5", time: 61.58, type: "detent", gain: 0.16, bright: 1.2 },
  { id: "s4-fmt-6", time: 61.85, type: "detent", gain: 0.16, bright: 1.26 },
  { id: "s4-dbl-1", time: 62.8, type: "click", gain: 0.42, bright: 1.06 },
  { id: "s4-dbl-2", time: 62.98, type: "click", gain: 0.46, bright: 1.2 },
  { id: "s4-launch", time: 63.1, type: "whoosh", gain: 0.28 },
  { id: "s4-input-focus", time: 64.5, type: "click", gain: 0.36, bright: 1.06 },
  ...VIEWER_TYPING_SFX,
  { id: "s4-axes-open", time: 66.45, type: "click", gain: 0.4, bright: 1.12 },
  { id: "s4-vd1", time: 66.9, type: "detent", gain: 0.19, bright: 1.02 },
  { id: "s4-vd2", time: 67.2, type: "detent", gain: 0.19, bright: 1.12 },
  { id: "s4-vd3", time: 67.52, type: "detent", gain: 0.19, bright: 1.0 },
  { id: "s4-vd4", time: 67.82, type: "detent", gain: 0.19, bright: 0.92 },
  { id: "s4-vd5", time: 68.15, type: "detent", gain: 0.19, bright: 1.08 },
  { id: "s4-close-1", time: 68.65, type: "air", gain: 0.2 },
  { id: "s4-fnt-dbl-1", time: 70.0, type: "click", gain: 0.42, bright: 1.06 },
  { id: "s4-fnt-dbl-2", time: 70.18, type: "click", gain: 0.46, bright: 1.2 },
  { id: "s4-fnt-launch", time: 70.32, type: "whoosh", gain: 0.28 },
  { id: "s4-nav-1", time: 73.2, type: "click", gain: 0.42, bright: 1.04 },
  { id: "s4-nav-2", time: 73.72, type: "click", gain: 0.42, bright: 1.1 },
  { id: "s4-nav-3", time: 74.24, type: "click", gain: 0.42, bright: 1.16 },
  { id: "s4-nav-4", time: 74.76, type: "click", gain: 0.42, bright: 1.22 },
  { id: "s4-nav-5", time: 75.32, type: "click", gain: 0.42, bright: 1.02 },

  // Beat Card 06 (76.0s) + Act VI 4-Row Vertical Spec List (77.5 - 82.0s) & Act VII Outro (82.0 - 86.0s)
  { id: "beat-06", time: 76.0, type: "air", gain: 0.22 },
  { id: "s6-c1", time: 77.38, type: "detent", gain: 0.18, bright: 0.98 },
  { id: "s6-c2", time: 77.51, type: "detent", gain: 0.18, bright: 1.05 },
  { id: "s6-c3", time: 77.64, type: "detent", gain: 0.18, bright: 1.12 },
  { id: "s6-c4", time: 77.77, type: "detent", gain: 0.18, bright: 1.19 },
  { id: "s7-wipe", time: 82.0, type: "air", gain: 0.16 },
]
  .map((ev) => {
    // Intro extends +1.0s (4.0..34.0 -> +1.0s); Act II adds +1.0s for rapid font clicks (34.0+ -> +2.0s)
    if (ev.time < 4.0) return ev;
    const shift = ev.time < 34.0 ? 1.0 : 2.0;
    return { ...ev, time: Number((ev.time + shift).toFixed(3)) };
  })
  .sort((a, b) => a.time - b.time);

// Exact 120 BPM pocket: 1 beat = 0.5s, 1 bar = 2.0s, 16th = 0.125s, 36 bars = 72.0s
const BPM = 120;
const BEAT = 60 / BPM;
const BAR = BEAT * 4;
const STEP16 = BEAT / 4;

// Crisp modern Eb Major / C Minor pitch table (Hz)
const P = {
  C2: 65.41,
  D2: 73.42,
  Eb2: 77.78,
  F2: 87.31,
  G2: 98.0,
  Ab2: 103.83,
  Bb2: 116.54,
  C3: 130.81,
  D3: 146.83,
  Eb3: 155.56,
  F3: 174.61,
  G3: 196.0,
  Ab3: 207.65,
  Bb3: 233.08,
  C4: 261.63,
  D4: 293.66,
  Eb4: 311.13,
  F4: 349.23,
  G4: 392.0,
  Ab4: 415.3,
  Bb4: 466.16,
  C5: 523.25,
  D5: 587.33,
  Eb5: 622.25,
  F5: 698.46,
  G5: 783.99,
  Ab5: 830.61,
  Bb5: 932.33,
  C6: 1046.5,
  Eb6: 1244.51,
};

// Compact, tight-voiced marimba triads/7ths (never muddy!)
const CHORD = {
  Ebmaj7: { stab: [P.Eb4, P.G4, P.Bb4, P.D5], bass: P.Eb2, oct: P.Eb3, fifth: P.Bb2 },
  Cm9: { stab: [P.C4, P.Eb4, P.G4, P.D5], bass: P.C2, oct: P.C3, fifth: P.G2 },
  Abmaj7: { stab: [P.Ab3, P.C4, P.Eb4, P.G4], bass: P.Ab2 * 0.5, oct: P.Ab2, fifth: P.Eb2 },
  Bb6: { stab: [P.Bb3, P.D4, P.F4, P.G4], bass: P.Bb2 * 0.5, oct: P.Bb2, fifth: P.F2 },
  Fm9: { stab: [P.F3, P.Ab3, P.C4, P.G4], bass: P.F2, oct: P.F3, fifth: P.C3 },
  Gm7: { stab: [P.G3, P.Bb3, P.D4, P.F4], bass: P.G2, oct: P.G3, fifth: P.D3 },
};

// 44-bar upbeat crisp progression (0..43 -> 0.0..88.0s)
// mode: "intro" | "fresh" | "bounce" | "bridge" | "dark" | "wrap1" | "wrap2" | "tag" | "tail"
const BARS = [
  // Intro (0.0 - 6.0s, 3 bars)
  { c: CHORD.Ebmaj7, mode: "intro", hook: [P.Bb4, P.Eb5, P.G5, P.F5, P.Eb5] },
  { c: CHORD.Abmaj7, mode: "intro", hook: [P.G5, P.Eb5, P.Bb4, P.G5, P.F5] },
  { c: CHORD.Bb6, mode: "intro", hook: [P.F5, P.G5, P.Bb5, P.G5, P.F5] },
  // Legacy Hook (4.0 - 8.5s) + Trio (8.5 - 14.0s): 5 exact bars (4.0 - 14.0s)
  { c: CHORD.Cm9, mode: "bridge", hook: [P.G5, P.Eb5, P.D5, P.C5, P.Eb5] },
  { c: CHORD.Bb6, mode: "fresh", hook: [P.F5, P.G5, P.Bb5, P.C6, P.Bb5] },
  { c: CHORD.Ebmaj7, mode: "fresh", hook: [P.G5, P.Bb5, P.G5, P.Eb5, P.F5] },
  { c: CHORD.Cm9, mode: "fresh", hook: [P.G5, P.Eb5, P.D5, P.C5, P.Eb5] },
  { c: CHORD.Bb6, mode: "fresh", hook: [P.F5, P.G5, P.Bb5, P.G5, P.F5] },
  // Beat 01 + Act I Views, Typing, Search & Batch Delete (14.0 - 32.0s, 9 bars)
  { c: CHORD.Ebmaj7, mode: "bounce", hook: [P.Bb5, P.G5, P.F5, P.Eb5, P.G5] },
  { c: CHORD.Gm7, mode: "bounce", hook: [P.F5, P.D5, P.Bb4, P.D5, P.F5] },
  { c: CHORD.Abmaj7, mode: "bounce", hook: [P.G5, P.Eb5, P.C5, P.Eb5, P.G5] },
  { c: CHORD.Bb6, mode: "bounce", hook: [P.F5, P.G5, P.Bb5, P.C6, P.Bb5] },
  { c: CHORD.Cm9, mode: "bounce", hook: [P.G5, P.Eb5, P.G5, P.Bb5, P.G5] },
  { c: CHORD.Abmaj7, mode: "bounce", hook: [P.Eb5, P.G5, P.F5, P.Eb5, P.C5] },
  { c: CHORD.Ebmaj7, mode: "bounce", hook: [P.Bb5, P.G5, P.Eb5, P.G5, P.Bb5] },
  { c: CHORD.Fm9, mode: "bounce", hook: [P.Ab5, P.G5, P.F5, P.Eb5, P.F5] },
  { c: CHORD.Bb6, mode: "bounce", hook: [P.F5, P.D5, P.F5, P.G5, P.Bb5] },
  // Beat 02 + Act II Detail & Variable (32.0 - 42.0s, 5 bars)
  { c: CHORD.Abmaj7, mode: "fresh", hook: [P.G5, P.F5, P.Eb5, P.G5, P.Bb5] },
  { c: CHORD.Ebmaj7, mode: "fresh", hook: [P.Bb5, P.G5, P.Eb5, P.F5, P.G5] },
  { c: CHORD.Fm9, mode: "fresh", hook: [P.Ab5, P.G5, P.F5, P.Eb5, P.C5] },
  { c: CHORD.Bb6, mode: "fresh", hook: [P.F5, P.G5, P.Bb5, P.G5, P.F5] },
  { c: CHORD.Ebmaj7, mode: "bounce", hook: [P.G5, P.Bb5, P.C6, P.Bb5, P.G5] },
  // Beat 03 + Act III Toggle (42.0 - 50.0s, 4 bars)
  { c: CHORD.Cm9, mode: "bounce", hook: [P.Eb5, P.G5, P.Bb5, P.G5, P.Eb5] },
  { c: CHORD.Abmaj7, mode: "bounce", hook: [P.C5, P.Eb5, P.G5, P.Eb5, P.F5] },
  { c: CHORD.Ebmaj7, mode: "bounce", hook: [P.G5, P.F5, P.Eb5, P.Bb4, P.Eb5] },
  { c: CHORD.Bb6, mode: "bounce", hook: [P.F5, P.G5, P.Bb5, P.G5, P.F5] },
  // Beat 04 + Act IV Batch Install (50.0 - 56.0s, 3 bars) + Beat 05 Dark Bridge (56.0 - 58.0s, 1 bar)
  { c: CHORD.Abmaj7, mode: "bounce", hook: [P.Eb5, P.G5, P.Bb5, P.G5, P.F5] },
  { c: CHORD.Bb6, mode: "bounce", hook: [P.F5, P.G5, P.Bb5, P.C6, P.Bb5] },
  { c: CHORD.Cm9, mode: "bounce", hook: [P.Bb5, P.G5, P.Eb5, P.F5, P.G5] },
  { c: CHORD.Gm7, mode: "bridge", hook: [P.D5, P.F5, P.G5, P.Bb5, P.C6] },
  // Act V Dark Mode Viewer Climax (57.0 - 76.0s, 9 bars) + Beat 06 Pickup (76.0 - 78.0s, 1 bar)
  { c: CHORD.Cm9, mode: "dark", hook: [P.G5, P.Eb5, P.Bb5, P.G5, P.F5] },
  { c: CHORD.Abmaj7, mode: "dark", hook: [P.Eb5, P.G5, P.C6, P.Bb5, P.G5] },
  { c: CHORD.Fm9, mode: "dark", hook: [P.Ab5, P.G5, P.F5, P.Eb5, P.G5] },
  { c: CHORD.Gm7, mode: "dark", hook: [P.Bb5, P.G5, P.F5, P.D5, P.F5] },
  { c: CHORD.Cm9, mode: "dark", hook: [P.G5, P.Bb5, P.C6, P.Bb5, P.G5] },
  { c: CHORD.Abmaj7, mode: "dark", hook: [P.Eb5, P.G5, P.Bb5, P.G5, P.Eb5] },
  { c: CHORD.Fm9, mode: "dark", hook: [P.Ab5, P.F5, P.G5, P.Eb5, P.F5] },
  { c: CHORD.Cm9, mode: "dark", hook: [P.G5, P.Eb5, P.G5, P.Bb5, P.G5] },
  { c: CHORD.Bb6, mode: "dark", hook: [P.F5, P.G5, P.Bb5, P.C6, P.Bb5] },
  { c: CHORD.Abmaj7, mode: "fresh", hook: [P.G5, P.Eb5, P.G5, P.Bb5, P.G5] },
  // Act VI 4-Row Vertical List (78.0 - 82.0s) -> Act VII Outro (82.0 - 86.0s)
  { c: CHORD.Abmaj7, mode: "wrap1", hook: [P.G5, P.Eb5, P.G5, P.Bb5, P.G5] },
  { c: CHORD.Bb6, mode: "wrap2", hook: [P.F5, P.G5, P.Bb5, P.G5, P.F5] },
  { c: CHORD.Ebmaj7, mode: "tag", hook: [] },
  { c: CHORD.Ebmaj7, mode: "tail", hook: [] },
];

function buildScoreEvents() {
  const events = [];

  // Crisp short air lifts gluing major sections
  [5.35, 9.85, 15.85, 33.35, 58.0, 78.85].forEach((t) => {
    events.push({ kind: "swell", time: t, dur: t === 58.0 ? 1.0 : 0.65, gain: t === 58.0 ? 0.13 : 0.085 });
  });

  BARS.forEach((bar, barIdx) => {
    const t0 = barIdx * BAR;
    const { c, mode, hook } = bar;

    if (mode === "tail") {
      // Bar 36 (70.0 - 72.0s): clean silent tail after the 69.0s sparkle fades by ~71.1s
      return;
    }

    if (mode === "tag") {
      // Bar 35 (68.0 - 70.0s): Crisp iconic tech-brand rhythmic landing!
      // Beat 1 (68.0s): confident tonic marimba chord + clean bass + dry kick tap
      events.push({ kind: "kick", time: t0, gain: 0.24 });
      events.push({ kind: "funkbass", time: t0, freq: c.bass, dur: 0.9, gain: 0.24, punch: 0.7 });
      events.push({ kind: "marimba-chord", time: t0, freqs: c.stab, dur: 0.55, gain: 0.2, bright: 1.08 });
      // Crisp 3-note sonic-logo signature on tight rhythmic subdivisions (68.5s, 68.75s, 69.0s -> clean decay by 71.1s!)
      events.push({ kind: "kalimba", time: t0 + 0.5, freq: P.G5, dur: 0.45, gain: 0.13 });
      events.push({ kind: "kalimba", time: t0 + 0.75, freq: P.Bb5, dur: 0.48, gain: 0.135 });
      events.push({ kind: "kalimba", time: t0 + 1.0, freq: P.Eb6, dur: 1.65, gain: 0.15, sparkle: true });
      events.push({ kind: "marimba-chord", time: t0 + 1.0, freqs: [P.Eb4, P.G4, P.Bb4, P.F5], dur: 1.4, gain: 0.14, bright: 0.95 });
      return;
    }

    // Intro (Bars 1-2): Immediate crisp bouncy kalimba + soft marimba stabs + beat-4 snap pickup!
    if (mode === "intro") {
      [0, 6, 10].forEach((s, idx) => {
        events.push({
          kind: "marimba-chord",
          time: Number((t0 + s * STEP16).toFixed(4)),
          freqs: c.stab,
          dur: 0.22,
          gain: idx === 0 ? 0.16 : 0.11,
          bright: 0.96,
        });
      });
      events.push({ kind: "funkbass", time: t0, freq: c.bass, dur: 0.42, gain: 0.18, punch: 0.65 });
      events.push({ kind: "funkbass", time: t0 + STEP16 * 8, freq: c.fifth, dur: 0.36, gain: 0.15, punch: 0.6 });
      [0, 3, 6, 10, 12].forEach((s, i) => {
        events.push({
          kind: "kalimba",
          time: Number((t0 + s * STEP16).toFixed(4)),
          freq: hook[i % hook.length],
          dur: 0.24,
          gain: 0.1,
        });
      });
      for (let s = 0; s < 16; s += 2) {
        events.push({ kind: "hat", time: Number((t0 + s * STEP16).toFixed(4)), gain: s % 4 === 2 ? 0.036 : 0.018, open: false });
      }
      if (barIdx === 2) {
        events.push({ kind: "snap", time: t0 + STEP16 * 4, gain: 0.13 });
        events.push({ kind: "snap", time: t0 + STEP16 * 12, gain: 0.16 });
        events.push({ kind: "hat", time: t0 + STEP16 * 14, gain: 0.055, open: true });
      }
      return;
    }

    // Bridge (Bar 26, 50.0 - 52.0s): Crisp stripped-back percussion & climbing kalimba build into Dark Mode!
    if (mode === "bridge") {
      events.push({ kind: "kick", time: t0, gain: 0.28 });
      events.push({ kind: "funkbass", time: t0, freq: c.bass, dur: 0.55, gain: 0.24, punch: 0.8 });
      events.push({ kind: "marimba-chord", time: t0, freqs: c.stab, dur: 0.26, gain: 0.17, bright: 1.0 });
      events.push({ kind: "snap", time: t0 + STEP16 * 4, gain: 0.14 });
      events.push({ kind: "snap", time: t0 + STEP16 * 12, gain: 0.18 });
      events.push({ kind: "clave", time: t0 + STEP16 * 14, gain: 0.15 });
      [0, 3, 6, 10, 14].forEach((s, i) => {
        events.push({
          kind: "kalimba",
          time: Number((t0 + s * STEP16).toFixed(4)),
          freq: hook[i % hook.length],
          dur: 0.26,
          gain: 0.105 + i * 0.008,
        });
      });
      events.push({ kind: "hat", time: t0 + STEP16 * 14, gain: 0.068, open: true });
      return;
    }

    // Wrap Bars 33-34 (64.0 - 68.0s): Crisp upbeat wrap that hands off cleanly to the 68.0s tonic signature!
    if (mode === "wrap1" || mode === "wrap2") {
      const isW1 = mode === "wrap1";
      events.push({ kind: "kick", time: t0, gain: isW1 ? 0.28 : 0.22 });
      if (isW1) events.push({ kind: "kick", time: t0 + STEP16 * 8, gain: 0.24 });
      events.push({ kind: "snap", time: t0 + STEP16 * 4, gain: isW1 ? 0.16 : 0.13 });
      events.push({ kind: "snap", time: t0 + STEP16 * 12, gain: isW1 ? 0.17 : 0.14 });
      [0, 3, 6, 10].forEach((s, idx) => {
        if (!isW1 && s === 10) return;
        events.push({
          kind: "marimba-chord",
          time: Number((t0 + s * STEP16).toFixed(4)),
          freqs: c.stab,
          dur: 0.2,
          gain: idx === 0 ? 0.17 : 0.115,
          bright: 1.04,
        });
      });
      events.push({ kind: "funkbass", time: t0, freq: c.bass, dur: 0.36, gain: 0.22, punch: 0.85 });
      events.push({ kind: "funkbass", time: t0 + STEP16 * 6, freq: c.oct, dur: 0.22, gain: 0.16, punch: 0.8 });
      if (isW1) {
        events.push({ kind: "funkbass", time: t0 + STEP16 * 8, freq: c.fifth, dur: 0.32, gain: 0.19, punch: 0.8 });
      } else {
        // Crisp 2-note pickup into tonic Eb at 68.0s!
        events.push({ kind: "funkbass", time: t0 + STEP16 * 12, freq: c.bass, dur: 0.22, gain: 0.18, punch: 0.85 });
        events.push({ kind: "funkbass", time: t0 + STEP16 * 14, freq: P.D2, dur: 0.22, gain: 0.18, punch: 0.85 });
      }
      for (let s = 0; s < 16; s += 2) {
        if (!isW1 && s > 12) continue;
        events.push({ kind: "hat", time: Number((t0 + s * STEP16).toFixed(4)), gain: s % 4 === 2 ? 0.044 : 0.02, open: !isW1 && s === 12 });
      }
      [0, 3, 6, 10, 12].forEach((s, i) => {
        if (!isW1 && s >= 12) return;
        events.push({
          kind: "kalimba",
          time: Number((t0 + s * STEP16).toFixed(4)),
          freq: hook[i % hook.length],
          dur: 0.24,
          gain: 0.11,
        });
      });
      return;
    }

    // Active Crisp Commercial Groove ("fresh" | "bounce" | "dark")
    const isDark = mode === "dark";
    const isBounce = mode === "bounce";
    const kickG = isDark ? 0.34 : isBounce ? 0.3 : 0.27;
    const snapG = isDark ? 0.18 : 0.165;
    const bassG = isDark ? 0.27 : isBounce ? 0.24 : 0.21;

    // 1. Tight Dry Kick (Crisp 4-on-floor/syncopated commercial pulse)
    events.push({ kind: "kick", time: t0, gain: kickG });
    events.push({ kind: "kick", time: t0 + STEP16 * 8, gain: kickG * 0.94 });
    if (isBounce || isDark) {
      events.push({ kind: "kick", time: t0 + STEP16 * 10, gain: kickG * 0.56 });
    }
    if (isDark && barIdx % 2 === 1) {
      events.push({ kind: "kick", time: t0 + STEP16 * 14, gain: kickG * 0.5 });
    }

    // 2. Crisp Finger Snap on 2 & 4 + organic wood clave syncopation
    events.push({ kind: "snap", time: t0 + STEP16 * 4, gain: snapG });
    events.push({ kind: "snap", time: t0 + STEP16 * 12, gain: snapG * 1.06 });
    if (isBounce || isDark) {
      events.push({ kind: "clave", time: t0 + STEP16 * (barIdx % 2 === 0 ? 7 : 14), gain: isDark ? 0.13 : 0.1 });
    }

    // 3. Driving 16th Micro-Shaker / Closed Hat with upbeat bounce
    for (let s = 0; s < 16; s++) {
      if (s % 2 === 0 || s === 7 || s === 15) {
        const isUp8 = s % 4 === 2;
        const open = s === 14 && barIdx % 2 === 1;
        const g = open ? 0.062 : isUp8 ? (isDark ? 0.056 : 0.048) : 0.022;
        events.push({ kind: "hat", time: Number((t0 + s * STEP16).toFixed(4)), gain: g, open });
      }
    }

    // 4. Syncopated Woody Marimba Stabs (Zero sluggish sustain!)
    const stabSteps = isDark ? [0, 3, 6, 10, 14] : [0, 3, 6, 10, 12];
    stabSteps.forEach((s, i) => {
      events.push({
        kind: "marimba-chord",
        time: Number((t0 + s * STEP16).toFixed(4)),
        freqs: i % 2 === 0 ? c.stab : c.stab.slice(1),
        dur: s === 0 ? 0.22 : 0.16,
        gain: (s === 0 ? 0.18 : 0.12) * (isDark ? 1.06 : 1.0),
        bright: isDark ? 0.94 : 1.08,
      });
    });

    // 5. Crisp Funky Pluck Bass (tight octave pop & syncopated pickup)
    events.push({ kind: "funkbass", time: t0, freq: c.bass, dur: 0.3, gain: bassG, punch: isDark ? 1.05 : 0.9 });
    events.push({ kind: "funkbass", time: t0 + STEP16 * 3, freq: c.oct, dur: 0.18, gain: bassG * 0.68, punch: 0.95 });
    events.push({ kind: "funkbass", time: t0 + STEP16 * 6, freq: c.bass, dur: 0.22, gain: bassG * 0.82, punch: 0.9 });
    events.push({ kind: "funkbass", time: t0 + STEP16 * 8, freq: c.fifth, dur: 0.28, gain: bassG * 0.86, punch: 0.9 });
    events.push({ kind: "funkbass", time: t0 + STEP16 * 11, freq: c.oct, dur: 0.18, gain: bassG * 0.64, punch: 0.95 });
    events.push({ kind: "funkbass", time: t0 + STEP16 * 14, freq: c.bass * 2, dur: 0.2, gain: bassG * 0.72, punch: 0.9 });

    // 6. Sparkling Kalimba Lead Hook
    const hookSteps = isDark ? [0, 3, 6, 10, 12] : [0, 2, 6, 10, 12];
    hook.forEach((freq, i) => {
      events.push({
        kind: "kalimba",
        time: Number((t0 + hookSteps[i % hookSteps.length] * STEP16).toFixed(4)),
        freq,
        dur: 0.24,
        gain: (i === 0 ? 0.118 : 0.09) * (isDark ? 1.08 : 1.0),
      });
    });
  });

  return events.sort((a, b) => a.time - b.time);
}

export const BGM_EVENTS_A = buildScoreEvents();

// ==================== TRACK B: WARM VELVETY LAYERED GROOVE (F MAJOR / D MINOR, 120 BPM, 43 BARS = 86.0s) ====================
const PB = {
  D2: 73.42,
  E2: 82.41,
  F2: 87.31,
  G2: 98.0,
  A2: 110.0,
  Bb2: 116.54,
  C3: 130.81,
  D3: 146.83,
  E3: 164.81,
  F3: 174.61,
  G3: 196.0,
  A3: 220.0,
  Bb3: 233.08,
  C4: 261.63,
  D4: 293.66,
  E4: 329.63,
  F4: 349.23,
  G4: 392.0,
  A4: 440.0,
  Bb4: 466.16,
  C5: 523.25,
  D5: 587.33,
  E5: 659.25,
  F5: 698.46,
};

// Pure, open, zero-clash spread voicings in F Major / D Minor (no adjacent-2nd cluster rubs)
const CHORD_B = {
  Fmaj7: {
    felt: [PB.F3, PB.A3, PB.C4, PB.G4],
    pad: [PB.C4, PB.F4],
    bass: PB.F2,
    oct: PB.F3,
    fifth: PB.C3,
  },
  Dm9: {
    felt: [PB.D3, PB.A3, PB.C4, PB.F4],
    pad: [PB.A3, PB.D4],
    bass: PB.D2,
    oct: PB.D3,
    fifth: PB.A2,
  },
  Bbmaj7: {
    felt: [PB.F3, PB.Bb3, PB.D4, PB.F4],
    pad: [PB.F3, PB.Bb3],
    bass: PB.Bb2,
    oct: PB.Bb3,
    fifth: PB.F2,
  },
  C69: {
    felt: [PB.G3, PB.C4, PB.E4, PB.G4],
    pad: [PB.G3, PB.C4],
    bass: PB.C3,
    oct: PB.C4,
    fifth: PB.G2,
  },
  Am7: {
    felt: [PB.E3, PB.A3, PB.C4, PB.G4],
    pad: [PB.E4, PB.A4],
    bass: PB.A2,
    oct: PB.A3,
    fifth: PB.E3,
  },
  Gm9: {
    felt: [PB.G3, PB.Bb3, PB.D4, PB.F4],
    pad: [PB.D4, PB.G4],
    bass: PB.G2,
    oct: PB.G3,
    fifth: PB.D3,
  },
  C9sus: {
    felt: [PB.G3, PB.C4, PB.F4, PB.G4],
    pad: [PB.G3, PB.C4],
    bass: PB.C3,
    oct: PB.C4,
    fifth: PB.G2,
  },
};

// 43 exact 2.0s bars (86.0s): pure F-major pentatonic melodic clarity, zero dissonant rubs
const BARS_B = [
  // 0-4 (0.0-10.0s): Unified consonant 5-bar opening (Intro 0-6s + Legacy 6-10s -> Trio 10s)
  { c: CHORD_B.Fmaj7, mode: "open1", hook: [PB.F4, PB.A4, PB.C5, PB.A4] },
  { c: CHORD_B.Fmaj7, mode: "open2", hook: [PB.A4, PB.C5, PB.D5, PB.C5] },
  { c: CHORD_B.C69, mode: "open2", hook: [PB.C5, PB.A4, PB.G4, PB.A4] },
  { c: CHORD_B.Dm9, mode: "open3", hook: [PB.F4, PB.A4, PB.C5, PB.A4] },
  { c: CHORD_B.Bbmaj7, mode: "open4", hook: [PB.G4, PB.F4, PB.G4, PB.A4] },
  // 4-6 (8.0-14.0s): Trio + Beat 01 — Confident warm pocket enters
  { c: CHORD_B.Fmaj7, mode: "groove", hook: [PB.C5, PB.A4, PB.G4, PB.A4] },
  { c: CHORD_B.Bbmaj7, mode: "groove", hook: [PB.D5, PB.C5, PB.A4, PB.G4] },
  { c: CHORD_B.C69, mode: "groove", hook: [PB.G4, PB.A4, PB.C5, PB.D5] },
  // 7-14 (14.0-30.0s): Act I Views / Typing / Search / Delete
  { c: CHORD_B.Fmaj7, mode: "lush", pad: true, hook: [PB.A4, PB.C5, PB.F5, PB.D5] },
  { c: CHORD_B.Dm9, mode: "lush", pad: true, hook: [PB.A4, PB.C5, PB.D5, PB.C5] },
  { c: CHORD_B.Bbmaj7, mode: "lush", pad: true, hook: [PB.D5, PB.C5, PB.A4, PB.G4] },
  { c: CHORD_B.C69, mode: "lush", pad: true, hook: [PB.G4, PB.A4, PB.C5, PB.A4] },
  { c: CHORD_B.Fmaj7, mode: "groove", hook: [PB.C5, PB.A4, PB.G4, PB.A4] },
  { c: CHORD_B.Am7, mode: "groove", hook: [PB.C5, PB.D5, PB.C5, PB.A4] },
  { c: CHORD_B.Bbmaj7, mode: "groove", hook: [PB.D5, PB.C5, PB.A4, PB.G4] },
  { c: CHORD_B.C69, mode: "groove", hook: [PB.G4, PB.A4, PB.C5, PB.D5] },
  // 15-19 (30.0-40.0s): Act II Detail Panel (breathing warmth) -> Variable Font (smooth build)
  { c: CHORD_B.Bbmaj7, mode: "breathe", pad: true, hook: [PB.D5, PB.C5, PB.A4] },
  { c: CHORD_B.Fmaj7, mode: "breathe", pad: true, hook: [PB.C5, PB.A4, PB.G4] },
  { c: CHORD_B.Dm9, mode: "groove", hook: [PB.A4, PB.C5, PB.D5, PB.C5] },
  { c: CHORD_B.Gm9, mode: "lush", pad: true, hook: [PB.D5, PB.C5, PB.A4, PB.G4] },
  { c: CHORD_B.C69, mode: "lush", pad: true, hook: [PB.G4, PB.A4, PB.C5, PB.D5] },
  // 20-23 (40.0-48.0s): Act III Quick Toggle — Dry crisp tactile pocket
  { c: CHORD_B.Fmaj7, mode: "minimal", hook: [PB.A4, PB.C5, PB.A4] },
  { c: CHORD_B.Dm9, mode: "minimal", hook: [PB.F4, PB.A4, PB.C5] },
  { c: CHORD_B.Gm9, mode: "minimal", hook: [PB.G4, PB.A4, PB.D5] },
  { c: CHORD_B.C9sus, mode: "minimal", hook: [PB.G4, PB.A4, PB.C5] },
  // 24-26 (48.0-54.0s): Act IV Drag & Batch Installer — Warm ascending lift
  { c: CHORD_B.Bbmaj7, mode: "lush", pad: true, hook: [PB.F4, PB.A4, PB.D5, PB.C5] },
  { c: CHORD_B.C69, mode: "lush", pad: true, hook: [PB.G4, PB.C5, PB.D5, PB.C5] },
  { c: CHORD_B.Dm9, mode: "lush", pad: true, hook: [PB.A4, PB.C5, PB.F5, PB.D5] },
  // 27 (54.0-56.0s): Beat 05 Dark Mode Climax Anticipation
  { c: CHORD_B.C9sus, mode: "drop-build", hook: [PB.G4, PB.A4, PB.C5, PB.D5] },
  // 28-37 (56.0-76.0s): Act V Pitch Dark Mode Climax — Deep, warm, confident flagship groove
  { c: CHORD_B.Dm9, mode: "climax", pad: true, hook: [PB.F5, PB.D5, PB.C5, PB.A4] },
  { c: CHORD_B.Bbmaj7, mode: "climax", pad: true, hook: [PB.D5, PB.C5, PB.A4, PB.C5] },
  { c: CHORD_B.Fmaj7, mode: "climax", pad: true, hook: [PB.C5, PB.A4, PB.C5, PB.D5] },
  { c: CHORD_B.C69, mode: "climax", pad: true, hook: [PB.E5, PB.D5, PB.C5, PB.A4] },
  { c: CHORD_B.Dm9, mode: "climax", pad: true, hook: [PB.A4, PB.C5, PB.D5, PB.F5] },
  { c: CHORD_B.Bbmaj7, mode: "climax", pad: true, hook: [PB.D5, PB.F5, PB.D5, PB.C5] },
  { c: CHORD_B.Fmaj7, mode: "climax", pad: true, hook: [PB.C5, PB.D5, PB.F5, PB.C5] },
  { c: CHORD_B.C69, mode: "climax", pad: true, hook: [PB.G4, PB.A4, PB.C5, PB.D5] },
  { c: CHORD_B.Gm9, mode: "climax", pad: true, hook: [PB.G4, PB.A4, PB.D5, PB.C5] },
  { c: CHORD_B.C69, mode: "climax", pad: true, hook: [PB.C5, PB.D5, PB.E5, PB.C5] },
  // 38-40 (76.0-82.0s): Act VI Overview — Open, bright, unhurried exhale
  { c: CHORD_B.Bbmaj7, mode: "wrap", pad: true, hook: [PB.D5, PB.C5, PB.A4] },
  { c: CHORD_B.Fmaj7, mode: "wrap", pad: true, hook: [PB.A4, PB.C5, PB.D5] },
  { c: CHORD_B.C69, mode: "pre-outro", pad: true, hook: [PB.G4, PB.A4, PB.C5] },
  // 41-42 (82.0-86.0s): Outro — Warm Fadd9 felt chord + 3-note warm cadence + natural silence tail
  { c: CHORD_B.Fmaj7, mode: "outro-resolve", hook: [] },
  { c: CHORD_B.Fmaj7, mode: "tail", hook: [] },
];

function buildScoreEventsB() {
  const events = [];

  // Gentle soft air transitions ONLY at the 3 biggest scene pivots
  [9.35, 56.7, 77.5].forEach((t) => {
    const big = t === 56.7;
    events.push({ kind: "swell", time: t, dur: big ? 1.25 : 0.58, gain: big ? 0.1 : 0.06 });
  });

  BARS_B.forEach((bar, barIdx) => {
    const t0 = barIdx * BAR;
    const { c, mode, hook, pad } = bar;

    if (mode === "tail") return;

    // Bar 41 (82.0 - 84.0s): Warm Fmaj7 landing + intimate 3-note warm cadence (fades smoothly by 85.4s)
    if (mode === "outro-resolve") {
      events.push({ kind: "warm-kick", time: t0, gain: 0.2 });
      events.push({ kind: "sub-bass", time: t0, freq: c.bass, dur: 2.1, gain: 0.24, punch: 0.5 });
      events.push({ kind: "rhodes-chord", time: t0, freqs: c.felt, dur: 2.5, gain: 0.24, bright: 0.92 });
      events.push({ kind: "air-pad", time: t0, freqs: c.pad, dur: 2.6, gain: 0.075 });
      events.push({ kind: "bell-lead", time: t0 + 0.5, freq: PB.A4, dur: 0.7, gain: 0.13 });
      events.push({ kind: "bell-lead", time: t0 + 0.875, freq: PB.C5, dur: 0.75, gain: 0.135 });
      events.push({ kind: "bell-lead", time: t0 + 1.25, freq: PB.F5, dur: 1.95, gain: 0.145, sparkle: true });
      return;
    }

    // Warm low-mid 2-note velvet pad on chorus / climax / breathe bars
    if (pad) {
      events.push({
        kind: "air-pad",
        time: t0,
        freqs: c.pad,
        dur: BAR * 0.98,
        gain: mode === "climax" ? 0.088 : 0.068,
      });
    }

    // Opening 4-Bar Sentence (Bars 0-3, 0.0 - 8.0s): One unified, steady, crystal-clear 120 BPM pulse into Trio at 8.0s
    if (mode === "open1" || mode === "open2" || mode === "open3" || mode === "open4") {
      const isBar0 = mode === "open1";
      const isBar3 = mode === "open4";
      // Steady grounded pulse: soft kick on beats 1 & 3 (steps 0, 8), rim joins cleanly from bar 1 on beats 2 & 4 (steps 4, 12)
      events.push({ kind: "warm-kick", time: t0, gain: isBar0 ? 0.19 : 0.22 });
      events.push({ kind: "warm-kick", time: t0 + STEP16 * 8, gain: isBar0 ? 0.16 : 0.19 });
      if (!isBar0) {
        events.push({ kind: "rim", time: t0 + STEP16 * 4, gain: 0.125 });
        events.push({ kind: "rim", time: t0 + STEP16 * 12, gain: isBar3 ? 0.15 : 0.135 });
      }
      // Steady satin offbeat pulse on every beat's upbeat (steps 2, 6, 10, 14)
      for (let s = 2; s < 16; s += 4) {
        events.push({ kind: "shaker", time: Number((t0 + s * STEP16).toFixed(4)), gain: isBar0 ? 0.02 : 0.028 });
      }
      // Smooth warm bass + felt piano chords
      if (isBar3) {
        // Bar 3 (6.0-8.0s): Bbmaj7 on 6.0s -> warm C69 bloom right on 7.0s ("试试 FontFox") -> clean landing into 8.0s Fmaj7!
        events.push({ kind: "sub-bass", time: t0, freq: c.bass, dur: 0.9, gain: 0.22, punch: 0.58 });
        events.push({ kind: "rhodes-chord", time: t0, freqs: c.felt, dur: 0.92, gain: 0.195, bright: 0.9 });
        events.push({ kind: "sub-bass", time: t0 + 1.0, freq: CHORD_B.C69.bass, dur: 0.92, gain: 0.23, punch: 0.65 });
        events.push({ kind: "rhodes-chord", time: t0 + 1.0, freqs: CHORD_B.C69.felt, dur: 0.95, gain: 0.215, bright: 0.98 });
      } else {
        events.push({ kind: "sub-bass", time: t0, freq: c.bass, dur: 0.92, gain: 0.21, punch: 0.55 });
        events.push({ kind: "sub-bass", time: t0 + 1.0, freq: c.fifth, dur: 0.85, gain: 0.18, punch: 0.55 });
        events.push({ kind: "rhodes-chord", time: t0, freqs: c.felt, dur: 1.45, gain: 0.2, bright: 0.92 });
      }
      // Clean symmetrical quarter-note / dotted-quarter lyrical melody (zero rhythmic clutter!)
      [0, 4, 8, 12].forEach((s, i) => {
        if (isBar0 && i === 3) return; // gentle breath at end of bar 0
        events.push({
          kind: "bell-lead",
          time: Number((t0 + s * STEP16).toFixed(4)),
          freq: hook[i % hook.length],
          dur: 0.48,
          gain: 0.115,
        });
      });
      return;
    }

    // Breathe (Detail Panel opening, Bars 15-16): Airy, wide, zero clutter
    if (mode === "breathe") {
      events.push({ kind: "warm-kick", time: t0, gain: 0.2 });
      events.push({ kind: "rim", time: t0 + STEP16 * 4, gain: 0.12 });
      events.push({ kind: "rim", time: t0 + STEP16 * 12, gain: 0.13 });
      events.push({ kind: "rhodes-chord", time: t0, freqs: c.felt, dur: 1.5, gain: 0.2, bright: 0.9 });
      events.push({ kind: "sub-bass", time: t0, freq: c.bass, dur: 1.0, gain: 0.21, punch: 0.55 });
      events.push({ kind: "sub-bass", time: t0 + STEP16 * 10, freq: c.fifth, dur: 0.55, gain: 0.17, punch: 0.58 });
      [0, 6, 12].forEach((s, i) => {
        events.push({
          kind: "bell-lead",
          time: Number((t0 + s * STEP16).toFixed(4)),
          freq: hook[i % hook.length],
          dur: 0.48,
          gain: 0.11,
        });
      });
      return;
    }

    // Drop Build (Bar 27, 54.0 - 56.0s): Smooth warm anticipation into Dark Mode
    if (mode === "drop-build") {
      events.push({ kind: "warm-kick", time: t0, gain: 0.25 });
      events.push({ kind: "sub-bass", time: t0, freq: c.bass, dur: 1.1, gain: 0.24, punch: 0.65 });
      events.push({ kind: "rhodes-chord", time: t0, freqs: c.felt, dur: 1.2, gain: 0.21, bright: 0.95 });
      events.push({ kind: "clap", time: t0 + STEP16 * 4, gain: 0.13 });
      events.push({ kind: "clap", time: t0 + STEP16 * 12, gain: 0.16 });
      [0, 6, 10, 14].forEach((s, i) => {
        events.push({
          kind: "bell-lead",
          time: Number((t0 + s * STEP16).toFixed(4)),
          freq: hook[i % hook.length],
          dur: 0.36,
          gain: 0.11 + i * 0.008,
        });
      });
      return;
    }

    // Pre-Outro (Bar 40, 80.0 - 82.0s): Gentle handoff to 82.0s Fmaj7 resolve
    if (mode === "pre-outro") {
      events.push({ kind: "warm-kick", time: t0, gain: 0.2 });
      events.push({ kind: "rim", time: t0 + STEP16 * 4, gain: 0.12 });
      events.push({ kind: "rim", time: t0 + STEP16 * 12, gain: 0.13 });
      events.push({ kind: "rhodes-chord", time: t0, freqs: c.felt, dur: 1.35, gain: 0.2, bright: 0.92 });
      events.push({ kind: "sub-bass", time: t0, freq: c.bass, dur: 0.9, gain: 0.21, punch: 0.58 });
      events.push({ kind: "sub-bass", time: t0 + STEP16 * 12, freq: PB.E2, dur: 0.42, gain: 0.18, punch: 0.62 });
      [0, 6, 12].forEach((s, i) => {
        events.push({
          kind: "bell-lead",
          time: Number((t0 + s * STEP16).toFixed(4)),
          freq: hook[i % hook.length],
          dur: 0.44,
          gain: 0.115,
        });
      });
      return;
    }

    // Clean 4-Lane Modes: groove, lush, minimal, climax, wrap
    const isClimax = mode === "climax";
    const isLush = mode === "lush";
    const isMinimal = mode === "minimal";
    const isWrap = mode === "wrap";

    // Lane 1: Warm Soft-Thump Kick + Velvety Bass (grounded, never muddy)
    const kickSteps = isClimax ? [0, 4, 8, 12] : isMinimal ? [0, 8] : [0, 6, 8];
    kickSteps.forEach((s) => {
      events.push({
        kind: "warm-kick",
        time: Number((t0 + s * STEP16).toFixed(4)),
        gain: s === 0 || s === 8 ? (isClimax ? 0.29 : 0.25) : 0.2,
      });
    });

    const bassNotes = isClimax
      ? [
          [0, c.bass, 0.52, 0.26],
          [6, c.oct, 0.26, 0.18],
          [8, c.fifth, 0.48, 0.22],
          [14, c.oct, 0.24, 0.18],
        ]
      : [
          [0, c.bass, 0.6, 0.24],
          [8, c.fifth, 0.52, 0.2],
          ...(isMinimal ? [] : [[14, c.oct, 0.24, 0.16]]),
        ];
    bassNotes.forEach(([s, freq, dur, gain]) => {
      events.push({
        kind: "sub-bass",
        time: Number((t0 + s * STEP16).toFixed(4)),
        freq,
        dur,
        gain,
        punch: isClimax ? 0.72 : 0.6,
      });
    });

    // Lane 2: Warm Felt-Piano Chords (ONLY 2 clean syncopated hits per bar -> super clean breathing room!)
    const chordSteps = isMinimal ? [0] : isClimax ? [0, 6, 12] : [0, 6];
    chordSteps.forEach((s, idx) => {
      events.push({
        kind: "rhodes-chord",
        time: Number((t0 + s * STEP16).toFixed(4)),
        freqs: c.felt,
        dur: idx === 0 ? 0.85 : 0.55,
        gain: idx === 0 ? (isClimax ? 0.215 : 0.195) : 0.135,
        bright: isClimax ? 0.98 : 0.9,
      });
    });

    // Lane 3: Lyrical Sparse Warm Pluck Melody (ONLY 3-4 unhurried notes per bar — catchy, zero chaos!)
    const hookSteps = isMinimal ? [0, 6, 10] : isWrap ? [0, 6, 12] : [0, 4, 10, 14];
    hookSteps.forEach((s, i) => {
      events.push({
        kind: "bell-lead",
        time: Number((t0 + s * STEP16).toFixed(4)),
        freq: hook[i % hook.length],
        dur: 0.42,
        gain: isClimax ? 0.132 : 0.115,
        sparkle: isClimax && i === 2,
      });
    });

    // Lane 4: Silky Soft Percussion (velvety rim / soft clap on 2 & 4 + gentle 8th brushed hat)
    [4, 12].forEach((s) => {
      if (isClimax || isLush) {
        events.push({ kind: "clap", time: Number((t0 + s * STEP16).toFixed(4)), gain: isClimax ? 0.15 : 0.125 });
      } else {
        events.push({ kind: "rim", time: Number((t0 + s * STEP16).toFixed(4)), gain: 0.145 });
      }
    });
    for (let s = 0; s < 16; s += 2) {
      if (isMinimal && s % 4 !== 2) continue;
      events.push({
        kind: "shaker",
        time: Number((t0 + s * STEP16).toFixed(4)),
        gain: s % 4 === 2 ? (isClimax ? 0.04 : 0.032) : 0.015,
      });
    }
  });

  return events.sort((a, b) => a.time - b.time);
}

export const BGM_EVENTS_B = buildScoreEventsB();
export const BGM_TRACKS = { a: BGM_EVENTS_A, b: BGM_EVENTS_B };
export const BGM_EVENTS = BGM_EVENTS_B;

export class AudioEngine {
  constructor(initialTrack = "b") {
    this.ctx = null;
    this.master = null;
    this.sfxBus = null;
    this.bgmBus = null;
    this.delayNode = null;
    this.noiseBuffer = null;
    this.muted = false;
    this.bgmMuted = false;
    this.track = initialTrack === "a" ? "a" : "b";
    this.lastTime = -1;
    this.activeNodes = new Set();
  }

  setTrack(track) {
    this.track = track === "a" ? "a" : "b";
    this.stopAll();
  }

  getTrack() {
    return this.track;
  }

  getActiveBgmEvents() {
    return BGM_TRACKS[this.track] || BGM_EVENTS_B;
  }

  _initGraph(ctx, muted = false, bgmMuted = false) {
    this.ctx = ctx;

    const comp = ctx.createDynamicsCompressor();
    comp.threshold.value = -11;
    comp.knee.value = 10;
    comp.ratio.value = 4;
    comp.attack.value = 0.004;
    comp.release.value = 0.1;

    this.master = ctx.createGain();
    this.master.gain.value = muted ? 0 : 0.92;
    this.master.connect(comp);
    comp.connect(ctx.destination);

    this.sfxBus = ctx.createGain();
    this.sfxBus.gain.value = 0.94;
    this.sfxBus.connect(this.master);

    this.bgmBus = ctx.createGain();
    this.bgmBus.gain.value = bgmMuted ? 0 : 0.88;
    this.bgmBus.connect(this.master);

    const delay = ctx.createDelay(0.5);
    delay.delayTime.value = BEAT * 0.75; // 0.375s
    const delayFb = ctx.createGain();
    delayFb.gain.value = 0.16;
    const delayHp = ctx.createBiquadFilter();
    delayHp.type = "highpass";
    delayHp.frequency.value = 600;
    const delayWet = ctx.createGain();
    delayWet.gain.value = 0.18;

    delay.connect(delayHp);
    delayHp.connect(delayFb);
    delayFb.connect(delay);
    delayHp.connect(delayWet);
    delayWet.connect(this.bgmBus);
    this.delayNode = delay;

    this.noiseBuffer = this._createNoiseBuffer(ctx, 1.2);
  }

  ensureContext() {
    if (!this.ctx) {
      const AudioCtx = window.AudioContext || window.webkitAudioContext;
      if (!AudioCtx) return null;
      this._initGraph(new AudioCtx(), this.muted, this.bgmMuted);
    }
    if (this.ctx.state === "suspended") {
      this.ctx.resume().catch(() => {});
    }
    return this.ctx;
  }

  // Deterministic 48kHz stereo 16-bit PCM WAV offline render reusing identical synth graph & event tables
  static async renderOfflineWavBase64(durationSec, track = "b", sampleRate = 48000) {
    const OfflineCtx = window.OfflineAudioContext || window.webkitOfflineAudioContext;
    const totalFrames = Math.ceil(durationSec * sampleRate);
    const offlineCtx = new OfflineCtx(2, totalFrames, sampleRate);
    const engine = new AudioEngine(track);
    engine._initGraph(offlineCtx, false, false);

    for (const ev of SFX_EVENTS) {
      if (ev.time >= 0 && ev.time < durationSec) {
        engine._triggerSfx(ev, ev.time);
      }
    }
    const bgmEvents = engine.getActiveBgmEvents();
    for (const ev of bgmEvents) {
      if (ev.time >= 0 && ev.time < durationSec) {
        engine._triggerBgm(ev, ev.time);
      }
    }

    const rendered = await offlineCtx.startRendering();
    const numChannels = rendered.numberOfChannels;
    const len = rendered.length;
    const chL = rendered.getChannelData(0);
    const chR = numChannels > 1 ? rendered.getChannelData(1) : chL;

    let peak = 0;
    for (let i = 0; i < len; i++) {
      const a = Math.abs(chL[i]);
      const b = Math.abs(chR[i]);
      if (a > peak) peak = a;
      if (b > peak) peak = b;
    }
    const norm = peak > 0.96 ? 0.96 / peak : 1.0;

    const dataSize = len * 2 * 2;
    const buf = new ArrayBuffer(44 + dataSize);
    const view = new DataView(buf);
    const writeStr = (off, s) => {
      for (let i = 0; i < s.length; i++) view.setUint8(off + i, s.charCodeAt(i));
    };
    writeStr(0, "RIFF");
    view.setUint32(4, 36 + dataSize, true);
    writeStr(8, "WAVE");
    writeStr(12, "fmt ");
    view.setUint32(16, 16, true);
    view.setUint16(20, 1, true);
    view.setUint16(22, 2, true);
    view.setUint32(24, sampleRate, true);
    view.setUint32(28, sampleRate * 4, true);
    view.setUint16(32, 4, true);
    view.setUint16(34, 16, true);
    writeStr(36, "data");
    view.setUint32(40, dataSize, true);

    let offset = 44;
    for (let i = 0; i < len; i++) {
      const l = Math.max(-1, Math.min(1, chL[i] * norm));
      const r = Math.max(-1, Math.min(1, chR[i] * norm));
      view.setInt16(offset, l < 0 ? l * 0x8000 : l * 0x7fff, true);
      view.setInt16(offset + 2, r < 0 ? r * 0x8000 : r * 0x7fff, true);
      offset += 4;
    }

    const bytes = new Uint8Array(buf);
    let bin = "";
    const chunk = 0x8000;
    for (let i = 0; i < bytes.length; i += chunk) {
      bin += String.fromCharCode.apply(null, bytes.subarray(i, i + chunk));
    }
    return { base64: btoa(bin), peak, sampleRate, durationSec, samples: len };
  }

  setMuted(muted) {
    this.muted = Boolean(muted);
    if (this.master && this.ctx) {
      this.master.gain.setTargetAtTime(this.muted ? 0 : 0.92, this.ctx.currentTime, 0.015);
    }
  }

  setBgmMuted(muted) {
    this.bgmMuted = Boolean(muted);
    if (this.bgmBus && this.ctx) {
      this.bgmBus.gain.setTargetAtTime(this.bgmMuted ? 0 : 0.88, this.ctx.currentTime, 0.025);
    }
  }

  stopAll() {
    for (const node of this.activeNodes) {
      try {
        node.stop();
      } catch {}
    }
    this.activeNodes.clear();
  }

  reset(t) {
    this.stopAll();
    this.lastTime = t;
  }

  startFrom(t) {
    const ctx = this.ensureContext();
    if (!ctx) return;
    this.stopAll();
    this.lastTime = t;
  }

  update(currentTime, isPlaying) {
    if (!isPlaying) {
      this.lastTime = currentTime;
      return;
    }
    if (this.lastTime < 0 || currentTime < this.lastTime || currentTime - this.lastTime > 0.35) {
      this.lastTime = currentTime;
      return;
    }
    if (!this.muted) {
      for (const ev of SFX_EVENTS) {
        if (ev.time > this.lastTime && ev.time <= currentTime) this._triggerSfx(ev);
      }
      if (!this.bgmMuted) {
        const bgmEvents = this.getActiveBgmEvents();
        for (const ev of bgmEvents) {
          if (ev.time > this.lastTime && ev.time <= currentTime) this._triggerBgm(ev);
        }
      }
    }
    this.lastTime = currentTime;
  }

  _track(node) {
    this.activeNodes.add(node);
    node.onended = () => this.activeNodes.delete(node);
    return node;
  }

  _createNoiseBuffer(ctx, durationSec) {
    const length = Math.floor(ctx.sampleRate * durationSec);
    const buffer = ctx.createBuffer(1, length, ctx.sampleRate);
    const data = buffer.getChannelData(0);
    let seed = 0x517cc1b7;
    for (let i = 0; i < length; i++) {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      data[i] = (seed / 0xffffffff) * 2 - 1;
    }
    return buffer;
  }

  // ==================== CRISP TACTILE SFX ====================

  _triggerSfx(ev, scheduledTime = null) {
    const ctx = scheduledTime === null ? this.ensureContext() : this.ctx;
    if (!ctx || !this.sfxBus) return;
    const now = scheduledTime === null ? ctx.currentTime + 0.003 : scheduledTime;
    const g = ev.gain ?? 0.4;
    const b = ev.bright ?? 1.0;

    switch (ev.type) {
      case "click":
        this._sfxCrispClick(ctx, now, g, b);
        break;
      case "detent":
        this._sfxDetent(ctx, now, g, b);
        break;
      case "switch-off":
        this._sfxSwitch(ctx, now, g, false);
        break;
      case "switch-on":
        this._sfxSwitch(ctx, now, g, true);
        break;
      case "air":
        this._sfxAir(ctx, now, g);
        break;
      case "whoosh":
        this._sfxWhoosh(ctx, now, g);
        break;
      case "done":
        this._sfxDone(ctx, now, g);
        break;
      default:
        break;
    }
  }

  _sfxCrispClick(ctx, t, gainVal, bright) {
    const noise = this._track(ctx.createBufferSource());
    noise.buffer = this.noiseBuffer;
    const bp = ctx.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.value = 4200 * bright;
    bp.Q.value = 1.7;

    const ng = ctx.createGain();
    ng.gain.setValueAtTime(0.0001, t);
    ng.gain.linearRampToValueAtTime(gainVal * 0.54, t + 0.0011);
    ng.gain.exponentialRampToValueAtTime(0.0001, t + 0.01);

    noise.connect(bp);
    bp.connect(ng);
    ng.connect(this.sfxBus);
    noise.start(t);
    noise.stop(t + 0.014);

    const osc = this._track(ctx.createOscillator());
    osc.type = "sine";
    osc.frequency.setValueAtTime(1240 * bright, t);
    osc.frequency.exponentialRampToValueAtTime(810 * bright, t + 0.011);

    const og = ctx.createGain();
    og.gain.setValueAtTime(0.0001, t);
    og.gain.linearRampToValueAtTime(gainVal * 0.32, t + 0.0014);
    og.gain.exponentialRampToValueAtTime(0.0001, t + 0.017);

    osc.connect(og);
    og.connect(this.sfxBus);
    osc.start(t);
    osc.stop(t + 0.021);
  }

  _sfxDetent(ctx, t, gainVal, bright) {
    const noise = this._track(ctx.createBufferSource());
    noise.buffer = this.noiseBuffer;
    const bp = ctx.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.value = 4900 * bright;
    bp.Q.value = 3.2;

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal * 0.48, t + 0.001);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.008);

    noise.connect(bp);
    bp.connect(g);
    g.connect(this.sfxBus);
    noise.start(t);
    noise.stop(t + 0.012);
  }

  _sfxSwitch(ctx, t, gainVal, isOn) {
    this._sfxCrispClick(ctx, t, gainVal * 0.72, isOn ? 0.96 : 1.16);
    this._sfxCrispClick(ctx, t + 0.02, gainVal * 0.92, isOn ? 1.24 : 0.84);
  }

  _sfxAir(ctx, t, gainVal) {
    const noise = this._track(ctx.createBufferSource());
    noise.buffer = this.noiseBuffer;
    const bp = ctx.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.setValueAtTime(1150, t);
    bp.frequency.exponentialRampToValueAtTime(460, t + 0.14);
    bp.Q.value = 0.9;

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal * 0.26, t + 0.026);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.15);

    noise.connect(bp);
    bp.connect(g);
    g.connect(this.sfxBus);
    noise.start(t);
    noise.stop(t + 0.17);
  }

  _sfxWhoosh(ctx, t, gainVal) {
    const noise = this._track(ctx.createBufferSource());
    noise.buffer = this.noiseBuffer;
    const bp = ctx.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.setValueAtTime(460, t);
    bp.frequency.exponentialRampToValueAtTime(2150, t + 0.12);
    bp.frequency.exponentialRampToValueAtTime(780, t + 0.24);
    bp.Q.value = 1.15;

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal * 0.38, t + 0.05);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.25);

    noise.connect(bp);
    bp.connect(g);
    g.connect(this.sfxBus);
    noise.start(t);
    noise.stop(t + 0.27);
  }

  _sfxDone(ctx, t, gainVal) {
    // Harmonically matched to Eb Major (Eb6 + Bb6)
    [1244.51, 1864.66].forEach((f, idx) => {
      const osc = this._track(ctx.createOscillator());
      osc.type = "sine";
      osc.frequency.value = f;
      const g = ctx.createGain();
      g.gain.setValueAtTime(0.0001, t);
      g.gain.linearRampToValueAtTime(idx === 0 ? gainVal * 0.24 : gainVal * 0.1, t + 0.005);
      g.gain.exponentialRampToValueAtTime(0.0001, t + 0.26);
      osc.connect(g);
      g.connect(this.sfxBus);
      osc.start(t);
      osc.stop(t + 0.29);
    });
  }

  // ==================== CRISP UPBEAT 120 BPM SCORE ====================

  _triggerBgm(ev, scheduledTime = null) {
    const ctx = scheduledTime === null ? this.ensureContext() : this.ctx;
    if (!ctx || !this.bgmBus) return;
    const now = scheduledTime === null ? ctx.currentTime + 0.004 : scheduledTime;

    switch (ev.kind) {
      case "marimba-chord":
        this._playMarimbaChord(ctx, now, ev.freqs, ev.dur ?? 0.2, ev.gain, ev.bright ?? 1.0);
        break;
      case "kalimba":
        this._playKalimba(ctx, now, ev.freq, ev.dur ?? 0.24, ev.gain, ev.sparkle ?? false);
        break;
      case "funkbass":
        this._playFunkBass(ctx, now, ev.freq, ev.dur ?? 0.28, ev.gain, ev.punch ?? 0.9);
        break;
      case "kick":
        this._playKick(ctx, now, ev.gain);
        break;
      case "snap":
        this._playSnap(ctx, now, ev.gain);
        break;
      case "clave":
        this._playClave(ctx, now, ev.gain);
        break;
      case "hat":
        this._playHat(ctx, now, ev.gain, ev.open);
        break;
      case "swell":
        this._playSwell(ctx, now, ev.dur, ev.gain);
        break;
      case "warm-kick":
        this._playWarmKick(ctx, now, ev.gain);
        break;
      case "rhodes-chord":
        this._playRhodesChord(ctx, now, ev.freqs, ev.dur ?? 0.36, ev.gain, ev.bright ?? 1.0);
        break;
      case "muted-pluck":
        this._playMutedPluck(ctx, now, ev.freq, ev.dur ?? 0.14, ev.gain);
        break;
      case "bell-lead":
        this._playBellLead(ctx, now, ev.freq, ev.dur ?? 0.28, ev.gain, ev.sparkle ?? false);
        break;
      case "air-pad":
        this._playAirPad(ctx, now, ev.freqs, ev.dur ?? 1.9, ev.gain);
        break;
      case "sub-bass":
        this._playSubBass(ctx, now, ev.freq, ev.dur ?? 0.3, ev.gain, ev.punch ?? 0.85);
        break;
      case "clap":
        this._playClap(ctx, now, ev.gain);
        break;
      case "rim":
        this._playRim(ctx, now, ev.gain);
        break;
      case "shaker":
        this._playShaker(ctx, now, ev.gain);
        break;
      default:
        break;
    }
  }

  // Woody acoustic marimba chord stab: super crisp attack, tight decay, zero drag
  _playMarimbaChord(ctx, t, freqs, dur, gainVal, bright) {
    const lp = ctx.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.setValueAtTime(2800 * bright, t);
    lp.frequency.exponentialRampToValueAtTime(920, t + dur);

    const bus = ctx.createGain();
    bus.gain.setValueAtTime(0.0001, t);
    bus.gain.linearRampToValueAtTime(gainVal, t + 0.004);
    bus.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    lp.connect(bus);
    bus.connect(this.bgmBus);

    const per = 1 / freqs.length;
    freqs.forEach((freq, i) => {
      const start = t + i * 0.004;
      const body = this._track(ctx.createOscillator());
      body.type = "sine";
      body.frequency.value = freq;
      const bg = ctx.createGain();
      bg.gain.value = per;
      body.connect(bg);
      bg.connect(lp);
      body.start(start);
      body.stop(t + dur + 0.03);

      // Authentic marimba 4th-harmonic wooden mallet ping (decays in 26ms!)
      const mallet = this._track(ctx.createOscillator());
      mallet.type = "sine";
      mallet.frequency.value = freq * 3.98;
      const mg = ctx.createGain();
      mg.gain.setValueAtTime(per * 0.24, start);
      mg.gain.exponentialRampToValueAtTime(0.0001, start + 0.03);
      mallet.connect(mg);
      mg.connect(lp);
      mallet.start(start);
      mallet.stop(start + 0.04);
    });
  }

  // Crystalline wooden-tine kalimba pluck lead
  _playKalimba(ctx, t, freq, dur, gainVal, sparkle) {
    const osc = this._track(ctx.createOscillator());
    osc.type = "sine";
    osc.frequency.value = freq;

    const over = this._track(ctx.createOscillator());
    over.type = "triangle";
    over.frequency.value = freq * 2.0;
    const og = ctx.createGain();
    og.gain.setValueAtTime(sparkle ? 0.2 : 0.16, t);
    og.gain.exponentialRampToValueAtTime(0.0001, t + Math.min(dur * 0.55, 0.22));

    const ping = this._track(ctx.createOscillator());
    ping.type = "sine";
    ping.frequency.value = freq * 3.0;
    const pg = ctx.createGain();
    pg.gain.setValueAtTime(0.11, t);
    pg.gain.exponentialRampToValueAtTime(0.0001, t + 0.035);

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.003);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    osc.connect(g);
    over.connect(og);
    og.connect(g);
    ping.connect(pg);
    pg.connect(g);
    g.connect(this.bgmBus);
    if (this.delayNode) g.connect(this.delayNode);

    osc.start(t);
    over.start(t);
    ping.start(t);
    osc.stop(t + dur + 0.03);
    over.stop(t + dur + 0.03);
    ping.stop(t + 0.05);
  }

  // Tight, articulated funky pluck bass (zero muddy boom)
  _playFunkBass(ctx, t, freq, dur, gainVal, punch) {
    const sub = this._track(ctx.createOscillator());
    sub.type = "sine";
    sub.frequency.value = freq;

    const saw = this._track(ctx.createOscillator());
    saw.type = "sawtooth";
    saw.frequency.value = freq;
    const sg = ctx.createGain();
    sg.gain.value = 0.32;

    const lp = ctx.createBiquadFilter();
    lp.type = "lowpass";
    lp.Q.value = 2.2;
    lp.frequency.setValueAtTime(920 * punch, t);
    lp.frequency.exponentialRampToValueAtTime(190, t + Math.min(dur * 0.6, 0.14));

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.005);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    sub.connect(lp);
    saw.connect(sg);
    sg.connect(lp);
    lp.connect(g);
    g.connect(this.bgmBus);

    sub.start(t);
    saw.start(t);
    sub.stop(t + dur + 0.03);
    saw.stop(t + dur + 0.03);
  }

  // Tight dry punchy kick
  _playKick(ctx, t, gainVal) {
    const osc = this._track(ctx.createOscillator());
    osc.type = "sine";
    osc.frequency.setValueAtTime(138, t);
    osc.frequency.exponentialRampToValueAtTime(46, t + 0.044);

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.003);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.13);

    osc.connect(g);
    g.connect(this.bgmBus);
    osc.start(t);
    osc.stop(t + 0.15);
  }

  // Crisp organic finger snap
  _playSnap(ctx, t, gainVal) {
    const noise = this._track(ctx.createBufferSource());
    noise.buffer = this.noiseBuffer;
    const bp = ctx.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.value = 2650;
    bp.Q.value = 2.6;

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.0018);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.045);

    noise.connect(bp);
    bp.connect(g);
    g.connect(this.bgmBus);
    noise.start(t);
    noise.stop(t + 0.055);

    const pop = this._track(ctx.createOscillator());
    pop.type = "triangle";
    pop.frequency.setValueAtTime(1350, t);
    pop.frequency.exponentialRampToValueAtTime(760, t + 0.015);
    const pg = ctx.createGain();
    pg.gain.setValueAtTime(0.0001, t);
    pg.gain.linearRampToValueAtTime(gainVal * 0.42, t + 0.0015);
    pg.gain.exponentialRampToValueAtTime(0.0001, t + 0.024);

    pop.connect(pg);
    pg.connect(this.bgmBus);
    pop.start(t);
    pop.stop(t + 0.03);
  }

  // Crisp wooden clave tick for syncopated texture
  _playClave(ctx, t, gainVal) {
    const osc = this._track(ctx.createOscillator());
    osc.type = "sine";
    osc.frequency.value = 2150;

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.0015);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.028);

    osc.connect(g);
    g.connect(this.bgmBus);
    osc.start(t);
    osc.stop(t + 0.035);
  }

  _playHat(ctx, t, gainVal, open = false) {
    const noise = this._track(ctx.createBufferSource());
    noise.buffer = this.noiseBuffer;
    const hp = ctx.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = 8200;

    const dur = open ? 0.085 : 0.02;
    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.0015);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    noise.connect(hp);
    hp.connect(g);
    g.connect(this.bgmBus);
    noise.start(t);
    noise.stop(t + dur + 0.01);
  }

  _playSwell(ctx, t, dur, gainVal) {
    const noise = this._track(ctx.createBufferSource());
    noise.buffer = this.noiseBuffer;
    const bp = ctx.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.setValueAtTime(600, t);
    bp.frequency.exponentialRampToValueAtTime(3200, t + dur * 0.9);
    bp.Q.value = 1.6;

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.exponentialRampToValueAtTime(gainVal, t + dur * 0.88);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur + 0.05);

    noise.connect(bp);
    bp.connect(g);
    g.connect(this.bgmBus);
    noise.start(t);
    noise.stop(t + dur + 0.08);
  }

  // ==================== TRACK B WARM VELVETY STUDIO VOICES ====================

  // Soft-thump analog kick (warm, rounded low punch)
  _playWarmKick(ctx, t, gainVal) {
    const osc = this._track(ctx.createOscillator());
    osc.type = "sine";
    osc.frequency.setValueAtTime(118, t);
    osc.frequency.exponentialRampToValueAtTime(44, t + 0.052);

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.004);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.16);

    osc.connect(g);
    g.connect(this.bgmBus);
    osc.start(t);
    osc.stop(t + 0.18);
  }

  // Warm Felt-Piano / Soft Rhodes chord (zero metallic harshness, warm lowpass <= 1450Hz)
  _playRhodesChord(ctx, t, freqs, dur, gainVal, bright) {
    const lp = ctx.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.setValueAtTime(1450 * bright, t);
    lp.frequency.exponentialRampToValueAtTime(620, t + Math.min(dur, 0.9));

    const bus = ctx.createGain();
    bus.gain.setValueAtTime(0.0001, t);
    bus.gain.linearRampToValueAtTime(gainVal, t + 0.012);
    bus.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    lp.connect(bus);
    bus.connect(this.bgmBus);
    if (this.delayNode) {
      const send = ctx.createGain();
      send.gain.value = 0.16;
      bus.connect(send);
      send.connect(this.delayNode);
    }

    const per = 1 / freqs.length;
    freqs.forEach((freq, i) => {
      const start = t + i * 0.007;
      const o1 = this._track(ctx.createOscillator());
      o1.type = "sine";
      o1.frequency.value = freq;
      o1.detune.value = i % 2 === 0 ? -2.5 : 2.5;

      const o2 = this._track(ctx.createOscillator());
      o2.type = "triangle";
      o2.frequency.value = freq;
      const g2 = ctx.createGain();
      g2.gain.setValueAtTime(per * 0.28, start);
      g2.gain.exponentialRampToValueAtTime(0.0001, start + Math.min(dur * 0.45, 0.24));

      const g1 = ctx.createGain();
      g1.gain.value = per * 0.9;

      o1.connect(g1);
      g1.connect(lp);
      o2.connect(g2);
      g2.connect(lp);

      o1.start(start);
      o2.start(start);
      o1.stop(t + dur + 0.04);
      o2.stop(t + dur + 0.04);
    });
  }

  // Warm wooden / nylon pluck melody (round, intimate, strictly lowpassed <= 1850Hz)
  _playBellLead(ctx, t, freq, dur, gainVal, sparkle) {
    const o1 = this._track(ctx.createOscillator());
    o1.type = "sine";
    o1.frequency.value = freq;

    const o2 = this._track(ctx.createOscillator());
    o2.type = "triangle";
    o2.frequency.value = freq;
    const g2 = ctx.createGain();
    g2.gain.setValueAtTime(sparkle ? 0.34 : 0.24, t);
    g2.gain.exponentialRampToValueAtTime(0.0001, t + Math.min(dur * 0.35, 0.12));

    const lp = ctx.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.setValueAtTime(sparkle ? 1850 : 1550, t);
    lp.frequency.exponentialRampToValueAtTime(750, t + dur);

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.006);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    o1.connect(lp);
    o2.connect(g2);
    g2.connect(lp);
    lp.connect(g);
    g.connect(this.bgmBus);
    if (this.delayNode) {
      const send = ctx.createGain();
      send.gain.value = 0.2;
      g.connect(send);
      send.connect(this.delayNode);
    }

    o1.start(t);
    o2.start(t);
    o1.stop(t + dur + 0.04);
    o2.stop(t + dur + 0.04);
  }

  // Warm velvety mid-register harmonic pad (lowpassed at 920Hz — pure depth, zero hiss)
  _playAirPad(ctx, t, freqs, dur, gainVal) {
    const hp = ctx.createBiquadFilter();
    hp.type = "highpass";
    hp.frequency.value = 180;

    const lp = ctx.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.value = 920;

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + Math.min(0.35, dur * 0.25));
    g.gain.setValueAtTime(gainVal * 0.88, t + dur * 0.72);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    hp.connect(lp);
    lp.connect(g);
    g.connect(this.bgmBus);

    const per = 1 / freqs.length;
    freqs.forEach((freq, i) => {
      const oA = this._track(ctx.createOscillator());
      oA.type = "sine";
      oA.frequency.value = freq;
      oA.detune.value = -4 + i * 2;
      const oB = this._track(ctx.createOscillator());
      oB.type = "triangle";
      oB.frequency.value = freq;
      oB.detune.value = 4 - i * 2;

      const ng = ctx.createGain();
      ng.gain.value = per * 0.55;
      oA.connect(ng);
      oB.connect(ng);
      ng.connect(hp);
      oA.start(t);
      oB.start(t);
      oA.stop(t + dur + 0.04);
      oB.stop(t + dur + 0.04);
    });
  }

  // Velvety round Moog-style sub bass (warm lowpass <= 420Hz, zero buzz)
  _playSubBass(ctx, t, freq, dur, gainVal, punch) {
    const sub = this._track(ctx.createOscillator());
    sub.type = "sine";
    sub.frequency.value = freq;

    const body = this._track(ctx.createOscillator());
    body.type = "triangle";
    body.frequency.value = freq;
    const bg = ctx.createGain();
    bg.gain.value = 0.45;

    const lp = ctx.createBiquadFilter();
    lp.type = "lowpass";
    lp.Q.value = 1.0;
    lp.frequency.setValueAtTime(420 * punch, t);
    lp.frequency.exponentialRampToValueAtTime(145, t + Math.min(dur * 0.55, 0.16));

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.008);
    g.gain.exponentialRampToValueAtTime(0.0001, t + dur);

    sub.connect(lp);
    body.connect(bg);
    bg.connect(lp);
    lp.connect(g);
    g.connect(this.bgmBus);

    sub.start(t);
    body.start(t);
    sub.stop(t + dur + 0.03);
    body.stop(t + dur + 0.03);
  }

  // Soft brushed studio clap (warm band 1150-1500Hz, never harsh)
  _playClap(ctx, t, gainVal) {
    [0, 0.013].forEach((offset, idx) => {
      const noise = this._track(ctx.createBufferSource());
      noise.buffer = this.noiseBuffer;
      const bp = ctx.createBiquadFilter();
      bp.type = "bandpass";
      bp.frequency.value = 1220 + idx * 240;
      bp.Q.value = 1.6;

      const dur = idx === 1 ? 0.068 : 0.02;
      const g = ctx.createGain();
      g.gain.setValueAtTime(0.0001, t + offset);
      g.gain.linearRampToValueAtTime(gainVal * (idx === 1 ? 0.85 : 0.5), t + offset + 0.003);
      g.gain.exponentialRampToValueAtTime(0.0001, t + offset + dur);

      noise.connect(bp);
      bp.connect(g);
      g.connect(this.bgmBus);
      noise.start(t + offset);
      noise.stop(t + offset + dur + 0.01);
    });
  }

  // Warm woody sidestick rimshot (rounded mid knock, zero sharp snap)
  _playRim(ctx, t, gainVal) {
    const osc = this._track(ctx.createOscillator());
    osc.type = "sine";
    osc.frequency.setValueAtTime(680, t);
    osc.frequency.exponentialRampToValueAtTime(340, t + 0.016);

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal * 0.65, t + 0.002);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.032);

    osc.connect(g);
    g.connect(this.bgmBus);
    osc.start(t);
    osc.stop(t + 0.04);

    const noise = this._track(ctx.createBufferSource());
    noise.buffer = this.noiseBuffer;
    const bp = ctx.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.value = 1900;
    bp.Q.value = 2.0;
    const ng = ctx.createGain();
    ng.gain.setValueAtTime(0.0001, t);
    ng.gain.linearRampToValueAtTime(gainVal * 0.35, t + 0.002);
    ng.gain.exponentialRampToValueAtTime(0.0001, t + 0.018);
    noise.connect(bp);
    bp.connect(ng);
    ng.connect(this.bgmBus);
    noise.start(t);
    noise.stop(t + 0.025);
  }

  // Silky brushed soft shaker (lowpassed below 5200Hz, gentle satin texture)
  _playShaker(ctx, t, gainVal) {
    const noise = this._track(ctx.createBufferSource());
    noise.buffer = this.noiseBuffer;
    const bp = ctx.createBiquadFilter();
    bp.type = "bandpass";
    bp.frequency.value = 4600;
    bp.Q.value = 1.6;

    const g = ctx.createGain();
    g.gain.setValueAtTime(0.0001, t);
    g.gain.linearRampToValueAtTime(gainVal, t + 0.006);
    g.gain.exponentialRampToValueAtTime(0.0001, t + 0.03);

    noise.connect(bp);
    bp.connect(g);
    g.connect(this.bgmBus);
    noise.start(t);
    noise.stop(t + 0.038);
  }
}
