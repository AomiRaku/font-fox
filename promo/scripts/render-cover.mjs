// Captures 1920x1080 Bilibili cover PNG (< 5MB) + safe-zone check preview using headless Edge CDP.
import { spawn } from "node:child_process";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const outDir = path.join(repoRoot, "promo", "out");
const qaDir = process.argv[2] || path.join(outDir, "_cover_qa");
fs.mkdirSync(outDir, { recursive: true });
fs.mkdirSync(qaDir, { recursive: true });

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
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

async function capturePage(url, destPath) {
  for (let attempt = 1; attempt <= 4; attempt++) {
    const profileDir = path.join(os.tmpdir(), `fontfox-cover-${process.pid}-${attempt}-${Date.now()}`);
    const debugPort = 9350 + Math.floor(Math.random() * 400);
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
      if (!wsUrl) throw new Error("CDP timeout");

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

      const cdp = (method, params = {}, timeoutMs = 10000) =>
        new Promise((resolve, reject) => {
          const id = seq++;
          const timer = setTimeout(() => {
            pending.delete(id);
            reject(new Error(`Timeout on ${method}`));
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

      await cdp("Page.enable");
      await cdp("Runtime.enable");
      await cdp("Emulation.setDeviceMetricsOverride", {
        width: 1920,
        height: 1080,
        deviceScaleFactor: 1,
        mobile: false,
      });
      await cdp("Page.navigate", { url });
      let ready = false;
      for (let i = 0; i < 60; i++) {
        const r = await cdp("Runtime.evaluate", { expression: "window.__coverReady === true", returnByValue: true });
        if (r?.result?.value === true) {
          ready = true;
          break;
        }
        await new Promise((r) => setTimeout(r, 100));
      }
      if (!ready) throw new Error("Cover not ready");
      await new Promise((r) => setTimeout(r, 120));
      const shot = await cdp("Page.captureScreenshot", { format: "png", fromSurface: true });
      fs.writeFileSync(destPath, Buffer.from(shot.data, "base64"));
      const kb = (fs.statSync(destPath).size / 1024).toFixed(1);
      console.log(`[cover] wrote ${destPath} (${kb} KB)`);
      return;
    } catch (err) {
      console.warn(`[cover] attempt ${attempt} failed: ${err.message}`);
    } finally {
      try {
        ws?.close();
      } catch {}
      try {
        edge.kill("SIGKILL");
      } catch {}
      try {
        fs.rmSync(profileDir, { recursive: true, force: true });
      } catch {}
    }
  }
  throw new Error("Failed to capture cover");
}

try {
  await capturePage(`http://127.0.0.1:${port}/promo/cover.html`, path.join(outDir, "fontfox-cover-1080p.png"));
  await capturePage(`http://127.0.0.1:${port}/promo/cover.html?guides=1`, path.join(qaDir, "cover-guides.png"));
} finally {
  server.close();
}
