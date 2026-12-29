// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! AngelCode BMFont（`.fnt`）位图字体的解析、元信息提取与 PNG 图集预览栅格化。
//! 支持二进制（`BMF\x03`）、纯文本（`info face=...`）与 XML（`<font>`）三种格式。

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use crate::parse::FontMeta;

/// 单个 `.fnt` 描述文件允许的最大体积（16 MiB）。
const MAX_FNT_BYTES: usize = 16 * 1024 * 1024;
/// 单张图集 PNG 允许的最大宽高（防止畸形文件 OOM）。
const MAX_PAGE_DIM: u32 = 8192;
/// 缓存最多保留的 BMFont 实例数（图集 PNG 较大，严格限制常驻数量）。
const MAX_CACHED_BMFONTS: usize = 2;
/// 位图四周留白、折行上限与输出尺寸上限，与 `preview.rs` 保持一致。
const PAD: i32 = 2;
const MAX_LINES: usize = 8;
const MAX_BITMAP_WIDTH: u32 = 4096;
const MAX_BITMAP_HEIGHT: u32 = 2048;

type CachedBmFontEntry = (String, String, Arc<BmFontFile>);
static BMFONT_CACHE: OnceLock<Mutex<VecDeque<CachedBmFontEntry>>> = OnceLock::new();

/// 释放已缓存的 BMFont 描述与解码图集。
pub fn clear_cache() {
    if let Some(cache) = BMFONT_CACHE.get() {
        if let Ok(mut list) = cache.lock() {
            list.clear();
        }
    }
}

/// 根据扩展名判断是否为 `.fnt`（BMFont 位图字体）。
pub fn is_bmfont_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("fnt"))
}

#[derive(Debug, Clone, Copy)]
struct BmGlyph {
    x: u16,
    y: u16,
    width: u16,
    height: u16,
    xoffset: i16,
    yoffset: i16,
    xadvance: i16,
    page: u8,
    chnl: u8,
}

struct BmPageImage {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
    /// 全部非透明像素均为同一色值时为 `true`（按当前主题文字色着色）；含描边或多色时为 `false`（保留原色）。
    monochrome: bool,
}

pub struct BmFontFile {
    face: String,
    size: u16,
    bold: bool,
    italic: bool,
    line_height: u16,
    page_files: Vec<String>,
    glyphs: HashMap<u32, BmGlyph>,
    kernings: HashMap<(u32, u32), i16>,
    sample_chars: Vec<char>,
    base_dir: PathBuf,
    pages: Mutex<HashMap<u8, Option<Arc<BmPageImage>>>>,
}

impl BmFontFile {
    fn style_name(&self) -> String {
        match (self.bold, self.italic) {
            (true, true) => "Bold Italic".to_string(),
            (true, false) => "Bold".to_string(),
            (false, true) => "Italic".to_string(),
            (false, false) => "Regular".to_string(),
        }
    }

    fn effective_line_height(&self) -> f32 {
        self.line_height.max(self.size).max(8) as f32
    }

    fn space_advance(&self) -> f32 {
        if let Some(g) = self.glyphs.get(&(b' ' as u32)) {
            if g.xadvance > 0 {
                return g.xadvance as f32;
            }
        }
        (self.effective_line_height() * 0.4).max(4.0)
    }

    fn is_monospace(&self) -> bool {
        let mut ref_adv: Option<i16> = None;
        let mut checked = 0usize;
        for code in 0x21u32..=0x7Eu32 {
            let Some(g) = self.glyphs.get(&code) else {
                continue;
            };
            if g.xadvance <= 0 {
                continue;
            }
            match ref_adv {
                None => ref_adv = Some(g.xadvance),
                Some(prev) if prev != g.xadvance => return false,
                _ => {}
            }
            checked += 1;
        }
        checked >= 10
    }

    fn detect_languages(&self) -> (String, Vec<String>) {
        let mut cjk = 0usize;
        let mut hangul = 0usize;
        let mut kana = 0usize;
        let mut latin = 0usize;
        let mut cyrillic = 0usize;
        let mut greek = 0usize;
        let mut arabic = 0usize;
        let mut hebrew = 0usize;
        let mut thai = 0usize;

        for &code in self.glyphs.keys() {
            match code {
                0x4E00..=0x9FFF | 0x3400..=0x4DBF => cjk += 1,
                0xAC00..=0xD7AF | 0x1100..=0x11FF => hangul += 1,
                0x3040..=0x30FF => kana += 1,
                0x0041..=0x005A | 0x0061..=0x007A => latin += 1,
                0x0400..=0x04FF => cyrillic += 1,
                0x0370..=0x03FF => greek += 1,
                0x0600..=0x06FF => arabic += 1,
                0x0590..=0x05FF => hebrew += 1,
                0x0E00..=0x0E7F => thai += 1,
                _ => {}
            }
        }

        let mut langs = Vec::new();
        if cjk >= 20 && kana < 20 {
            langs.push("中文".to_string());
        }
        if kana >= 20 {
            langs.push("日文".to_string());
            if cjk >= 200 {
                langs.push("中文".to_string());
            }
        }
        if hangul >= 20 {
            langs.push("韩文".to_string());
        }
        if cyrillic >= 20 {
            langs.push("俄语".to_string());
        }
        if greek >= 16 {
            langs.push("希腊语".to_string());
        }
        if arabic >= 16 {
            langs.push("阿拉伯语".to_string());
        }
        if hebrew >= 16 {
            langs.push("希伯来语".to_string());
        }
        if thai >= 16 {
            langs.push("泰语".to_string());
        }
        if latin >= 20 {
            langs.push("英语".to_string());
        }

        let primary = langs
            .first()
            .cloned()
            .unwrap_or_else(|| "未知".to_string());
        (primary, langs)
    }

