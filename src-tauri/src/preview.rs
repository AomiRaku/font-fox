// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 预览样字的 Rust 栅格化；WebView 不加载字体文件。
//! 缺失字符不回落；`max_width > 0` 时按词或字符折行。

use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::sync::{Arc, Mutex, OnceLock};

use memmap2::{Mmap, MmapOptions};

use ab_glyph::{
    point, Font, FontRef, Glyph, GlyphId, OutlineCurve, OutlinedGlyph, PxScale, Rect, ScaleFont,
    VariableFont,
};
use base64::Engine;

/// 缓存配额：主程序偏向多字体列表滚动，独立查看器偏向单字体大字号，严格收紧常驻内存。
#[derive(Clone, Copy)]
struct CacheLimits {
    max_files: usize,
    max_owned_files: usize,
    max_glyph_maps: usize,
    max_png_entries: usize,
    max_png_bytes: usize,
}

const MAIN_CACHE_LIMITS: CacheLimits = CacheLimits {
    max_files: 8,
    max_owned_files: 2,
    max_glyph_maps: 8,
    max_png_entries: 400,
    max_png_bytes: 48 * 1024 * 1024,
};

const VIEWER_CACHE_LIMITS: CacheLimits = CacheLimits {
    max_files: 2,
    max_owned_files: 1,
    max_glyph_maps: 2,
    max_png_entries: 32,
    max_png_bytes: 8 * 1024 * 1024,
};

static CACHE_LIMITS: OnceLock<CacheLimits> = OnceLock::new();

fn cache_limits() -> CacheLimits {
    *CACHE_LIMITS.get_or_init(|| MAIN_CACHE_LIMITS)
}

/// 独立字体查看器启动时调用，启用紧凑内存配额（最多保留 1 份解压后网页字体、2 份映射与 8MB 位图缓存）。
pub fn use_viewer_cache_limits() {
    let _ = CACHE_LIMITS.set(VIEWER_CACHE_LIMITS);
}

/// 紧凑有序 cmap 映射（`Vec<(u32, u16)>`），单条仅 8 字节，较 `HashMap` 节省约 4 倍内存。
struct GlyphMap {
    entries: Vec<(u32, u16)>,
}

impl GlyphMap {
    fn from_pairs(mut entries: Vec<(u32, u16)>) -> Self {
        entries.sort_unstable_by_key(|&(code, _)| code);
        entries.dedup_by_key(|entry| entry.0);
        entries.shrink_to_fit();
        Self { entries }
    }

    fn get(&self, code: u32) -> Option<u16> {
        self.entries
            .binary_search_by_key(&code, |&(c, _)| c)
            .ok()
            .map(|idx| self.entries[idx].1)
    }

    fn contains_key(&self, code: u32) -> bool {
        self.entries.binary_search_by_key(&code, |&(c, _)| c).is_ok()
    }
}

/// 位图四周留白（设备像素）
const PAD: i32 = 2;
/// 折行后最多渲染的行数
const MAX_LINES: usize = 8;
/// 单次预览文本最大字符数（避免长粘贴撑爆位图）
const MAX_PREVIEW_CHARS: usize = 512;
/// 单个 cmap 映射表最多收集的码位数（防止畸形 Format 12/13 表 OOM）
const MAX_CMAP_ENTRIES: usize = 131_072;
/// 预览位图最大宽高（设备像素），防止异常度量或长行导致溢出 / OOM
const MAX_BITMAP_WIDTH: u32 = 4096;
const MAX_BITMAP_HEIGHT: u32 = 2048;

/// 预览文字 → 实际渲染文字的解析缓存（无字形时取样）。
static RESOLVED: OnceLock<Mutex<VecDeque<(String, String)>>> = OnceLock::new();
/// cmap 映射缓存：(路径, face 索引, 文件时间戳, 映射)。
type GlyphEntry = (String, u32, String, Arc<GlyphMap>);
static GLYPH_MAPS: OnceLock<Mutex<VecDeque<GlyphEntry>>> = OnceLock::new();
/// 缓存的字体原始 SFNT 字节：普通字体与 65535 字形修补均使用只读/写时复制 mmap，
/// 仅 WOFF / WOFF2 解码后使用堆缓冲区。
pub(crate) enum FontBytes {
    Mmap(Mmap),
    Owned(Vec<u8>),
}

impl FontBytes {
    pub(crate) fn as_slice(&self) -> &[u8] {
        match self {
            FontBytes::Mmap(map) => &map[..],
            FontBytes::Owned(buf) => buf.as_slice(),
        }
    }

    fn is_owned(&self) -> bool {
        matches!(self, FontBytes::Owned(_))
    }
}

/// mmap / 解码字节缓存：(路径, 文件时间戳, 字节)。
type FileEntry = (String, String, Arc<FontBytes>);
static FILE_MAPS: OnceLock<Mutex<Vec<FileEntry>>> = OnceLock::new();
/// 缓存代次：`clear_caches()` 递增，避免在途渲染回写释放前的 mmap 句柄。
static CACHE_EPOCH: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// 加载互斥锁：防止同一大字体 / WOFF2 的并发渲染请求重复解码或重复扫描 cmap。
static FILE_LOAD_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static GLYPH_LOAD_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

