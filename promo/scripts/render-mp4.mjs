// Parallel 4-worker deterministic 1920x1080 60fps frame capture + lossless shard concat + FFmpeg AAC mux.
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const outDir = path.join(repoRoot, "promo", "out");
const shardDir = path.join(outDir, "_shards");
fs.mkdirSync(shardDir, { recursive: true });

const FPS = 60;
const DURATION = 90.0;
const TOTAL_FRAMES = Math.round(DURATION * FPS); // 5400 frames
const WORKERS = Number(process.argv[2]) || Math.min(4, Math.max(2, Math.floor(os.cpus().length / 2)));

function findFfmpeg() {
  const candidates = [
    process.env.FFMPEG_PATH,
    path.join(process.env.LOCALAPPDATA || "", "Microsoft", "WinGet", "Links", "ffmpeg.exe"),
    "ffmpeg",
  ].filter(Boolean);
  for (const c of candidates) {
    const r = spawnSync(c, ["-version"], { stdio: "ignore" });
    if (r.status === 0) return c;
  }
  // Search WinGet Packages folder
  const pkgRoot = path.join(process.env.LOCALAPPDATA || "", "Microsoft", "WinGet", "Packages");
  if (fs.existsSync(pkgRoot)) {
    for (const entry of fs.readdirSync(pkgRoot)) {
      if (entry.toLowerCase().includes("ffmpeg")) {
        const stack = [path.join(pkgRoot, entry)];
        while (stack.length) {
          const cur = stack.pop();
          for (const item of fs.readdirSync(cur, { withFileTypes: true })) {
            const full = path.join(cur, item.name);
            if (item.isDirectory()) stack.push(full);
            else if (item.name.toLowerCase() === "ffmpeg.exe") return full;
          }
        }
      }
    }
  }
  throw new Error("ffmpeg.exe not found");
}

const ffmpegPath = findFfmpeg();
console.log(`[render] ffmpeg: ${ffmpegPath}`);
console.log(`[render] ${TOTAL_FRAMES} frames (${DURATION}s @ ${FPS}fps) across ${WORKERS} parallel workers`);

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".ttf": "font/ttf",
  ".woff2": "font/woff2",
};

const server = http.createServer((req, res) => {
  const urlPath = decodeURIComponent((req.url || "/").split("?")[0]);
  let filePath = path.join(repoRoot, urlPath);
  if (fs.existsSync(filePath) && fs.statSync(filePath).isDirectory()) {
    filePath = path.join(filePath, "index.html");
  }
  const resolved = path.resolve(filePath);
  if (!resolved.startsWith(repoRoot) || !fs.existsSync(resolved)) {
    res.writeHead(404);
    res.end("Not found");
    return;
  }
  res.writeHead(200, { "Content-Type": MIME[path.extname(resolved).toLowerCase()] || "application/octet-stream" });
  fs.createReadStream(resolved).pipe(res);
});

await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const port = server.address().port;
const edgePath = "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe";

