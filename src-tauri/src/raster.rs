// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! Windows `.fon`（NE / PE `RT_FONT` 容器，内含 FNT v1.0 / v2.0 / v3.0 资源）
//! 点阵 / 折线矢量字体的解析、元信息提取与预览栅格化。

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use crate::parse::FontMeta;

/// 单个 `.fon` / `.fnt` 文件允许解析的最大体积（16 MiB），防止畸形文件占用过多内存。
const MAX_RASTER_FILE_BYTES: usize = 16 * 1024 * 1024;
/// 缓存最多保留的已解析点阵字体文件数量（单文件通常仅数 KB～数十 KB）。
const MAX_CACHED_FILES: usize = 8;
/// 位图四周留白（设备像素），与 `preview.rs` 保持一致。
const PAD: i32 = 2;
/// 折行最大行数与输出位图最大尺寸，与 `preview.rs` 保持一致。
const MAX_LINES: usize = 8;
const MAX_BITMAP_WIDTH: u32 = 4096;
const MAX_BITMAP_HEIGHT: u32 = 2048;

/// 已解析点阵字体缓存：(路径, 文件时间戳, 数据)。
type CachedRasterEntry = (String, String, Arc<RasterFontFile>);
static RASTER_CACHE: OnceLock<Mutex<VecDeque<CachedRasterEntry>>> = OnceLock::new();

/// 释放已解析的点阵字体缓存。
pub fn clear_cache() {
    if let Some(cache) = RASTER_CACHE.get() {
        if let Ok(mut list) = cache.lock() {
            list.clear();
        }
    }
}

/// 根据文件扩展名判断是否为 `.fon`。
pub fn is_raster_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("fon"))
}

#[derive(Debug, Clone, Copy)]
struct StrokeSegment {
    x0: i16,
    y0: i16,
    x1: i16,
    y1: i16,
}

#[derive(Debug, Clone)]
enum GlyphData {
    /// 列主序 1-bit 位图切片（每列 8 像素宽，每列占 `pix_height` 字节，MSB 在左）。
    Bitmap { width: u16, bytes: Vec<u8> },
    /// Windows 矢量 FNT 折线笔划段（坐标系以字符格左上角为原点，Y 向下）。
    Vector { width: u16, segments: Vec<StrokeSegment> },
}

impl GlyphData {
    fn width(&self) -> u16 {
        match self {
            GlyphData::Bitmap { width, .. } | GlyphData::Vector { width, .. } => *width,
        }
    }
}

#[derive(Debug, Clone)]
struct FntStrike {
    version: u16,
    family: String,
    copyright: String,
    is_vector: bool,
    pix_height: u16,
    internal_leading: u16,
    dpi: u16,
    weight: u16,
    italic: bool,
    charset: u8,
    monospace: bool,
    avg_width: u16,
    break_char: u8,
    glyphs: Vec<GlyphData>,
    char_map: HashMap<char, usize>,
    sample_chars: Vec<char>,
}

impl FntStrike {
    /// 对应 Windows `lfHeight` 的 em 高度（不含内部行距）。
    fn em_height(&self) -> f32 {
        self.pix_height
            .saturating_sub(self.internal_leading)
            .max(1) as f32
    }

    fn style_name(&self) -> String {
        let bold = self.weight >= 650;
        let base = match (bold, self.italic) {
            (true, true) => "Bold Italic",
            (true, false) => "Bold",
            (false, true) => "Italic",
            (false, false) => {
                if self.weight > 0 && self.weight <= 300 {
                    "Light"
                } else {
                    "Regular"
                }
            }
        };
        if self.dpi > 0 {
            format!("{base} ({} DPI)", self.dpi)
        } else {
            base.to_string()
        }
    }

    fn glyph_for_char(&self, ch: char) -> Option<&GlyphData> {
        let idx = *self.char_map.get(&ch)?;
        self.glyphs.get(idx)
    }

