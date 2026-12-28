// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 字体文件解析：只读 `name` 表，提取家族名 / 样式 / 版本 / 版权。
//!
//! 用 `ttf-parser` 做纯解析，不写回、不修改任何字体文件。

use memmap2::Mmap;
use std::fs::File;
use std::path::Path;

use ttf_parser::{name_id, Face, PlatformId};

use crate::model::FontAxis;

/// 从字体文件中读到的最小元信息集合。
#[derive(Debug, Clone, Default)]
pub struct FontMeta {
    /// 选中的那个 face 的家族名。
    pub family: String,
    pub style: String,
    pub full_name: String,
    pub version: String,
    pub copyright: String,
    /// 主语言（列表里显示的那一个）：中文 / 日文 / 英语 …。
    pub language: String,
    /// 依据字形覆盖算出的全部语言，按常见度排序。
    pub languages: Vec<String>,
    /// 可变字体（含 fvar 表）。
    pub variable: bool,
    /// 可变字体 `wght` 轴范围；不是可变字体时为 0。
    pub weight_min: u16,
    pub weight_max: u16,
    /// 等宽字体。
    pub monospace: bool,
    /// 含连字特性（GSUB 里的 liga / clig）。
    pub ligatures: bool,
    /// 含 TrueType hinting 表（fpgm / prep / cvt）。
    pub hinting: bool,
    /// OpenType 排版与高级特性键列表（如 `openTypeLayout`、`kerning`、`vertical` 等）。
    pub layout_features: Vec<String>,
    /// 可变字体的全部可调轴。
    pub axes: Vec<FontAxis>,
    /// 文件内所有 face 的家族名（TTC 时会有多个）。
    pub families: Vec<String>,
    /// 选中的 face 在 TTC 中的索引（单 face 字体为 0）。
    pub face_index: u32,
    pub format: String,
    /// 轮廓类型：`TrueType` / `PostScript` / `Bitmap` / `SVG` / `Raster` / 空串。
    pub outline: String,
    /// 是否包含数字签名表（`DSIG` 或 TTC v2.0 签名）。
    pub signed: bool,
}

fn system_ui_language() -> u16 {
    // 只影响“优先显示哪个语言的 name 记录”，失败时回退英文。FontFox 仅面向 Windows。
    unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }
}

/// 可变字体的 `wght` 轴范围；非可变字体返回 `(0, 0)`。
fn axes_of(face: &Face) -> Vec<FontAxis> {
    let Some(fvar) = face.tables().fvar else {
        return Vec::new();
    };
    let mut axes = Vec::new();
    for axis in fvar.axes {
        if axis.hidden || axis.max_value <= axis.min_value {
            continue;
        }
        axes.push(FontAxis {
            tag: String::from_utf8_lossy(&axis.tag.to_bytes()).to_string(),
            min: axis.min_value,
            max: axis.max_value,
            default: axis.def_value,
        });
    }
    axes
}

fn weight_range(face: &Face) -> (u16, u16) {
    let Some(fvar) = face.tables().fvar else {
        return (0, 0);
    };
    for axis in fvar.axes {
        if &axis.tag.to_bytes() == b"wght" {
            let min = axis.min_value.round().clamp(1.0, 1000.0) as u16;
            let max = axis.max_value.round().clamp(1.0, 1000.0) as u16;
            return (min.min(max), max);
        }
    }
    (0, 0)
}

fn pick_name(face: &Face, wanted: u16, ui_lang: u16) -> Option<String> {
    let mut english: Option<String> = None;
    let mut fallback: Option<String> = None;

    for name in face.names() {
        if name.name_id != wanted {
            continue;
        }
        let Some(value) = name.to_string() else {
            continue;
        };
        let value = value.trim().to_string();
        if value.is_empty() {
            continue;
        }
        if name.language_id == ui_lang {
            return Some(value);
        }
        if name.platform_id == PlatformId::Windows
            && name.language_id == 0x0409
            && english.is_none()
        {
            english = Some(value.clone());
        }
        if fallback.is_none() {
            fallback = Some(value);
        }
    }

    english.or(fallback)
}

