// Captures 10 deterministic 1920x1080 keyframes using local static server + headless Edge CDP.
import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const outDir = process.argv[2] || path.join(repoRoot, "promo", ".keyframes");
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
const debugPort = 9222 + Math.floor(Math.random() * 500);
const userDataDir = path.join(outDir, "_edge_profile");
fs.mkdirSync(userDataDir, { recursive: true });

const edgePath = "C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe";
console.log(`Server on http://127.0.0.1:${port}, launching Edge CDP on ${debugPort}`);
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
    `--user-data-dir=${userDataDir}`,
    `--remote-debugging-port=${debugPort}`,
    "--window-size=1920,1080",
    "about:blank",
  ],
  { stdio: ["ignore", "pipe", "pipe"] },
);
edge.stderr.on("data", (d) => {
  const txt = d.toString().trim();
  if (txt) console.error("[edge]", txt.slice(0, 300));
});
edge.on("exit", (code) => console.log(`[edge] exited with code ${code}`));

async function waitForTargets() {
  for (let i = 0; i < 40; i++) {
    try {
      const res = await fetch(`http://127.0.0.1:${debugPort}/json/list`);
      const list = await res.json();
      const page = list.find((t) => t.type === "page");
      if (page?.webSocketDebuggerUrl) return page.webSocketDebuggerUrl;
    } catch {}
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error("Timed out waiting for Edge CDP");
}

const KEYFRAMES = [
  { name: "v39-01-legacy-big.png", t: 7.0 },
  { name: "v39-02-trio-big.png", t: 11.5 },
  { name: "v39-03-float-search.png", t: 23.0 },
  { name: "v39-04-float-dark.png", t: 62.5 },
  { name: "v39-05-overview-big.png", t: 81.5 },
];

try {
  const wsUrl = await waitForTargets();
  console.log("Connecting CDP:", wsUrl);
  const ws = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", reject, { once: true });
  });
  console.log("CDP connected!");

  let seq = 1;
  const pending = new Map();
  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(ev.data);
    if (msg.method === "Runtime.exceptionThrown") {
      console.error("[page-exception]", JSON.stringify(msg.params?.exceptionDetails));
    }
    if (msg.id && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) reject(new Error(msg.error.message));
      else resolve(msg.result);
    }
  });

  const cdp = (method, params = {}) =>
    new Promise((resolve, reject) => {
      const id = seq++;
      pending.set(id, { resolve, reject });
      ws.send(JSON.stringify({ id, method, params }));
    });

  await cdp("Page.enable");
  await cdp("Runtime.enable");
  await cdp("Emulation.setDeviceMetricsOverride", {
    width: 1920,
    height: 1080,
    deviceScaleFactor: 1,
    mobile: false,
  });

  const targetUrl = `http://127.0.0.1:${port}/promo/index.html?render=1`;
  console.log("Navigating to", targetUrl);
  await cdp("Page.navigate", { url: targetUrl });
  // Wait for window.__promoReady (image decode + font ready + GPU warm-up)
  for (let i = 0; i < 80; i++) {
    const r = await cdp("Runtime.evaluate", {
      expression: "window.__promoReady === true",
      returnByValue: true,
    });
    if (r?.result?.value === true) {
      console.log("Page ready at poll", i);
      break;
    }
    await new Promise((res) => setTimeout(res, 100));
  }
  await new Promise((res) => setTimeout(res, 200));

  for (const kf of KEYFRAMES) {
    console.log(`Seeking ${kf.name} @ ${kf.t}s`);
    const ev = await cdp("Runtime.evaluate", {
      expression: `window.seek(${kf.t}); document.body.offsetHeight;`,
      returnByValue: true,
    });
    console.log(`Eval done for ${kf.name}`);
    if (ev.exceptionDetails) {
      console.error("Seek error:", JSON.stringify(ev.exceptionDetails));
    }
    await new Promise((r) => setTimeout(r, 80));
    const shot = await cdp("Page.captureScreenshot", { format: "png", fromSurface: true });
    const dest = path.join(outDir, kf.name);
    fs.writeFileSync(dest, Buffer.from(shot.data, "base64"));
    console.log(`Captured ${kf.name} @ t=${kf.t}s`);
  }

  ws.close();
} finally {
  edge.kill();
  server.close();
  try {
    fs.rmSync(userDataDir, { recursive: true, force: true });
  } catch {}
  process.exit(0);
}
