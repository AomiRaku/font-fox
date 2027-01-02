// Extracts 256x256 PNG images from src-tauri/icons/formats/*.ico into promo/assets/formats/.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const srcDir = path.join(repoRoot, "src-tauri", "icons", "formats");
const outDir = path.join(repoRoot, "promo", "assets", "formats");

fs.mkdirSync(outDir, { recursive: true });

for (const file of fs.readdirSync(srcDir)) {
  if (!file.endsWith(".ico")) continue;
  const buf = fs.readFileSync(path.join(srcDir, file));
  const count = buf.readUInt16LE(4);
  for (let i = 0; i < count; i++) {
    const w = buf[6 + i * 16] || 256;
    if (w !== 256) continue;
    const size = buf.readUInt32LE(6 + i * 16 + 8);
    const offset = buf.readUInt32LE(6 + i * 16 + 12);
    const slice = buf.subarray(offset, offset + size);
    const outName = file.replace(/\.ico$/i, ".png");
    fs.writeFileSync(path.join(outDir, outName), slice);
  }
}
console.log("Extracted 256x256 format icons to", outDir);