/// 文件长度 + 修改时间；字体被替换后缓存自动失效。
fn file_stamp(path: &str) -> String {
    match std::fs::metadata(path) {
        Ok(meta) => {
            let modified = meta
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|span| span.as_nanos())
                .unwrap_or(0);
            format!("{}:{}", meta.len(), modified)
        }
        Err(_) => "0:0".to_string(),
    }
}

/// 释放所有预览缓存。删除字体前调用，避免 Windows 因 mmap 占用而删不掉文件；
/// 字体文件被替换后也用它强制重新读取。
pub fn clear_caches() {
    CACHE_EPOCH.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    if let Ok(mut cache) = cache().lock() {
        cache.data.clear();
        cache.order.clear();
        cache.bytes = 0;
    }
    if let Some(cache) = RESOLVED.get() {
        if let Ok(mut cache) = cache.lock() {
            cache.clear();
        }
    }
    if let Some(cache) = GLYPH_MAPS.get() {
        if let Ok(mut cache) = cache.lock() {
            cache.clear();
        }
    }
    if let Some(cache) = FILE_MAPS.get() {
        if let Ok(mut cache) = cache.lock() {
            cache.clear();
        }
    }
    crate::raster::clear_cache();
    crate::bmfont::clear_cache();
}

#[allow(clippy::too_many_arguments)]
pub fn render(
    path: &str,
    face_index: u32,
    text: &str,
    size: f32,
    color: &str,
    dpr: f32,
    max_width: f32,
    max_height: f32,
    clip_width: f32,
    weight: f32,
    axes: &HashMap<String, f32>,
    fresh: bool,
    fallback: bool,
) -> Result<String, String> {
    let clamped_text: String = text.chars().take(MAX_PREVIEW_CHARS).collect();
    let clip_bucket = if max_width <= 0.0 && clip_width.is_finite() && clip_width > 0.0 {
        // 按 64px 档位向上取整，兼顾缓存命中率与避免渲染大量屏外字形
        ((clip_width / 64.0).ceil() * 64.0) as u32
    } else {
        0
    };

    // Windows 点阵 / 折线字体（.fon）与 AngelCode BMFont（.fnt）走专用快速栅格化分支，复用同一 PNG 缓存
    let path_ref = std::path::Path::new(path);
    if crate::raster::is_raster_path(path_ref) {
        let key = format!(
            "raster|{path}|{face_index}|{}|{clamped_text}|{size}|{dpr}|{color}|{max_width}|{max_height}|{clip_bucket}|{fallback}",
            file_stamp(path)
        );
        if !fresh {
            if let Some(hit) = cache_lookup(&key) {
                return Ok(hit);
            }
        }
        let rgb = parse_color(color);
        let (width, height, pixels) = crate::raster::rasterize_rgba(
            path_ref,
            face_index,
            &clamped_text,
            size,
            rgb,
            dpr,
            max_width,
            max_height,
            clip_bucket as f32,
            fallback,
        )?;
        let data_url = encode_rgba_png(width, height, &pixels)?;
        if !fresh {
            cache_store(key, data_url.clone());
        }
        return Ok(data_url);
    }

    if crate::bmfont::is_bmfont_path(path_ref) {
        let key = format!(
            "bmfont|{path}|{}|{clamped_text}|{size}|{dpr}|{color}|{max_width}|{max_height}|{clip_bucket}|{fallback}",
            file_stamp(path)
        );
        if !fresh {
            if let Some(hit) = cache_lookup(&key) {
                return Ok(hit);
            }
        }
        let rgb = parse_color(color);
        let (width, height, pixels) = crate::bmfont::rasterize_rgba(
            path_ref,
            &clamped_text,
            size,
            rgb,
            dpr,
            max_width,
            max_height,
            clip_bucket as f32,
            fallback,
        )?;
        let data_url = encode_rgba_png(width, height, &pixels)?;
        if !fresh {
            cache_store(key, data_url.clone());
        }
        return Ok(data_url);
    }

    // 默认预览文字在字体里没有字形时，回退到字体自身字符集；
    // 用户手动输入的预览文字则直接报「没有对应字符」。
    let text = resolve_text(path, face_index, &clamped_text, fallback)?;
    let mut axis_items: Vec<(&String, &f32)> = axes.iter().collect();
    axis_items.sort_by(|a, b| a.0.cmp(b.0));
    let axis_key = axis_items
        .iter()
        .map(|(tag, value)| format!("{tag}={value:.3}"))
        .collect::<Vec<_>>()
        .join(",");
    let key = format!(
        "{path}|{face_index}|{}|{text}|{size}|{dpr}|{color}|{max_width}|{max_height}|{clip_bucket}|{weight}|{axis_key}|{fallback}",
        file_stamp(path)
    );
    if !fresh {
        if let Some(hit) = cache_lookup(&key) {
            return Ok(hit);
        }
    }

    let mapped = font_map(path)?;
    let glyphs = glyph_map(path, face_index)?;
    let mut font = FontRef::try_from_slice_and_index(mapped.as_slice(), face_index)
        .or_else(|_| FontRef::try_from_slice(mapped.as_slice()))
        .map_err(|error| format!("Failed to parse font: {error}"))?;
    if axes.is_empty() {
        if weight > 0.0 {
            // 仅传入字重时，按 wght 轴实例化。
            font.set_variation(b"wght", weight);
        }
    } else {
        for (tag, value) in axes {
            if let Ok(bytes) = <[u8; 4]>::try_from(tag.as_bytes()) {
                font.set_variation(&bytes, *value);
            }
        }
    }
    let data_url = rasterize(
        &font,
        &glyphs,
        &text,
        size,
        color,
        dpr,
        max_width,
        max_height,
        clip_bucket as f32,
    )?;
    if !fresh {
        cache_store(key, data_url.clone());
    }
    Ok(data_url)
}

