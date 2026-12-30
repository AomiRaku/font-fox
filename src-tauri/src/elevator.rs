// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! FontFox Elevator 一次性会话协议（下载 / 安装双模式）、校验与轻量本地化读取。
//! 本模块不依赖 Tauri 或 serde，供主程序（`fontfox_lib`）与纯 Win32 `fontfox-elevator.exe` 共用。

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

/// GitHub Release API 仓库路径（与 `update.rs` 保持一致）。
const GITHUB_RELEASE_API_BASE: &str = "https://api.github.com/repos/AomiRaku/font-fox/releases/tags";
/// 允许拉取 Release 元信息 JSON 的体积上限（字节）。
pub const MAX_RELEASE_JSON_BYTES: usize = 512 * 1024;

/// 会话文件首行标记：确保校验方只识别并消费自己签发的会话文件。
const SESSION_HEADER: &str = "# FontFox Elevator Session";
/// 会话文件大小上限（字节）。
const MAX_SESSION_BYTES: u64 = 16 * 1024;
/// 会话有效期（秒）：覆盖用户确认 UAC 提示的等待时间，同时防止旧会话重放。
const SESSION_TTL_SECS: u64 = 600;
/// 允许的系统时钟回拨容差（秒）。
const FUTURE_SKEW_SECS: u64 = 60;

/// FontFox Elevator 运行阶段。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevatorMode {
    /// 普通权限独立窗口：下载安装包并提示重新启动安装。
    Download,
    /// 提权阶段：关闭运行中主程序、静默执行安装包并以普通用户权限重启。
    Install,
}

impl ElevatorMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Download => "download",
            Self::Install => "install",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "download" => Some(Self::Download),
            "install" => Some(Self::Install),
            _ => None,
        }
    }
}

/// 一次性更新会话参数。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElevatorSession {
    pub mode: ElevatorMode,
    pub token: String,
    /// 下载模式为目标下载 URL（HTTPS）；安装模式为空。
    pub download_url: String,
    /// 安装模式为已校验的安装包路径；下载模式为空。
    pub installer: PathBuf,
    /// 安装模式为已与 GitHub 官方 `digest` 比对通过的 64 位小写 SHA-256；下载模式为空。
    pub installer_sha256: String,
    /// 更新暂存目录（`%USERPROFILE%\.FontFox\update`）。
    pub update_dir: PathBuf,
    pub version: String,
    pub parent_pid: u32,
    pub install_dir: PathBuf,
    pub main_exe: PathBuf,
    pub lang_file: Option<PathBuf>,
    pub created_at: u64,
}

/// 会话校验失败原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionError {
    Missing,
    Invalid,
    TokenMismatch,
    Expired,
    InvalidInstaller,
}

/// 当前 Unix 时间戳（秒）。
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// 生成 128 位随机十六进制会话令牌（32 个小写十六进制字符）。
pub fn generate_token() -> String {
    let mut bytes = [0u8; 16];
    if !fill_os_random(&mut bytes) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let pid = std::process::id() as u128;
        let mix = nanos ^ (pid.rotate_left(41)) ^ 0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C834;
        bytes = mix.to_le_bytes();
    }
    let mut out = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

#[cfg(windows)]
fn fill_os_random(buf: &mut [u8]) -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        fn SystemFunction036(random_buffer: *mut u8, random_buffer_length: u32) -> u8;
    }
    unsafe { SystemFunction036(buf.as_mut_ptr(), buf.len() as u32) != 0 }
}

#[cfg(not(windows))]
fn fill_os_random(_buf: &mut [u8]) -> bool {
    false
}