async function launchEdgeReady(profileDir, debugPort) {
  fs.mkdirSync(profileDir, { recursive: true });
  const edge = spawn(
    edgePath,
    [
      "--headless=new",
      "--no-sandbox",
      "--disable-gpu",
      "--disable-background-networking",
      "--proxy-server=direct://",
      "--proxy-bypass-list=*",
      "--no-first-run",
      "--no-default-browser-check",
      "--disable-extensions",
      "--mute-audio",
      `--user-data-dir=${profileDir}`,
      `--remote-debugging-port=${debugPort}`,
      "--window-size=1920,1080",
      "about:blank",
    ],
    { stdio: ["ignore", "ignore", "ignore"] },
  );

  let ws = null;
  try {
    let wsUrl = null;
    for (let i = 0; i < 50; i++) {
      try {
        const r = await fetch(`http://127.0.0.1:${debugPort}/json/list`);
        const list = await r.json();
        const page = list.find((t) => t.type === "page");
        if (page?.webSocketDebuggerUrl) {
          wsUrl = page.webSocketDebuggerUrl;
          break;
        }
      } catch {}
      await new Promise((r) => setTimeout(r, 150));
    }
    if (!wsUrl) throw new Error("CDP target timeout");

    ws = new WebSocket(wsUrl);
    await new Promise((resolve, reject) => {
      ws.addEventListener("open", resolve, { once: true });
      ws.addEventListener("error", reject, { once: true });
    });

    let seq = 1;
    const pending = new Map();
    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(String(ev.data));
      if (msg.id && pending.has(msg.id)) {
        const { resolve, reject } = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) reject(new Error(msg.error.message));
        else resolve(msg.result);
      }
    });

    const cdp = (method, params = {}, timeoutMs = 15000) =>
      new Promise((resolve, reject) => {
        const id = seq++;
        const timer = setTimeout(() => {
          pending.delete(id);
          reject(new Error(`CDP timeout on ${method}`));
        }, timeoutMs);
        pending.set(id, {
          resolve: (v) => {
            clearTimeout(timer);
            resolve(v);
          },
          reject: (e) => {
            clearTimeout(timer);
            reject(e);
          },
        });
        ws.send(JSON.stringify({ id, method, params }));
      });

    await cdp("Page.enable", {}, 10000);
    await cdp("Runtime.enable", {}, 10000);
    await cdp("Emulation.setDeviceMetricsOverride", {
      width: 1920,
      height: 1080,
      deviceScaleFactor: 1,
      mobile: false,
    });
    await cdp("Page.navigate", { url: `http://127.0.0.1:${port}/promo/index.html?render=1` }, 10000);

    let ready = false;
    for (let i = 0; i < 80; i++) {
      const r = await cdp("Runtime.evaluate", { expression: "window.__promoReady === true", returnByValue: true }, 6000);
      if (r?.result?.value === true) {
        ready = true;
        break;
      }
      await new Promise((res) => setTimeout(res, 100));
    }
    if (!ready) throw new Error("Page did not become ready");
    await new Promise((res) => setTimeout(res, 150));
    return { edge, ws, cdp };
  } catch (err) {
    try {
      ws?.close();
    } catch {}
    try {
      edge.kill("SIGKILL");
    } catch {}
    throw err;
  }
}

function writePipe(stream, buf) {
  if (stream.write(buf)) return Promise.resolve();
  return new Promise((resolve, reject) => {
    const onDrain = () => {
      stream.off("error", onErr);
      resolve();
    };
    const onErr = (err) => {
      stream.off("drain", onDrain);
      reject(err);
    };
    stream.once("drain", onDrain);
    stream.once("error", onErr);
  });
}