/// 预览文本在该字体里一个字形都没有时，从字体自己的 cmap 取样一行字。
/// 这样符号 / 图标字体不会预览成空白，而是显示它真正拥有的字符。
fn resolve_text(path: &str, face_index: u32, raw: &str, fallback: bool) -> Result<String, String> {
    let key = format!("{path}|{face_index}|{}|{raw}|{fallback}", file_stamp(path));
    if let Ok(mut cache) = RESOLVED.get_or_init(|| Mutex::new(VecDeque::new())).lock() {
        if let Some(position) = cache.iter().position(|(item, _)| *item == key) {
            if let Some(value) = cache.remove(position) {
                let text = value.1.clone();
                cache.push_back(value);
                return Ok(text);
            }
        }
    }

    let mut resolved = raw.to_string();
    if let Ok(glyphs) = glyph_map(path, face_index) {
        // 空格几乎在所有字体里都有，判定覆盖时要忽略空白字符
        let has_any = raw
            .chars()
            .filter(|ch| !ch.is_whitespace())
            .any(|ch| glyphs.contains_key(ch as u32));
        if !has_any {
            if !fallback {
                // 用户手动输入的预览文字：不替换，交给前端显示提示
                return Err("NO_GLYPHS".to_string());
            }
            if let Some(sample) = cmap_sample(&glyphs) {
                resolved = sample;
            }
        }
    }

    if let Ok(mut cache) = RESOLVED.get_or_init(|| Mutex::new(VecDeque::new())).lock() {
        cache.push_back((key, resolved.clone()));
        while cache.len() > 256 {
            cache.pop_front();
        }
    }
    Ok(resolved)
}

/// 从 cmap 全部子表取最多 24 个有字形的字符，优先 ASCII。
fn cmap_sample(glyphs: &GlyphMap) -> Option<String> {
    let mut candidates: Vec<u32> = (0x21..=0x7E)
        .filter(|&code| glyphs.contains_key(code))
        .collect();
    for &(code, _) in &glyphs.entries {
        if candidates.len() >= 128 {
            break;
        }
        if !(0x21..=0x7E).contains(&code) {
            candidates.push(code);
        }
    }

    let mut picked: Vec<char> = Vec::new();
    for code in candidates {
        if (0xD800..=0xDFFF).contains(&code) {
            continue;
        }
        let Some(ch) = char::from_u32(code) else {
            continue;
        };
        if ch.is_control() || ch.is_whitespace() {
            continue;
        }
        if !picked.contains(&ch) {
            picked.push(ch);
        }
        if picked.len() >= 24 {
            break;
        }
    }
    if picked.is_empty() {
        None
    } else {
        Some(picked.into_iter().collect())
    }
}

/// 字体文件的 cmap 映射（码位 -> 字形 id）：优先 Unicode 子表，再补充 Windows Symbol 子表，
/// 跳过 Mac Roman 等非 Unicode 子表，避免 0x80..=0xFF 码位映射错乱。
fn glyph_map(path: &str, face_index: u32) -> Result<Arc<GlyphMap>, String> {
    let epoch = CACHE_EPOCH.load(std::sync::atomic::Ordering::SeqCst);
    let stamp = file_stamp(path);
    let cache = GLYPH_MAPS.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Ok(mut list) = cache.lock() {
        if let Some(position) = list.iter().position(|(item, idx, item_stamp, _)| {
            item == path && *idx == face_index && item_stamp == &stamp
        }) {
            let entry = list.remove(position).expect("index valid");
            let value = entry.3.clone();
            list.push_back(entry);
            return Ok(value);
        }
    }

    let _load_guard = GLYPH_LOAD_LOCK.get_or_init(|| Mutex::new(())).lock();
    if let Ok(mut list) = cache.lock() {
        if let Some(position) = list.iter().position(|(item, idx, item_stamp, _)| {
            item == path && *idx == face_index && item_stamp == &stamp
        }) {
            let entry = list.remove(position).expect("index valid");
            let value = entry.3.clone();
            list.push_back(entry);
            return Ok(value);
        }
    }

    let mapped = font_map(path)?;
    let face = ttf_parser::Face::parse(mapped.as_slice(), face_index)
        .or_else(|_| ttf_parser::Face::parse(mapped.as_slice(), 0))
        .map_err(|error| format!("Failed to parse font: {error}"))?;
    let mut pair_map: HashMap<u32, u16> = HashMap::new();
    if let Some(cmap) = face.tables().cmap {
        let mut collect = |table: ttf_parser::cmap::Subtable<'_>| {
            table.codepoints(|code| {
                if code > 0x10_FFFF || pair_map.len() >= MAX_CMAP_ENTRIES {
                    return;
                }
                if let Some(id) = table.glyph_index(code) {
                    if id.0 != 0 {
                        pair_map.entry(code).or_insert(id.0);
                    }
                }
            });
        };
        // 1. Unicode 子表优先（Format 12/13/4 等）
        for table in cmap.subtables {
            if table.is_unicode() {
                collect(table);
            }
        }
        // 2. 补充 Windows Symbol 子表（支持符号 / 图标字体取样）
        for table in cmap.subtables {
            if table.platform_id == ttf_parser::PlatformId::Windows && table.encoding_id == 0 {
                collect(table);
            }
        }
    }
    let pairs: Vec<(u32, u16)> = pair_map.into_iter().collect();
    let map = Arc::new(GlyphMap::from_pairs(pairs));
    let max_glyph_maps = cache_limits().max_glyph_maps;
    if CACHE_EPOCH.load(std::sync::atomic::Ordering::SeqCst) == epoch {
        if let Ok(mut list) = cache.lock() {
            list.push_back((path.to_string(), face_index, stamp, map.clone()));
            while list.len() > max_glyph_maps {
                list.pop_front();
            }
        }
    }
    Ok(map)
}