/// 检测系统地区或系统时区是否为中国大陆（GeoID 45 / ISO2 "CN" 或时区键名 "China Standard Time"）。
#[cfg(windows)]
pub fn is_mainland_china_env() -> bool {
    use windows_sys::Win32::Globalization::{
        GetGeoInfoW, GetUserGeoID, GEOCLASS_NATION, GEO_ISO2,
    };
    use windows_sys::Win32::System::Time::{
        GetDynamicTimeZoneInformation, DYNAMIC_TIME_ZONE_INFORMATION,
    };

    unsafe {
        const GEOID_CHINA: i32 = 45;
        let geo_id = GetUserGeoID(GEOCLASS_NATION);
        if geo_id == GEOID_CHINA {
            return true;
        }
        if geo_id != -1 {
            let mut iso2 = [0u16; 8];
            let len = GetGeoInfoW(geo_id, GEO_ISO2, iso2.as_mut_ptr(), iso2.len() as i32, 0);
            if len > 0 {
                let code = String::from_utf16_lossy(&iso2[..(len as usize).saturating_sub(1)]);
                if code.eq_ignore_ascii_case("CN") {
                    return true;
                }
            }
        }

        let mut dtzi: DYNAMIC_TIME_ZONE_INFORMATION = std::mem::zeroed();
        if GetDynamicTimeZoneInformation(&mut dtzi) != u32::MAX {
            let end = dtzi
                .TimeZoneKeyName
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(dtzi.TimeZoneKeyName.len());
            let tz = String::from_utf16_lossy(&dtzi.TimeZoneKeyName[..end]);
            if tz.eq_ignore_ascii_case("China Standard Time") {
                return true;
            }
        }
    }
    false
}

#[cfg(not(windows))]
pub fn is_mainland_china_env() -> bool {
    false
}

/// 去除 `canonicalize()` 产生的 `\\?\` verbatim 前缀。
pub fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.as_os_str().to_string_lossy();
    if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

fn sanitize_line(value: &str) -> String {
    value.replace(['\r', '\n', '\0'], "")
}

/// 写出一次性会话文件。
pub fn write_session(path: &Path, session: &ElevatorSession) -> Result<(), String> {
    let lang = session
        .lang_file
        .as_ref()
        .map(|p| sanitize_line(&p.to_string_lossy()))
        .unwrap_or_default();
    let content = format!(
        "{SESSION_HEADER}\r\n\
         mode={}\r\n\
         token={}\r\n\
         download_url={}\r\n\
         installer={}\r\n\
         installer_sha256={}\r\n\
         update_dir={}\r\n\
         version={}\r\n\
         parent_pid={}\r\n\
         install_dir={}\r\n\
         main_exe={}\r\n\
         lang_file={}\r\n\
         created_at={}\r\n",
        session.mode.as_str(),
        sanitize_line(&session.token),
        sanitize_line(&session.download_url),
        sanitize_line(&session.installer.to_string_lossy()),
        sanitize_line(&session.installer_sha256),
        sanitize_line(&session.update_dir.to_string_lossy()),
        sanitize_line(&session.version),
        session.parent_pid,
        sanitize_line(&session.install_dir.to_string_lossy()),
        sanitize_line(&session.main_exe.to_string_lossy()),
        lang,
        session.created_at,
    );
    std::fs::write(path, content.as_bytes())
        .map_err(|err| format!("Unable to write update session file: {err}"))
}

fn is_valid_token_format(token: &str) -> bool {
    token.len() >= 16 && token.len() <= 128 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn is_valid_pe_exe(path: &Path) -> bool {
    let is_exe = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if !is_exe || !path.is_file() {
        return false;
    }
    let mut magic = [0u8; 2];
    File::open(path)
        .and_then(|mut f| f.read_exact(&mut magic))
        .map(|_| &magic == b"MZ")
        .unwrap_or(false)
}

fn is_valid_version(version: &str) -> bool {
    !version.is_empty()
        && version.len() <= 32
        && !version.starts_with('.')
        && !version.ends_with('.')
        && !version.contains("..")
        && version.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

/// 识别下载地址对应的镜像源前缀（GitHub 直连返回 `None`）。
pub fn mirror_prefix_from_download_url(url: &str) -> Option<&'static str> {
    const PREFIXES: [&str; 3] = [
        "https://v4.gh-proxy.org/",
        "https://gh-proxy.org/",
        "https://v6.gh-proxy.org/",
    ];
    PREFIXES.into_iter().find(|prefix| {
        url.starts_with(prefix) && url[prefix.len()..].starts_with("https://github.com/")
    })
}

/// 构造用于获取 GitHub Release 官方 `assets[].digest` 的直连 API URL 与可选镜像回退 URL。
pub fn release_api_urls_for_download(download_url: &str, version: &str) -> (String, Option<String>) {
    #[cfg(debug_assertions)]
    if let Some(rest) = download_url.strip_prefix("http://127.0.0.1:") {
        if let Some((port, path)) = rest.split_once('/') {
            let origin = format!("http://127.0.0.1:{port}");
            let direct = format!("{origin}/api/direct/v{version}");
            let mirror = if path.starts_with("mirror/") {
                Some(format!("{origin}/api/mirror/v{version}"))
            } else {
                None
            };
            return (direct, mirror);
        }
    }
    let direct = format!("{GITHUB_RELEASE_API_BASE}/v{version}");
    let mirror = mirror_prefix_from_download_url(download_url).map(|prefix| format!("{prefix}{direct}"));
    (direct, mirror)
}

/// 检查字符串是否为合法的 64 位十六进制 SHA-256。
pub fn is_valid_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// 将字节数组编码为小写十六进制字符串。
pub fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// 流式计算文件的 SHA-256（小写十六进制）。
pub fn sha256_file_hex(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|err| format!("Unable to read installer file: {err}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|err| format!("Unable to hash installer file: {err}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(bytes_to_hex(&hasher.finalize()))
}

/// 解析 GitHub Release 官方 `digest` 时的错误分类。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DigestExtractError {
    /// 响应体不是合法的 Release JSON（例如劫持页、代理错误页或截断响应），可按网络异常处理。
    Syntax(String),
    /// 响应体是合法的 Release JSON，但其中未找到目标附件或合法 SHA-256 摘要。
    Missing(String),
}

impl std::fmt::Display for DigestExtractError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax(msg) | Self::Missing(msg) => f.write_str(msg),
        }
    }
}