/// 书写系统归类。仅作为「字形覆盖判不出语言」时的兜底。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Script {
    Han,
    Japanese,
    Korean,
    Latin,
    Cyrillic,
    Arabic,
    Hebrew,
    Greek,
    Thai,
    Devanagari,
    Other,
}

impl Script {
    fn from_lcid(lcid: u16) -> Script {
        // 只列常见分支；未命中一律当拉丁文（绝大多数西文字体声明 en/de/fr…）
        match lcid {
            // 中文：zh-TW / zh-CN / zh-HK / zh-SG / zh-MO …
            0x0404 | 0x0804 | 0x0C04 | 0x1004 | 0x1404 => Script::Han,
            0x0411 => Script::Japanese,
            0x0412 => Script::Korean,
            // 阿拉伯 / 波斯 / 乌尔都
            0x0401 | 0x0801 | 0x0C01 | 0x1001 | 0x1401 | 0x1801 | 0x1C01 | 0x2001 | 0x2401
            | 0x2801 | 0x2C01 | 0x3001 | 0x3401 | 0x3801 | 0x3C01 | 0x4001 | 0x0420 | 0x0429 => {
                Script::Arabic
            }
            // 西里尔：ru / uk / be / bg / sr / mk / kk / ky / tt / mn …
            0x0419 | 0x0422 | 0x0423 | 0x0402 | 0x0C1A | 0x1C1A | 0x042F | 0x043F | 0x0440
            | 0x0444 | 0x0450 | 0x0850 => Script::Cyrillic,
            0x040D => Script::Hebrew,
            0x0408 => Script::Greek,
            0x041E => Script::Thai,
            0x0439 | 0x044E | 0x044F | 0x0464 => Script::Devanagari,
            0 => Script::Other, // 语言中立：不参与统计，只在无其他记录时兜底
            _ => Script::Latin,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Script::Han => "中文",
            Script::Japanese => "日文",
            Script::Korean => "韩文",
            Script::Latin => "拉丁文",
            Script::Cyrillic => "西里尔文",
            Script::Arabic => "阿拉伯文",
            Script::Hebrew => "希伯来文",
            Script::Greek => "希腊文",
            Script::Thai => "泰文",
            Script::Devanagari => "天城文",
            Script::Other => "其他",
        }
    }
}

/// 依 name 表里各语言的记录条数，取占比最高的书写系统；并列时按枚举顺序（CJK 优先）。
fn face_language(face: &Face) -> &'static str {
    let mut counts: Vec<(Script, usize)> = Vec::new();
    let mut neutral = 0usize;
    for name in face.names() {
        if !matches!(
            name.name_id,
            name_id::FAMILY | name_id::TYPOGRAPHIC_FAMILY | name_id::FULL_NAME
        ) {
            continue;
        }
        if name.language_id == 0 {
            neutral += 1;
            continue;
        }
        let script = Script::from_lcid(name.language_id);
        match counts.iter_mut().find(|(s, _)| *s == script) {
            Some((_, n)) => *n += 1,
            None => counts.push((script, 1)),
        }
    }
    // 拉丁文几乎出现在所有字体的 name 表里，只要有其它书写系统就优先显示它
    let non_latin: Vec<&(Script, usize)> =
        counts.iter().filter(|(s, _)| *s != Script::Latin).collect();
    if non_latin.len() == 1 {
        return non_latin[0].0.label();
    }
    if non_latin.len() > 1 {
        return "多语言";
    }
    if counts.iter().any(|(s, _)| *s == Script::Latin) {
        return "拉丁文";
    }
    if neutral > 0 {
        return "拉丁文";
    }
    "未知"
}

fn face_meta(face: &Face, ui_lang: u16) -> (String, String, String) {
    let family = pick_name(face, name_id::TYPOGRAPHIC_FAMILY, ui_lang)
        .or_else(|| pick_name(face, name_id::FAMILY, ui_lang))
        .unwrap_or_default();
    let style = pick_name(face, name_id::TYPOGRAPHIC_SUBFAMILY, ui_lang)
        .or_else(|| pick_name(face, name_id::SUBFAMILY, ui_lang))
        .unwrap_or_default();
    let full = pick_name(face, name_id::FULL_NAME, ui_lang).unwrap_or_else(|| {
        if style.is_empty() {
            family.clone()
        } else {
            format!("{} {}", family, style)
        }
    });
    (family, style, full)
}

