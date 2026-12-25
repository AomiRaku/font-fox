import { existsSync, readdirSync, readFileSync, renameSync, unlinkSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const config = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));
const product = String(config.productName || "FontFox");
const fullVersion = String(config.version);
const [major = "0", minor = "0", patch = "0"] = fullVersion.split(".");
const displayVersion =
  minor === "0" && patch === "0"
    ? major
    : patch === "0"
      ? `${major}.${minor}`
      : fullVersion;
const expected = `${product}_${displayVersion}_x64.exe`;
const rawSetup = `${product}_${fullVersion}_x64-setup.exe`;
const bundleDir = join(root, "src-tauri", "target", "release", "bundle", "nsis");

if (!existsSync(bundleDir)) {
  console.error(`[installer] 找不到 NSIS 输出目录：${bundleDir}`);
  process.exit(1);
}
const files = readdirSync(bundleDir);
const matched = files.find((name) => name.toLowerCase() === rawSetup.toLowerCase());
const target = join(bundleDir, expected);
if (!matched) {
  if (files.some((name) => name.toLowerCase() === expected.toLowerCase())) {
    console.log(`[installer] 已是目标文件名：${expected}`);
    process.exit(0);
  }
  console.error(`[installer] 找不到当前版本的安装包 ${rawSetup}`);
  process.exit(1);
}
const source = join(bundleDir, matched);
if (matched.toLowerCase() !== expected.toLowerCase()) {
  if (existsSync(target)) unlinkSync(target);
  renameSync(source, target);
}
console.log(`[installer] ${matched} → ${expected}`);