/// `ttf-parser` 0.25 在解析 65535 字形（`u16::MAX`）的 TrueType 字体时，
/// 会因 `loca` 的 65536 条偏移与 `gvar.glyphCount + 1` 触发 `u16` 溢出导致全字形空白；
/// 在内存副本中仅收窄目录 `loca` 长度与 `gvar.glyphCount` 至 65535 / 65534 即可正常渲染与变体插值。
type LocaGvarPatches = (Vec<(usize, u32)>, Vec<(usize, u16)>);

fn collect_65535_patches(data: &[u8]) -> LocaGvarPatches {
    let mut loca_patches = Vec::new();
    let mut gvar_patches = Vec::new();
    if data.len() < 12 {
        return (loca_patches, gvar_patches);
    }

    let mut face_offsets: Vec<usize> = Vec::new();
    if &data[0..4] == b"ttcf" {
        let num_fonts = u32::from_be_bytes([data[8], data[9], data[10], data[11]]) as usize;
        for i in 0..num_fonts.min(64) {
            let pos = 12 + i * 4;
            let Some(bytes) = data.get(pos..pos + 4) else {
                break;
            };
            face_offsets.push(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize);
        }
    } else {
        face_offsets.push(0);
    }

    for face_off in face_offsets {
        let Some(header) = data.get(face_off..face_off + 12) else {
            continue;
        };
        let num_tables = u16::from_be_bytes([header[4], header[5]]) as usize;
        let dir_start = face_off + 12;
        if dir_start.saturating_add(num_tables * 16) > data.len() {
            continue;
        }

        let mut head_loc_fmt: Option<u16> = None;
        let mut loca_rec: Option<(usize, u32)> = None;
        let mut gvar_rec: Option<(usize, usize)> = None;

        for i in 0..num_tables {
            let rec = dir_start + i * 16;
            let tag = &data[rec..rec + 4];
            let off = u32::from_be_bytes([data[rec + 8], data[rec + 9], data[rec + 10], data[rec + 11]]) as usize;
            let len = u32::from_be_bytes([data[rec + 12], data[rec + 13], data[rec + 14], data[rec + 15]]);
            if tag == b"head" {
                if let Some(bytes) = data.get(off + 50..off + 52) {
                    head_loc_fmt = Some(u16::from_be_bytes([bytes[0], bytes[1]]));
                }
            } else if tag == b"loca" {
                loca_rec = Some((rec + 12, len));
            } else if tag == b"gvar" {
                gvar_rec = Some((off, len as usize));
            }
        }

        if let (Some(fmt), Some((len_pos, len))) = (head_loc_fmt, loca_rec) {
            let stride: u32 = if fmt == 0 { 2 } else { 4 };
            let max_len = u32::from(u16::MAX) * stride;
            if len > max_len {
                loca_patches.push((len_pos, max_len));
            }
        }
        if let Some((gvar_off, gvar_len)) = gvar_rec {
            if gvar_len >= 20 {
                if let Some(bytes) = data.get(gvar_off + 12..gvar_off + 14) {
                    if u16::from_be_bytes([bytes[0], bytes[1]]) == u16::MAX {
                        gvar_patches.push((gvar_off + 12, u16::MAX - 1));
                    }
                }
            }
        }
    }

    (loca_patches, gvar_patches)
}

fn apply_65535_patches(buf: &mut [u8], loca_patches: &[(usize, u32)], gvar_patches: &[(usize, u16)]) {
    for &(pos, new_len) in loca_patches {
        if pos + 4 <= buf.len() {
            buf[pos..pos + 4].copy_from_slice(&new_len.to_be_bytes());
        }
    }
    for &(pos, new_count) in gvar_patches {
        if pos + 2 <= buf.len() {
            buf[pos..pos + 2].copy_from_slice(&new_count.to_be_bytes());
        }
    }
}

