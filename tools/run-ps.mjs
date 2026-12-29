// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/** 跨版本 PowerShell 启动器：优先使用 pwsh，缺失时回退到系统自带 Windows PowerShell。 */

import { spawnSync } from "node:child_process";

const [script, ...rest] = process.argv.slice(2);
if (!script) {
  console.error("Usage: node tools/run-ps.mjs <script.ps1> [args...]");
  process.exit(2);
}

const probe = spawnSync("pwsh", ["-NoProfile", "-Command", "$PSVersionTable.PSVersion.Major"], {
  stdio: "ignore",
});
const shell = !probe.error && probe.status === 0 ? "pwsh" : "powershell";

const result = spawnSync(
  shell,
  ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, ...rest],
  { stdio: "inherit" },
);
if (result.error) {
  console.error(`[run-ps] Failed to launch ${shell}: ${result.error.message}`);
  process.exit(1);
}
process.exit(result.status ?? 1);
