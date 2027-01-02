// Extracts and normalizes the exact SVG icons referenced by src/icons.ts into promo/icons-data.js.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..", "..");
const ixDir = path.join(repoRoot, "node_modules", "@siemens", "ix-icons", "svg");
const customDir = path.join(repoRoot, "src", "assets", "icons");

const ICON_FILES = {
  add: path.join(ixDir, "add.svg"),
  "chevron-down": path.join(ixDir, "chevron-down.svg"),
  "chevron-left": path.join(ixDir, "chevron-left.svg"),
  "chevron-right": path.join(ixDir, "chevron-right.svg"),
  "chevron-up": path.join(ixDir, "chevron-up.svg"),
  "chevron-expand": path.join(customDir, "chevron-expand.svg"),
  "chevron-collapse": path.join(customDir, "chevron-collapse.svg"),
  configuration: path.join(ixDir, "configuration.svg"),
  "control-textbox": path.join(ixDir, "control-textbox.svg"),
  document: path.join(ixDir, "document.svg"),
  "document-info": path.join(ixDir, "document-info.svg"),
  "document-success": path.join(ixDir, "document-success.svg"),
  "document-bulk": path.join(customDir, "document-bulk-filled.svg"),
  reset: path.join(ixDir, "reset.svg"),
  "data-type-string": path.join(ixDir, "data-type-string.svg"),
  filter: path.join(ixDir, "filter.svg"),
  "filter-filled": path.join(ixDir, "filter-filled.svg"),
  "checkbox-check": path.join(customDir, "checkbox-check.svg"),
  "checkbox-cross": path.join(customDir, "checkbox-cross.svg"),
  about: path.join(ixDir, "about.svg"),
  "more-menu": path.join(ixDir, "more-menu.svg"),
  cogwheel: path.join(ixDir, "cogwheel.svg"),
  "earth-filled": path.join(ixDir, "earth-filled.svg"),
  "app-menu": path.join(customDir, "app-menu.svg"),
  "fontfox-mark": path.join(customDir, "fontfox-mark.svg"),
  "error-filled": path.join(ixDir, "error-filled.svg"),
  "expand-all": path.join(ixDir, "expand-all.svg"),
  "navigation-right": path.join(ixDir, "navigation-right.svg"),
  "navigation-right-hide": path.join(ixDir, "navigation-right-hide.svg"),
  "heart-filled": path.join(ixDir, "heart-filled.svg"),
  "open-external": path.join(ixDir, "open-external.svg"),
  "eye-cancelled-filled": path.join(ixDir, "eye-cancelled-filled.svg"),
  folder: path.join(ixDir, "folder.svg"),
  "folder-open-filled": path.join(ixDir, "folder-open-filled.svg"),
  "github-logo": path.join(ixDir, "github-logo.svg"),
  import: path.join(ixDir, "import.svg"),
  export: path.join(ixDir, "export.svg"),
  "list-add": path.join(ixDir, "list-add.svg"),
  "trashcan-filled": path.join(ixDir, "trashcan-filled.svg"),
  "light-dark": path.join(ixDir, "light-dark.svg"),
  "table-rows": path.join(ixDir, "table-rows.svg"),
  "text-alignment-justified": path.join(ixDir, "text-alginment-justified.svg"),
  tiles: path.join(ixDir, "tiles.svg"),
  close: path.join(ixDir, "close.svg"),
  lock: path.join(ixDir, "lock.svg"),
  minus: path.join(ixDir, "minus.svg"),
  "mouse-click": path.join(ixDir, "mouse-click.svg"),
  workspace: path.join(ixDir, "workspace.svg"),
  refresh: path.join(ixDir, "refresh.svg"),
  search: path.join(ixDir, "search.svg"),
  maximize: path.join(ixDir, "square.svg"),
  restore: path.join(ixDir, "copy.svg"),
};

const COLOR_ICONS = new Set(["fontfox-mark"]);