    fn space_width(&self) -> f32 {
        if let Some(g) = self.glyph_for_char(' ') {
            if g.width() > 0 {
                return g.width() as f32;
            }
        }
        let break_idx = self.break_char as usize;
        if let Some(g) = self.glyphs.get(break_idx) {
            if g.width() > 0 {
                return g.width() as f32;
            }
        }
        self.avg_width.max((self.pix_height / 2).max(4)) as f32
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
}

#[derive(Debug, Clone)]
struct RasterFace {
    family: String,
    style: String,
    weight: u16,
    italic: bool,
    dpi: u16,
    strikes: Vec<FntStrike>,
}

#[derive(Debug, Clone)]
pub struct RasterFontFile {
    faces: Vec<RasterFace>,
}

fn read_u16_le(data: &[u8], off: usize) -> Option<u16> {
    let bytes = data.get(off..off + 2)?;
    Some(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32_le(data: &[u8], off: usize) -> Option<u32> {
    let bytes = data.get(off..off + 4)?;
    Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_cstr(data: &[u8], off: usize, max_len: usize) -> String {
    let Some(slice) = data.get(off..) else {
        return String::new();
    };
    let end = slice
        .iter()
        .take(max_len)
        .position(|&b| b == 0)
        .unwrap_or_else(|| slice.len().min(max_len));
    String::from_utf8_lossy(&slice[..end]).trim().to_string()
}

fn charset_to_codepage(charset: u8) -> Option<u32> {
    match charset {
        0 | 1 => Some(1252),   // ANSI / DEFAULT
        128 => Some(932),      // SHIFTJIS
        129 => Some(949),      // HANGEUL
        134 => Some(936),      // GB2312
        136 => Some(950),      // CHINESEBIG5
        161 => Some(1253),     // GREEK
        162 => Some(1254),     // TURKISH
        177 => Some(1255),     // HEBREW
        178 => Some(1256),     // ARABIC
        186 => Some(1257),     // BALTIC
        204 => Some(1251),     // RUSSIAN
        222 => Some(874),      // THAI
        238 => Some(1250),     // EASTEUROPE
        255 => Some(437),      // OEM
        _ => None,
    }
}

fn charset_language(charset: u8) -> (&'static str, Vec<String>) {
    let lang = match charset {
        0 | 1 | 162 | 186 | 238 | 255 => "英语",
        128 => "日文",
        129 => "韩文",
        134 | 136 => "中文",
        161 => "希腊语",
        177 => "希伯来语",
        178 => "阿拉伯语",
        204 => "俄语",
        222 => "泰语",
        _ => "未知",
    };
    let list = if lang == "未知" {
        Vec::new()
    } else {
        vec![lang.to_string()]
    };
    (lang, list)
}

fn decode_byte_with_codepage(byte: u8, codepage: u32) -> Option<char> {
    use windows_sys::Win32::Globalization::MultiByteToWideChar;
    let src = [byte];
    let mut dst = [0u16; 2];
    let written = unsafe {
        MultiByteToWideChar(
            codepage,
            0,
            src.as_ptr(),
            1,
            dst.as_mut_ptr(),
            dst.len() as i32,
        )
    };
    if written == 1 {
        char::from_u32(dst[0] as u32)
    } else {
        None
    }
}

fn build_char_map(first_char: u8, last_char: u8, charset: u8) -> (HashMap<char, usize>, Vec<char>) {
    let mut map = HashMap::new();
    let mut samples = Vec::new();
    let codepage = charset_to_codepage(charset);
    let is_symbol = charset == 2;

    for code in first_char..=last_char {
        let idx = (code - first_char) as usize;
        if is_symbol {
            if let Some(ch) = char::from_u32(code as u32) {
                map.entry(ch).or_insert(idx);
                if !ch.is_control() && !ch.is_whitespace() {
                    samples.push(ch);
                }
            }
            if let Some(pua) = char::from_u32(0xF000 + code as u32) {
                map.entry(pua).or_insert(idx);
            }
            continue;
        }

        if (0x20..=0x7E).contains(&code) {
            let ch = code as char;
            map.entry(ch).or_insert(idx);
            if ch.is_ascii_graphic() {
                samples.push(ch);
            }
            continue;
        }

        if let Some(cp) = codepage {
            if let Some(ch) = decode_byte_with_codepage(code, cp) {
                if ch != '\u{FFFD}' {
                    map.entry(ch).or_insert(idx);
                    if !ch.is_control() && !ch.is_whitespace() && !samples.contains(&ch) {
                        samples.push(ch);
                    }
                }
            }
        } else if code >= 0x20 {
            let ch = char::from(code);
            map.entry(ch).or_insert(idx);
            if !ch.is_control() && !ch.is_whitespace() && !samples.contains(&ch) {
                samples.push(ch);
            }
        }
    }

    (map, samples)
}

fn decode_vector_strokes(bytes: &[u8]) -> Vec<StrokeSegment> {
    let mut segments = Vec::new();
    let mut cx: i32 = 0;
    let mut cy: i32 = 0;
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == 0x80 {
            if i + 2 >= bytes.len() {
                break;
            }
            cx += bytes[i + 1] as i8 as i32;
            cy += bytes[i + 2] as i8 as i32;
            i += 3;
        } else {
            if i + 1 >= bytes.len() {
                break;
            }
            let dx = bytes[i] as i8 as i32;
            let dy = bytes[i + 1] as i8 as i32;
            let nx = cx + dx;
            let ny = cy + dy;
            segments.push(StrokeSegment {
                x0: cx.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                y0: cy.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                x1: nx.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
                y1: ny.clamp(i16::MIN as i32, i16::MAX as i32) as i16,
            });
            cx = nx;
            cy = ny;
            i += 2;
        }
    }
    segments
}

fn parse_fnt(data: &[u8]) -> Option<FntStrike> {
    if data.len() < 117 {
        return None;
    }
    let version = read_u16_le(data, 0)?;
    if version != 0x0100 && version != 0x0200 && version != 0x0300 {
        return None;
    }
    if version == 0x0200 && data.len() < 118 {
        return None;
    }
    if version == 0x0300 && data.len() < 148 {
        return None;
    }

    let df_size = read_u32_le(data, 2)? as usize;
    let slice = if df_size >= 117 && df_size <= data.len() {
        &data[..df_size]
    } else {
        data
    };

    let copyright = read_cstr(slice, 6, 60);
    let df_type = read_u16_le(slice, 66)?;
    let is_vector = (df_type & 1) != 0;
    // FNT v1.0 光栅字体采用行优先单条带格式，与 v2.0/v3.0 的 4/6 字节字符表不兼容；仅接受 v1.0 矢量字体
    if version == 0x0100 && !is_vector {
        return None;
    }
    let vert_res = read_u16_le(slice, 70)?;
    let horiz_res = read_u16_le(slice, 72)?;
    let dpi = if vert_res > 0 { vert_res } else { horiz_res };
    let internal_leading = read_u16_le(slice, 76)?;
    let italic = *slice.get(80)? != 0;
    let weight = read_u16_le(slice, 83)?;
    let charset = *slice.get(85)?;
    let pix_width = read_u16_le(slice, 86)?;
    let pix_height = read_u16_le(slice, 88)?;
    let pitch_and_family = *slice.get(90)?;
    let avg_width = read_u16_le(slice, 91)?;
    let first_char = *slice.get(95)?;
    let last_char = *slice.get(96)?;
    let break_char = *slice.get(98)?;
    let face_off = read_u32_le(slice, 105)? as usize;
    let bits_off = read_u32_le(slice, 113)? as usize;

    if pix_height == 0 || pix_height > 512 || first_char > last_char {
        return None;
    }

    let family = if face_off > 0 && face_off < slice.len() {
        read_cstr(slice, face_off, 128)
    } else {
        String::new()
    };

    let count = (last_char - first_char) as usize + 1;
    let table_start = match version {
        0x0100 => 117,
        0x0300 => 148,
        _ => 118,
    };
    let mut glyphs = Vec::with_capacity(count);

    if is_vector {
        let bits = slice.get(bits_off..)?;
        if pix_width == 0 {
            // 变宽矢量 FNT：每项 (rel_offset: u16, width: u16)，末尾多 1 项哨兵偏移
            for i in 0..count {
                let entry_off = table_start + i * 4;
                let rel_start = read_u16_le(slice, entry_off)? as usize;
                let width = read_u16_le(slice, entry_off + 2)?.min(512);
                let rel_end = read_u16_le(slice, entry_off + 4)
                    .map(|v| v as usize)
                    .unwrap_or(bits.len());
                let segs = if rel_start < rel_end && rel_end <= bits.len() {
                    decode_vector_strokes(&bits[rel_start..rel_end])
                } else {
                    Vec::new()
                };
                glyphs.push(GlyphData::Vector {
                    width,
                    segments: segs,
                });
            }
        } else {
            // 定宽矢量 FNT：每项 rel_offset: u16，末尾多 1 项哨兵偏移
            let fixed_w = pix_width.min(512);
            for i in 0..count {
                let entry_off = table_start + i * 2;
                let rel_start = read_u16_le(slice, entry_off)? as usize;
                let rel_end = read_u16_le(slice, entry_off + 2)
                    .map(|v| v as usize)
                    .unwrap_or(bits.len());
                let segs = if rel_start < rel_end && rel_end <= bits.len() {
                    decode_vector_strokes(&bits[rel_start..rel_end])
                } else {
                    Vec::new()
                };
                glyphs.push(GlyphData::Vector {
                    width: fixed_w,
                    segments: segs,
                });
            }
        }
    } else {
        let entry_size = if version == 0x0300 { 6 } else { 4 };
        for i in 0..count {
            let entry_off = table_start + i * entry_size;
            let width = read_u16_le(slice, entry_off)?.min(256);
            let offset = if version == 0x0300 {
                read_u32_le(slice, entry_off + 2)? as usize
            } else {
                read_u16_le(slice, entry_off + 2)? as usize
            };
            let stripes = (width as usize).div_ceil(8);
            let byte_len = stripes.saturating_mul(pix_height as usize);
            let bytes = if byte_len > 0 && offset.saturating_add(byte_len) <= slice.len() {
                slice[offset..offset + byte_len].to_vec()
            } else {
                Vec::new()
            };
            glyphs.push(GlyphData::Bitmap { width, bytes });
        }
    }

    let monospace = pix_width > 0 || (pitch_and_family & 1) == 0;
    let (char_map, sample_chars) = build_char_map(first_char, last_char, charset);

    Some(FntStrike {
        version,
        family,
        copyright,
        is_vector,
        pix_height,
        internal_leading: internal_leading.min(pix_height.saturating_sub(1)),
        dpi,
        weight,
        italic,
        charset,
        monospace,
        avg_width,
        break_char,
        glyphs,
        char_map,
        sample_chars,
    })
}

/// 从 16 位 NE 可执行文件（常见 `.fon`）中提取全部 `RT_FONT`（0x8008）资源切片。
fn extract_ne_fonts(data: &[u8], ne_off: usize) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let Some(res_rel) = read_u16_le(data, ne_off + 0x24) else {
        return out;
    };
    let res_table = ne_off.saturating_add(res_rel as usize);
    let Some(align_shift) = read_u16_le(data, res_table) else {
        return out;
    };
    if align_shift > 20 {
        return out;
    }

    let mut pos = res_table + 2;
    for _ in 0..256 {
        let Some(type_id) = read_u16_le(data, pos) else {
            break;
        };
        if type_id == 0 {
            break;
        }
        let Some(count) = read_u16_le(data, pos + 2) else {
            break;
        };
        pos += 8; // type_id (2) + count (2) + reserved (4)
        for _ in 0..count {
            let Some(off_units) = read_u16_le(data, pos) else {
                return out;
            };
            let Some(len_units) = read_u16_le(data, pos + 2) else {
                return out;
            };
            pos += 12;
            if type_id == 0x8008 {
                let start = (off_units as usize) << align_shift;
                let len = (len_units as usize) << align_shift;
                if let Some(slice) = data.get(start..start.saturating_add(len)) {
                    out.push(slice);
                    if out.len() >= 128 {
                        return out;
                    }
                }
            }
        }
    }
    out
}

struct PeSection {
    va: u32,
    vsize: u32,
    raw_size: u32,
    raw_ptr: u32,
}

fn pe_rva_to_offset(sections: &[PeSection], rva: u32) -> Option<usize> {
    for s in sections {
        let span = s.vsize.max(s.raw_size);
        if rva >= s.va && rva < s.va.saturating_add(span) {
            return Some((rva - s.va) as usize + s.raw_ptr as usize);
        }
    }
    None
}

fn walk_pe_res_dir<'a>(
    data: &'a [u8],
    sections: &[PeSection],
    res_base: usize,
    dir_rel: usize,
    depth: u8,
    out: &mut Vec<&'a [u8]>,
) {
    if depth > 4 || out.len() >= 128 {
        return;
    }
    let dir_off = res_base.saturating_add(dir_rel);
    let Some(named) = read_u16_le(data, dir_off + 12) else {
        return;
    };
    let Some(id_entries) = read_u16_le(data, dir_off + 14) else {
        return;
    };
    let total = (named as usize).saturating_add(id_entries as usize).min(256);
    for i in 0..total {
        let entry_off = dir_off + 16 + i * 8;
        let Some(name_or_id) = read_u32_le(data, entry_off) else {
            break;
        };
        let Some(offset_to_data) = read_u32_le(data, entry_off + 4) else {
            break;
        };
        // 第 0 层仅进入 RT_FONT (ID = 8)
        if depth == 0 && name_or_id != 8 {
            continue;
        }
        if (offset_to_data & 0x8000_0000) != 0 {
            let sub_rel = (offset_to_data & 0x7FFF_FFFF) as usize;
            walk_pe_res_dir(data, sections, res_base, sub_rel, depth + 1, out);
        } else if depth > 0 {
            let leaf_off = res_base.saturating_add(offset_to_data as usize);
            let Some(data_rva) = read_u32_le(data, leaf_off) else {
                continue;
            };
            let Some(size) = read_u32_le(data, leaf_off + 4) else {
                continue;
            };
            if let Some(file_off) = pe_rva_to_offset(sections, data_rva) {
                if let Some(slice) = data.get(file_off..file_off.saturating_add(size as usize)) {
                    out.push(slice);
                }
            }
        }
    }
}

/// 从 32/64 位 PE 可执行文件（现代 `.fon`）中提取全部 `RT_FONT`（ID 8）资源切片。
fn extract_pe_fonts(data: &[u8], pe_off: usize) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let Some(num_sections) = read_u16_le(data, pe_off + 6) else {
        return out;
    };
    let Some(opt_size) = read_u16_le(data, pe_off + 20) else {
        return out;
    };
    let opt_off = pe_off + 24;
    let Some(magic) = read_u16_le(data, opt_off) else {
        return out;
    };
    // 资源表数据目录位于 DataDirectory[2]
    let res_dir_rva_off = match magic {
        0x10B => opt_off + 112, // PE32
        0x20B => opt_off + 128, // PE32+
        _ => return out,
    };
    let Some(res_rva) = read_u32_le(data, res_dir_rva_off) else {
        return out;
    };
    if res_rva == 0 {
        return out;
    }