enum JsonVal {
    Null,
    Bool,
    Number,
    Str(String),
    Array(Vec<JsonVal>),
    Object(Vec<(String, JsonVal)>),
}

struct JsonParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        let trimmed = input.trim_start_matches('\u{feff}');
        Self {
            src: trimmed,
            bytes: trimmed.as_bytes(),
            pos: 0,
            depth: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Result<JsonVal, String> {
        self.skip_ws();
        let ch = self.peek().ok_or_else(|| "Unexpected end of JSON".to_string())?;
        match ch {
            b'{' => self.parse_object(),
            b'[' => self.parse_array(),
            b'"' => self.parse_string().map(JsonVal::Str),
            b't' => self.expect_literal(b"true").map(|_| JsonVal::Bool),
            b'f' => self.expect_literal(b"false").map(|_| JsonVal::Bool),
            b'n' => self.expect_literal(b"null").map(|_| JsonVal::Null),
            b'-' | b'0'..=b'9' => self.parse_number().map(|_| JsonVal::Number),
            _ => Err("Invalid JSON token".to_string()),
        }
    }

    fn expect_literal(&mut self, lit: &[u8]) -> Result<(), String> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err("Invalid JSON literal".to_string())
        }
    }

    fn parse_number(&mut self) -> Result<(), String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let mut has_digit = false;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                has_digit = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if !has_digit {
            return Err("Invalid JSON number".to_string());
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if self.pos > start {
            Ok(())
        } else {
            Err("Invalid JSON number".to_string())
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, String> {
        let slice = self
            .bytes
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| "Truncated JSON unicode escape".to_string())?;
        let text = std::str::from_utf8(slice).map_err(|_| "Invalid JSON escape".to_string())?;
        let val = u16::from_str_radix(text, 16).map_err(|_| "Invalid JSON hex escape".to_string())?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.peek() != Some(b'"') {
            return Err("Expected JSON string".to_string());
        }
        self.pos += 1;
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| "Unterminated JSON escape".to_string())?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'b' => out.push('\u{0008}'),
                    b'f' => out.push('\u{000C}'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        let code = self.parse_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code)
                            && self.bytes.get(self.pos..self.pos + 2) == Some(b"\\u")
                        {
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if (0xDC00..=0xDFFF).contains(&low) {
                                let cp = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                if let Some(ch) = char::from_u32(cp) {
                                    out.push(ch);
                                }
                            }
                        } else if let Some(ch) = char::from_u32(code as u32) {
                            out.push(ch);
                        }
                    }
                    _ => return Err("Unsupported JSON escape".to_string()),
                }
            } else {
                let start = self.pos;
                while self.pos < self.bytes.len() {
                    let cur = self.bytes[self.pos];
                    if cur == b'"' || cur == b'\\' {
                        break;
                    }
                    self.pos += 1;
                }
                out.push_str(&self.src[start..self.pos]);
            }
        }
        Err("Unterminated JSON string".to_string())
    }

    fn parse_array(&mut self) -> Result<JsonVal, String> {
        self.depth += 1;
        if self.depth > 32 {
            return Err("JSON nesting too deep".to_string());
        }
        self.pos += 1;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(JsonVal::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(JsonVal::Array(items));
                }
                _ => return Err("Expected ',' or ']' in JSON array".to_string()),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonVal, String> {
        self.depth += 1;
        if self.depth > 32 {
            return Err("JSON nesting too deep".to_string());
        }
        self.pos += 1;
        let mut pairs = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            self.depth -= 1;
            return Ok(JsonVal::Object(pairs));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.peek() != Some(b':') {
                return Err("Expected ':' in JSON object".to_string());
            }
            self.pos += 1;
            let val = self.parse_value()?;
            pairs.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    self.depth -= 1;
                    return Ok(JsonVal::Object(pairs));
                }
                _ => return Err("Expected ',' or '}' in JSON object".to_string()),
            }
        }
    }
}