fn format_of(path: &Path, data: &[u8]) -> String {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let magic = &data[..data.len().min(4)];
    match magic {
        b"wOFF" => "WOFF".to_string(),
        b"wOF2" => "WOFF2".to_string(),
        b"ttcf" => "TrueType Collection".to_string(),
        b"OTTO" => "OpenType".to_string(),
        b"true" | b"\x00\x01\x00\x00" => "TrueType".to_string(),
        _ => match ext.as_str() {
            "woff" => "WOFF".to_string(),
            "woff2" => "WOFF2".to_string(),
            "ttc" | "otc" => "TrueType Collection".to_string(),
            "otf" => "OpenType".to_string(),
            "fon" => "Raster".to_string(),
            "fnt" => "BMFont".to_string(),
            "ttf" => "TrueType".to_string(),
            _ => "Unknown".to_string(),
        },
    }
}

/// GSUB 的 featureList 里是否包含指定标签。
fn has_hinting(face: &Face) -> bool {
    let raw = face.raw_face();
    let has_program = [b"fpgm", b"prep"]
        .iter()
        .any(|tag| raw.table(ttf_parser::Tag::from_bytes(tag)).is_some());
    if !has_program {
        return false;
    }
    // maxp v1.0 的 maxSizeOfInstructions 为 0 时，没有实际 glyph 指令，
    // 仅有残留的 fpgm / prep / cvt 表，不计为 Hinting。
    let Some(maxp) = raw.table(ttf_parser::Tag::from_bytes(b"maxp")) else {
        return false;
    };
    if maxp.len() < 28 {
        return false;
    }
    let version = u32::from_be_bytes([maxp[0], maxp[1], maxp[2], maxp[3]]);
    if version != 0x0001_0000 || u16::from_be_bytes([maxp[26], maxp[27]]) == 0 {
        return false;
    }
    // 只有 gasp 中启用 grid-fitting 时，Windows 才会在相应字号应用 hinting。
    let Some(gasp) = raw.table(ttf_parser::Tag::from_bytes(b"gasp")) else {
        return false;
    };
    if gasp.len() < 4 {
        return false;
    }
    let count = u16::from_be_bytes([gasp[2], gasp[3]]) as usize;
    for i in 0..count {
        let record = 4 + i * 4;
        let Some(flags) = gasp.get(record + 2..record + 4) else {
            return false;
        };
        if u16::from_be_bytes([flags[0], flags[1]]) & 1 != 0 {
            return true;
        }
    }
    false
}

/// 提取 GSUB / GPOS 表 featureList 中的全部 4 字节标签。
fn collect_otl_feature_tags(table: &[u8]) -> Vec<[u8; 4]> {
    let read_u16 = |at: usize| -> Option<usize> {
        let bytes = table.get(at..at + 2)?;
        Some(u16::from_be_bytes([bytes[0], bytes[1]]) as usize)
    };
    let Some(feature_list) = read_u16(6) else {
        return Vec::new();
    };
    let count = read_u16(feature_list).unwrap_or(0).min(1024);
    let mut tags = Vec::with_capacity(count);
    for i in 0..count {
        let record = feature_list + 2 + i * 6;
        let Some(tag) = table.get(record..record + 4) else {
            break;
        };
        tags.push([tag[0], tag[1], tag[2], tag[3]]);
    }
    tags
}