    let sec_start = opt_off.saturating_add(opt_size as usize);
    let mut sections = Vec::with_capacity(num_sections.min(96) as usize);
    for i in 0..num_sections.min(96) as usize {
        let off = sec_start + i * 40;
        let (Some(vsize), Some(va), Some(raw_size), Some(raw_ptr)) = (
            read_u32_le(data, off + 8),
            read_u32_le(data, off + 12),
            read_u32_le(data, off + 16),
            read_u32_le(data, off + 20),
        ) else {
            break;
        };
        sections.push(PeSection {
            va,
            vsize,
            raw_size,
            raw_ptr,
        });
    }

    if let Some(res_base) = pe_rva_to_offset(&sections, res_rva) {
        walk_pe_res_dir(data, &sections, res_base, 0, 0, &mut out);
    }
    out
}

/// 解析原始 `.fon`（NE / PE `RT_FONT` 容器）字节。
pub fn parse_bytes(data: &[u8]) -> Result<RasterFontFile, String> {
    if data.len() < 118 || data.len() > MAX_RASTER_FILE_BYTES {
        return Err("Invalid or unsupported raster font file.".to_string());
    }

    let mut raw_fnts: Vec<&[u8]> = Vec::new();
    if data.starts_with(b"MZ") {
        if let Some(lfanew) = read_u32_le(data, 0x3C).map(|v| v as usize) {
            if data.get(lfanew..lfanew + 2) == Some(b"NE") {
                raw_fnts = extract_ne_fonts(data, lfanew);
            } else if data.get(lfanew..lfanew + 4) == Some(b"PE\0\0") {
                raw_fnts = extract_pe_fonts(data, lfanew);
            }
        }
    }

    let mut strikes: Vec<FntStrike> = raw_fnts
        .into_iter()
        .filter_map(parse_fnt)
        .collect();
    if strikes.is_empty() {
        return Err("No valid FNT font resources found.".to_string());
    }

    let mut faces: Vec<RasterFace> = Vec::new();
    for strike in strikes.drain(..) {
        let key_family = strike.family.to_ascii_lowercase();
        let style = strike.style_name();
        if let Some(existing) = faces.iter_mut().find(|face| {
            face.family.to_ascii_lowercase() == key_family
                && face.weight == strike.weight
                && face.italic == strike.italic
                && face.dpi == strike.dpi
        }) {
            existing.strikes.push(strike);
        } else {
            faces.push(RasterFace {
                family: strike.family.clone(),
                style,
                weight: strike.weight,
                italic: strike.italic,
                dpi: strike.dpi,
                strikes: vec![strike],
            });
        }
    }

    for face in &mut faces {
        face.strikes.sort_by_key(|s| s.pix_height);
    }

    Ok(RasterFontFile { faces })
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

/// 加载并缓存 `.fon` / `.fnt` 文件。
pub fn load_file(path: &Path) -> Result<Arc<RasterFontFile>, String> {
    let key = path.to_string_lossy().to_string();
    let stamp = file_stamp(path);
    let cache = RASTER_CACHE.get_or_init(|| Mutex::new(VecDeque::new()));
    if let Ok(mut list) = cache.lock() {
        if let Some(pos) = list
            .iter()
            .position(|(p, s, _)| p == &key && s == &stamp)
        {
            let entry = list.remove(pos).expect("index valid");
            let value = entry.2.clone();
            list.push_back(entry);
            return Ok(value);
        }
    }

    let meta = std::fs::metadata(path)
        .map_err(|err| format!("Failed to read font file: {err}"))?;
    if meta.len() as usize > MAX_RASTER_FILE_BYTES {
        return Err("Raster font file exceeds size limit.".to_string());
    }
    let bytes =
        std::fs::read(path).map_err(|err| format!("Failed to read font file: {err}"))?;
    let parsed = Arc::new(parse_bytes(&bytes)?);

    if let Ok(mut list) = cache.lock() {
        list.push_back((key, stamp, parsed.clone()));
        while list.len() > MAX_CACHED_FILES {
            list.pop_front();
        }
    }
    Ok(parsed)
}

/// 轻量读取 `.fon` / `.fnt` 的首个展示名称（供查看器目录悬停提示使用）。
pub fn peek_display_name(path: &Path) -> Option<String> {
    let file = load_file(path).ok()?;
    let face = file.faces.first()?;
    if !face.family.is_empty() {
        Some(if face.style.is_empty() || face.style == "Regular" {
            face.family.clone()
        } else {
            format!("{} {}", face.family, face.style)
        })
    } else {
        path.file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
    }
}

/// 从 `.fon` / `.fnt` 提取完整元信息及多 face 列表（供主程序枚举与查看器详情使用）。
pub fn read_meta(path: &Path, requested_face: u32) -> Result<(FontMeta, Vec<(u32, String)>), String> {
    let file = load_file(path)?;
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut families_all = Vec::new();
    let mut face_entries = Vec::new();
    for (idx, face) in file.faces.iter().enumerate() {
        let fam = if face.family.is_empty() {
            stem.clone()
        } else {
            face.family.clone()
        };
        if !fam.is_empty() && !families_all.contains(&fam) {
            families_all.push(fam.clone());
        }
        let label = if face.style.is_empty() || face.style == "Regular" {
            fam
        } else {
            format!("{fam} {}", face.style)
        };
        face_entries.push((idx as u32, label));
    }

    let chosen_idx = (requested_face as usize).min(file.faces.len().saturating_sub(1));
    let face = &file.faces[chosen_idx];
    let strike = face.strikes.first().ok_or_else(|| "Empty raster face.".to_string())?;

    let family = if face.family.is_empty() {
        stem.clone()
    } else {
        face.family.clone()
    };
    let style = face.style.clone();
    let full_name = if style.is_empty() || style == "Regular" {
        family.clone()
    } else {
        format!("{family} {style}")
    };
    let version = format!("{}.{}", strike.version >> 8, strike.version & 0xFF);
    let (language, languages) = charset_language(strike.charset);

    let meta = FontMeta {
        family,
        style,
        full_name,
        version,
        copyright: strike.copyright.clone(),
        language: language.to_string(),
        languages,
        monospace: strike.monospace,
        families: families_all,
        face_index: chosen_idx as u32,
        format: "Raster".to_string(),
        outline: "Raster".to_string(),
        ..FontMeta::default()
    };

    Ok((meta, face_entries))
}

fn pick_strike(face: &RasterFace, target_em_px: f32) -> Option<&FntStrike> {
    face.strikes.iter().min_by(|a, b| {
        let ae = a.em_height();
        let be = b.em_height();
        // 轻微偏向 <= target 的尺寸（整数像素放大比缩小更锐利）
        let score = |em: f32| {
            let diff = (em - target_em_px).abs();
            if em > target_em_px {
                diff * 1.15
            } else {
                diff
            }
        };
        score(ae)
            .partial_cmp(&score(be))
            .unwrap_or(std::cmp::Ordering::Equal)
    })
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

fn char_advance(strike: &FntStrike, ch: char, scale: f32) -> f32 {
    if ch.is_whitespace() {
        return strike.space_width() * scale;
    }
    strike
        .glyph_for_char(ch)
        .map(|g| g.width() as f32 * scale)
        .unwrap_or(0.0)
}

fn layout_raster(
    strike: &FntStrike,
    text: &str,
    scale: f32,
    limit: f32,
    clip_limit: f32,
    max_lines: usize,
) -> Vec<Vec<(char, f32)>> {
    let mut lines: Vec<Vec<(char, f32)>> = vec![Vec::new()];
    let mut pen = 0.0f32;

    for token in tokenize(text) {
        let is_space = token == " ";
        let word_width: f32 = token
            .chars()
            .map(|ch| char_advance(strike, ch, scale))
            .sum();

        if limit > 0.0 && !is_space && pen > 0.0 && pen + word_width > limit {
            if lines.len() >= max_lines {
                break;
            }
            lines.push(Vec::new());
            pen = 0.0;
        }
        if is_space && pen == 0.0 && limit > 0.0 {
            continue;
        }

        for ch in token.chars() {
            let adv = char_advance(strike, ch, scale);
            if adv <= 0.0 {
                continue;
            }
            if limit > 0.0 && pen > 0.0 && pen + adv > limit {
                if lines.len() >= max_lines {
                    return lines;
                }
                lines.push(Vec::new());
                pen = 0.0;
            }
            if let Some(current) = lines.last_mut() {
                current.push((ch, pen));
            }
            pen += adv;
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

fn bitmap_pixel_set(bytes: &[u8], pix_height: usize, x: usize, y: usize) -> bool {
    let stripe = x / 8;
    let bit = 7 - (x % 8);
    let idx = stripe * pix_height + y;
    bytes
        .get(idx)
        .map(|&b| (b & (1 << bit)) != 0)
        .unwrap_or(false)
}

#[allow(clippy::too_many_arguments)]
fn draw_bitmap_glyph(
    pixels: &mut [u8],
    buf_w: i32,
    buf_h: i32,
    origin_x: f32,
    origin_y: f32,
    src_w: usize,
    src_h: usize,
    bytes: &[u8],
    scale: f32,
    rgb: (u8, u8, u8),
) {
    if src_w == 0 || src_h == 0 || bytes.is_empty() {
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
                if bitmap_pixel_set(bytes, src_h, sx, sy) {
                    let off = py as usize * stride + px as usize * 4;
                    pixels[off] = rgb.0;
                    pixels[off + 1] = rgb.1;
                    pixels[off + 2] = rgb.2;
                    pixels[off + 3] = 255;
                }
            }
        }
    } else {
        // 缩小按区域覆盖率抗锯齿，防止 1px 细笔画消失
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

                let mut hit = 0.0f32;
                let area = ((sx1 - sx0) * (sy1 - sy0)).max(1e-4);
                for sy in iy0..iy1 {
                    let wy = ((sy + 1) as f32).min(sy1) - (sy as f32).max(sy0);
                    if wy <= 0.0 {
                        continue;
                    }
                    for sx in ix0..ix1 {
                        if bitmap_pixel_set(bytes, src_h, sx, sy) {
                            let wx = ((sx + 1) as f32).min(sx1) - (sx as f32).max(sx0);
                            if wx > 0.0 {
                                hit += wx * wy;
                            }
                        }
                    }
                }
                let alpha = ((hit / area).clamp(0.0, 1.0) * 255.0).round() as u8;
                if alpha > 0 {
                    let off = py as usize * stride + px as usize * 4;
                    if alpha > pixels[off + 3] {
                        pixels[off] = rgb.0;
                        pixels[off + 1] = rgb.1;
                        pixels[off + 2] = rgb.2;
                        pixels[off + 3] = alpha;
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_vector_glyph(
    pixels: &mut [u8],
    buf_w: i32,
    buf_h: i32,
    origin_x: f32,
    origin_y: f32,
    segments: &[StrokeSegment],
    scale: f32,
    rgb: (u8, u8, u8),
) {
    if segments.is_empty() {
        return;
    }
    let radius = (scale * 0.55).clamp(0.65, 3.5);
    let stride = buf_w as usize * 4;

    for seg in segments {
        let ax = origin_x + seg.x0 as f32 * scale;
        let ay = origin_y + seg.y0 as f32 * scale;
        let bx = origin_x + seg.x1 as f32 * scale;
        let by = origin_y + seg.y1 as f32 * scale;
        let abx = bx - ax;
        let aby = by - ay;
        let ab_len2 = abx * abx + aby * aby;

        let min_x = (ax.min(bx) - radius - 1.0).floor().max(0.0) as i32;
        let max_x = (ax.max(bx) + radius + 1.0)
            .ceil()
            .min((buf_w - 1) as f32) as i32;
        let min_y = (ay.min(by) - radius - 1.0).floor().max(0.0) as i32;
        let max_y = (ay.max(by) + radius + 1.0)
            .ceil()
            .min((buf_h - 1) as f32) as i32;

        for py in min_y..=max_y {
            let cy = py as f32 + 0.5;
            for px in min_x..=max_x {
                let cx = px as f32 + 0.5;
                let t = if ab_len2 > 1e-6 {
                    (((cx - ax) * abx + (cy - ay) * aby) / ab_len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let dx = cx - (ax + abx * t);
                let dy = cy - (ay + aby * t);
                let dist = (dx * dx + dy * dy).sqrt();
                let cov = (radius + 0.5 - dist).clamp(0.0, 1.0);
                if cov <= 0.0 {
                    continue;
                }
                let alpha = (cov * 255.0).round() as u8;
                let off = py as usize * stride + px as usize * 4;
                if alpha > pixels[off + 3] {
                    pixels[off] = rgb.0;
                    pixels[off + 1] = rgb.1;
                    pixels[off + 2] = rgb.2;
                    pixels[off + 3] = alpha;
                }
            }
        }
    }
}

/// 将 `.fon` / `.fnt` 栅格化为 RGBA 位图，返回 `(width, height, rgba_pixels)`。
#[allow(clippy::too_many_arguments)]
pub fn rasterize_rgba(
    path: &Path,
    face_index: u32,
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

    let file = load_file(path)?;
    let face = file
        .faces
        .get(face_index as usize)
        .or_else(|| file.faces.first())
        .ok_or_else(|| "Raster font contains no faces.".to_string())?;
    let strike = pick_strike(face, em_px).ok_or_else(|| "Raster face has no strikes.".to_string())?;

    // 判断预览文本是否存在可绘制字符；缺失时按 fallback 决定报错或从字体内取样
    let has_any = raw_text
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .any(|ch| strike.char_map.contains_key(&ch));
    let resolved_text = if has_any {
        raw_text.to_string()
    } else if !fallback {
        return Err("NO_GLYPHS".to_string());
    } else if let Some(sample) = strike.sample_text() {
        sample
    } else {
        return Err("NO_GLYPHS".to_string());
    };

    let mut scale = (em_px / strike.em_height()).clamp(0.15, 32.0);
    if !strike.is_vector && (0.92..=1.12).contains(&scale) {
        scale = 1.0;
    }

    let line_height = (strike.pix_height as f32 * scale)
        .ceil()
        .clamp(em_px * 0.8, em_px * 4.0);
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

    let lines = layout_raster(strike, &resolved_text, scale, limit, clip_limit, max_lines);
    let mut widest = 0.0f32;
    for line in &lines {
        if let Some((last_ch, last_x)) = line.last() {
            let end = *last_x + char_advance(strike, *last_ch, scale);
            if end.is_finite() {
                widest = widest.max(end);
            }
        }
    }

    let raw_w = widest
        .ceil()
        .clamp(0.0, (MAX_BITMAP_WIDTH as i32 - PAD * 2) as f32) as i32;
    let raw_h = (line_height * lines.len() as f32)
        .ceil()
        .clamp(0.0, (MAX_BITMAP_HEIGHT as i32 - PAD * 2) as f32) as i32;
    let width = raw_w.saturating_add(PAD * 2).clamp(8, MAX_BITMAP_WIDTH as i32) as u32;
    let height = raw_h.saturating_add(PAD * 2).clamp(8, MAX_BITMAP_HEIGHT as i32) as u32;
    let total_bytes = (width as usize)
        .checked_mul(4)
        .and_then(|s| s.checked_mul(height as usize))
        .ok_or_else(|| "Preview bitmap dimensions overflow".to_string())?;
    let mut pixels = vec![0u8; total_bytes];

    for (line_idx, line) in lines.iter().enumerate() {
        let origin_y = PAD as f32 + line_idx as f32 * line_height;
        for &(ch, x) in line {
            if ch.is_whitespace() {
                continue;
            }
            let Some(glyph) = strike.glyph_for_char(ch) else {
                continue;
            };
            let origin_x = PAD as f32 + x;
            match glyph {
                GlyphData::Bitmap { width: gw, bytes } => draw_bitmap_glyph(
                    &mut pixels,
                    width as i32,
                    height as i32,
                    origin_x,
                    origin_y,
                    *gw as usize,
                    strike.pix_height as usize,
                    bytes,
                    scale,
                    rgb,
                ),
                GlyphData::Vector { segments, .. } => draw_vector_glyph(
                    &mut pixels,
                    width as i32,
                    height as i32,
                    origin_x,
                    origin_y,
                    segments,
                    scale,
                    rgb,
                ),
            }
        }
    }

    Ok((width, height, pixels))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 构造一个最小的 FNT v2.0 位图字体（包含 'A' 的 5x7 像素图案）验证解析与渲染。
    fn build_minimal_fnt_v2() -> Vec<u8> {
        let pix_h: u16 = 7;
        let face_name = b"TestRaster\0";
        let char_table_off = 118usize;
        // 单字符 'A' (0x41)
        let bits_off = char_table_off + 4;
        let glyph_bytes: [u8; 7] = [
            0b0111_0000,
            0b1000_1000,
            0b1000_1000,
            0b1111_1000,
            0b1000_1000,
            0b1000_1000,
            0b1000_1000,
        ];
        let face_off = bits_off + glyph_bytes.len();
        let total = face_off + face_name.len();
        let mut buf = vec![0u8; total];

        buf[0..2].copy_from_slice(&0x0200u16.to_le_bytes()); // dfVersion
        buf[2..6].copy_from_slice(&(total as u32).to_le_bytes()); // dfSize
        buf[6..18].copy_from_slice(b"TestCopy 1.0"); // dfCopyright
        buf[66..68].copy_from_slice(&0u16.to_le_bytes()); // dfType = raster
        buf[74..76].copy_from_slice(&6u16.to_le_bytes()); // dfAscent
        buf[83..85].copy_from_slice(&400u16.to_le_bytes()); // dfWeight
        buf[85] = 0; // ANSI_CHARSET
        buf[86..88].copy_from_slice(&5u16.to_le_bytes()); // dfPixWidth (fixed)
        buf[88..90].copy_from_slice(&pix_h.to_le_bytes()); // dfPixHeight
        buf[95] = b'A'; // dfFirstChar
        buf[96] = b'A'; // dfLastChar
        buf[105..109].copy_from_slice(&(face_off as u32).to_le_bytes()); // dfFace
        buf[113..117].copy_from_slice(&(bits_off as u32).to_le_bytes()); // dfBitsOffset

        // Char table: width=5, offset=bits_off
        buf[char_table_off..char_table_off + 2].copy_from_slice(&5u16.to_le_bytes());
        buf[char_table_off + 2..char_table_off + 4]
            .copy_from_slice(&(bits_off as u16).to_le_bytes());
        buf[bits_off..bits_off + glyph_bytes.len()].copy_from_slice(&glyph_bytes);
        buf[face_off..face_off + face_name.len()].copy_from_slice(face_name);
        buf
    }

    #[test]
    fn parses_minimal_fnt_v2_and_extracts_glyph() {
        let bytes = build_minimal_fnt_v2();
        let strike = parse_fnt(&bytes).expect("parse minimal FNT v2");
        assert_eq!(strike.family, "TestRaster");
        assert_eq!(strike.copyright, "TestCopy 1.0");
        assert!(strike.monospace);
        assert!(strike.glyph_for_char('A').is_some());
        assert!(strike.glyph_for_char('B').is_none());
    }

    #[test]
    fn parses_and_renders_real_system_fon_files() {
        let dir = crate::registry::system_font_dir();
        let mut tested = 0usize;
        for name in ["vgasys.fon", "sserife.fon", "coure.fon", "modern.fon", "roman.fon"] {
            let path = dir.join(name);
            if !path.exists() {
                continue;
            }
            let (meta, _) = read_meta(&path, 0).expect("read_meta on system .fon");
            assert_eq!(meta.format, "Raster");
            assert!(!meta.family.is_empty());
            let (w, h, pixels) = rasterize_rgba(
                &path,
                0,
                "The quick brown fox 1234567890",
                24.0,
                (0x1a, 0x1a, 0x1c),
                1.0,
                0.0,
                0.0,
                600.0,
                true,
            )
            .expect("rasterize system .fon");
            assert!(w > 8 && h > 8);
            assert!(
                pixels.chunks_exact(4).any(|px| px[3] > 0),
                "{name} should draw visible pixels"
            );
            tested += 1;
        }
        assert!(tested > 0, "expected at least one system .fon in Windows Fonts dir");
    }
}