/// 从 GitHub Releases API JSON 中提取指定附件的官方 `digest`（`sha256:<64-hex>`）并返回 64 位小写十六进制哈希。
pub fn extract_asset_sha256_from_release_json(
    json: &str,
    asset_name: &str,
) -> Result<String, DigestExtractError> {
    let mut parser = JsonParser::new(json);
    let root = parser.parse_value().map_err(DigestExtractError::Syntax)?;
    let JsonVal::Object(fields) = root else {
        return Err(DigestExtractError::Syntax(
            "Release API payload is not a JSON object".to_string(),
        ));
    };
    let assets = fields
        .iter()
        .find_map(|(k, v)| (k == "assets").then_some(v))
        .ok_or_else(|| {
            DigestExtractError::Syntax("Release API payload is missing assets array".to_string())
        })?;
    let JsonVal::Array(items) = assets else {
        return Err(DigestExtractError::Syntax(
            "Release API assets field is not an array".to_string(),
        ));
    };
    for item in items {
        let JsonVal::Object(asset_fields) = item else {
            continue;
        };
        let name = asset_fields.iter().find_map(|(k, v)| match (k.as_str(), v) {
            ("name", JsonVal::Str(s)) => Some(s.as_str()),
            _ => None,
        });
        if !name.map(|n| n.eq_ignore_ascii_case(asset_name)).unwrap_or(false) {
            continue;
        }
        let digest = asset_fields
            .iter()
            .find_map(|(k, v)| match (k.as_str(), v) {
                ("digest", JsonVal::Str(s)) => Some(s.as_str()),
                _ => None,
            })
            .ok_or_else(|| {
                DigestExtractError::Missing(
                    "Release asset does not publish a SHA-256 digest".to_string(),
                )
            })?;
        let hex = digest
            .trim()
            .strip_prefix("sha256:")
            .or_else(|| digest.trim().strip_prefix("SHA256:"))
            .ok_or_else(|| {
                DigestExtractError::Missing("Unsupported release asset digest algorithm".to_string())
            })?;
        if !is_valid_sha256_hex(hex) {
            return Err(DigestExtractError::Missing(
                "Release asset SHA-256 digest is malformed".to_string(),
            ));
        }
        return Ok(hex.to_ascii_lowercase());
    }
    Err(DigestExtractError::Missing(format!(
        "Release asset “{asset_name}” was not found in release metadata"
    )))
}

fn is_valid_download_url(url: &str) -> bool {
    if url.len() <= 12 || url.chars().any(char::is_whitespace) {
        return false;
    }
    let allowed_origin = url.starts_with("https://github.com/")
        || mirror_prefix_from_download_url(url).is_some()
        || (cfg!(debug_assertions) && url.starts_with("http://127.0.0.1:"));
    allowed_origin
}