    fn sample_text(&self) -> Option<String> {
        if self.sample_chars.is_empty() {
            return None;
        }
        let mut out = String::new();
        for &ch in &self.sample_chars {
            if ch.is_ascii_graphic() {
                out.push(ch);
                if out.chars().count() >= 24 {
                    return Some(out);
                }
            }
        }
        for &ch in &self.sample_chars {
            if !ch.is_ascii_graphic() && !ch.is_control() && !ch.is_whitespace() {
                out.push(ch);
                if out.chars().count() >= 24 {
                    break;
                }
            }
        }
        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    fn load_page(&self, page_id: u8) -> Option<Arc<BmPageImage>> {
        if let Ok(guard) = self.pages.lock() {
            if let Some(cached) = guard.get(&page_id) {
                return cached.clone();
            }
        }

        let loaded = self
            .page_files
            .get(page_id as usize)
            .and_then(|file| resolve_page_path(&self.base_dir, file))
            .and_then(|path| decode_png_page(&path).ok())
            .map(Arc::new);

        if let Ok(mut guard) = self.pages.lock() {
            guard.insert(page_id, loaded.clone());
        }
        loaded
    }
}

fn resolve_page_path(base_dir: &Path, page_file: &str) -> Option<PathBuf> {
    let trimmed = page_file.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    // 防止路径穿越：仅允许当前目录或子目录内的纯相对路径（排除 Windows 盘符与根路径）
    let rel = Path::new(trimmed);
    if rel
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir))
    {
        let candidate = base_dir.join(rel);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    // 回退到同目录同名文件
    let file_name = rel.file_name()?;
    let candidate = base_dir.join(file_name);
    if candidate.is_file() {
        Some(candidate)
    } else {
        None
    }
}

fn decode_png_page(path: &Path) -> Result<BmPageImage, String> {
    let file = File::open(path).map_err(|err| format!("Failed to open BMFont atlas: {err}"))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|err| format!("Failed to decode BMFont PNG header: {err}"))?;
    let info = reader.info();
    if info.width == 0 || info.height == 0 || info.width > MAX_PAGE_DIM || info.height > MAX_PAGE_DIM
    {
        return Err("BMFont PNG dimensions out of range.".to_string());
    }
    let buf_size = reader.output_buffer_size();
    let mut raw = vec![0u8; buf_size];
    let frame = reader
        .next_frame(&mut raw)
        .map_err(|err| format!("Failed to decode BMFont PNG frame: {err}"))?;
    let src = &raw[..frame.buffer_size()];
    let w = frame.width;
    let h = frame.height;
    let pixel_count = (w as usize)
        .checked_mul(h as usize)
        .ok_or_else(|| "BMFont PNG dimensions overflow.".to_string())?;

    let rgba = match frame.color_type {
        png::ColorType::Rgba => src.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(pixel_count * 4);
            for px in src.chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(pixel_count * 4);
            for px in src.chunks_exact(2) {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(pixel_count * 4);
            for &g in src {
                out.extend_from_slice(&[255, 255, 255, g]);
            }
            out
        }
        png::ColorType::Indexed => return Err("Unexpected indexed PNG after EXPAND.".to_string()),
    };

    let monochrome = detect_monochrome(&rgba);
    Ok(BmPageImage {
        width: w,
        height: h,
        rgba,
        monochrome,
    })
}

/// 采样检测图集可见像素是否为单一色值：单色（如纯白透明蒙版）随主题色着色，多色/描边保留原色。
fn detect_monochrome(rgba: &[u8]) -> bool {
    let mut reference: Option<(u8, u8, u8)> = None;
    let step = if rgba.len() > 1024 * 1024 * 4 { 4 } else { 1 };
    for px in rgba.chunks_exact(4).step_by(step) {
        if px[3] < 32 {
            continue;
        }
        let rgb = (px[0], px[1], px[2]);
        match reference {
            None => reference = Some(rgb),
            Some((r0, g0, b0)) => {
                if r0.abs_diff(rgb.0) > 16 || g0.abs_diff(rgb.1) > 16 || b0.abs_diff(rgb.2) > 16 {
                    return false;
                }
            }
        }
    }
    true
}