function normalizeSvg(raw, preserveColor) {
  let s = raw
    .replace(/<\?xml[^>]*\?>/gi, "")
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<title[\s\S]*?<\/title>/gi, "")
    .replace(/<desc[\s\S]*?<\/desc>/gi, "")
    .trim();

  if (!preserveColor) {
    // Parse inline <style> rules if present
    const classMap = new Map();
    s = s.replace(/<style[^>]*>([\s\S]*?)<\/style>/gi, (_, css) => {
      for (const m of css.matchAll(/\.([\w:-]+)\s*\{([^}]*)\}/g)) {
        const decls = {};
        for (const part of m[2].split(";")) {
          const i = part.indexOf(":");
          if (i < 0) continue;
          const k = part.slice(0, i).trim().toLowerCase();
          const v = part.slice(i + 1).trim();
          if (k && v) decls[k] = v;
        }
        classMap.set(m[1], decls);
      }
      return "";
    });

    // Replace class attributes referencing style rules
    s = s.replace(/\sclass="([^"]+)"/g, (_, cls) => {
      let attrs = "";
      for (const name of cls.split(/\s+/)) {
        const decls = classMap.get(name);
        if (!decls) continue;
        for (const [k, v] of Object.entries(decls)) {
          if (k === "fill" || k === "stroke") {
            attrs += ` ${k}="${v.toLowerCase() === "none" ? "none" : "currentColor"}"`;
          } else if (/^(stroke-width|stroke-linecap|stroke-linejoin|fill-rule|clip-rule)$/.test(k)) {
            attrs += ` ${k}="${v}"`;
          }
        }
      }
      return attrs;
    });

    // Normalize fill and stroke attributes
    s = s.replace(/\b(fill|stroke)="([^"]+)"/gi, (_, attr, val) => {
      const lower = val.trim().toLowerCase();
      return `${attr}="${lower === "none" ? "none" : "currentColor"}"`;
    });

    // Strip inline style attributes after normalizing fills/strokes if any
    s = s.replace(/\sstyle="([^"]*)"/gi, (_, styleVal) => {
      let attrs = "";
      for (const part of styleVal.split(";")) {
        const i = part.indexOf(":");
        if (i < 0) continue;
        const k = part.slice(0, i).trim().toLowerCase();
        const v = part.slice(i + 1).trim();
        if (k === "fill" || k === "stroke") {
          attrs += ` ${k}="${v.toLowerCase() === "none" ? "none" : "currentColor"}"`;
        } else if (/^(stroke-width|stroke-linecap|stroke-linejoin|fill-rule|clip-rule)$/.test(k)) {
          attrs += ` ${k}="${v}"`;
        }
      }
      return attrs;
    });
  }

  const isStroke = !preserveColor && /\bstroke="currentColor"/.test(s);

  // Clean root <svg ...> attributes
  s = s.replace(/<svg\b([^>]*)>/i, (_, attrs) => {
    const vbMatch = attrs.match(/\bviewBox="([^"]+)"/i);
    const wMatch = attrs.match(/\bwidth="([\d.]+)"/i);
    const hMatch = attrs.match(/\bheight="([\d.]+)"/i);
    const viewBox = vbMatch
      ? vbMatch[1]
      : wMatch && hMatch
        ? `0 0 ${wMatch[1]} ${hMatch[1]}`
        : "0 0 24 24";
    if (preserveColor) {
      return `<svg viewBox="${viewBox}" aria-hidden="true" focusable="false">`;
    }
    return isStroke
      ? `<svg viewBox="${viewBox}" fill="none" stroke="currentColor" aria-hidden="true" focusable="false">`
      : `<svg viewBox="${viewBox}" fill="currentColor" aria-hidden="true" focusable="false">`;
  });

  // Remove stray id/data-name/xmlns noise on inner tags
  s = s.replace(/\s(data-name|enable-background)="[^"]*"/gi, "");
  // For fill-based icons, remove inner fill="none" wrappers so paths inherit root currentColor
  if (!preserveColor && !isStroke) {
    s = s.replace(/(<svg\b[^>]*>)([\s\S]*)/i, (_, head, body) => {
      return head + body.replace(/\sfill="none"/gi, "");
    });
  }
  return s.replace(/\s+/g, " ").replace(/>\s+</g, "><").trim();
}

const out = {};
for (const [name, file] of Object.entries(ICON_FILES)) {
  const raw = fs.readFileSync(file, "utf8");
  out[name] = normalizeSvg(raw, COLOR_ICONS.has(name));
}

const target = path.join(repoRoot, "promo", "icons-data.js");
const content = `// Auto-generated from @siemens/ix-icons and src/assets/icons to keep promo icons 1:1 with FontFox.\nexport const ICONS = ${JSON.stringify(out, null, 2)};\n\nexport function iconHtml(name, className = "") {\n  const raw = ICONS[name];\n  if (!raw) return "";\n  if (!className) return raw;\n  return raw.replace("<svg ", \`<svg class="\${className}" \`);\n}\n\nexport function mountIcons(root = document) {\n  for (const slot of root.querySelectorAll("[data-icon]")) {\n    const name = slot.dataset.icon;\n    if (!ICONS[name]) continue;\n    const cls = slot.className.replace(/\\s*icon-slot\\s*/, "").trim();\n    const tpl = document.createElement("template");\n    tpl.innerHTML = iconHtml(name, cls);\n    slot.replaceWith(tpl.content.firstElementChild);\n  }\n}\n`;

fs.writeFileSync(target, content, "utf8");
console.log(`Wrote ${Object.keys(out).length} icons to ${target}`);
