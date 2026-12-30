// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 前后端共享的数据模型。

use serde::{Deserialize, Serialize};

/// 字体注册表所在的作用域。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// `HKEY_LOCAL_MACHINE\...\Fonts`，随系统分发或安装到系统字体目录。
    System,
    /// `HKEY_CURRENT_USER\...\Fonts`，仅当前用户可见。
    User,
}

impl Scope {
    pub fn as_str(self) -> &'static str {
        match self {
            Scope::System => "system",
            Scope::User => "user",
        }
    }
}

/// 保护原因，前端据此渲染不同的标记与 tooltip 文案。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Protection {
    /// 未受保护，可以删除。
    None,
    /// 命中内置的 Windows 系统字体保护清单。
    System,
    /// 命中内置的“Windows 内置字体补充清单”。
    Core,
    /// `.fon` / `.fnt` 光栅字体，删除会破坏系统界面。
    Raster,
    /// 注册在 HKCU，但文件位于 `%WINDIR%\Fonts`，实际是共享的系统文件。
    SharedSystemFile,
}

impl Protection {
    pub fn is_protected(self) -> bool {
        !matches!(self, Protection::None)
    }
}

/// 可变字体的一个可调轴。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FontAxis {
    /// 四字符轴标签，例如 `wght` / `wdth`。
    pub tag: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
}
/// 一条字体记录 = 一个注册表值 + 它指向的字体文件。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontEntry {
    /// 稳定 id：`{scope}:{valueName 小写}`。
    pub id: String,
    /// 注册表值名原文，例如 `Microsoft YaHei & Microsoft YaHei UI (TrueType)`。
    pub value_name: String,
    /// 去掉 `(TrueType)` 等后缀的注册表展示名。
    pub display_name: String,
    /// 字体家族名（来自 `name` 表，缺失时回退到注册表名）。
    pub family: String,
    /// 样式 / 子家族名。
    pub style: String,
    /// 完整名称。
    pub full_name: String,
    /// 主语言：中文 / 日文 / 英语 …（列表「语言」列显示这个）。
    pub language: String,
    /// 依据字形覆盖算出的全部语言，按常见度排序。
    pub languages: Vec<String>,
    /// 可变字体（含 fvar 表）。
    pub variable: bool,
    /// 可变字体 `wght` 轴下限（非可变字体为 0）。
    pub weight_min: u16,
    /// 可变字体 `wght` 轴上限（非可变字体为 0）。
    pub weight_max: u16,
    /// 等宽字体。
    pub monospace: bool,
    /// 含连字特性（GSUB 的 liga / clig）。
    pub ligatures: bool,
    /// 含 TrueType hinting 表（fpgm / prep / cvt）。
    #[serde(default)]
    pub hinting: bool,
    /// OpenType 排版与高级特性键列表。
    #[serde(default)]
    pub layout_features: Vec<String>,
    /// 可变字体的全部可调轴。
    #[serde(default)]
    pub axes: Vec<FontAxis>,
    /// TTC 文件中匹配到的 face 索引（非 TTC 为 0）。
    #[serde(default)]
    pub face_index: u32,
    pub scope: Scope,
    pub file_name: String,
    /// 解析后的绝对路径（`\` 分隔）。
    pub path: String,
    /// 字体文件是否仍然存在；false 表示注册表残留。
    pub exists: bool,
    /// 文件字节数，文件不存在时为 0。
    pub size: u64,
    /// 安装时间（Unix 秒，优先文件创建时间，读不到时回退修改时间，仍失败为 0）。
    pub added_at: u64,
    /// 文件创建时间（Unix 秒）；读不到时为 0。
    #[serde(default)]
    pub created_at: u64,
    /// 文件修改时间（Unix 秒）；读不到时为 0。
    #[serde(default)]
    pub modified_at: u64,
    /// `TrueType` / `OpenType` / `TrueType Collection` / `Raster` / `Unknown`。
    pub format: String,
    /// 轮廓类型：`TrueType` / `PostScript` / `Bitmap` / `SVG` / `Raster` / 空串。
    #[serde(default)]
    pub outline: String,
    /// 是否包含数字签名（`DSIG` 表或 TTC v2.0 签名）。
    #[serde(default)]
    pub signed: bool,
    /// 该文件内所有 face 的家族名（TTC 会有多个）。
    pub families: Vec<String>,
    pub protected: bool,
    pub protection: Protection,
    /// 是否被列在 `Font Management\Inactive Fonts` 中。
    pub hidden: bool,
    /// 删除是否需要管理员权限。
    pub requires_elevation: bool,
    /// 字体 `name` 表中的版本号。
    pub version: String,
    /// 字体 `name` 表中的版权信息。
    pub copyright: String,
}

/// `list_fonts` 的返回体。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontListPayload {
    pub fonts: Vec<FontEntry>,
    pub locked_files: Vec<String>,
}