async function renderShard(shardIdx, startFrame, endFrame) {
  const shardPath = path.join(shardDir, `shard-${shardIdx}.mp4`);
  let profileDir = "";
  let session = null;

  for (let attempt = 1; attempt <= 5; attempt++) {
    try {
      profileDir = path.join(os.tmpdir(), `fontfox-promo-edge-${process.pid}-${shardIdx}-${attempt}`);
      const debugPort = 9400 + shardIdx * 60 + attempt * 7;
      session = await launchEdgeReady(profileDir, debugPort);
      console.log(`[shard ${shardIdx}] Edge ready (frames ${startFrame}..${endFrame - 1})`);
      break;
    } catch (err) {
      console.warn(`[shard ${shardIdx}] launch attempt ${attempt} failed: ${err.message}`);
    }
  }
  if (!session) throw new Error(`Shard ${shardIdx} could not start Edge`);

  const ff = spawn(
    ffmpegPath,
    [
      "-loglevel",
      "error",
      "-y",
      "-f",
      "image2pipe",
      "-vcodec",
      "png",
      "-framerate",
      String(FPS),
      "-i",
      "-",
      "-c:v",
      "libx264",
      "-preset",
      "medium",
      "-crf",
      "15",
      "-pix_fmt",
      "yuv420p",
      "-g",
      "30",
      "-keyint_min",
      "30",
      "-sc_threshold",
      "0",
      "-color_primaries",
      "bt709",
      "-color_trc",
      "bt709",
      "-colorspace",
      "bt709",
      "-video_track_timescale",
      "60000",
      shardPath,
    ],
    { stdio: ["pipe", "ignore", "pipe"] },
  );

  let ffErr = "";
  ff.stderr.on("data", (d) => {
    ffErr += d.toString();
  });

  const ffDone = new Promise((resolve, reject) => {
    ff.on("close", (code) => {
      if (code === 0) resolve();
      else reject(new Error(`ffmpeg shard ${shardIdx} exited ${code}: ${ffErr}`));
    });
  });

  const count = endFrame - startFrame;
  const tStart = Date.now();
  try {
    // Prime first frame's previous anchors if shard starts mid-Dark-Mode (Explorer rest icon coordinates)
    if (startFrame > 0) {
      const startSec = startFrame / FPS;
      if (startSec >= 58.0 && startSec <= 78.5) {
        await session.cdp("Runtime.evaluate", { expression: "window.seek(61.5); document.body.offsetHeight;", returnByValue: true });
      }
    }

    for (let f = startFrame; f < endFrame; f++) {
      const sec = (f / FPS).toFixed(6);
      await session.cdp("Runtime.evaluate", {
        expression: `window.seek(${sec}); document.body.offsetHeight;`,
        returnByValue: true,
      });
      const shot = await session.cdp("Page.captureScreenshot", {
        format: "png",
        fromSurface: true,
      });
      await writePipe(ff.stdin, Buffer.from(shot.data, "base64"));

      const done = f - startFrame + 1;
      if (done % 150 === 0 || done === count) {
        const elapsed = (Date.now() - tStart) / 1000;
        const fpsRate = (done / Math.max(0.01, elapsed)).toFixed(1);
        console.log(`[shard ${shardIdx}] ${done}/${count} (${((done / count) * 100).toFixed(0)}%) @ ${fpsRate} fps`);
      }
    }
    ff.stdin.end();
    await ffDone;
  } finally {
    try {
      session.ws.close();
    } catch {}
    try {
      session.edge.kill("SIGKILL");
    } catch {}
    try {
      fs.rmSync(profileDir, { recursive: true, force: true });
    } catch {}
  }
  return shardPath;
}

const tAll = Date.now();
const perWorker = Math.ceil(TOTAL_FRAMES / WORKERS);
const ranges = [];
for (let i = 0; i < WORKERS; i++) {
  const s = i * perWorker;
  const e = Math.min(TOTAL_FRAMES, s + perWorker);
  if (s < e) ranges.push([i, s, e]);
}

let shardPaths;
try {
  shardPaths = await Promise.all(ranges.map(([i, s, e]) => renderShard(i, s, e)));
} finally {
  server.close();
}

const concatList = path.join(shardDir, "shards.txt");
fs.writeFileSync(
  concatList,
  shardPaths.map((p) => `file '${p.replace(/\\/g, "/")}'`).join("\n") + "\n",
);

function muxFinal(audioWav, outputMp4) {
  const r = spawnSync(
    ffmpegPath,
    [
      "-loglevel",
      "error",
      "-y",
      "-f",
      "concat",
      "-safe",
      "0",
      "-i",
      concatList,
      "-i",
      audioWav,
      "-c:v",
      "copy",
      "-c:a",
      "aac",
      "-b:a",
      "256k",
      "-ar",
      "48000",
      "-ac",
      "2",
      "-movflags",
      "+faststart",
      "-shortest",
      outputMp4,
    ],
    { encoding: "utf8" },
  );
  if (r.status !== 0) {
    throw new Error(`Final mux failed: ${r.stderr}`);
  }
  const mb = (fs.statSync(outputMp4).size / 1024 / 1024).toFixed(2);
  console.log(`[mux] wrote ${outputMp4} (${mb} MB)`);
}

const wavA = path.join(outDir, "audio-bgmA.wav");
const finalOut = path.join(outDir, "fontfox-promo-1080p60.mp4");

if (!fs.existsSync(wavA)) {
  throw new Error(`Missing audio track: ${wavA}`);
}
muxFinal(wavA, finalOut);

try {
  fs.rmSync(shardDir, { recursive: true, force: true });
} catch {}
console.log(`[render] ALL DONE in ${((Date.now() - tAll) / 1000).toFixed(1)}s!`);
