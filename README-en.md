<div align="center">

<img src="docs/img/FontFox_Logo.webp" width="144" height="144" style="display: block; margin: 0 auto;" alt="icon" />

# FontFox
### A fast, fluid, and easy-to-use local font manager

Made with ❤️ by 羽梦千景 Raku Inkyetta

**English** | [简体中文](README.md) | [日本語](README-ja.md) | [Русский](README-ru.md)



</div>



## Quick Start

Download the latest release [here](https://github.com/AomiRaku/font-fox/releases/latest).

You can also build FontFox from source.



## Overview

FontFox is a local font manager for Windows that lets you **install**, **browse**, **preview**, **inspect details**, **delete**, and **quickly disable or enable** fonts.

When installing fonts, you can select individual font files or choose a folder to **automatically detect** all font files inside it.

Installed fonts can be **searched**, **filtered**, and **grouped by type**, with protected system fonts clearly marked.

You can mark **favorites** or create **collections** to organize and browse fonts in groups, and batch-enable or disable every font in a collection with one click.

By default, disabling fonts uses **Dynamic Mode** (temporary uninstallation), allowing Adobe and other third-party apps to refresh their font lists without restarting whenever possible. Windows' **built-in font hiding** method is also available as an option, though it has no effect in most third-party apps.

In addition, FontFox can associate common font file formats and set **FontFox Font Viewer** as the default opener, replacing the default Windows font viewer for quick previewing, inspecting details, and installing fonts.

Built-in languages include **简体中文**, **繁體中文**, **English**, **Français**, **Русский**, **日本語**, and **한국어**, following the system language by default.



## Features

FontFox includes the following features:

- Install, browse, and preview fonts, mark favorites, inspect font details, delete fonts, and quickly disable or enable fonts.

- Search, filter, and group installed fonts.

- Create font collections to categorize and manage fonts.

- Detect font registry entries whose font files are missing.



## Supported Formats

The **FontFox Font Viewer** module can be set as the **default opener** for font files, replacing the default Windows font viewer for a better experience.

Supported formats include:

- `.ttf`, `.otf`, `.ttc`, `.otc` — four common font formats.
- `.woff`, `.woff2` — two web font formats.
- `.fnt` — BMFont game bitmap font files.
- `.fon` — legacy Windows 3.x raster font files.



## Screenshots

![Main window](docs/screenshots/1001.webp)

![Main window](docs/screenshots/1002.webp)

![Font Viewer](docs/screenshots/1003.webp)



## System Requirements

**Windows 11** is recommended.
Minimum requirement: Windows 10 1809 (64-bit).



## Languages

Built-in languages: 简体中文, English (US), Français, Русский, 日本語, 한국어, and 繁體中文 (Hong Kong / Taiwan / Macau / Classical); follows the system language by default. Language packs are stored in the `lang` folder inside the application directory, and translations can be added manually.



## Developers

- FontFox is currently in early, rapid iteration with frequent plans and changes, so PRs are not open for now. If you have bugs or suggestions, please open an Issue.
- For detailed development documentation, see the [FontFox Development Guide](docs/development.md).
- For architecture details, see the [FontFox Architecture Notes](docs/architecture.md).
- For UI specifications, see the [FontFox UI Specification](docs/ui-spec.md).



## Notes

- Font management runs entirely locally; network access is used only when checking for updates.

- Built with Tauri + Rust. The UI is rendered by WebView2 with no bundled browser. Font previews are rasterized by the Rust backend, and the frontend does not cache fonts.

- When uninstalling, if the disable mode is set to Dynamic Mode, all disabled fonts are automatically restored.

- All UI and features of this project are designed by the author, with functional code implemented with the assistance of Gemini.

- Completely free and licensed under the [Apache 2.0 License](LICENSE). See [NOTICE](NOTICE) for third-party components and data sources.



## Repository Structure

```
src/                Frontend: entry point main.ts, virtual list, row rendering, details, menus, i18n, etc.
src/assets/icons/   Directory for custom icon extensions
src-tauri/src/      Rust: enumeration, parsing, protection rules, hiding/deletion, elevation, settings, and collection storage
src-tauri/src/data/ Bundled system font lists (system_fonts.json / core_fonts.json)
langBuild/          Source language packs (copied to lang/ next to the executable at build time)
docs/               UI specification, architecture notes, development docs, screenshots
tools/              Language-pack copying, third-party license generation, design parsing scripts
```



## Star History

<a href="https://www.star-history.com/?repos=aomiraku%2Ffont-fox&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=aomiraku/font-fox&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=aomiraku/font-fox&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=aomiraku/font-fox&type=date&legend=top-left" />
 </picture>
</a>