/// 读取、校验并立即消费（删除）一次性会话文件。
/// 仅在文件首行匹配会话标记时才执行删除，避免误删任意路径。
pub fn read_and_consume_session(
    session_path: &Path,
    expected_token: &str,
) -> Result<ElevatorSession, SessionError> {
    if !is_valid_token_format(expected_token) {
        return Err(SessionError::TokenMismatch);
    }
    let meta = std::fs::metadata(session_path).map_err(|_| SessionError::Missing)?;
    if !meta.is_file() || meta.len() > MAX_SESSION_BYTES {
        return Err(SessionError::Invalid);
    }
    let canonical_session = session_path
        .canonicalize()
        .map_err(|_| SessionError::Missing)?;
    let session_dir = canonical_session
        .parent()
        .ok_or(SessionError::Invalid)?
        .to_path_buf();

    let text = std::fs::read_to_string(&canonical_session).map_err(|_| SessionError::Invalid)?;
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(SESSION_HEADER) {
        return Err(SessionError::Invalid);
    }

    // 已确认为本模块签发的会话文件，立即消费删除，防止二次重放。
    let _ = std::fs::remove_file(&canonical_session);

    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            map.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let mode = map
        .remove("mode")
        .and_then(|v| ElevatorMode::parse(&v))
        .unwrap_or(ElevatorMode::Install);

    let token = map.remove("token").ok_or(SessionError::Invalid)?;
    if !is_valid_token_format(&token) || !constant_time_eq(&token, expected_token) {
        return Err(SessionError::TokenMismatch);
    }

    let created_at: u64 = map
        .remove("created_at")
        .and_then(|v| v.parse().ok())
        .ok_or(SessionError::Invalid)?;
    let now = now_unix_secs();
    if now > created_at.saturating_add(SESSION_TTL_SECS)
        || created_at > now.saturating_add(FUTURE_SKEW_SECS)
    {
        return Err(SessionError::Expired);
    }

    let install_dir_raw = map.remove("install_dir").ok_or(SessionError::Invalid)?;
    let install_dir = strip_verbatim_prefix(
        &Path::new(&install_dir_raw)
            .canonicalize()
            .map_err(|_| SessionError::Invalid)?,
    );
    if !install_dir.is_dir() {
        return Err(SessionError::Invalid);
    }

    let main_exe_raw = map.remove("main_exe").ok_or(SessionError::Invalid)?;
    if main_exe_raw.is_empty() {
        return Err(SessionError::Invalid);
    }
    let main_exe = strip_verbatim_prefix(Path::new(&main_exe_raw));
    let main_name_ok = main_exe
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("fontfox.exe"))
        .unwrap_or(false);
    let main_parent_ok = main_exe
        .parent()
        .and_then(|p| p.canonicalize().ok())
        .map(|p| strip_verbatim_prefix(&p).to_string_lossy().eq_ignore_ascii_case(&install_dir.to_string_lossy()))
        .unwrap_or(false);
    if !main_name_ok || !main_parent_ok {
        return Err(SessionError::Invalid);
    }

    let parent_pid: u32 = map
        .remove("parent_pid")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let version = map.remove("version").unwrap_or_default();
    if !version.is_empty() && !is_valid_version(&version) {
        return Err(SessionError::Invalid);
    }
    if mode == ElevatorMode::Download && version.is_empty() {
        return Err(SessionError::Invalid);
    }
    let lang_file = map
        .remove("lang_file")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);

    let update_dir = match map.remove("update_dir").filter(|v| !v.is_empty()) {
        Some(raw) => {
            let canonical_upd = Path::new(&raw)
                .canonicalize()
                .map_err(|_| SessionError::Invalid)?;
            if canonical_upd != session_dir {
                return Err(SessionError::Invalid);
            }
            strip_verbatim_prefix(&canonical_upd)
        }
        None => strip_verbatim_prefix(&session_dir),
    };

    let (download_url, installer, installer_sha256) = match mode {
        ElevatorMode::Download => {
            let url = map.remove("download_url").ok_or(SessionError::Invalid)?;
            if !is_valid_download_url(&url) || version.is_empty() {
                return Err(SessionError::Invalid);
            }
            (url, PathBuf::new(), String::new())
        }
        ElevatorMode::Install => {
            let installer_raw = map
                .remove("installer")
                .ok_or(SessionError::InvalidInstaller)?;
            let canonical_installer = Path::new(&installer_raw)
                .canonicalize()
                .map_err(|_| SessionError::InvalidInstaller)?;
            if canonical_installer.parent() != Some(session_dir.as_path())
                || !is_valid_pe_exe(&canonical_installer)
            {
                return Err(SessionError::InvalidInstaller);
            }
            let sha = map
                .remove("installer_sha256")
                .ok_or(SessionError::InvalidInstaller)?;
            if !is_valid_sha256_hex(&sha) {
                return Err(SessionError::InvalidInstaller);
            }
            let url = map.remove("download_url").unwrap_or_default();
            if !url.is_empty() && !is_valid_download_url(&url) {
                return Err(SessionError::Invalid);
            }
            (
                url,
                strip_verbatim_prefix(&canonical_installer),
                sha.to_ascii_lowercase(),
            )
        }
    };

    Ok(ElevatorSession {
        mode,
        token,
        download_url,
        installer,
        installer_sha256,
        update_dir,
        version,
        parent_pid,
        install_dir,
        main_exe,
        lang_file,
        created_at,
    })
}

