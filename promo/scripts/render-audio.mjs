// Deterministic 48kHz stereo 16-bit PCM WAV offline renderer using headless Edge OfflineAudioContext.
import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const outDir = path.join(repoRoot, "promo", "out");
fs.mkdirSync(outDir, { recursive: true });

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

async function launchEdgePage(profileDir, debugPort) {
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
      "--window-size=1280,720",
      "about:blank",
    ],
    { stdio: ["ignore", "pipe", "pipe"] },
  );

  let wsUrl = null;
  for (let i = 0; i < 40; i++) {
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
  if (!wsUrl) {
    edge.kill("SIGKILL");
    throw new Error("Timed out waiting for Edge CDP");
  }

  const ws = new WebSocket(wsUrl);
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

  const cdp = (method, params = {}, timeoutMs = 60000) =>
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
  await cdp("Page.navigate", { url: `http://127.0.0.1:${port}/promo/index.html?render=1` }, 10000);

  let ready = false;
  for (let i = 0; i < 60; i++) {
    const r = await cdp("Runtime.evaluate", { expression: "typeof window.renderAudioWavBase64 === 'function'", returnByValue: true }, 5000);
    if (r?.result?.value === true) {
      ready = true;
      break;
    }
    await new Promise((res) => setTimeout(res, 100));
  }
  if (!ready) {
    ws.close();
    edge.kill("SIGKILL");
    throw new Error("Audio page not ready in time");
  }

  return { edge, ws, cdp };
}

const tracks = process.argv.slice(2);
const targetTracks = tracks.length ? tracks : ["b", "a"];
const tmpProfile = path.join(outDir, "_audio_profile");

let session = null;
for (let attempt = 1; attempt <= 3; attempt++) {
  try {
    const debugPort = 9300 + Math.floor(Math.random() * 400);
    console.log(`[audio] launching Edge attempt ${attempt} on port ${debugPort}`);
    session = await launchEdgePage(tmpProfile, debugPort);
    break;
  } catch (err) {
    console.warn(`[audio] attempt ${attempt} failed: ${err.message}`);
  }
}
if (!session) {
  server.close();
  process.exit(1);
}

try {
  for (const track of targetTracks) {
    console.log(`[audio] rendering 48kHz stereo WAV for track "${track}"...`);
    const t0 = Date.now();
    const res = await session.cdp(
      "Runtime.evaluate",
      {
        expression: `window.renderAudioWavBase64(${JSON.stringify(track)})`,
        awaitPromise: true,
        returnByValue: true,
      },
      120000,
    );
    if (res.exceptionDetails) {
      throw new Error(JSON.stringify(res.exceptionDetails));
    }
    const val = res.result.value;
    const wavPath = path.join(outDir, `audio-bgm${track.toUpperCase()}.wav`);
    fs.writeFileSync(wavPath, Buffer.from(val.base64, "base64"));
    const mb = (fs.statSync(wavPath).size / 1024 / 1024).toFixed(2);
    console.log(
      `[audio] wrote ${path.basename(wavPath)} (${mb} MB, ${val.durationSec}s @ ${val.sampleRate}Hz, peak=${val.peak.toFixed(3)}) in ${((Date.now() - t0) / 1000).toFixed(1)}s`,
    );
  }
} finally {
  try {
    session.ws.close();
  } catch {}
  try {
    session.edge.kill("SIGKILL");
  } catch {}
  server.close();
  fs.rmSync(tmpProfile, { recursive: true, force: true });
}