/// 字体文件的 mmap / WOFF 解码缓存：大字体（10MB+）反复读盘是实时预览的主要开销。
/// 路径 + 时间戳作为缓存键；缓存未命中时串行加载，避免同一 WOFF2 / 大字体被并发重复解码。
pub(crate) fn font_map(path: &str) -> Result<Arc<FontBytes>, String> {
    let epoch = CACHE_EPOCH.load(std::sync::atomic::Ordering::SeqCst);
    let stamp = file_stamp(path);
    let cache = FILE_MAPS.get_or_init(|| Mutex::new(Vec::new()));
    if let Ok(mut list) = cache.lock() {
        if let Some(position) = list
            .iter()
            .position(|(item, item_stamp, _)| item == path && item_stamp == &stamp)
        {
            let entry = list.remove(position);
            let map = entry.2.clone();
            list.push(entry);
            return Ok(map);
        }
    }

    let _load_guard = FILE_LOAD_LOCK.get_or_init(|| Mutex::new(())).lock();
    if let Ok(mut list) = cache.lock() {
        if let Some(position) = list
            .iter()
            .position(|(item, item_stamp, _)| item == path && item_stamp == &stamp)
        {
            let entry = list.remove(position);
            let map = entry.2.clone();
            list.push(entry);
            return Ok(map);
        }
    }

    let file = File::open(path).map_err(|error| format!("Failed to open font: {error}"))?;
    let file_len = file
        .metadata()
        .map_err(|error| format!("Failed to read font metadata: {error}"))?
        .len();
    if file_len < 12 {
        return Err("Font file is too small or corrupted.".to_string());
    }
    let map =
        unsafe { Mmap::map(&file) }.map_err(|error| format!("Failed to map font: {error}"))?;
    let bytes = if crate::webfont::detect(&map[..]).is_some() {
        let (_, mut sfnt) = crate::webfont::decode_if_webfont(&map[..])?
            .ok_or_else(|| "Failed to decode webfont".to_string())?;
        let (loca_p, gvar_p) = collect_65535_patches(&sfnt);
        if !loca_p.is_empty() || !gvar_p.is_empty() {
            apply_65535_patches(&mut sfnt, &loca_p, &gvar_p);
        }
        Arc::new(FontBytes::Owned(sfnt))
    } else {
        let (loca_p, gvar_p) = collect_65535_patches(&map[..]);
        if !loca_p.is_empty() || !gvar_p.is_empty() {
            // 使用写时复制（FILE_MAP_COPY）修补 65535 字形头：仅修改 1~2 个 4KB 页，
            // 避免把整份 60MB 字体文件拷贝到私有堆内存。
            drop(map);
            let cow = unsafe { MmapOptions::new().map_copy(&file) };
            match cow {
                Ok(mut writable) => {
                    apply_65535_patches(&mut writable[..], &loca_p, &gvar_p);
                    match writable.make_read_only() {
                        Ok(readonly) => Arc::new(FontBytes::Mmap(readonly)),
                        Err(_) => {
                            let mut owned = std::fs::read(path)
                                .map_err(|error| format!("Failed to read font: {error}"))?;
                            apply_65535_patches(&mut owned, &loca_p, &gvar_p);
                            Arc::new(FontBytes::Owned(owned))
                        }
                    }
                }
                Err(_) => {
                    let mut owned = std::fs::read(path)
                        .map_err(|error| format!("Failed to read font: {error}"))?;
                    apply_65535_patches(&mut owned, &loca_p, &gvar_p);
                    Arc::new(FontBytes::Owned(owned))
                }
            }
        } else {
            Arc::new(FontBytes::Mmap(map))
        }
    };
    let limits = cache_limits();
    if CACHE_EPOCH.load(std::sync::atomic::Ordering::SeqCst) == epoch {
        if let Ok(mut list) = cache.lock() {
            list.push((path.to_string(), stamp, bytes.clone()));
            while list.len() > limits.max_files {
                list.remove(0);
            }
            while list.iter().filter(|(_, _, item)| item.is_owned()).count() > limits.max_owned_files {
                if let Some(pos) = list.iter().position(|(_, _, item)| item.is_owned()) {
                    list.remove(pos);
                } else {
                    break;
                }
            }
        }
    }
    Ok(bytes)
}

/// 将 CSS 像素字号（`1 em = em_px` 物理像素）换算为 `ab_glyph::PxScale`（`ascender - descender`）。
fn em_to_px_scale(font: &FontRef<'_>, em_px: f32) -> PxScale {
    let scale = match font.units_per_em() {
        Some(upem) if upem.is_finite() && upem > 0.0 => {
            let height = font.height_unscaled();
            if height.is_finite() && height > 0.0 {
                (em_px * height / upem).min(4096.0)
            } else {
                em_px
            }
        }
        _ => em_px,
    };
    PxScale::from(scale)
}

