import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const config = JSON.parse(readFileSync(join(root, "src-tauri", "tauri.conf.json"), "utf8"));
const [major = "0", minor = "0", patch = "0"] = String(config.version).split(".");
const displayVersion =
  minor === "0" && patch === "0"
    ? major
    : patch === "0"
      ? `${major}.${minor}`
      : String(config.version);
writeFileSync(
  join(root, "src-tauri", "nsis", "version.nsh"),
  `!define DISPLAYVERSION "${displayVersion}"\n`,
  "utf8",
);
console.log(`[installer] display version ${displayVersion}`);
