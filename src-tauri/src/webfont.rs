// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! WOFF 1.0 与 WOFF 2.0 网页字体解码：还原为标准 SFNT（TTF / OTF / TTC）字节流，
//! 供 `ttf-parser` 与 `ab_glyph` 统一解析与栅格化。

use std::io::Read;

use flate2::read::ZlibDecoder;

/// 解码后最大允许输出字节数（128 MB），防止畸形压缩流耗尽内存。
const MAX_DECOMPRESSED_BYTES: usize = 128 * 1024 * 1024;
/// 单个表最大表项数量上限。
const MAX_TABLES: usize = 1024;

/// 网页字体容器类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebFontKind {
    Woff,
    Woff2,
}

/// 根据文件头魔数检测是否为 WOFF / WOFF2 容器。
pub fn detect(data: &[u8]) -> Option<WebFontKind> {
    if data.len() < 4 {
        return None;
    }
    match &data[0..4] {
        b"wOFF" => Some(WebFontKind::Woff),
        b"wOF2" => Some(WebFontKind::Woff2),
        _ => None,
    }
}

/// 若输入为 WOFF / WOFF2，则解码为标准 SFNT 字节；非网页字体返回 `Ok(None)`。
pub fn decode_if_webfont(data: &[u8]) -> Result<Option<(WebFontKind, Vec<u8>)>, String> {
    match detect(data) {
        Some(WebFontKind::Woff) => decode_woff1(data).map(|bytes| Some((WebFontKind::Woff, bytes))),
        Some(WebFontKind::Woff2) => {
            decode_woff2(data).map(|bytes| Some((WebFontKind::Woff2, bytes)))
        }
        None => Ok(None),
    }
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16, String> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or_else(|| "Unexpected end of font data".to_string())?;
    Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| "Unexpected end of font data".to_string())?;
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn sfnt_checksum(data: &[u8]) -> u32 {
    let mut sum = 0u32;
    let mut chunks = data.chunks_exact(4);
    for chunk in &mut chunks {
        sum = sum.wrapping_add(u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    let rem = chunks.remainder();
    if !rem.is_empty() {
        let mut tail = [0u8; 4];
        tail[..rem.len()].copy_from_slice(rem);
        sum = sum.wrapping_add(u32::from_be_bytes(tail));
    }
    sum
}

fn sfnt_search_params(num_tables: u16) -> (u16, u16, u16) {
    let mut max_pow2 = 1u16;
    let mut entry_selector = 0u16;
    while max_pow2.saturating_mul(2) <= num_tables {
        max_pow2 *= 2;
        entry_selector += 1;
    }
    let search_range = max_pow2.saturating_mul(16);
    let range_shift = num_tables.saturating_mul(16).saturating_sub(search_range);
    (search_range, entry_selector, range_shift)
}

fn assemble_sfnt(flavor: u32, mut tables: Vec<([u8; 4], Vec<u8>)>) -> Result<Vec<u8>, String> {
    if tables.is_empty() || tables.len() > MAX_TABLES {
        return Err("Invalid SFNT table count".to_string());
    }
    tables.sort_by_key(|(tag, _)| *tag);

    let num_tables = tables.len() as u16;
    let header_len = 12usize + tables.len() * 16;
    let mut total_size = header_len;
    for (_, content) in &tables {
        let padded = (content.len() + 3) & !3;
        total_size = total_size
            .checked_add(padded)
            .ok_or_else(|| "SFNT size overflow".to_string())?;
        if total_size > MAX_DECOMPRESSED_BYTES {
            return Err("Decoded font exceeds size limit".to_string());
        }
    }

    let mut out = Vec::with_capacity(total_size);
    let (search_range, entry_selector, range_shift) = sfnt_search_params(num_tables);
    out.extend_from_slice(&flavor.to_be_bytes());
    out.extend_from_slice(&num_tables.to_be_bytes());
    out.extend_from_slice(&search_range.to_be_bytes());
    out.extend_from_slice(&entry_selector.to_be_bytes());
    out.extend_from_slice(&range_shift.to_be_bytes());

    // 先将 head 表的 checkSumAdjustment 清零，再统一计算整表与全局校验和。
    let mut head_offset = None;
    let mut cursor = header_len;
    for (tag, content) in &mut tables {
        if tag == b"head" && content.len() >= 12 {
            content[8..12].copy_from_slice(&[0, 0, 0, 0]);
            head_offset = Some(cursor);
        }
        let checksum = sfnt_checksum(content);
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum.to_be_bytes());
        out.extend_from_slice(&(cursor as u32).to_be_bytes());
        out.extend_from_slice(&(content.len() as u32).to_be_bytes());
        cursor += (content.len() + 3) & !3;
    }

    for (_, content) in &tables {
        out.extend_from_slice(content);
        let pad = (4 - (content.len() & 3)) & 3;
        out.extend(std::iter::repeat(0u8).take(pad));
    }

    if let Some(off) = head_offset {
        let whole_checksum = sfnt_checksum(&out);
        let adjustment = 0xB1B0_AFBAu32.wrapping_sub(whole_checksum);
        if off + 12 <= out.len() {
            out[off + 8..off + 12].copy_from_slice(&adjustment.to_be_bytes());
        }
    }

    Ok(out)
}

/// 解码 WOFF 1.0（zlib 压缩分表）为标准 SFNT。
pub fn decode_woff1(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 44 || &data[0..4] != b"wOFF" {
        return Err("Invalid WOFF 1.0 header".to_string());
    }
    let flavor = read_u32(data, 4)?;
    let num_tables = read_u16(data, 12)? as usize;
    if num_tables == 0 || num_tables > MAX_TABLES {
        return Err("Invalid WOFF table count".to_string());
    }
    let dir_end = 44usize
        .checked_add(num_tables * 20)
        .ok_or_else(|| "WOFF directory overflow".to_string())?;
    if dir_end > data.len() {
        return Err("Truncated WOFF table directory".to_string());
    }

    let mut tables = Vec::with_capacity(num_tables);
    let mut total_unpacked = 0usize;

    for i in 0..num_tables {
        let base = 44 + i * 20;
        let tag = [data[base], data[base + 1], data[base + 2], data[base + 3]];
        let offset = read_u32(data, base + 4)? as usize;
        let comp_len = read_u32(data, base + 8)? as usize;
        let orig_len = read_u32(data, base + 12)? as usize;

        total_unpacked = total_unpacked
            .checked_add(orig_len)
            .ok_or_else(|| "WOFF size overflow".to_string())?;
        if total_unpacked > MAX_DECOMPRESSED_BYTES {
            return Err("Decoded WOFF exceeds size limit".to_string());
        }

        let end = offset
            .checked_add(comp_len)
            .ok_or_else(|| "WOFF table offset overflow".to_string())?;
        let slice = data
            .get(offset..end)
            .ok_or_else(|| "Truncated WOFF table data".to_string())?;

        let raw = if comp_len < orig_len {
            let decoder = ZlibDecoder::new(slice);
            let mut buf = Vec::with_capacity(orig_len.min(4 * 1024 * 1024));
            decoder
                .take(orig_len as u64 + 1)
                .read_to_end(&mut buf)
                .map_err(|err| format!("Failed to decompress WOFF table: {err}"))?;
            if buf.len() != orig_len {
                return Err("WOFF decompressed table length mismatch".to_string());
            }
            buf
        } else if comp_len == orig_len {
            slice.to_vec()
        } else {
            return Err("Invalid WOFF compressed table length".to_string());
        };

        tables.push((tag, raw));
    }

    assemble_sfnt(flavor, tables)
}

// ── WOFF 2.0 解码 ────────────────────────────────────────────────

const WOFF2_KNOWN_TAGS: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC",
    b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar",
    b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty",
    b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn read_u8(&mut self) -> Result<u8, String> {
        let b = *self
            .data
            .get(self.pos)
            .ok_or_else(|| "Unexpected end of WOFF2 stream".to_string())?;
        self.pos += 1;
        Ok(b)
    }

    fn read_u16(&mut self) -> Result<u16, String> {
        let slice = self.read_bytes(2)?;
        Ok(u16::from_be_bytes([slice[0], slice[1]]))
    }

    fn read_i16(&mut self) -> Result<i16, String> {
        let slice = self.read_bytes(2)?;
        Ok(i16::from_be_bytes([slice[0], slice[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, String> {
        let slice = self.read_bytes(4)?;
        Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or_else(|| "WOFF2 stream offset overflow".to_string())?;
        let slice = self
            .data
            .get(self.pos..end)
            .ok_or_else(|| "Unexpected end of WOFF2 stream".to_string())?;
        self.pos = end;
        Ok(slice)
    }

    fn read_uint_base128(&mut self) -> Result<u32, String> {
        let mut accum = 0u32;
        for i in 0..5 {
            let b = self.read_u8()?;
            if i == 0 && b == 0x80 {
                return Err("Invalid UIntBase128 leading zero".to_string());
            }
            if (accum & 0xFE00_0000) != 0 {
                return Err("UIntBase128 overflow".to_string());
            }
            accum = (accum << 7) | u32::from(b & 0x7F);
            if (b & 0x80) == 0 {
                return Ok(accum);
            }
        }
        Err("UIntBase128 exceeds 5 bytes".to_string())
    }

    fn read_255_uint16(&mut self) -> Result<u16, String> {
        let code = self.read_u8()?;
        match code {
            253 => self.read_u16(),
            255 => Ok(253 + u16::from(self.read_u8()?)),
            254 => Ok(506 + u16::from(self.read_u8()?)),
            _ => Ok(u16::from(code)),
        }
    }
}

struct Woff2TableEntry {
    tag: [u8; 4],
    transform_version: u8,
    transformed: bool,
    orig_length: usize,
    transform_length: usize,
}

struct Woff2CollectionFont {
    flavor: u32,
    table_indices: Vec<usize>,
}

/// 解码 WOFF 2.0（Brotli 压缩流 + glyf/loca/hmtx 还原）为标准 SFNT 或 TTC。
pub fn decode_woff2(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.len() < 48 || &data[0..4] != b"wOF2" {
        return Err("Invalid WOFF 2.0 header".to_string());
    }
    let flavor = read_u32(data, 4)?;
    let num_tables = read_u16(data, 12)? as usize;
    let total_compressed_size = read_u32(data, 20)? as usize;

    if num_tables == 0 || num_tables > MAX_TABLES {
        return Err("Invalid WOFF2 table count".to_string());
    }

    let mut reader = Reader::new(&data[48..]);
    let mut dir = Vec::with_capacity(num_tables);
    for _ in 0..num_tables {
        let flags = reader.read_u8()?;
        let tag_idx = (flags & 0x3F) as usize;
        let transform_version = (flags >> 6) & 0x03;
        let tag = if tag_idx == 63 {
            let raw = reader.read_bytes(4)?;
            [raw[0], raw[1], raw[2], raw[3]]
        } else if tag_idx < WOFF2_KNOWN_TAGS.len() {
            *WOFF2_KNOWN_TAGS[tag_idx]
        } else {
            return Err("Invalid WOFF2 known table tag index".to_string());
        };

        let is_glyf_or_loca = &tag == b"glyf" || &tag == b"loca";
        let transformed = if is_glyf_or_loca {
            match transform_version {
                0 => true,
                3 => false,
                _ => return Err("Unsupported WOFF2 glyf/loca transform version".to_string()),
            }
        } else {
            transform_version != 0
        };

        let orig_length = reader.read_uint_base128()? as usize;
        let transform_length = if transformed {
            reader.read_uint_base128()? as usize
        } else {
            orig_length
        };

        dir.push(Woff2TableEntry {
            tag,
            transform_version,
            transformed,
            orig_length,
            transform_length,
        });
    }

    let mut collection: Option<(u32, Vec<Woff2CollectionFont>)> = None;
    if &flavor.to_be_bytes() == b"ttcf" {
        let ttc_version = reader.read_u32()?;
        let num_fonts = reader.read_255_uint16()? as usize;
        if num_fonts == 0 || num_fonts > MAX_TABLES {
            return Err("Invalid WOFF2 collection font count".to_string());
        }
        let mut fonts = Vec::with_capacity(num_fonts);
        for _ in 0..num_fonts {
            let font_tables = reader.read_255_uint16()? as usize;
            if font_tables == 0 || font_tables > MAX_TABLES {
                return Err("Invalid WOFF2 collection table count".to_string());
            }
            let font_flavor = reader.read_u32()?;
            let mut indices = Vec::with_capacity(font_tables);
            for _ in 0..font_tables {
                let idx = reader.read_255_uint16()? as usize;
                if idx >= num_tables {
                    return Err("WOFF2 collection table index out of range".to_string());
                }
                indices.push(idx);
            }
            fonts.push(Woff2CollectionFont {
                flavor: font_flavor,
                table_indices: indices,
            });
        }
        collection = Some((ttc_version, fonts));
    }

    let comp_slice = reader.read_bytes(total_compressed_size)?;
    let brotli = brotli_decompressor::Decompressor::new(comp_slice, 4096);
    let mut stream = Vec::new();
    brotli
        .take(MAX_DECOMPRESSED_BYTES as u64 + 1)
        .read_to_end(&mut stream)
        .map_err(|err| format!("Failed to decompress WOFF2 Brotli stream: {err}"))?;
    if stream.len() > MAX_DECOMPRESSED_BYTES {
        return Err("Decoded WOFF2 stream exceeds size limit".to_string());
    }

    // 切分每张表在解压流中的原始切片。
    let mut slices: Vec<&[u8]> = Vec::with_capacity(num_tables);
    let mut offset = 0usize;
    for entry in &dir {
        let len = if entry.transformed {
            entry.transform_length
        } else {
            entry.orig_length
        };
        let end = offset
            .checked_add(len)
            .ok_or_else(|| "WOFF2 stream slice overflow".to_string())?;
        let slice = stream
            .get(offset..end)
            .ok_or_else(|| "Truncated WOFF2 decompressed stream".to_string())?;
        slices.push(slice);
        offset = end;
    }

    let mut decoded_tables: Vec<Option<Vec<u8>>> = vec![None; num_tables];
    let mut loca_by_glyf: Vec<Option<Vec<u8>>> = vec![None; num_tables];
    let mut x_mins_by_glyf: Vec<Option<Vec<i16>>> = vec![None; num_tables];
    let mut index_format_by_glyf: Vec<Option<u16>> = vec![None; num_tables];

    // 第一轮：复制未变换的表，并还原所有变换后的 glyf / loca 对（累计体积受 MAX_DECOMPRESSED_BYTES 上限约束）。
    let mut total_reconstructed: usize = 0;
    for i in 0..num_tables {
        if !dir[i].transformed {
            total_reconstructed = total_reconstructed
                .checked_add(slices[i].len())
                .ok_or_else(|| "Decoded WOFF2 tables exceed size limit".to_string())?;
            if total_reconstructed > MAX_DECOMPRESSED_BYTES {
                return Err("Decoded WOFF2 tables exceed size limit".to_string());
            }
            decoded_tables[i] = Some(slices[i].to_vec());
        }
    }

    let font_groups: Vec<Vec<usize>> = if let Some((_, ref fonts)) = collection {
        fonts.iter().map(|f| f.table_indices.clone()).collect()
    } else {
        vec![(0..num_tables).collect()]
    };

    for group in &font_groups {
        let glyf_idx = group.iter().copied().find(|&i| &dir[i].tag == b"glyf");
        let loca_idx = group.iter().copied().find(|&i| &dir[i].tag == b"loca");

        if let (Some(gi), Some(li)) = (glyf_idx, loca_idx) {
            if dir[gi].transformed {
                if decoded_tables[gi].is_none() {
                    let (glyf_bytes, loca_bytes, x_mins, actual_index_format) =
                        reconstruct_glyf_loca(slices[gi])?;
                    total_reconstructed = total_reconstructed
                        .checked_add(glyf_bytes.len())
                        .and_then(|v| v.checked_add(loca_bytes.len()))
                        .ok_or_else(|| "Decoded WOFF2 tables exceed size limit".to_string())?;
                    if total_reconstructed > MAX_DECOMPRESSED_BYTES {
                        return Err("Decoded WOFF2 tables exceed size limit".to_string());
                    }
                    decoded_tables[gi] = Some(glyf_bytes);
                    loca_by_glyf[gi] = Some(loca_bytes.clone());
                    decoded_tables[li] = Some(loca_bytes);
                    x_mins_by_glyf[gi] = Some(x_mins);
                    index_format_by_glyf[gi] = Some(actual_index_format);
                } else if decoded_tables[li].is_none() {
                    if let Some(loca_bytes) = loca_by_glyf[gi].as_ref() {
                        decoded_tables[li] = Some(loca_bytes.clone());
                    }
                }
                // 为所有共享该 glyf/loca 的 face 同步各自的 head.indexToLocFormat
                if let Some(actual_index_format) = index_format_by_glyf[gi] {
                    if let Some(head_idx) = group.iter().copied().find(|&i| &dir[i].tag == b"head")
                    {
                        if let Some(Some(head_bytes)) = decoded_tables.get_mut(head_idx) {
                            if head_bytes.len() >= 52 {
                                head_bytes[50..52]
                                    .copy_from_slice(&actual_index_format.to_be_bytes());
                            }
                        }
                    }
                }
            }
        }

        let hmtx_idx = group.iter().copied().find(|&i| &dir[i].tag == b"hmtx");
        if let Some(hi) = hmtx_idx {
            if dir[hi].transformed && decoded_tables[hi].is_none() {
                if dir[hi].transform_version != 1 {
                    return Err("Unsupported WOFF2 hmtx transform version".to_string());
                }
                let hhea_bytes = group
                    .iter()
                    .copied()
                    .find(|&i| &dir[i].tag == b"hhea")
                    .and_then(|i| decoded_tables[i].as_deref())
                    .ok_or_else(|| "Missing hhea table for transformed hmtx".to_string())?;
                let maxp_bytes = group
                    .iter()
                    .copied()
                    .find(|&i| &dir[i].tag == b"maxp")
                    .and_then(|i| decoded_tables[i].as_deref())
                    .ok_or_else(|| "Missing maxp table for transformed hmtx".to_string())?;
                let x_mins = glyf_idx
                    .and_then(|gi| x_mins_by_glyf[gi].as_deref())
                    .ok_or_else(|| "Missing glyph xMin values for transformed hmtx".to_string())?;
                let hmtx_bytes =
                    reconstruct_hmtx(slices[hi], hhea_bytes, maxp_bytes, x_mins)?;
                decoded_tables[hi] = Some(hmtx_bytes);
            }
        }
    }

    for (i, table) in decoded_tables.iter().enumerate() {
        if table.is_none() {
            return Err(format!(
                "Unsupported WOFF2 transform for table {}",
                String::from_utf8_lossy(&dir[i].tag)
            ));
        }
    }

    // 尽早释放解压后的整段原始流，降低大体积 WOFF2 重建 SFNT 时的峰值内存。
    drop(slices);
    drop(stream);

    if let Some((ttc_version, fonts)) = collection {
        return assemble_ttc(ttc_version, &fonts, &dir, &decoded_tables);
    }

    let tables: Vec<([u8; 4], Vec<u8>)> = dir
        .into_iter()
        .zip(decoded_tables)
        .map(|(entry, bytes)| (entry.tag, bytes.unwrap_or_default()))
        .collect();
    assemble_sfnt(flavor, tables)
}

fn assemble_ttc(
    ttc_version: u32,
    fonts: &[Woff2CollectionFont],
    dir: &[Woff2TableEntry],
    decoded_tables: &[Option<Vec<u8>>],
) -> Result<Vec<u8>, String> {
    let version = if ttc_version == 0x0002_0000 {
        0x0002_0000u32
    } else {
        0x0001_0000u32
    };
    let ttc_header_len = if version == 0x0002_0000 {
        12 + fonts.len() * 4 + 12
    } else {
        12 + fonts.len() * 4
    };

    let mut font_offsets = Vec::with_capacity(fonts.len());
    let mut cursor = ttc_header_len;
    for font in fonts {
        font_offsets.push(cursor as u32);
        cursor += 12 + font.table_indices.len() * 16;
    }

    let mut table_offsets = Vec::with_capacity(dir.len());
    let mut table_checksums = Vec::with_capacity(dir.len());
    for bytes_opt in decoded_tables {
        let bytes = bytes_opt.as_deref().unwrap_or(&[]);
        table_offsets.push(cursor as u32);
        table_checksums.push(sfnt_checksum(bytes));
        cursor += (bytes.len() + 3) & !3;
    }
    if cursor > MAX_DECOMPRESSED_BYTES {
        return Err("Decoded WOFF2 collection exceeds size limit".to_string());
    }

    let mut out = Vec::with_capacity(cursor);
    out.extend_from_slice(b"ttcf");
    out.extend_from_slice(&version.to_be_bytes());
    out.extend_from_slice(&(fonts.len() as u32).to_be_bytes());
    for off in &font_offsets {
        out.extend_from_slice(&off.to_be_bytes());
    }
    if version == 0x0002_0000 {
        out.extend_from_slice(&[0u8; 12]);
    }

    for font in fonts {
        let mut sorted = font.table_indices.clone();
        sorted.sort_by_key(|&idx| dir[idx].tag);
        let num_tables = sorted.len() as u16;
        let (search_range, entry_selector, range_shift) = sfnt_search_params(num_tables);
        out.extend_from_slice(&font.flavor.to_be_bytes());
        out.extend_from_slice(&num_tables.to_be_bytes());
        out.extend_from_slice(&search_range.to_be_bytes());
        out.extend_from_slice(&entry_selector.to_be_bytes());
        out.extend_from_slice(&range_shift.to_be_bytes());
        for idx in sorted {
            let len = decoded_tables[idx].as_ref().map(|b| b.len()).unwrap_or(0) as u32;
            out.extend_from_slice(&dir[idx].tag);
            out.extend_from_slice(&table_checksums[idx].to_be_bytes());
            out.extend_from_slice(&table_offsets[idx].to_be_bytes());
            out.extend_from_slice(&len.to_be_bytes());
        }
    }

    for bytes_opt in decoded_tables {
        let bytes = bytes_opt.as_deref().unwrap_or(&[]);
        out.extend_from_slice(bytes);
        let pad = (4 - (bytes.len() & 3)) & 3;
        out.extend(std::iter::repeat(0u8).take(pad));
    }

    Ok(out)
}

type ReconstructedGlyfLoca = (Vec<u8>, Vec<u8>, Vec<i16>, u16);

/// 还原 WOFF 2.0 变换后的 `glyf` 与 `loca` 表，返回 `(glyf, loca, x_mins, actual_index_format)`。
fn reconstruct_glyf_loca(data: &[u8]) -> Result<ReconstructedGlyfLoca, String> {
    let mut header = Reader::new(data);
    let _reserved = header.read_u16()?;
    let option_flags = header.read_u16()?;
    let num_glyphs = header.read_u16()? as usize;
    let index_format = header.read_u16()?;

    let n_contour_size = header.read_u32()? as usize;
    let n_points_size = header.read_u32()? as usize;
    let flag_size = header.read_u32()? as usize;
    let glyph_size = header.read_u32()? as usize;
    let composite_size = header.read_u32()? as usize;
    let bbox_size = header.read_u32()? as usize;
    let instruction_size = header.read_u32()? as usize;

    let mut n_contour_r = Reader::new(header.read_bytes(n_contour_size)?);
    let mut n_points_r = Reader::new(header.read_bytes(n_points_size)?);
    let mut flag_r = Reader::new(header.read_bytes(flag_size)?);
    let mut glyph_r = Reader::new(header.read_bytes(glyph_size)?);
    let mut composite_r = Reader::new(header.read_bytes(composite_size)?);
    let bbox_raw = header.read_bytes(bbox_size)?;
    let mut instruction_r = Reader::new(header.read_bytes(instruction_size)?);

    let overlap_bitmap = if (option_flags & 0x0001) != 0 {
        let len = num_glyphs.div_ceil(8);
        Some(header.read_bytes(len)?)
    } else {
        None
    };

    let bbox_bitmap_len = ((num_glyphs + 31) >> 5) * 4;
    if bbox_bitmap_len > bbox_raw.len() {
        return Err("Truncated WOFF2 bbox bitmap".to_string());
    }
    let bbox_bitmap = &bbox_raw[..bbox_bitmap_len];
    let mut bbox_r = Reader::new(&bbox_raw[bbox_bitmap_len..]);

    let mut glyf_out = Vec::new();
    let mut loca_offsets: Vec<u32> = Vec::with_capacity(num_glyphs + 1);
    let mut x_mins: Vec<i16> = Vec::with_capacity(num_glyphs);

    for glyph_idx in 0..num_glyphs {
        loca_offsets.push(glyf_out.len() as u32);
        let n_contours = n_contour_r.read_i16()?;
        let has_bbox = (bbox_bitmap[glyph_idx >> 3] & (0x80 >> (glyph_idx & 7))) != 0;

        if n_contours == 0 {
            if has_bbox {
                return Err("Empty WOFF2 glyph must not have explicit bbox".to_string());
            }
            x_mins.push(0);
            continue;
        }

        if n_contours < 0 {
            // 复合字形
            if !has_bbox {
                return Err("Composite WOFF2 glyph missing bbox".to_string());
            }
            let x_min = bbox_r.read_i16()?;
            let y_min = bbox_r.read_i16()?;
            let x_max = bbox_r.read_i16()?;
            let y_max = bbox_r.read_i16()?;
            x_mins.push(x_min);

            let comp_start = composite_r.pos;
            let mut has_instructions = false;
            loop {
                let flags = composite_r.read_u16()?;
                let _gid = composite_r.read_u16()?;
                let arg_bytes = if (flags & 0x0001) != 0 { 4 } else { 2 };
                composite_r.read_bytes(arg_bytes)?;
                if (flags & 0x0008) != 0 {
                    composite_r.read_bytes(2)?;
                } else if (flags & 0x0040) != 0 {
                    composite_r.read_bytes(4)?;
                } else if (flags & 0x0080) != 0 {
                    composite_r.read_bytes(8)?;
                }
                if (flags & 0x0100) != 0 {
                    has_instructions = true;
                }
                if (flags & 0x0020) == 0 {
                    break;
                }
            }
            let comp_bytes = &composite_r.data[comp_start..composite_r.pos];

            glyf_out.extend_from_slice(&(-1i16).to_be_bytes());
            glyf_out.extend_from_slice(&x_min.to_be_bytes());
            glyf_out.extend_from_slice(&y_min.to_be_bytes());
            glyf_out.extend_from_slice(&x_max.to_be_bytes());
            glyf_out.extend_from_slice(&y_max.to_be_bytes());
            glyf_out.extend_from_slice(comp_bytes);

            if has_instructions {
                let inst_len = glyph_r.read_255_uint16()? as usize;
                let inst = instruction_r.read_bytes(inst_len)?;
                glyf_out.extend_from_slice(&(inst_len as u16).to_be_bytes());
                glyf_out.extend_from_slice(inst);
            }
        } else {
            // 简单字形
            let count = n_contours as usize;
            let mut end_pts: Vec<u16> = Vec::with_capacity(count);
            let mut total_points = 0usize;
            for _ in 0..count {
                let pts = n_points_r.read_255_uint16()? as usize;
                total_points = total_points
                    .checked_add(pts)
                    .ok_or_else(|| "Glyph point count overflow".to_string())?;
                if total_points == 0 || total_points > u16::MAX as usize {
                    return Err("Invalid WOFF2 contour point count".to_string());
                }
                end_pts.push((total_points - 1) as u16);
            }

            let mut points: Vec<(i16, i16, bool)> = Vec::with_capacity(total_points);
            let mut cur_x = 0i32;
            let mut cur_y = 0i32;
            let mut min_x = i32::MAX;
            let mut min_y = i32::MAX;
            let mut max_x = i32::MIN;
            let mut max_y = i32::MIN;

            for _ in 0..total_points {
                let (dx, dy, on_curve) = decode_triplet(&mut flag_r, &mut glyph_r)?;
                cur_x = cur_x.saturating_add(dx);
                cur_y = cur_y.saturating_add(dy);
                min_x = min_x.min(cur_x);
                min_y = min_y.min(cur_y);
                max_x = max_x.max(cur_x);
                max_y = max_y.max(cur_y);
                points.push((
                    dx.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                    dy.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16,
                    on_curve,
                ));
            }

            let clamp_i16 = |v: i32| v.clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16;
            let (x_min, y_min, x_max, y_max) = if has_bbox {
                (
                    bbox_r.read_i16()?,
                    bbox_r.read_i16()?,
                    bbox_r.read_i16()?,
                    bbox_r.read_i16()?,
                )
            } else if total_points > 0 {
                (
                    clamp_i16(min_x),
                    clamp_i16(min_y),
                    clamp_i16(max_x),
                    clamp_i16(max_y),
                )
            } else {
                (0, 0, 0, 0)
            };
            x_mins.push(x_min);

            let inst_len = glyph_r.read_255_uint16()? as usize;
            let inst = instruction_r.read_bytes(inst_len)?;

            let overlap = overlap_bitmap
                .map(|bm| (bm[glyph_idx >> 3] & (0x80 >> (glyph_idx & 7))) != 0)
                .unwrap_or(false);

            glyf_out.extend_from_slice(&n_contours.to_be_bytes());
            glyf_out.extend_from_slice(&x_min.to_be_bytes());
            glyf_out.extend_from_slice(&y_min.to_be_bytes());
            glyf_out.extend_from_slice(&x_max.to_be_bytes());
            glyf_out.extend_from_slice(&y_max.to_be_bytes());
            for ep in end_pts {
                glyf_out.extend_from_slice(&ep.to_be_bytes());
            }
            glyf_out.extend_from_slice(&(inst_len as u16).to_be_bytes());
            glyf_out.extend_from_slice(inst);

            let mut tt_flags = Vec::with_capacity(points.len());
            let mut x_bytes = Vec::with_capacity(points.len() * 2);
            let mut y_bytes = Vec::with_capacity(points.len() * 2);

            for (idx, &(dx, dy, on_curve)) in points.iter().enumerate() {
                let mut f = if on_curve { 0x01u8 } else { 0x00u8 };
                if idx == 0 && overlap {
                    f |= 0x40;
                }
                if dx == 0 {
                    f |= 0x10;
                } else if (-255..=255).contains(&dx) {
                    f |= 0x02;
                    if dx > 0 {
                        f |= 0x10;
                    }
                    x_bytes.push(dx.unsigned_abs() as u8);
                } else {
                    x_bytes.extend_from_slice(&dx.to_be_bytes());
                }

                if dy == 0 {
                    f |= 0x20;
                } else if (-255..=255).contains(&dy) {
                    f |= 0x04;
                    if dy > 0 {
                        f |= 0x20;
                    }
                    y_bytes.push(dy.unsigned_abs() as u8);
                } else {
                    y_bytes.extend_from_slice(&dy.to_be_bytes());
                }
                tt_flags.push(f);
            }

            glyf_out.extend_from_slice(&tt_flags);
            glyf_out.extend_from_slice(&x_bytes);
            glyf_out.extend_from_slice(&y_bytes);
        }

        // 每个字形按 4 字节对齐，保证短格式 loca 偏移精确整除 2。
        let pad = (4 - (glyf_out.len() & 3)) & 3;
        glyf_out.extend(std::iter::repeat(0u8).take(pad));
        if glyf_out.len() > MAX_DECOMPRESSED_BYTES {
            return Err("Reconstructed glyf table exceeds size limit".to_string());
        }
    }

    loca_offsets.push(glyf_out.len() as u32);

    // 若原为短格式 loca 但重建后的 glyf 超过 131070 字节，自动升级为 32 位长格式 loca。
    let actual_index_format = if index_format == 0 && glyf_out.len() <= (u16::MAX as usize) * 2 {
        0u16
    } else if index_format == 0 || index_format == 1 {
        1u16
    } else {
        return Err("Unsupported WOFF2 loca indexFormat".to_string());
    };

    let mut loca_out = Vec::with_capacity(
        loca_offsets.len() * if actual_index_format == 0 { 2 } else { 4 },
    );
    if actual_index_format == 0 {
        for off in loca_offsets {
            let half = (off / 2) as u16;
            loca_out.extend_from_slice(&half.to_be_bytes());
        }
    } else {
        for off in loca_offsets {
            loca_out.extend_from_slice(&off.to_be_bytes());
        }
    }

    Ok((glyf_out, loca_out, x_mins, actual_index_format))
}

/// W3C WOFF 2.0 坐标三元组解码。
fn decode_triplet(flag_r: &mut Reader<'_>, glyph_r: &mut Reader<'_>) -> Result<(i32, i32, bool), String> {
    let raw = flag_r.read_u8()?;
    let on_curve = (raw & 0x80) == 0;
    let flag = raw & 0x7F;

    if flag < 10 {
        let b0 = i32::from(glyph_r.read_u8()?);
        let base = i32::from(flag >> 1) * 256;
        let sign = if (flag & 1) == 0 { -1 } else { 1 };
        return Ok((0, sign * (base + b0), on_curve));
    }
    if flag < 20 {
        let k = flag - 10;
        let b0 = i32::from(glyph_r.read_u8()?);
        let base = i32::from(k >> 1) * 256;
        let sign = if (k & 1) == 0 { -1 } else { 1 };
        return Ok((sign * (base + b0), 0, on_curve));
    }
    if flag < 84 {
        let k = flag - 20;
        let b0 = glyph_r.read_u8()?;
        let x_base = i32::from(k >> 4) * 16 + 1;
        let y_base = i32::from((k >> 2) & 3) * 16 + 1;
        let x_sign = if (k & 1) == 0 { -1 } else { 1 };
        let y_sign = if (k & 2) == 0 { -1 } else { 1 };
        let dx = x_sign * (x_base + i32::from(b0 >> 4));
        let dy = y_sign * (y_base + i32::from(b0 & 0x0F));
        return Ok((dx, dy, on_curve));
    }
    if flag < 120 {
        let k = flag - 84;
        let b0 = i32::from(glyph_r.read_u8()?);
        let b1 = i32::from(glyph_r.read_u8()?);
        let group = k >> 2;
        let x_base = i32::from(group / 3) * 256 + 1;
        let y_base = i32::from(group % 3) * 256 + 1;
        let x_sign = if (k & 1) == 0 { -1 } else { 1 };
        let y_sign = if (k & 2) == 0 { -1 } else { 1 };
        return Ok((x_sign * (x_base + b0), y_sign * (y_base + b1), on_curve));
    }
    if flag < 124 {
        let k = flag - 120;
        let b0 = i32::from(glyph_r.read_u8()?);
        let b1 = i32::from(glyph_r.read_u8()?);
        let b2 = i32::from(glyph_r.read_u8()?);
        let x_mag = (b0 << 4) | (b1 >> 4);
        let y_mag = ((b1 & 0x0F) << 8) | b2;
        let x_sign = if (k & 1) == 0 { -1 } else { 1 };
        let y_sign = if (k & 2) == 0 { -1 } else { 1 };
        return Ok((x_sign * x_mag, y_sign * y_mag, on_curve));
    }
    let k = flag - 124;
    let b0 = i32::from(glyph_r.read_u8()?);
    let b1 = i32::from(glyph_r.read_u8()?);
    let b2 = i32::from(glyph_r.read_u8()?);
    let b3 = i32::from(glyph_r.read_u8()?);
    let x_mag = (b0 << 8) | b1;
    let y_mag = (b2 << 8) | b3;
    let x_sign = if (k & 1) == 0 { -1 } else { 1 };
    let y_sign = if (k & 2) == 0 { -1 } else { 1 };
    Ok((x_sign * x_mag, y_sign * y_mag, on_curve))
}

/// 还原 WOFF 2.0 变换后的 `hmtx` 表。
fn reconstruct_hmtx(
    data: &[u8],
    hhea: &[u8],
    maxp: &[u8],
    x_mins: &[i16],
) -> Result<Vec<u8>, String> {
    if hhea.len() < 36 || maxp.len() < 6 {
        return Err("Invalid hhea/maxp table for hmtx reconstruction".to_string());
    }
    let num_h_metrics = u16::from_be_bytes([hhea[34], hhea[35]]) as usize;
    let num_glyphs = u16::from_be_bytes([maxp[4], maxp[5]]) as usize;
    if num_h_metrics > num_glyphs || num_glyphs > x_mins.len() {
        return Err("Inconsistent glyph counts for hmtx reconstruction".to_string());
    }

    let mut reader = Reader::new(data);
    let flags = reader.read_u8()?;
    let has_proportional_lsbs = (flags & 0x01) == 0;
    let has_monospace_lsbs = (flags & 0x02) == 0;

    let mut advances = Vec::with_capacity(num_h_metrics);
    for _ in 0..num_h_metrics {
        advances.push(reader.read_u16()?);
    }

    let mut out = Vec::with_capacity(num_h_metrics * 4 + (num_glyphs - num_h_metrics) * 2);
    for (i, adv) in advances.into_iter().enumerate() {
        let lsb = if has_proportional_lsbs {
            reader.read_i16()?
        } else {
            x_mins[i]
        };
        out.extend_from_slice(&adv.to_be_bytes());
        out.extend_from_slice(&lsb.to_be_bytes());
    }
    for &x_min in &x_mins[num_h_metrics..num_glyphs] {
        let lsb = if has_monospace_lsbs {
            reader.read_i16()?
        } else {
            x_min
        };
        out.extend_from_slice(&lsb.to_be_bytes());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;

    /// 将真实 SFNT 封装为合法 WOFF 1.0，验证往返解码与 `ttf-parser` 解析。
    #[test]
    fn roundtrip_woff1_from_system_font() {
        let path = crate::registry::system_font_dir().join("segoeui.ttf");
        if !path.exists() {
            return;
        }
        let sfnt = std::fs::read(&path).expect("read segoeui.ttf");
        let flavor = read_u32(&sfnt, 0).unwrap();
        let num_tables = read_u16(&sfnt, 4).unwrap() as usize;

        let mut records = Vec::new();
        let mut blobs = Vec::new();
        let mut cur_offset = 44 + num_tables * 20;
        let mut total_sfnt = 12 + num_tables * 16;

        for i in 0..num_tables {
            let base = 12 + i * 16;
            let tag = [sfnt[base], sfnt[base + 1], sfnt[base + 2], sfnt[base + 3]];
            let checksum = read_u32(&sfnt, base + 4).unwrap();
            let offset = read_u32(&sfnt, base + 8).unwrap() as usize;
            let length = read_u32(&sfnt, base + 12).unwrap() as usize;
            let raw = &sfnt[offset..offset + length];

            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
            encoder.write_all(raw).unwrap();
            let compressed = encoder.finish().unwrap();
            let use_raw = compressed.len() >= raw.len();
            let payload = if use_raw { raw.to_vec() } else { compressed };
            let comp_len = payload.len() as u32;
            records.push((tag, cur_offset as u32, comp_len, length as u32, checksum));
            let padded = (payload.len() + 3) & !3;
            cur_offset += padded;
            total_sfnt += (length + 3) & !3;
            blobs.push(payload);
        }

        let mut woff = Vec::new();
        woff.extend_from_slice(b"wOFF");
        woff.extend_from_slice(&flavor.to_be_bytes());
        woff.extend_from_slice(&(cur_offset as u32).to_be_bytes());
        woff.extend_from_slice(&(num_tables as u16).to_be_bytes());
        woff.extend_from_slice(&0u16.to_be_bytes());
        woff.extend_from_slice(&(total_sfnt as u32).to_be_bytes());
        woff.extend_from_slice(&1u16.to_be_bytes());
        woff.extend_from_slice(&0u16.to_be_bytes());
        woff.extend_from_slice(&[0u8; 20]);

        for (tag, offset, comp_len, orig_len, checksum) in records {
            woff.extend_from_slice(&tag);
            woff.extend_from_slice(&offset.to_be_bytes());
            woff.extend_from_slice(&comp_len.to_be_bytes());
            woff.extend_from_slice(&orig_len.to_be_bytes());
            woff.extend_from_slice(&checksum.to_be_bytes());
        }
        for blob in blobs {
            let pad = (4 - (blob.len() & 3)) & 3;
            woff.extend_from_slice(&blob);
            woff.extend(std::iter::repeat_n(0u8, pad));
        }

        assert_eq!(detect(&woff), Some(WebFontKind::Woff));
        let decoded = decode_woff1(&woff).expect("decode woff1");
        let face = ttf_parser::Face::parse(&decoded, 0).expect("parse decoded sfnt");
        assert!(face.number_of_glyphs() > 0);
    }

    #[test]
    fn decodes_woff2_triplets_correctly() {
        // flag 0: dx=0, dy=-(0+5)=-5, on_curve=true
        let mut fr = Reader::new(&[0u8, 11u8, 23u8]);
        let mut gr = Reader::new(&[5u8, 7u8, 0x23u8]);
        assert_eq!(decode_triplet(&mut fr, &mut gr).unwrap(), (0, -5, true));
        // flag 11 -> k=1: dx=+(0+7)=7, dy=0
        assert_eq!(decode_triplet(&mut fr, &mut gr).unwrap(), (7, 0, true));
        // flag 23 -> k=3: x_base=1, y_base=1, signs (+,+), b0=0x23 -> dx=+(1+2)=3, dy=+(1+3)=4
        assert_eq!(decode_triplet(&mut fr, &mut gr).unwrap(), (3, 4, true));
    }
}