#[allow(clippy::too_many_arguments)]
fn rasterize(
    font: &FontRef<'_>,
    glyphs: &GlyphMap,
    text: &str,
    size: f32,
    color: &str,
    dpr: f32,
    max_width: f32,
    max_height: f32,
    clip_width: f32,
) -> Result<String, String> {
    if !size.is_finite() || !dpr.is_finite() || size <= 0.0 || dpr <= 0.0 {
        return Err("Invalid preview size".to_string());
    }
    let raw_em = size * dpr;
    if !raw_em.is_finite() {
        return Err("Invalid preview size".to_string());
    }
    let em_px = raw_em.clamp(6.0, 512.0);
    let px_scale = em_to_px_scale(font, em_px);
    let scaled = font.as_scaled(px_scale);
    let (red, green, blue) = parse_color(color);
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

    let raw_ascent = scaled.ascent();
    let raw_descent = scaled.descent();
    if !raw_ascent.is_finite() || !raw_descent.is_finite() {
        return Err("Font has invalid vertical metrics".to_string());
    }
    let ascent = raw_ascent.ceil().clamp(0.0, em_px * 4.0);
    let descent = raw_descent.floor().clamp(-em_px * 4.0, 0.0);
    let line_height = (ascent - descent).clamp(em_px, em_px * 4.0);
    let max_lines = if max_height.is_finite() && max_height > 0.0 {
        let usable = (max_height * dpr - (PAD * 2) as f32).max(0.0);
        ((usable / line_height).floor() as usize).clamp(1, MAX_LINES)
    } else {
        MAX_LINES
    };

    let lines = layout(font, glyphs, px_scale, text, limit, clip_limit, max_lines);
    let mut widest = 0.0f32;
    for line in &lines {
        let mut end = 0.0f32;
        if let Some((last_id, last_x)) = line.last() {
            let adv = scaled.h_advance(*last_id);
            if last_x.is_finite() && adv.is_finite() {
                end = *last_x + adv.max(0.0);
            }
        }
        if end.is_finite() {
            widest = widest.max(end);
        }
    }

    let raw_w = widest.ceil().clamp(0.0, (MAX_BITMAP_WIDTH as i32 - PAD * 2) as f32) as i32;
    let raw_h = (line_height * lines.len() as f32)
        .ceil()
        .clamp(0.0, (MAX_BITMAP_HEIGHT as i32 - PAD * 2) as f32) as i32;
    let width = raw_w.saturating_add(PAD * 2).clamp(8, MAX_BITMAP_WIDTH as i32) as u32;
    let height = raw_h.saturating_add(PAD * 2).clamp(8, MAX_BITMAP_HEIGHT as i32) as u32;
    let stride = (width as usize)
        .checked_mul(4)
        .ok_or_else(|| "Preview bitmap dimensions overflow".to_string())?;
    let total_bytes = stride
        .checked_mul(height as usize)
        .ok_or_else(|| "Preview bitmap dimensions overflow".to_string())?;
    let mut pixels = vec![0u8; total_bytes];

    let mut drawn_glyphs = 0usize;
    let has_non_space = text.chars().any(|ch| !ch.is_whitespace());
    let mut has_mapped_glyph = false;

    for (line_index, line) in lines.iter().enumerate() {
        let baseline = PAD as f32 + ascent + line_index as f32 * line_height;
        for (id, x) in line {
            if id.0 != 0 {
                has_mapped_glyph = true;
            }
            let glyph = Glyph {
                id: *id,
                scale: px_scale,
                position: point(PAD as f32 + *x, baseline),
            };
            let Some(outlined) = outline_glyph_safe(font, glyph) else {
                continue;
            };
            let bounds = outlined.px_bounds();
            let bw = bounds.width();
            let bh = bounds.height();
            if !bounds.min.x.is_finite()
                || !bounds.min.y.is_finite()
                || !bw.is_finite()
                || !bh.is_finite()
                || bw < 0.0
                || bh < 0.0
                || bw > (MAX_BITMAP_WIDTH * 2) as f32
                || bh > (MAX_BITMAP_HEIGHT * 2) as f32
            {
                continue;
            }
            drawn_glyphs += 1;
            outlined.draw(|gx, gy, coverage| {
                let px = (bounds.min.x as i32).saturating_add(gx as i32);
                let py = (bounds.min.y as i32).saturating_add(gy as i32);
                if px < 0 || py < 0 || px >= width as i32 || py >= height as i32 {
                    return;
                }
                let offset = py as usize * stride + px as usize * 4;
                let alpha = (coverage * 255.0).round() as u8;
                if alpha <= pixels[offset + 3] {
                    return;
                }
                pixels[offset] = red;
                pixels[offset + 1] = green;
                pixels[offset + 2] = blue;
                pixels[offset + 3] = alpha;
            });
        }
    }

    if has_non_space && has_mapped_glyph && drawn_glyphs == 0 {
        return Err("NO_VECTOR_OUTLINES".to_string());
    }

    encode_rgba_png(width, height, &pixels)
}

fn encode_rgba_png(width: u32, height: u32, pixels: &[u8]) -> Result<String, String> {
    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|error| format!("Encoding failed: {error}"))?;
        writer
            .write_image_data(pixels)
            .map_err(|error| format!("Encoding failed: {error}"))?;
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(&png_bytes);
    Ok(format!("data:image/png;base64,{encoded}"))
}

/// 先查 cmap 映射（覆盖 symbol 编码），再退回 ab_glyph 的 unicode 查询。
fn glyph_for(glyphs: &GlyphMap, font: &FontRef<'_>, ch: char) -> GlyphId {
    let mapped = glyphs.get(ch as u32).unwrap_or(0);
    if mapped != 0 {
        GlyphId(mapped)
    } else {
        font.glyph_id(ch)
    }
}