/// 识别字形的实际轮廓类型。
fn detect_outline(face: &Face) -> String {
    let raw = face.raw_face();
    if raw.table(ttf_parser::Tag::from_bytes(b"CFF ")).is_some()
        || raw.table(ttf_parser::Tag::from_bytes(b"CFF2")).is_some()
    {
        "PostScript".to_string()
    } else if raw.table(ttf_parser::Tag::from_bytes(b"glyf")).is_some() {
        "TrueType".to_string()
    } else if raw.table(ttf_parser::Tag::from_bytes(b"SVG ")).is_some() {
        "SVG".to_string()
    } else if raw.table(ttf_parser::Tag::from_bytes(b"CBDT")).is_some()
        || raw.table(ttf_parser::Tag::from_bytes(b"sbix")).is_some()
        || raw.table(ttf_parser::Tag::from_bytes(b"EBDT")).is_some()
    {
        "Bitmap".to_string()
    } else {
        String::new()
    }
}

/// 检查字体是否包含数字签名（`DSIG` 表或 TTC v2.0 集合级数字签名）。
fn has_digital_signature(face: &Face, sfnt: &[u8]) -> bool {
    if face
        .raw_face()
        .table(ttf_parser::Tag::from_bytes(b"DSIG"))
        .is_some()
    {
        return true;
    }
    if sfnt.len() >= 12 && &sfnt[..4] == b"ttcf" {
        let major = u16::from_be_bytes([sfnt[4], sfnt[5]]);
        let num_fonts = u32::from_be_bytes([sfnt[8], sfnt[9], sfnt[10], sfnt[11]]) as usize;
        if major >= 2 {
            if let Some(dsig_pos) = num_fonts.checked_mul(4).and_then(|n| 12usize.checked_add(n)) {
                if let Some(header) = sfnt.get(dsig_pos..dsig_pos + 12) {
                    let tag = &header[0..4];
                    let len = u32::from_be_bytes([header[4], header[5], header[6], header[7]]);
                    let off = u32::from_be_bytes([header[8], header[9], header[10], header[11]]);
                    if tag == b"DSIG" && len > 0 && off > 0 {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn is_stylistic_set_tag(tag: &[u8; 4]) -> bool {
    (tag[0] == b's' && tag[1] == b's' && tag[2].is_ascii_digit() && tag[3].is_ascii_digit())
        || (tag[0] == b'c' && tag[1] == b'v' && tag[2].is_ascii_digit() && tag[3].is_ascii_digit())
}

/// 检测 OpenType 排版及高级特性键列表，按稳定顺序返回。
fn detect_layout_features(face: &Face) -> Vec<String> {
    let raw = face.raw_face();
    let has_table = |tag: &[u8; 4]| raw.table(ttf_parser::Tag::from_bytes(tag)).is_some();

    let gsub_tags = raw
        .table(ttf_parser::Tag::from_bytes(b"GSUB"))
        .map(collect_otl_feature_tags)
        .unwrap_or_default();
    let gpos_tags = raw
        .table(ttf_parser::Tag::from_bytes(b"GPOS"))
        .map(collect_otl_feature_tags)
        .unwrap_or_default();

    let has_gsub = |wanted: &[&[u8; 4]]| gsub_tags.iter().any(|tag| wanted.contains(&tag));
    let has_gpos = |wanted: &[&[u8; 4]]| gpos_tags.iter().any(|tag| wanted.contains(&tag));

    let mut out = Vec::new();
    let has_otl = has_table(b"GSUB")
        || has_table(b"GPOS")
        || has_table(b"GDEF")
        || has_table(b"BASE")
        || has_table(b"JSTF");
    if has_otl {
        out.push("openTypeLayout".to_string());
    }
    if has_table(b"kern") || has_gpos(&[b"kern", b"vkrn"]) {
        out.push("kerning".to_string());
    }
    if has_gsub(&[b"liga", b"clig", b"dlig", b"hlig", b"rlig"]) {
        out.push("ligatures".to_string());
    }
    if has_gpos(&[b"mark", b"mkmk", b"curs"]) {
        out.push("markPositioning".to_string());
    }
    if (has_table(b"vhea") && has_table(b"vmtx"))
        || has_gsub(&[b"vert", b"vrt2", b"vkna"])
        || has_gpos(&[b"vpal", b"vhal", b"valt", b"vkrn"])
    {
        out.push("vertical".to_string());
    }
    if has_gsub(&[b"smcp", b"c2sc"]) {
        out.push("smallCaps".to_string());
    }
    if has_gsub(&[b"salt", b"aalt", b"swsh", b"cswh", b"calt", b"titl"])
        || gsub_tags.iter().any(is_stylistic_set_tag)
    {
        out.push("stylisticAlternates".to_string());
    }
    if has_gsub(&[b"lnum", b"onum", b"pnum", b"tnum", b"zero"]) {
        out.push("figureStyles".to_string());
    }
    if has_gsub(&[b"frac", b"afrc", b"sups", b"subs", b"ordn", b"sinf"]) {
        out.push("fractions".to_string());
    }
    if has_gsub(&[b"locl"]) {
        out.push("localizedForms".to_string());
    }
    if has_table(b"MATH") {
        out.push("math".to_string());
    }
    if has_table(b"COLR")
        || has_table(b"CPAL")
        || has_table(b"SVG ")
        || has_table(b"CBDT")
        || has_table(b"sbix")
    {
        out.push("color".to_string());
    }
    out
}

/// GSUB 的 featureList 里是否包含指定标签。
fn has_gsub_feature(face: &Face, wanted: &[&[u8; 4]]) -> bool {
    let Some(gsub) = face.raw_face().table(ttf_parser::Tag::from_bytes(b"GSUB")) else {
        return false;
    };
    collect_otl_feature_tags(gsub)
        .iter()
        .any(|tag| wanted.contains(&tag))
}

/// 从 SFNT 字节切片解析指定 face 的完整元信息。
fn parse_face_meta(face: &Face, sfnt: &[u8], index: u32, ui_lang: u16, format: &str) -> FontMeta {
    let (family, style, full) = face_meta(face, ui_lang);
    let detected: Vec<String> = crate::langs::detect(face)
        .into_iter()
        .map(|name| name.to_string())
        .collect();
    let language = detected
        .first()
        .cloned()
        .unwrap_or_else(|| face_language(face).to_string());
    let weight = weight_range(face);
    FontMeta {
        language,
        languages: detected,
        variable: face.is_variable(),
        weight_min: weight.0,
        weight_max: weight.1,
        monospace: face.is_monospaced(),
        ligatures: has_gsub_feature(face, &[b"liga", b"clig"]),
        hinting: has_hinting(face),
        layout_features: detect_layout_features(face),
        axes: axes_of(face),
        version: pick_name(face, name_id::VERSION, ui_lang).unwrap_or_default(),
        copyright: pick_name(face, name_id::COPYRIGHT_NOTICE, ui_lang).unwrap_or_default(),
        format: format.to_string(),
        outline: detect_outline(face),
        signed: has_digital_signature(face, sfnt),
        family,
        style,
        full_name: full,
        families: Vec::new(),
        face_index: index,
    }
}

/// 查看器专用解析：支持桌面字体与 WOFF / WOFF2，返回指定 face 元信息与集合内全部有效 `(face_index, 名称)`。
pub fn read_viewer_meta(
    path: &Path,
    requested_face: u32,
) -> Result<(FontMeta, Vec<(u32, String)>), String> {
    let mut header = [0u8; 12];
    {
        use std::io::Read;
        let mut file = File::open(path).map_err(|err| format!("Failed to open font file: {err}"))?;
        let n = file
            .read(&mut header)
            .map_err(|err| format!("Failed to read font file: {err}"))?;
        if n < 12 {
            return Err("Font file is too small or corrupted.".to_string());
        }
    }

    let format = format_of(path, &header);
    if format == "BMFont" {
        return crate::bmfont::read_meta(path);
    }
    if format == "Raster" {
        if let Ok(parsed) = crate::raster::read_meta(path, requested_face) {
            return Ok(parsed);
        }
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        return Ok((
            FontMeta {
                family: stem.clone(),
                full_name: stem,
                format,
                outline: "Raster".to_string(),
                language: "未知".to_string(),
                ..FontMeta::default()
            },
            Vec::new(),
        ));
    }

    // 与 preview::font_map 共用解码/映射缓存，避免大型 WOFF2 或 65535 字形字体在打开与预览阶段重复解码。
    let path_str = path.to_string_lossy();
    let cached = crate::preview::font_map(&path_str)?;
    let sfnt = cached.as_slice();

    let count = ttf_parser::fonts_in_collection(sfnt).unwrap_or(1).clamp(1, 64);
    let ui_lang = system_ui_language();
    let mut face_entries: Vec<(u32, String)> = Vec::with_capacity(count as usize);
    let mut families_all: Vec<String> = Vec::new();
    let mut valid_indices: Vec<u32> = Vec::new();

    for index in 0..count {
        let Ok(face) = Face::parse(sfnt, index) else {
            continue;
        };
        let (family, style, full) = face_meta(&face, ui_lang);
        let label = if !family.is_empty() && !style.is_empty() {
            format!("{family} {style}")
        } else if !full.is_empty() {
            full
        } else if !family.is_empty() {
            family.clone()
        } else {
            format!("Face {}", index + 1)
        };
        if !family.is_empty() && !families_all.contains(&family) {
            families_all.push(family);
        }
        face_entries.push((index, label));
        valid_indices.push(index);
    }

    if valid_indices.is_empty() {
        return Err("Unsupported or corrupted font file.".to_string());
    }

    let chosen = if valid_indices.contains(&requested_face) {
        requested_face
    } else {
        valid_indices[0]
    };
    let face = Face::parse(sfnt, chosen)
        .map_err(|err| format!("Failed to parse font face: {err}"))?;
    let mut meta = parse_face_meta(&face, sfnt, chosen, ui_lang, &format);
    if meta.family.is_empty() {
        meta.family = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
    }
    if meta.full_name.is_empty() {
        meta.full_name = if meta.style.is_empty() {
            meta.family.clone()
        } else {
            format!("{} {}", meta.family, meta.style)
        };
    }
    meta.families = families_all;
    Ok((meta, face_entries))
}

/// 轻量读取字体文件首 face 的展示名称，不保留解码缓存，供查看器目录悬停提示使用。
pub fn peek_display_name(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    let data = unsafe { Mmap::map(&file).ok()? };
    if data.len() < 12 {
        return None;
    }
    let format = format_of(path, &data);
    if format == "BMFont" {
        return crate::bmfont::peek_display_name(path).or_else(|| {
            path.file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .filter(|s| !s.is_empty())
        });
    }
    if format == "Raster" {
        return crate::raster::peek_display_name(path).or_else(|| {
            path.file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .filter(|s| !s.is_empty())
        });
    }
    let decoded;
    let sfnt: &[u8] = if crate::webfont::detect(&data).is_some() {
        let (_, bytes) = crate::webfont::decode_if_webfont(&data).ok()??;
        decoded = bytes;
        &decoded
    } else {
        &data
    };
    let ui_lang = system_ui_language();
    let count = ttf_parser::fonts_in_collection(sfnt).unwrap_or(1).clamp(1, 64);
    for index in 0..count {
        let Ok(face) = Face::parse(sfnt, index) else {
            continue;
        };
        let (family, style, full) = face_meta(&face, ui_lang);
        if !family.is_empty() {
            return Some(if face.is_variable() || style.is_empty() {
                family
            } else {
                format!("{family} {style}")
            });
        }
        if !full.is_empty() {
            return Some(full);
        }
    }
    None
}

/// 解析字体文件；`hint` 用于选择 TTC 中最接近注册表名称的 face。
pub fn read_meta(path: &Path, hint: &str) -> Option<FontMeta> {
    let file = File::open(path).ok()?;
    let data = unsafe { Mmap::map(&file).ok()? };
    if data.len() < 12 {
        return None;
    }
    let format = format_of(path, &data);
    if format == "BMFont" {
        return crate::bmfont::read_meta(path).ok().map(|(meta, _)| meta);
    }
    if format == "Raster" {
        return crate::raster::read_meta(path, 0).ok().map(|(meta, _)| meta);
    }
    let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1).max(1);
    let ui_lang = system_ui_language();

    let hint_key = crate::system_fonts::normalize(hint);
    let mut families_all: Vec<String> = Vec::new();
    let mut best: Option<(i32, FontMeta)> = None;

    for index in 0..count.min(64) {
        let Ok(face) = Face::parse(&data, index) else {
            continue;
        };
        let (family, style, full) = face_meta(&face, ui_lang);
        if family.is_empty() && full.is_empty() {
            continue;
        }
        if !family.is_empty() && !families_all.contains(&family) {
            families_all.push(family.clone());
        }
        // 同时收集同一文件内其它 face 的家族名，便于匹配。
        for id in [name_id::FAMILY, name_id::TYPOGRAPHIC_FAMILY] {
            if let Some(other) = pick_name(&face, id, ui_lang) {
                if !other.is_empty() && !families_all.contains(&other) {
                    families_all.push(other);
                }
            }
        }

        let mut score = 0i32;
        // 除当前界面语言外，同时比对英文及其他语言 name 记录，避免中文系统下英文注册表值名漏匹配 TTC face
        let mut match_names: Vec<String> = vec![family.clone(), full.clone()];
        for name in face.names() {
            if !matches!(
                name.name_id,
                name_id::FAMILY | name_id::TYPOGRAPHIC_FAMILY | name_id::FULL_NAME
            ) {
                continue;
            }
            if let Some(value) = name.to_string() {
                let value = value.trim();
                if !value.is_empty() && !match_names.iter().any(|existing| existing == value) {
                    match_names.push(value.to_string());
                }
            }
        }
        let mut exact_hit = false;
        let mut partial_hit = false;
        for candidate in &match_names {
            let key = crate::system_fonts::normalize(candidate);
            if key.is_empty() {
                continue;
            }
            if key == hint_key {
                exact_hit = true;
            } else if hint_key.contains(&key) || key.contains(&hint_key) {
                partial_hit = true;
            }
        }
        if exact_hit {
            score += 100;
        } else if partial_hit {
            score += 40;
        }
        if index == 0 {
            score += 1;
        }

        // 先按字形覆盖判定语言，判不出来时退回 name 表的书写系统启发
        let detected: Vec<String> = crate::langs::detect(&face)
            .into_iter()
            .map(|name| name.to_string())
            .collect();
        let language = detected
            .first()
            .cloned()
            .unwrap_or_else(|| face_language(&face).to_string());

        let weight = weight_range(&face);
        let meta = FontMeta {
            language,
            languages: detected,
            variable: face.is_variable(),
            weight_min: weight.0,
            weight_max: weight.1,
            monospace: face.is_monospaced(),
            ligatures: has_gsub_feature(&face, &[b"liga", b"clig"]),
            hinting: has_hinting(&face),
            layout_features: detect_layout_features(&face),
            axes: axes_of(&face),
            version: pick_name(&face, name_id::VERSION, ui_lang).unwrap_or_default(),
            copyright: pick_name(&face, name_id::COPYRIGHT_NOTICE, ui_lang).unwrap_or_default(),
            format: format.clone(),
            outline: detect_outline(&face),
            signed: has_digital_signature(&face, &data),
            family,
            style,
            full_name: full,
            families: Vec::new(),
            face_index: index,
        };

        match &best {
            Some((best_score, _)) if *best_score >= score => {}
            _ => best = Some((score, meta)),
        }
    }

    let (_, mut meta) = best?;
    meta.families = families_all;
    Some(meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_system_font() {
        let dir = crate::registry::system_font_dir();
        let candidate = dir.join("segoeui.ttf");
        if !candidate.exists() {
            return;
        }
        let meta = read_meta(&candidate, "Segoe UI").expect("应能解析 Segoe UI");
        assert!(!meta.family.is_empty());
        assert_eq!(meta.format, "TrueType");
    }

    #[test]
    fn parses_a_collection() {
        let dir = crate::registry::system_font_dir();
        for name in ["msyh.ttc", "simsun.ttc", "gulim.ttc"] {
            let path = dir.join(name);
            if path.exists() {
                let meta = read_meta(&path, "Microsoft YaHei").expect("应能解析 TTC");
                assert!(!meta.families.is_empty());
                assert_eq!(meta.format, "TrueType Collection");
                return;
            }
        }
    }
}