/// 解析语言包中指定 `[section]` 下的键值对。
pub fn parse_lang_section(text: &str, target_section: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut in_section = false;
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('[') {
            if let Some(name) = rest.strip_suffix(']') {
                in_section = name.trim().eq_ignore_ascii_case(target_section);
            }
            continue;
        }
        if !in_section {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim();
            if !key.is_empty() {
                out.insert(key.to_string(), value.trim().to_string());
            }
        }
    }
    out
}

/// 替换文案中的字面 `\n` 与 `{name}` 占位符。
pub fn format_template(template: &str, vars: &[(&str, &str)]) -> String {
    let mut out = template.replace("\\n", "\n");
    for (k, v) in vars {
        let placeholder = format!("{{{k}}}");
        out = out.replace(&placeholder, v);
    }
    out
}

fn is_safe_lang_id(name: &str) -> bool {
    if name.is_empty() || name.contains(['/', '\\', ':', '\0']) {
        return false;
    }
    let mut comps = Path::new(name).components();
    matches!(
        (comps.next(), comps.next()),
        (Some(Component::Normal(_)), None)
    )
}

fn read_lang_code(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let meta = parse_lang_section(&text, "meta");
    for (k, v) in meta {
        if k.eq_ignore_ascii_case("languagecode") && !v.trim().is_empty() {
            return Some(v.trim().to_string());
        }
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_string)
}

/// 按 FontFox 的系统语言回退规则定位语言包路径。
pub fn resolve_lang_file(
    lang_dir: &Path,
    configured_lang: &str,
    system_locale: &str,
) -> Option<PathBuf> {
    let configured = configured_lang.trim();
    if !configured.is_empty()
        && !configured.eq_ignore_ascii_case("system")
        && is_safe_lang_id(configured)
    {
        let direct = lang_dir.join(format!("{configured}.ini"));
        if direct.is_file() {
            return Some(direct);
        }
    }

    let entries = std::fs::read_dir(lang_dir).ok()?;
    let mut packs: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_ini = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("ini"))
            .unwrap_or(false);
        if !is_ini {
            continue;
        }
        if let Some(code) = read_lang_code(&path) {
            packs.push((code, path));
        }
    }
    if packs.is_empty() {
        return None;
    }

    let find_code = |target: &str| -> Option<PathBuf> {
        packs
            .iter()
            .find(|(code, _)| code.eq_ignore_ascii_case(target))
            .map(|(_, p)| p.clone())
    };

    let normalized = system_locale.trim().replace('_', "-");
    if !normalized.is_empty() {
        if let Some(hit) = find_code(&normalized) {
            return Some(hit);
        }
        let lower = normalized.to_ascii_lowercase();
        if lower == "zh" || lower.starts_with("zh-") {
            let zh_fallback = if lower.contains("hans")
                || lower.ends_with("-cn")
                || lower.ends_with("-sg")
                || lower.ends_with("-my")
            {
                "zh-CN"
            } else if lower.ends_with("-hk") || lower.ends_with("-mo") {
                "zh-HK"
            } else if lower.ends_with("-tw") || lower.contains("hant") {
                "zh-TW"
            } else {
                "zh-HK"
            };
            if let Some(hit) = find_code(zh_fallback) {
                return Some(hit);
            }
        }
        let primary = normalized.split('-').next().unwrap_or("");
        if !primary.is_empty() {
            if let Some((_, p)) = packs.iter().find(|(code, _)| {
                code.split('-')
                    .next()
                    .map(|p0| p0.eq_ignore_ascii_case(primary))
                    .unwrap_or(false)
            }) {
                return Some(p.clone());
            }
        }
    }

    find_code("en-US")
        .or_else(|| find_code("zh-CN"))
        .or_else(|| Some(packs[0].1.clone()))
}