fn read_u16_le(data: &[u8], off: usize) -> Option<u16> {
    let bytes = data.get(off..off + 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_i16_le(data: &[u8], off: usize) -> Option<i16> {
    let bytes = data.get(off..off + 2)?;
    Some(i16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32_le(data: &[u8], off: usize) -> Option<u32> {
    let bytes = data.get(off..off + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_cstr(data: &[u8], off: usize) -> String {
    let Some(slice) = data.get(off..) else {
        return String::new();
    };
    let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn collect_samples(glyphs: &HashMap<u32, BmGlyph>) -> Vec<char> {
    let mut codes: Vec<u32> = glyphs
        .iter()
        .filter(|(_, g)| g.width > 0 && g.height > 0)
        .map(|(&code, _)| code)
        .collect();
    codes.sort_unstable();
    let mut out = Vec::new();
    for code in codes {
        let Some(ch) = char::from_u32(code) else {
            continue;
        };
        if ch.is_control() || ch.is_whitespace() {
            continue;
        }
        out.push(ch);
        if out.len() >= 128 {
            break;
        }
    }
    out
}

fn parse_binary(data: &[u8], base_dir: PathBuf) -> Result<BmFontFile, String> {
    if data.len() < 4 || &data[0..4] != b"BMF\x03" {
        return Err("Not a BMFont v3 binary file.".to_string());
    }

    let mut face = String::new();
    let mut size: u16 = 0;
    let mut bold = false;
    let mut italic = false;
    let mut line_height: u16 = 0;
    let mut page_files: Vec<String> = Vec::new();
    let mut glyphs: HashMap<u32, BmGlyph> = HashMap::new();
    let mut kernings: HashMap<(u32, u32), i16> = HashMap::new();

    let mut pos = 4usize;
    while pos + 5 <= data.len() {
        let block_type = data[pos];
        let block_size = read_u32_le(data, pos + 1).unwrap_or(0) as usize;
        pos += 5;
        let Some(payload) = data.get(pos..pos.saturating_add(block_size)) else {
            break;
        };
        pos += block_size;

        match block_type {
            1 if payload.len() >= 14 => {
                size = read_i16_le(payload, 0).unwrap_or(0).unsigned_abs();
                let bits = payload[2];
                // AngelCode BMFont binary bitField（MSB 起）：bit 2 (0x20)=italic, bit 3 (0x10)=bold
                italic = (bits & 0x20) != 0;
                bold = (bits & 0x10) != 0;
                face = read_cstr(payload, 14);
            }
            2 if payload.len() >= 15 => {
                line_height = read_u16_le(payload, 0).unwrap_or(0);
            }
            3 => {
                for seg in payload.split(|&b| b == 0) {
                    if seg.is_empty() {
                        continue;
                    }
                    let name = String::from_utf8_lossy(seg).trim().to_string();
                    if !name.is_empty() {
                        page_files.push(name);
                    }
                }
            }
            4 => {
                for rec in payload.chunks_exact(20) {
                    let id = read_u32_le(rec, 0).unwrap_or(0);
                    let glyph = BmGlyph {
                        x: read_u16_le(rec, 4).unwrap_or(0),
                        y: read_u16_le(rec, 6).unwrap_or(0),
                        width: read_u16_le(rec, 8).unwrap_or(0),
                        height: read_u16_le(rec, 10).unwrap_or(0),
                        xoffset: read_i16_le(rec, 12).unwrap_or(0),
                        yoffset: read_i16_le(rec, 14).unwrap_or(0),
                        xadvance: read_i16_le(rec, 16).unwrap_or(0),
                        page: rec[18],
                        chnl: rec[19],
                    };
                    glyphs.insert(id, glyph);
                }
            }
            5 => {
                for rec in payload.chunks_exact(10) {
                    let first = read_u32_le(rec, 0).unwrap_or(0);
                    let second = read_u32_le(rec, 4).unwrap_or(0);
                    let amount = read_i16_le(rec, 8).unwrap_or(0);
                    if amount != 0 {
                        kernings.insert((first, second), amount);
                    }
                }
            }
            _ => {}
        }
    }

    if glyphs.is_empty() || page_files.is_empty() {
        return Err("BMFont binary contains no glyphs or page definitions.".to_string());
    }

    let sample_chars = collect_samples(&glyphs);
    Ok(BmFontFile {
        face,
        size,
        bold,
        italic,
        line_height,
        page_files,
        glyphs,
        kernings,
        sample_chars,
        base_dir,
        pages: Mutex::new(HashMap::new()),
    })
}

/// 解析一行 `key=value` / `key="quoted value"` 属性对。
fn parse_kv_pairs(line: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        while i < len && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let key_start = i;
        while i < len && bytes[i] != b'=' && !bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= len || bytes[i] != b'=' {
            while i < len && !bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            continue;
        }
        let key = &line[key_start..i];
        i += 1; // skip '='
        if i < len && bytes[i] == b'"' {
            i += 1;
            let val_start = i;
            while i < len && bytes[i] != b'"' {
                i += 1;
            }
            let val = &line[val_start..i];
            if i < len && bytes[i] == b'"' {
                i += 1;
            }
            out.push((key, val));
        } else {
            let val_start = i;
            while i < len && !bytes[i].is_ascii_whitespace() && bytes[i] != b'/' && bytes[i] != b'>'
            {
                i += 1;
            }
            out.push((key, &line[val_start..i]));
        }
    }
    out
}

fn parse_text_or_xml(text: &str, base_dir: PathBuf) -> Result<BmFontFile, String> {
    let mut face = String::new();
    let mut size: u16 = 0;
    let mut bold = false;
    let mut italic = false;
    let mut line_height: u16 = 0;
    let mut page_map: HashMap<usize, String> = HashMap::new();
    let mut glyphs: HashMap<u32, BmGlyph> = HashMap::new();
    let mut kernings: HashMap<(u32, u32), i16> = HashMap::new();

    let is_xml = text.trim_start().starts_with('<');
    let mut handle_record = |tag: &str, attrs: &str| {
        let pairs = parse_kv_pairs(attrs);
        let get = |k: &str| pairs.iter().find(|(pk, _)| *pk == k).map(|(_, v)| *v);
        match tag {
            "info" => {
                if let Some(v) = get("face") {
                    face = v.trim().to_string();
                }
                if let Some(v) = get("size").and_then(|s| s.parse::<i32>().ok()) {
                    size = v.unsigned_abs().min(u16::MAX as u32) as u16;
                }
                if let Some(v) = get("bold") {
                    bold = v == "1" || v.eq_ignore_ascii_case("true");
                }
                if let Some(v) = get("italic") {
                    italic = v == "1" || v.eq_ignore_ascii_case("true");
                }
            }
            "common" => {
                if let Some(v) = get("lineHeight").and_then(|s| s.parse::<u16>().ok()) {
                    line_height = v;
                }
            }
            "page" => {
                if let (Some(id), Some(file)) = (
                    get("id").and_then(|s| s.parse::<usize>().ok()),
                    get("file"),
                ) {
                    if !file.is_empty() && id < 256 {
                        page_map.insert(id, file.to_string());
                    }
                }
            }
            "char" => {
                let Some(id) = get("id").and_then(|s| s.parse::<u32>().ok()) else {
                    return;
                };
                let glyph = BmGlyph {
                    x: get("x").and_then(|s| s.parse::<u16>().ok()).unwrap_or(0),
                    y: get("y").and_then(|s| s.parse::<u16>().ok()).unwrap_or(0),
                    width: get("width").and_then(|s| s.parse::<u16>().ok()).unwrap_or(0),
                    height: get("height")
                        .and_then(|s| s.parse::<u16>().ok())
                        .unwrap_or(0),
                    xoffset: get("xoffset")
                        .and_then(|s| s.parse::<i16>().ok())
                        .unwrap_or(0),
                    yoffset: get("yoffset")
                        .and_then(|s| s.parse::<i16>().ok())
                        .unwrap_or(0),
                    xadvance: get("xadvance")
                        .and_then(|s| s.parse::<i16>().ok())
                        .unwrap_or(0),
                    page: get("page").and_then(|s| s.parse::<u8>().ok()).unwrap_or(0),
                    chnl: get("chnl").and_then(|s| s.parse::<u8>().ok()).unwrap_or(15),
                };
                glyphs.insert(id, glyph);
            }
            "kerning" => {
                if let (Some(first), Some(second), Some(amount)) = (
                    get("first").and_then(|s| s.parse::<u32>().ok()),
                    get("second").and_then(|s| s.parse::<u32>().ok()),
                    get("amount").and_then(|s| s.parse::<i16>().ok()),
                ) {
                    if amount != 0 {
                        kernings.insert((first, second), amount);
                    }
                }
            }
            _ => {}
        }
    };

    if is_xml {
        let mut rest = text;
        while let Some(start) = rest.find('<') {
            rest = &rest[start + 1..];
            let Some(end) = rest.find('>') else {
                break;
            };
            let inner = rest[..end].trim();
            rest = &rest[end + 1..];
            if inner.is_empty() || inner.starts_with('/') || inner.starts_with('?') || inner.starts_with('!') {
                continue;
            }
            let inner = inner.trim_end_matches('/').trim();
            let mut parts = inner.splitn(2, char::is_whitespace);
            let tag = parts.next().unwrap_or("");
            let attrs = parts.next().unwrap_or("");
            handle_record(tag, attrs);
        }
    } else {
        for raw_line in text.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            let mut parts = line.splitn(2, char::is_whitespace);
            let tag = parts.next().unwrap_or("");
            let attrs = parts.next().unwrap_or("");
            handle_record(tag, attrs);
        }
    }

    if glyphs.is_empty() || page_map.is_empty() {
        return Err("Unsupported or invalid BMFont file.".to_string());
    }

    let max_id = page_map.keys().copied().max().unwrap_or(0);
    let mut page_files = vec![String::new(); max_id + 1];
    for (id, file) in page_map {
        page_files[id] = file;
    }

    let sample_chars = collect_samples(&glyphs);
    Ok(BmFontFile {
        face,
        size,
        bold,
        italic,
        line_height,
        page_files,
        glyphs,
        kernings,
        sample_chars,
        base_dir,
        pages: Mutex::new(HashMap::new()),
    })
}

/// 解析 BMFont 字节（自动识别二进制 `BMF\x03`、纯文本与 XML）。
pub fn parse_bytes(data: &[u8], base_dir: PathBuf) -> Result<BmFontFile, String> {
    if data.len() < 12 || data.len() > MAX_FNT_BYTES {
        return Err("Invalid BMFont file size.".to_string());
    }
    if &data[0..4] == b"BMF\x03" {
        return parse_binary(data, base_dir);
    }
    let text = std::str::from_utf8(data)
        .map_err(|_| "Unsupported FNT format (expected AngelCode BMFont).".to_string())?;
    let trimmed = text.trim_start_matches('\u{FEFF}').trim_start();
    if trimmed.starts_with("info ") || trimmed.starts_with('<') {
        parse_text_or_xml(trimmed, base_dir)
    } else {
        Err("Unsupported FNT format (expected AngelCode BMFont).".to_string())
    }
}

fn file_stamp(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(meta) => {
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            format!("{}:{}", meta.len(), modified)
        }
        Err(_) => "0:0".to_string(),
    }
}

/// 加载并缓存 BMFont 描述文件（PNG 图集按需懒加载）。
pub fn load_file(path: &Path) -> Result<Arc<BmFontFile>, String> {
    let key = path.to_string_lossy().to_string();
    let stamp = file_stamp(path);
    let cache = BMFONT_CACHE.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Ok(mut list) = cache.lock() {
        if let Some(pos) = list.iter().position(|(p, s, _)| p == &key && s == &stamp) {
            let entry = list.remove(pos).expect("index valid");
            let value = entry.2.clone();
            list.push_back(entry);
            return Ok(value);
        }
    }

    let meta =
        std::fs::metadata(path).map_err(|err| format!("Failed to read BMFont file: {err}"))?;
    if meta.len() as usize > MAX_FNT_BYTES {
        return Err("BMFont file exceeds size limit.".to_string());
    }
    let bytes = std::fs::read(path).map_err(|err| format!("Failed to read BMFont file: {err}"))?;
    let base_dir = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let parsed = Arc::new(parse_bytes(&bytes, base_dir)?);

    if let Ok(mut list) = cache.lock() {
        list.push_back((key, stamp, parsed.clone()));
        while list.len() > MAX_CACHED_BMFONTS {
            list.pop_front();
        }
    }
    Ok(parsed)
}

/// 轻量读取 BMFont 展示名称（不解码 PNG）。
pub fn peek_display_name(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > MAX_FNT_BYTES as u64 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let base_dir = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let file = parse_bytes(&bytes, base_dir).ok()?;
    if !file.face.is_empty() {
        let style = file.style_name();
        Some(if style == "Regular" {
            file.face
        } else {
            format!("{} {style}", file.face)
        })
    } else {
        path.file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
    }
}

/// 读取 BMFont 元信息（不解码 PNG）。
pub fn read_meta(path: &Path) -> Result<(FontMeta, Vec<(u32, String)>), String> {
    let file = load_file(path)?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let family = if file.face.is_empty() {
        stem
    } else {
        file.face.clone()
    };
    let style = file.style_name();
    let full_name = if style == "Regular" {
        family.clone()
    } else {
        format!("{family} {style}")
    };
    let (language, languages) = file.detect_languages();
    let mut layout_features = Vec::new();
    if !file.kernings.is_empty() {
        layout_features.push("kerning".to_string());
    }

    let meta = FontMeta {
        family: family.clone(),
        style,
        full_name,
        language,
        languages,
        monospace: file.is_monospace(),
        layout_features,
        families: vec![family],
        face_index: 0,
        format: "BMFont".to_string(),
        outline: "Bitmap".to_string(),
        ..FontMeta::default()
    };
    Ok((meta, Vec::new()))
}

fn tokenize(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut space_run = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !space_run && !current.is_empty() {
                out.push(std::mem::take(&mut current));
            }
            space_run = true;
            out.push(" ".to_string());
        } else {
            space_run = false;
            current.push(ch);
        }
    }
    if !current.is_empty() {
        out.push(current);
    }
    out
}

fn glyph_advance(font: &BmFontFile, ch: char, scale: f32) -> f32 {
    if ch.is_whitespace() {
        return font.space_advance() * scale;
    }
    font.glyphs
        .get(&(ch as u32))
        .map(|g| (g.xadvance as i32).max(g.width as i32).max(0) as f32 * scale)
        .unwrap_or(0.0)
}

fn layout_bmfont(
    font: &BmFontFile,
    text: &str,
    scale: f32,
    limit: f32,
    clip_limit: f32,
    max_lines: usize,
) -> Vec<Vec<(char, f32)>> {
    let mut lines: Vec<Vec<(char, f32)>> = vec![Vec::new()];
    let mut pen = 0.0f32;
    let mut prev_code: Option<u32> = None;

    for token in tokenize(text) {
        let is_space = token == " ";
        let word_width: f32 = token
            .chars()
            .map(|ch| glyph_advance(font, ch, scale))
            .sum();

        if limit > 0.0 && !is_space && pen > 0.0 && pen + word_width > limit {
            if lines.len() >= max_lines {
                break;
            }
            lines.push(Vec::new());
            pen = 0.0;
            prev_code = None;
        }
        if is_space && pen == 0.0 && limit > 0.0 {
            continue;
        }

        for ch in token.chars() {
            let adv = glyph_advance(font, ch, scale);
            if adv <= 0.0 {
                continue;
            }
            let code = ch as u32;
            let kern = prev_code
                .and_then(|prev| font.kernings.get(&(prev, code)).copied())
                .unwrap_or(0) as f32
                * scale;
            if limit > 0.0 && pen > 0.0 && pen + kern + adv > limit {
                if lines.len() >= max_lines {
                    return lines;
                }
                lines.push(Vec::new());
                pen = 0.0;
            } else {
                pen = (pen + kern).max(0.0);
            }
            if let Some(current) = lines.last_mut() {
                current.push((ch, pen));
            }
            pen += adv;
            prev_code = Some(code);
            if clip_limit > 0.0 && pen > clip_limit {
                return lines;
            }
        }
    }

    if lines.is_empty() {
        lines.push(Vec::new());
    }
    lines
}

fn sample_page_pixel(page: &BmPageImage, x: usize, y: usize, chnl: u8, rgb: (u8, u8, u8)) -> [u8; 4] {
    if x >= page.width as usize || y >= page.height as usize {
        return [0, 0, 0, 0];
    }
    let off = (y * page.width as usize + x) * 4;
    let r = page.rgba[off];
    let g = page.rgba[off + 1];
    let b = page.rgba[off + 2];
    let a = page.rgba[off + 3];
    match chnl {
        1 => [rgb.0, rgb.1, rgb.2, b],
        2 => [rgb.0, rgb.1, rgb.2, g],
        4 => [rgb.0, rgb.1, rgb.2, r],
        8 => [rgb.0, rgb.1, rgb.2, a],
        _ if page.monochrome => [rgb.0, rgb.1, rgb.2, a],
        _ => [r, g, b, a],
    }
}

fn blend_over(dst: &mut [u8], src: [u8; 4]) {
    let sa = src[3] as u32;
    if sa == 0 {
        return;
    }
    if sa == 255 || dst[3] == 0 {
        dst[0] = src[0];
        dst[1] = src[1];
        dst[2] = src[2];
        dst[3] = src[3];
        return;
    }
    let da = dst[3] as u32;
    let inv_sa = 255 - sa;
    let out_a = sa + (da * inv_sa + 127) / 255;
    if out_a == 0 {
        return;
    }
    for c in 0..3 {
        let num = src[c] as u32 * sa + (dst[c] as u32 * da * inv_sa + 127) / 255;
        dst[c] = ((num + out_a / 2) / out_a).min(255) as u8;
    }
    dst[3] = out_a.min(255) as u8;
}

#[allow(clippy::too_many_arguments)]
fn draw_bm_glyph(
    pixels: &mut [u8],
    buf_w: i32,
    buf_h: i32,
    origin_x: f32,
    origin_y: f32,
    page: &BmPageImage,
    glyph: &BmGlyph,
    scale: f32,
    rgb: (u8, u8, u8),
) {
    let gx = glyph.x as usize;
    let gy = glyph.y as usize;
    let max_src_w = (page.width as usize).saturating_sub(gx);
    let max_src_h = (page.height as usize).saturating_sub(gy);
    let src_w = (glyph.width as usize).min(max_src_w);
    let src_h = (glyph.height as usize).min(max_src_h);
    if src_w == 0 || src_h == 0 {
        return;
    }
    let dst_w = ((src_w as f32 * scale).ceil() as i32).max(1);
    let dst_h = ((src_h as f32 * scale).ceil() as i32).max(1);
    let ox = origin_x.round() as i32;
    let oy = origin_y.round() as i32;
    let dy_start = (-oy).max(0);
    let dy_end = (buf_h - oy).min(dst_h);
    let dx_start = (-ox).max(0);
    let dx_end = (buf_w - ox).min(dst_w);
    if dy_start >= dy_end || dx_start >= dx_end {
        return;
    }
    let stride = buf_w as usize * 4;

    if scale >= 1.0 {
        // 放大与 1:1 保持锐利像素风最近邻采样
        for dy in dy_start..dy_end {
            let py = oy + dy;
            let sy = (((dy as f32 + 0.5) / scale).floor() as usize).min(src_h - 1);
            for dx in dx_start..dx_end {
                let px = ox + dx;
                let sx = (((dx as f32 + 0.5) / scale).floor() as usize).min(src_w - 1);
                let src_px = sample_page_pixel(page, gx + sx, gy + sy, glyph.chnl, rgb);
                if src_px[3] > 0 {
                    let off = py as usize * stride + px as usize * 4;
                    blend_over(&mut pixels[off..off + 4], src_px);
                }
            }
        }
    } else {
        // 缩小按区域预乘平均抗锯齿
        let inv = 1.0 / scale;
        for dy in dy_start..dy_end {
            let py = oy + dy;
            let sy0 = dy as f32 * inv;
            let sy1 = (dy + 1) as f32 * inv;
            let iy0 = (sy0.floor() as usize).min(src_h - 1);
            let iy1 = (sy1.ceil() as usize).min(src_h);
            for dx in dx_start..dx_end {
                let px = ox + dx;
                let sx0 = dx as f32 * inv;
                let sx1 = (dx + 1) as f32 * inv;
                let ix0 = (sx0.floor() as usize).min(src_w - 1);
                let ix1 = (sx1.ceil() as usize).min(src_w);

                let area = ((sx1 - sx0) * (sy1 - sy0)).max(1e-4);
                let mut acc_r = 0.0f32;
                let mut acc_g = 0.0f32;
                let mut acc_b = 0.0f32;
                let mut acc_a = 0.0f32;
                for sy in iy0..iy1 {
                    let wy = ((sy + 1) as f32).min(sy1) - (sy as f32).max(sy0);
                    if wy <= 0.0 {
                        continue;
                    }
                    for sx in ix0..ix1 {
                        let wx = ((sx + 1) as f32).min(sx1) - (sx as f32).max(sx0);
                        if wx <= 0.0 {
                            continue;
                        }
                        let w = wx * wy;
                        let sp = sample_page_pixel(page, gx + sx, gy + sy, glyph.chnl, rgb);
                        let af = sp[3] as f32 / 255.0;
                        acc_r += sp[0] as f32 * af * w;
                        acc_g += sp[1] as f32 * af * w;
                        acc_b += sp[2] as f32 * af * w;
                        acc_a += af * w;
                    }
                }
                let avg_a = (acc_a / area).clamp(0.0, 1.0);
                let alpha = (avg_a * 255.0).round() as u8;
                if alpha > 0 && acc_a > 1e-6 {
                    let src_px = [
                        (acc_r / acc_a).clamp(0.0, 255.0).round() as u8,
                        (acc_g / acc_a).clamp(0.0, 255.0).round() as u8,
                        (acc_b / acc_a).clamp(0.0, 255.0).round() as u8,
                        alpha,
                    ];
                    let off = py as usize * stride + px as usize * 4;
                    blend_over(&mut pixels[off..off + 4], src_px);
                }
            }
        }
    }
}

/// 将 BMFont `.fnt` 与同目录 PNG 图集栅格化为 RGBA 位图。
#[allow(clippy::too_many_arguments)]
pub fn rasterize_rgba(
    path: &Path,
    raw_text: &str,
    size: f32,
    rgb: (u8, u8, u8),
    dpr: f32,
    max_width: f32,
    max_height: f32,
    clip_width: f32,
    fallback: bool,
) -> Result<(u32, u32, Vec<u8>), String> {
    if !size.is_finite() || !dpr.is_finite() || size <= 0.0 || dpr <= 0.0 {
        return Err("Invalid preview size".to_string());
    }
    let raw_em = size * dpr;
    if !raw_em.is_finite() {
        return Err("Invalid preview size".to_string());
    }
    let em_px = raw_em.clamp(6.0, 512.0);

    let font = load_file(path)?;
    let has_any = raw_text
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .any(|ch| font.glyphs.contains_key(&(ch as u32)));
    let resolved_text = if has_any {
        raw_text.to_string()
    } else if !fallback {
        return Err("NO_GLYPHS".to_string());
    } else if let Some(sample) = font.sample_text() {
        sample
    } else {
        return Err("NO_GLYPHS".to_string());
    };

    let base_line = font.effective_line_height();
    let mut scale = (em_px / base_line).clamp(0.15, 32.0);
    if (0.92..=1.12).contains(&scale) {
        scale = 1.0;
    }

    let line_height = (base_line * scale).ceil().clamp(em_px * 0.8, em_px * 4.0);
    let limit = if max_width.is_finite() && max_width > 0.0 {
        (max_width * dpr).min(MAX_BITMAP_WIDTH as f32)
    } else {
        0.0
    };
    let clip_limit = if limit <= 0.0 && clip_width.is_finite() && clip_width > 0.0 {
        (clip_width * dpr).min(MAX_BITMAP_WIDTH as f32)
    } else {
        0.0
    };
    let max_lines = if max_height.is_finite() && max_height > 0.0 {
        let usable = (max_height * dpr - (PAD * 2) as f32).max(0.0);
        ((usable / line_height).floor() as usize).clamp(1, MAX_LINES)
    } else {
        MAX_LINES
    };

    let lines = layout_bmfont(&font, &resolved_text, scale, limit, clip_limit, max_lines);

    // 预计算实际可见边界（处理负 xoffset / yoffset 描边外扩）
    let mut min_x = 0.0f32;
    let mut max_x = 0.0f32;
    let mut min_y = 0.0f32;
    let mut max_y = line_height * lines.len() as f32;
    for (line_idx, line) in lines.iter().enumerate() {
        let line_y = line_idx as f32 * line_height;
        for &(ch, x) in line {
            if let Some(g) = font.glyphs.get(&(ch as u32)) {
                let gx0 = x + g.xoffset as f32 * scale;
                let gy0 = line_y + g.yoffset as f32 * scale;
                let gx1 = (gx0 + g.width as f32 * scale).max(x + glyph_advance(&font, ch, scale));
                let gy1 = gy0 + g.height as f32 * scale;
                min_x = min_x.min(gx0);
                max_x = max_x.max(gx1);
                min_y = min_y.min(gy0);
                max_y = max_y.max(gy1);
            } else {
                max_x = max_x.max(x + glyph_advance(&font, ch, scale));
            }
        }
    }

    let shift_x = -min_x.min(0.0);
    let shift_y = -min_y.min(0.0);
    let raw_w = (max_x + shift_x)
        .ceil()
        .clamp(0.0, (MAX_BITMAP_WIDTH as i32 - PAD * 2) as f32) as i32;
    let raw_h = (max_y + shift_y)
        .ceil()
        .clamp(0.0, (MAX_BITMAP_HEIGHT as i32 - PAD * 2) as f32) as i32;
    let width = raw_w.saturating_add(PAD * 2).clamp(8, MAX_BITMAP_WIDTH as i32) as u32;
    let height = raw_h.saturating_add(PAD * 2).clamp(8, MAX_BITMAP_HEIGHT as i32) as u32;
    let total_bytes = (width as usize)
        .checked_mul(4)
        .and_then(|s| s.checked_mul(height as usize))
        .ok_or_else(|| "Preview bitmap dimensions overflow".to_string())?;
    let mut pixels = vec![0u8; total_bytes];

    let mut any_page_loaded = false;
    let mut any_glyph_requested = false;
    for (line_idx, line) in lines.iter().enumerate() {
        let line_y = PAD as f32 + shift_y + line_idx as f32 * line_height;
        for &(ch, x) in line {
            if ch.is_whitespace() {
                continue;
            }
            let Some(glyph) = font.glyphs.get(&(ch as u32)) else {
                continue;
            };
            if glyph.width == 0 || glyph.height == 0 {
                continue;
            }
            any_glyph_requested = true;
            let Some(page) = font.load_page(glyph.page) else {
                continue;
            };
            any_page_loaded = true;
            draw_bm_glyph(
                &mut pixels,
                width as i32,
                height as i32,
                PAD as f32 + shift_x + x + glyph.xoffset as f32 * scale,
                line_y + glyph.yoffset as f32 * scale,
                &page,
                glyph,
                scale,
                rgb,
            );
        }
    }

    if any_glyph_requested && !any_page_loaded {
        return Err("BMFont atlas PNG image not found.".to_string());
    }

    Ok((width, height, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_text_and_xml_bmfont_descriptors() {
        let text_fnt = r#"info face="PixelDemo" size=16 bold=1 italic=0
common lineHeight=18 base=14 scaleW=64 scaleH=64 pages=1
page id=0 file="pixel_0.png"
chars count=2
char id=65 x=0 y=0 width=8 height=12 xoffset=0 yoffset=2 xadvance=9 page=0 chnl=15
char id=66 x=8 y=0 width=8 height=12 xoffset=0 yoffset=2 xadvance=9 page=0 chnl=15
kerning first=65 second=66 amount=-1
"#;
        let parsed = parse_bytes(text_fnt.as_bytes(), PathBuf::from(".")).expect("parse text");
        assert_eq!(parsed.face, "PixelDemo");
        assert_eq!(parsed.style_name(), "Bold");
        assert_eq!(parsed.page_files, vec!["pixel_0.png"]);
        assert_eq!(parsed.glyphs.len(), 2);
        assert_eq!(parsed.kernings.get(&(65, 66)), Some(&-1));

        let xml_fnt = r#"<?xml version="1.0"?>
<font>
  <info face="XmlDemo" size="20" bold="0" italic="1"/>
  <common lineHeight="22" base="18" pages="1"/>
  <pages><page id="0" file="xml_0.png"/></pages>
  <chars count="1">
    <char id="65" x="1" y="2" width="10" height="14" xoffset="0" yoffset="1" xadvance="11" page="0" chnl="15"/>
  </chars>
</font>"#;
        let parsed_xml = parse_bytes(xml_fnt.as_bytes(), PathBuf::from(".")).expect("parse xml");
        assert_eq!(parsed_xml.face, "XmlDemo");
        assert_eq!(parsed_xml.style_name(), "Italic");
        assert_eq!(parsed_xml.line_height, 22);
        assert!(parsed_xml.glyphs.contains_key(&65));
    }

    #[test]
    fn parses_binary_bmfont_v3_block_layout() {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"BMF\x03");
        // Block 1: info (14 bytes + "BinDemo\0")
        let mut info = vec![0u8; 14];
        info[0..2].copy_from_slice(&(-16i16).to_le_bytes());
        info[2] = 0x50; // unicode + bold
        info.extend_from_slice(b"BinDemo\0");
        buf.push(1);
        buf.extend_from_slice(&(info.len() as u32).to_le_bytes());
        buf.extend_from_slice(&info);

        // Block 2: common (15 bytes)
        let mut common = vec![0u8; 15];
        common[0..2].copy_from_slice(&18u16.to_le_bytes());
        buf.push(2);
        buf.extend_from_slice(&(common.len() as u32).to_le_bytes());
        buf.extend_from_slice(&common);

        // Block 3: pages
        let page = b"bin_0.png\0";
        buf.push(3);
        buf.extend_from_slice(&(page.len() as u32).to_le_bytes());
        buf.extend_from_slice(page);

        // Block 4: chars (1 record = 20 bytes)
        let mut ch = vec![0u8; 20];
        ch[0..4].copy_from_slice(&65u32.to_le_bytes());
        ch[8..10].copy_from_slice(&8u16.to_le_bytes());
        ch[10..12].copy_from_slice(&12u16.to_le_bytes());
        ch[16..18].copy_from_slice(&9i16.to_le_bytes());
        ch[19] = 15;
        buf.push(4);
        buf.extend_from_slice(&(ch.len() as u32).to_le_bytes());
        buf.extend_from_slice(&ch);

        let parsed = parse_bytes(&buf, PathBuf::from(".")).expect("parse binary BMFont");
        assert_eq!(parsed.face, "BinDemo");
        assert_eq!(parsed.size, 16);
        assert!(parsed.bold);
        assert!(!parsed.italic);
        assert_eq!(parsed.page_files, vec!["bin_0.png"]);
        assert!(parsed.glyphs.contains_key(&65));
    }

    #[test]
    fn renders_bmfont_from_companion_png_atlas() {
        let dir = std::env::temp_dir().join(format!("fontfox-bmfont-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let png_path = dir.join("atlas_0.png");
        let fnt_path = dir.join("demo.fnt");

        // 8x8 纯白单色字形图集
        let mut rgba = vec![0u8; 8 * 8 * 4];
        for y in 1..7 {
            for x in 1..7 {
                let off = (y * 8 + x) * 4;
                rgba[off..off + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        {
            let file = File::create(&png_path).expect("create test png");
            let mut enc = png::Encoder::new(file, 8, 8);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().expect("png header");
            w.write_image_data(&rgba).expect("png data");
        }
        let fnt = "info face=\"Demo\" size=12 bold=0 italic=0\n\
                   common lineHeight=12 base=10 pages=1\n\
                   page id=0 file=\"atlas_0.png\"\n\
                   char id=65 x=0 y=0 width=8 height=8 xoffset=0 yoffset=0 xadvance=8 page=0 chnl=15\n";
        std::fs::write(&fnt_path, fnt).expect("write fnt");

        let (w, h, pixels) = rasterize_rgba(
            &fnt_path,
            "A",
            24.0,
            (0x10, 0x20, 0x30),
            1.0,
            0.0,
            0.0,
            0.0,
            false,
        )
        .expect("rasterize bmfont");
        assert!(w >= 16 && h >= 16);
        // 单色图集应按主题色 (0x10, 0x20, 0x30) 着色
        assert!(pixels
            .chunks_exact(4)
            .any(|px| px == [0x10, 0x20, 0x30, 255]));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