/// 按实际曲线控制点重算精确浮点包围盒并在四边留 2px 缓冲：
/// `ab_glyph` 默认使用 `ttf-parser` 截整后的 `i16` 包围盒，在可变字体插值或子像素偏移时
/// 容易出现曲线越界 1 ULP 触发 `ab_glyph_rasterizer` 扫描线累加器错位（整字反白黑块）。
fn outline_glyph_safe(font: &FontRef<'_>, glyph: Glyph) -> Option<OutlinedGlyph> {
    let mut outline = font.outline(glyph.id)?;
    let scale_factor = font.as_scaled(glyph.scale).scale_factor();
    if !scale_factor.horizontal.is_finite()
        || !scale_factor.vertical.is_finite()
        || scale_factor.horizontal <= 0.0
        || scale_factor.vertical <= 0.0
    {
        return None;
    }

    if !outline.bounds.min.x.is_finite()
        || !outline.bounds.max.x.is_finite()
        || !outline.bounds.min.y.is_finite()
        || !outline.bounds.max.y.is_finite()
    {
        return None;
    }

    let mut min_x = outline.bounds.min.x;
    let mut max_x = outline.bounds.max.x;
    // ab_glyph 的 Outline::bounds 沿字形 Y 向上坐标系：min.y = y_max，max.y = y_min
    let mut max_y = outline.bounds.min.y;
    let mut min_y = outline.bounds.max.y;

    let mut include = |p: ab_glyph::Point| {
        if p.x.is_finite() && p.y.is_finite() {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
    };
    for curve in &outline.curves {
        match *curve {
            OutlineCurve::Line(p0, p1) => {
                include(p0);
                include(p1);
            }
            OutlineCurve::Quad(p0, p1, p2) => {
                include(p0);
                include(p1);
                include(p2);
            }
            OutlineCurve::Cubic(p0, p1, p2, p3) => {
                include(p0);
                include(p1);
                include(p2);
                include(p3);
            }
        }
    }

    let pad_x = 2.0 / scale_factor.horizontal;
    let pad_y = 2.0 / scale_factor.vertical;
    outline.bounds = Rect {
        min: point(min_x - pad_x, max_y + pad_y),
        max: point(max_x + pad_x, min_y - pad_y),
    };
    Some(OutlinedGlyph::new(glyph, outline, scale_factor))
}

/// 逐行排版：`limit <= 0` 表示不折行；`clip_limit > 0` 表示单行超出可视宽度后提前截断，避免渲染屏外字形；
/// `max_lines` 控制最大行数。
fn layout(
    font: &FontRef<'_>,
    glyphs: &GlyphMap,
    px_scale: PxScale,
    text: &str,
    limit: f32,
    clip_limit: f32,
    max_lines: usize,
) -> Vec<Vec<(GlyphId, f32)>> {
    let scaled = font.as_scaled(px_scale);
    let mut lines: Vec<Vec<(GlyphId, f32)>> = vec![Vec::new()];
    let mut pen = 0.0f32;
    let max_lines = max_lines.max(1);

    for token in tokens(text) {
        let is_space = token.chars().all(char::is_whitespace);
        let token_width: f32 = token
            .chars()
            .map(|ch| glyph_for(glyphs, font, ch))
            .filter(|id| id.0 != 0)
            .map(|id| scaled.h_advance(id))
            .sum();
        let current_empty = lines.last().map(|line| line.is_empty()).unwrap_or(true);

        if limit > 0.0 && !current_empty && pen + token_width > limit {
            if is_space {
                continue;
            }
            if lines.len() >= max_lines {
                if token_width <= limit {
                    break;
                }
            } else {
                lines.push(Vec::new());
                pen = 0.0;
            }
        }

        for ch in token.chars() {
            if ch.is_whitespace() {
                // 行首不加空格
                if pen <= 0.0 {
                    continue;
                }
                let id = glyph_for(glyphs, font, ch);
                if id.0 == 0 {
                    continue;
                }
                let advance = scaled.h_advance(id);
                if let Some(line) = lines.last_mut() {
                    line.push((id, pen));
                }
                pen += advance;
                if clip_limit > 0.0 && pen > clip_limit {
                    return lines;
                }
                continue;
            }
            let id = glyph_for(glyphs, font, ch);
            // 字体没有这个字符：直接跳过，不用别的字体冒充
            if id.0 == 0 {
                continue;
            }
            let advance = scaled.h_advance(id);
            if limit > 0.0 && pen + advance > limit && pen > 0.0 {
                if lines.len() >= max_lines {
                    return lines;
                }
                lines.push(Vec::new());
                pen = 0.0;
            }
            if let Some(line) = lines.last_mut() {
                line.push((id, pen));
            }
            pen += advance;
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

/// 切成「连续非空格」与「单个空格」两类片段，便于按词折行。
fn tokens(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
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

fn parse_color(color: &str) -> (u8, u8, u8) {
    let trimmed = color.trim().trim_start_matches('#');
    if trimmed.is_ascii() && trimmed.len() >= 6 {
        if let (Ok(red), Ok(green), Ok(blue)) = (
            u8::from_str_radix(&trimmed[0..2], 16),
            u8::from_str_radix(&trimmed[2..4], 16),
            u8::from_str_radix(&trimmed[4..6], 16),
        ) {
            return (red, green, blue);
        }
    }
    (0, 0, 0)
}

struct Cache {
    data: HashMap<String, (String, usize)>,
    order: VecDeque<String>,
    bytes: usize,
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(Cache {
            data: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
        })
    })
}

fn cache_lookup(key: &str) -> Option<String> {
    let mut cache = cache().lock().ok()?;
    let entry = cache.data.get(key)?;
    let value = entry.0.clone();
    if let Some(index) = cache.order.iter().position(|item| item == key) {
        cache.order.remove(index);
    }
    cache.order.push_back(key.to_string());
    Some(value)
}

fn cache_store(key: String, value: String) {
    let Ok(mut cache) = cache().lock() else {
        return;
    };
    let size = value.len();
    match cache.data.insert(key.clone(), (value, size)) {
        None => {
            cache.bytes += size;
            cache.order.push_back(key);
        }
        Some((_, old_size)) => {
            cache.bytes = cache.bytes.saturating_sub(old_size) + size;
            if let Some(index) = cache.order.iter().position(|item| item == &key) {
                cache.order.remove(index);
            }
            cache.order.push_back(key);
        }
    }
    let limits = cache_limits();
    while cache.order.len() > limits.max_png_entries || cache.bytes > limits.max_png_bytes {
        let Some(oldest) = cache.order.pop_front() else {
            break;
        };
        if let Some((_, freed)) = cache.data.remove(&oldest) {
            cache.bytes = cache.bytes.saturating_sub(freed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_color_handles_non_ascii_without_panicking() {
        assert_eq!(parse_color("#1a2b3c"), (0x1a, 0x2b, 0x3c));
        assert_eq!(parse_color("你好"), (0, 0, 0));
        assert_eq!(parse_color("#你好世界"), (0, 0, 0));
    }

    #[test]
    fn patches_65535_glyph_loca_and_gvar_headers() {
        // 构造一个带 head(indexToLocFormat=1)、loca(len=65536*4) 与 gvar(glyphCount=65535) 的最小 SFNT
        let head_off: u32 = 12 + 3 * 16;
        let gvar_off: u32 = head_off + 56;
        let mut buf = vec![0u8; gvar_off as usize + 24];
        buf[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
        buf[4..6].copy_from_slice(&3u16.to_be_bytes());

        // head record
        buf[12..16].copy_from_slice(b"head");
        buf[20..24].copy_from_slice(&head_off.to_be_bytes());
        buf[24..28].copy_from_slice(&54u32.to_be_bytes());
        buf[head_off as usize + 50..head_off as usize + 52].copy_from_slice(&1u16.to_be_bytes());

        // loca record: 65536 * 4 = 262144
        buf[28..32].copy_from_slice(b"loca");
        buf[36..40].copy_from_slice(&0u32.to_be_bytes());
        buf[40..44].copy_from_slice(&(65536u32 * 4).to_be_bytes());

        // gvar record: glyphCount = 65535
        buf[44..48].copy_from_slice(b"gvar");
        buf[52..56].copy_from_slice(&gvar_off.to_be_bytes());
        buf[56..60].copy_from_slice(&24u32.to_be_bytes());
        buf[gvar_off as usize + 12..gvar_off as usize + 14].copy_from_slice(&65535u16.to_be_bytes());

        let (loca_p, gvar_p) = collect_65535_patches(&buf);
        assert_eq!(loca_p, vec![(40, 65535u32 * 4)]);
        assert_eq!(gvar_p, vec![(gvar_off as usize + 12, 65534u16)]);
        apply_65535_patches(&mut buf, &loca_p, &gvar_p);
        assert_eq!(
            u32::from_be_bytes([buf[40], buf[41], buf[42], buf[43]]),
            65535 * 4
        );
        assert_eq!(
            u16::from_be_bytes([buf[gvar_off as usize + 12], buf[gvar_off as usize + 13]]),
            65534
        );
    }

    #[test]
    fn outline_glyph_safe_pads_bounds_without_inversion() {
        let path = crate::registry::system_font_dir().join("bahnschrift.ttf");
        if !path.exists() {
            return;
        }
        let raw = std::fs::read(&path).expect("read bahnschrift.ttf");
        let mut font = FontRef::try_from_slice(&raw).expect("parse bahnschrift");
        let gid = font.glyph_id('w');
        for wght in [300.0f32, 400.0, 610.0, 722.0] {
            font.set_variation(b"wght", wght);
            let outlined = outline_glyph_safe(
                &font,
                Glyph {
                    id: gid,
                    scale: PxScale::from(90.0),
                    position: point(100.25, 100.0),
                },
            )
            .expect("outline w");
            let b = outlined.px_bounds();
            let w = (b.width().ceil() as usize).max(1);
            let mut right_edge_black = 0usize;
            outlined.draw(|gx, _gy, cov| {
                if cov > 0.5 && (gx as usize) + 1 == w {
                    right_edge_black += 1;
                }
            });
            assert_eq!(right_edge_black, 0, "right edge should stay clear at wght={wght}");
        }
    }

    #[test]
    fn em_to_px_scale_matches_units_per_em() {
        let path = crate::registry::system_font_dir().join("segoeui.ttf");
        if !path.exists() {
            return;
        }
        let raw = std::fs::read(&path).expect("read segoeui.ttf");
        let font = FontRef::try_from_slice(&raw).expect("parse segoeui");
        let upem = font.units_per_em().expect("units_per_em");
        let em_px = 96.0f32;
        let px_scale = em_to_px_scale(&font, em_px);
        let factor = font.as_scaled(px_scale).scale_factor().vertical;
        let expected = em_px / upem;
        assert!(
            (factor - expected).abs() < 1e-5,
            "scale factor {factor} should match em_px/upem {expected}"
        );
    }

    #[test]
    fn layout_caps_lines_to_max_lines() {
        let path = crate::registry::system_font_dir().join("segoeui.ttf");
        if !path.exists() {
            return;
        }
        let raw = std::fs::read(&path).expect("read segoeui.ttf");
        let font = FontRef::try_from_slice(&raw).expect("parse segoeui");
        let glyphs = GlyphMap::from_pairs(Vec::new());
        let px_scale = em_to_px_scale(&font, 18.0);
        let text = "The quick brown fox jumps over the lazy dog 1234567890 again and again";
        let lines = layout(&font, &glyphs, px_scale, text, 148.0, 0.0, 3);
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|line| !line.is_empty()));
    }
}