/// 读取 `%USERPROFILE%\.FontFox\config.ini` 中的语言设置（供手动运行拦截时定位文案）。
#[allow(dead_code)]
pub fn read_user_lang() -> String {
    let profile = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .unwrap_or_else(|| std::ffi::OsString::from(r"C:\"));
    let path = PathBuf::from(profile).join(".FontFox").join("config.ini");
    let Ok(text) = std::fs::read_to_string(path) else {
        return "system".to_string();
    };
    for raw in text.strip_prefix('\u{FEFF}').unwrap_or(&text).lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('[') || line.starts_with(';') || line.starts_with('#')
        {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim().eq_ignore_ascii_case("Language") {
                return v.trim().to_string();
            }
        }
    }
    "system".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fontfox-elevator-test-{name}-{}-{}",
            std::process::id(),
            now_unix_secs()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn token_is_32_hex_chars_and_unique() {
        let a = generate_token();
        let b = generate_token();
        assert_eq!(a.len(), 32);
        assert!(is_valid_token_format(&a));
        assert_ne!(a, b);
    }

    #[test]
    fn validates_version_and_download_origins() {
        assert!(is_valid_version("1201"));
        assert!(is_valid_version("1201.2.3"));
        assert!(!is_valid_version(""));
        assert!(!is_valid_version("../evil"));
        assert!(!is_valid_version("1201..2"));
        assert!(is_valid_download_url(
            "https://github.com/AomiRaku/font-fox/releases/download/v1201/FontFox_1201_x64.exe"
        ));
        assert!(is_valid_download_url(
            "https://v4.gh-proxy.org/https://github.com/AomiRaku/font-fox/releases/download/v1201/FontFox_1201_x64.exe"
        ));
        assert!(is_valid_download_url(
            "https://gh-proxy.org/https://github.com/AomiRaku/font-fox/releases/download/v1201/FontFox_1201_x64.exe"
        ));
        assert!(is_valid_download_url(
            "https://v6.gh-proxy.org/https://github.com/AomiRaku/font-fox/releases/download/v1201/FontFox_1201_x64.exe"
        ));
        assert!(!is_valid_download_url("https://evil.example/FontFox.exe"));

        let (direct, mirror) = release_api_urls_for_download(
            "https://v4.gh-proxy.org/https://github.com/AomiRaku/font-fox/releases/download/v1201/FontFox_1201_x64.exe",
            "1201",
        );
        assert_eq!(
            direct,
            "https://api.github.com/repos/AomiRaku/font-fox/releases/tags/v1201"
        );
        assert_eq!(
            mirror.as_deref(),
            Some("https://v4.gh-proxy.org/https://api.github.com/repos/AomiRaku/font-fox/releases/tags/v1201")
        );
        let (_, no_mirror) = release_api_urls_for_download(
            "https://github.com/AomiRaku/font-fox/releases/download/v1201/FontFox_1201_x64.exe",
            "1201",
        );
        assert!(no_mirror.is_none());
    }

    #[test]
    fn extracts_sha256_digest_from_github_release_json() {
        let sample = r#"{
          "tag_name": "v1201",
          "body": "Notes mentioning \"assets\" and \"digest\": \"sha256:0000\"",
          "assets": [
            {
              "name": "other.zip",
              "uploader": { "login": "bot", "name": "FontFox_1201_x64.exe" },
              "digest": "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
            },
            {
              "name": "FontFox_1201_x64.exe",
              "size": 15000000,
              "uploader": { "login": "AomiRaku", "id": 1 },
              "digest": "sha256:DC8586EFCFDDE7121C7FA7922F9C500000000000000000000000000000000001"
            }
          ]
        }"#;
        assert_eq!(
            extract_asset_sha256_from_release_json(sample, "FontFox_1201_x64.exe").unwrap(),
            "dc8586efcfdde7121c7fa7922f9c500000000000000000000000000000000001"
        );
        assert!(extract_asset_sha256_from_release_json(sample, "Missing.exe").is_err());

        let no_digest = r#"{"assets":[{"name":"FontFox_1201_x64.exe","digest":null}]}"#;
        assert!(extract_asset_sha256_from_release_json(no_digest, "FontFox_1201_x64.exe").is_err());
    }

    #[test]
    fn download_and_install_sessions_roundtrip_and_consume() {
        let root = temp_dir("roundtrip");
        let install_dir = root.join("app");
        std::fs::create_dir_all(&install_dir).unwrap();

        // Download session
        let dl_path = root.join("dl.session");
        let dl_token = generate_token();
        let dl_session = ElevatorSession {
            mode: ElevatorMode::Download,
            token: dl_token.clone(),
            download_url: "https://github.com/AomiRaku/font-fox/releases/download/v1201/FontFox_1201_x64.exe".to_string(),
            installer: PathBuf::new(),
            installer_sha256: String::new(),
            update_dir: root.clone(),
            version: "1201".to_string(),
            parent_pid: 4321,
            install_dir: install_dir.clone(),
            main_exe: install_dir.join("fontfox.exe"),
            lang_file: None,
            created_at: now_unix_secs(),
        };
        write_session(&dl_path, &dl_session).unwrap();
        let loaded_dl = read_and_consume_session(&dl_path, &dl_token).unwrap();
        assert_eq!(loaded_dl.mode, ElevatorMode::Download);
        assert_eq!(loaded_dl.version, "1201");
        assert!(loaded_dl.download_url.starts_with("https://"));
        assert!(!dl_path.exists());

        // Install session
        let installer = root.join("FontFox_1201_x64.exe");
        std::fs::write(&installer, b"MZ\x90\x00dummy").unwrap();
        let inst_path = root.join("inst.session");
        let inst_token = generate_token();
        let inst_session = ElevatorSession {
            mode: ElevatorMode::Install,
            token: inst_token.clone(),
            download_url: String::new(),
            installer: installer.clone(),
            installer_sha256: sha256_file_hex(&installer).unwrap(),
            update_dir: root.clone(),
            version: "1201".to_string(),
            parent_pid: 4321,
            install_dir: install_dir.clone(),
            main_exe: install_dir.join("fontfox.exe"),
            lang_file: None,
            created_at: now_unix_secs(),
        };
        write_session(&inst_path, &inst_session).unwrap();
        let loaded_inst = read_and_consume_session(&inst_path, &inst_token).unwrap();
        assert_eq!(loaded_inst.mode, ElevatorMode::Install);
        assert_eq!(loaded_inst.parent_pid, 4321);
        assert!(!inst_path.exists());
        assert_eq!(
            read_and_consume_session(&inst_path, &inst_token),
            Err(SessionError::Missing)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_wrong_token_expired_insecure_url_and_foreign_file() {
        let root = temp_dir("rejects");
        let install_dir = root.join("app");
        std::fs::create_dir_all(&install_dir).unwrap();
        let installer = root.join("FontFox_1201_x64.exe");
        std::fs::write(&installer, b"MZ\x90\x00dummy").unwrap();

        let foreign = root.join("keep.txt");
        std::fs::write(&foreign, "user data").unwrap();
        assert_eq!(
            read_and_consume_session(&foreign, "0123456789abcdef0123456789abcdef"),
            Err(SessionError::Invalid)
        );
        assert!(foreign.exists());

        let token = generate_token();
        let mut session = ElevatorSession {
            mode: ElevatorMode::Install,
            token: token.clone(),
            download_url: String::new(),
            installer: installer.clone(),
            installer_sha256: sha256_file_hex(&installer).unwrap(),
            update_dir: root.clone(),
            version: "1201".to_string(),
            parent_pid: 1,
            install_dir: install_dir.clone(),
            main_exe: install_dir.join("fontfox.exe"),
            lang_file: None,
            created_at: now_unix_secs(),
        };

        let s1 = root.join("s1.session");
        write_session(&s1, &session).unwrap();
        assert_eq!(
            read_and_consume_session(&s1, "ffffffffffffffffffffffffffffffff"),
            Err(SessionError::TokenMismatch)
        );
        assert!(!s1.exists());

        let s2 = root.join("s2.session");
        session.created_at = now_unix_secs().saturating_sub(SESSION_TTL_SECS + 120);
        write_session(&s2, &session).unwrap();
        assert_eq!(
            read_and_consume_session(&s2, &token),
            Err(SessionError::Expired)
        );

        let s3 = root.join("s3.session");
        session.mode = ElevatorMode::Download;
        session.created_at = now_unix_secs();
        session.download_url = "http://insecure.example/test.exe".to_string();
        write_session(&s3, &session).unwrap();
        assert_eq!(
            read_and_consume_session(&s3, &token),
            Err(SessionError::Invalid)
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_elevator_section_and_formats_templates() {
        let ini = "[meta]\nLanguageCode=zh-CN\n[elevator]\ntitle=FontFox Elevator\nupdating=正在更新至 FontFox v{version}\\n请稍候\n";
        let map = parse_lang_section(ini, "elevator");
        assert_eq!(
            map.get("title").map(String::as_str),
            Some("FontFox Elevator")
        );
        let formatted = format_template(map.get("updating").unwrap(), &[("version", "1201")]);
        assert_eq!(formatted, "正在更新至 FontFox v1201\n请稍候");
    }
}