/// 隐藏 / 显示操作的结果。
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenPath {
    pub id: String,
    pub path: String,
    pub file_name: String,
    pub exists: bool,
    pub size: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HiddenReport {
    pub changed: usize,
    pub errors: Vec<String>,
    /// 动态模式下字体文件移动后的新路径。
    pub paths: Vec<HiddenPath>,
}

/// 单条删除结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteItem {
    pub id: String,
    pub family: String,
    /// 注册表值是否被移除。
    pub registry_removed: bool,
    /// 字体文件是否被删除。
    pub file_removed: bool,
    /// 文件被 GDI / 其它进程锁定，已登记到待清理清单。
    pub file_locked: bool,
    pub error: Option<String>,
}

/// `delete_fonts` 的返回体。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteReport {
    pub items: Vec<DeleteItem>,
    /// 是否因为缺少管理员权限而没有执行任何删除。
    pub elevation_required: bool,
    /// 用户在 UAC 提示处取消。
    pub cancelled: bool,
    pub removed_count: usize,
    pub locked_count: usize,
    pub errors: Vec<String>,
}

/// 用户偏好，对应 `%USERPROFILE%\.FontFox\config.ini`。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub view_mode: String,
    /// 预览文字：只存在于本次会话，不持久化（启动时为空）。
    pub preview_text: String,
    pub theme: String,
    /// 字体查看器主题是否跟随主程序。
    #[serde(default = "default_true")]
    pub viewer_follow_theme: bool,
    /// 字体查看器独立主题模式（关闭跟随时生效）。
    #[serde(default = "default_theme")]
    pub viewer_theme: String,
    /// 字体查看器侧栏上次展开状态。
    #[serde(default)]
    pub viewer_sidebar_open: bool,
    /// 界面语言：`system` 表示跟随系统，其余为语言文件名（如 `zh-cn`）。
    pub language: String,
    /// 是否在主程序列表、筛选与分组中显示 Windows 系统点阵字体（`.fon`）。
    #[serde(default)]
    pub show_raster_fonts: bool,
    /// 是否禁用 Windows 资源管理器的字体文件图标缩略图。
    #[serde(default)]
    pub disable_font_thumbnails: bool,
    /// 启动与打开关于页时是否自动检查更新。
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    /// 软件更新源：`github`、`mirror1`、`mirror2` 或 `mirror3`。
    #[serde(default = "default_update_source")]
    pub update_source: String,
    /// 启动更新弹窗当日取消记录（本地日期 `YYYY-MM-DD`，空串表示未记录）。
    #[serde(default)]
    pub update_dismissed_date: String,
    /// 右侧详情面板是否展开。
    #[serde(default = "default_true")]
    pub detail_open: bool,
    /// 紧凑列表模式下选中 / 取消选择时是否自动显示 / 隐藏侧栏。
    #[serde(default)]
    pub auto_detail: bool,
    /// 双击列表内字体时是否先显示详情面板（已显示时再双击打开字体）。
    #[serde(default)]
    pub dbl_click_show_detail: bool,
    /// 主窗口拖放文件执行的操作：`none`、`install` 或 `view`。
    #[serde(default = "default_drop_action")]
    pub drop_action: String,
    /// 是否持久启用开发者工具快捷键。
    #[serde(default)]
    pub dev_tools: bool,
    /// 字体列表行是否显示悬停底色。
    #[serde(default)]
    pub row_hover: bool,
    /// 字体列表行是否显示深浅交错底色。
    #[serde(default = "default_true")]
    pub row_stripes: bool,
    /// Mica 模式：off / sidebar / full。
    #[serde(default = "default_mica_mode")]
    pub mica_mode: String,
    /// 字体禁用方式：`windows`（Inactive Fonts）或 `dynamic`（注销 + 隔离文件）。
    #[serde(default = "default_disable_mode")]
    pub disable_mode: String,
    /// 下次启动时要切换到的禁用方式；空串表示没有待应用变更。
    #[serde(default)]
    pub disable_mode_next: String,
    /// 是否已完成首次使用指引。
    #[serde(default)]
    pub onboarding_done: bool,
}

fn default_mica_mode() -> String {
    "sidebar".to_string()
}

fn default_disable_mode() -> String {
    "dynamic".to_string()
}

fn default_update_source() -> String {
    "github".to_string()
}

fn default_drop_action() -> String {
    "install".to_string()
}

fn default_theme() -> String {
    "system".to_string()
}

fn default_true() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            view_mode: "preview".to_string(),
            preview_text: String::new(),
            theme: default_theme(),
            viewer_follow_theme: true,
            viewer_theme: default_theme(),
            viewer_sidebar_open: false,
            disable_mode: default_disable_mode(),
            disable_mode_next: String::new(),
            language: "system".to_string(),
            show_raster_fonts: false,
            disable_font_thumbnails: false,
            auto_check_updates: true,
            update_source: default_update_source(),
            update_dismissed_date: String::new(),
            detail_open: true,
            auto_detail: false,
            dbl_click_show_detail: false,
            drop_action: default_drop_action(),
            dev_tools: false,
            row_hover: false,
            row_stripes: true,
            mica_mode: default_mica_mode(),
            onboarding_done: false,
        }
    }
}

/// 删除时文件被锁定、等待下次启动Retry的条目。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDelete {
    pub path: String,
    pub label: String,
}
