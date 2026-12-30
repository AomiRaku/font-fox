# FontFox 架构说明

本文描述当前的实现结构：模块职责、进程模型、IPC 契约与关键机制。界面规范见
[ui-spec.md](ui-spec.md)，构建、数据落点与边界见 [development.md](development.md)。

## 运行形态

- 四个解耦的可执行程序（其中主程序、安装模块与查看器为 Tauri v2 应用，共用核心库 `fontfox_lib`、前端资源与 `lang/*.ini`；自动更新模块为纯 Win32 原生程序，同样读取 `lang/*.ini`）：
  - `fontfox.exe`：主程序，单窗口（`main`，`index.html`），使用可控原生文件拖放目标（按设置项 `DropAction` 切换「无操作 / 安装字体 / 查看字体」，「无操作」或存在模态弹窗时返回 `DROPEFFECT_NONE` 显示系统禁用光标；导航栏字体单排序使用指针事件实现，不与系统文件拖放冲突）；在侧栏已显示时双击字体行会以单文件模式唤起 `fontfox-viewer.exe`；缺少安装程序或查看器时仍可独立运行。
  - `fontfox-installer.exe`：独立字体安装模块，单窗口（`installer`，`installer.html`），启用原生拖放并保持单实例；可由主程序「更多 → 安装字体」、主窗口拖入文件/文件夹或字体查看器「安装」按钮唤起，也可单独运行或将字体文件/文件夹拖到该 exe 上直接启动。重复启动携带路径时通过临时交接文件与命名事件 `Local\FontFoxInstallerOpenPaths` 转发给已有实例并前置窗口。无初始路径手动启动时，安装完成或取消安装后留在主页；启动时已携带待安装路径时，报错确认后、取消安装时或安装完成点击「完成」后直接退出。有字体安装成功时通过命名事件 `Local\FontFoxInstallDone` 即时通知主程序重新扫描。
  - `fontfox-viewer.exe`：独立字体查看器模块，单窗口（`viewer`，`viewer.html`），启用原生拖放且允许独立多窗口运行；可由主程序双击字体行或拖放（当「拖放文件功能」设为「查看字体」时）唤起，也可单独运行、通过系统文件关联或命令行传入字体文件/文件夹路径直接预览。支持 `.ttf` / `.otf` / `.ttc` / `.otc` / `.fon` / `.fnt` 以及 `.woff` / `.woff2` 网页字体，结合当前目录（单层）字体浏览与详情侧栏，桌面字体可直接点击「安装」转交 `fontfox-installer.exe`。
  - `fontfox-elevator.exe`：自动更新模块（FontFox Elevator），纯 Win32 原生窗口，不依赖 WebView2 与 Tauri 运行时，**禁止手动运行**。主程序负责检查更新，用户点击「下载更新」后由主程序以普通权限启动 `fontfox-elevator.exe` 独立窗口执行下载（WinHTTP，遵循系统代理与环境变量代理），下载期间主程序可正常使用；下载完成后提示「更新下载完成，重新启动 FontFox 安装。」并提供「重新启动」按钮；点击「重新启动」后暂存副本到 `%USERPROFILE%\.FontFox\update\` 并写入一次性安装会话，以 `ShellExecuteExW` + `runas` 单次提权接管安装阶段，礼貌关闭主程序、等待安装目录内 FontFox 进程退出、以 `/S /UPDATE /D=<安装目录>` 静默覆盖安装，随后通过桌面外壳令牌以普通用户权限重新启动 `fontfox.exe`。手动直接运行则弹出原生提示框并退出。
- 前端不直接触达文件系统或注册表，一切系统操作都通过 IPC 命令。
- 删除系统作用域字体（`fontfox.exe`）或将字体安装为系统字体（`fontfox-installer.exe`）时，各自用 `ShellExecuteExW` + `runas` 拉起自身的一个**无窗口子进程**完成系统目录与 `HKLM` 写入；安装应用更新时由普通权限的 `fontfox-elevator.exe` 在用户点击「重新启动」后提权拉起暂存副本完成静默覆盖安装；其余操作全部在普通权限下进行。
- 应用清单为 `asInvoker`；安装器是 NSIS 机器级安装，安装与卸载需要管理员权限，同时打包 `fontfox.exe`、`fontfox-installer.exe`、`fontfox-viewer.exe` 与 `fontfox-elevator.exe`。

## 模块

### 前端

| 路径 | 职责 |
| --- | --- |
| `src/main.ts` | 应用入口：状态、渲染编排、事件绑定、启动流程 |
| `src/list.ts` | 虚拟列表（行高、偏移、可见区间、滚动锚定） |
| `src/rows.ts` | 行 DOM：字体行、宫格卡片行、字族行、分组带 |
| `src/detail.ts` | 右侧侧栏（单字体 / 字族 / 多选 / 空态，含可变字体全部轴滑块） |
| `src/filtermenu.ts` | 筛选菜单（分类 tab + 选项面板 + 清除筛选） |
| `src/contextmenu.ts` | 右键菜单与二级菜单（「添加到字体单」） |
| `src/dropdown.ts` | 自定义下拉框 |
| `src/scrollbar.ts` | 悬浮滚动条（不占轨道、可拖动、可常驻） |
| `src/marquee.ts` | 超长单行文本动态柔边裁切与往复滚动（UI 类自动循环、项目类仅选中循环、滚到头隐藏柔边） |
| `src/guide.ts` | 首次使用分步指引（SVG 镂空聚光灯、锚定卡片定位、窗口缩放追踪与键盘导航） |
| `src/installer-app.ts` | 独立安装程序入口（`installer.html`）：主题、Mica、语言包、窗控与原生拖放桥接 |
| `src/install.ts` | 字体安装向导界面（拖放区 + 来源选择、确认清单、高级选项、安装进度、重复/异常/取消交互、完成与详情） |
| `src/viewer-app.ts` | 独立字体查看器入口（`viewer.html`）：主题、Mica、语言包、窗控、右键复制/输入菜单与原生拖放桥接 |
| `src/viewer.ts` | 字体查看器界面：多字号不换行瀑布预览、可变字体轴浮层、TTC/OTC 样式切换、同层目录浏览与可隐藏侧栏 |
| `src/preview.ts` | 预览样字缓存：请求 Rust 栅格化的 PNG（data URL），供行与侧栏贴图 |
| `src/i18n.ts` | 语言包载入、`t()` 插值、静态文案替换 |
| `src/icons.ts` | SVG 图标注册、归一化（`currentColor`、去 id、展开 style） |
| `src/api.ts` | IPC 封装与错误文本化 |
| `src/types.ts` | 前后端共享的数据结构 |

### Rust

| 路径 | 职责 |
| --- | --- |
| `src-tauri/src/main.rs` | 主程序（`fontfox.exe`）入口；无窗口 CLI 模式：`--set-associations`（安装时关联选定格式）、`--clear-associations`（卸载时清理文件关联与缩略图覆写）、`--restore-fonts`（卸载前恢复停用字体） |
| `src-tauri/src/bin/fontfox-installer.rs` | 独立安装模块（`fontfox-installer.exe`）入口；单实例激活、`--fontfox-elevated-install` 提权工作进程 |
| `src-tauri/src/bin/fontfox-viewer.rs` | 独立字体查看器（`fontfox-viewer.exe`）入口 |
| `src-tauri/src/bin/fontfox-elevator.rs` | 自动更新模块（`fontfox-elevator.exe`）纯 Win32 原生入口：禁止手动运行、WinHTTP 独立下载、下载完成重启提示、单次 UAC 提权接管、进程等待、静默安装、失败重试 / 手动安装兜底、普通用户权限重启主程序 |
| `src-tauri/src/elevator.rs` | FontFox Elevator 一次性交接会话协议（下载 / 安装双模式）、随机令牌生成、校验消费、中国大陆地区/时区环境检测与语言包解析（主程序与 Elevator 共用） |
| `src-tauri/src/lib.rs` | 主程序、安装程序与查看器的 Tauri 构建、动态窗口创建、插件与命令注册、启动时重试待清理文件、监听系统主题 |
| `src-tauri/src/commands.rs` | 全部 IPC 命令实现 |
| `src-tauri/src/model.rs` | 数据模型与序列化 |
| `src-tauri/src/enumerate.rs` | 注册表枚举 → `FontEntry`，含文件元数据、跨作用域与同作用域同文件同 face 去重、保护判定与安装时间 |
| `src-tauri/src/parse.rs` | `ttf-parser` 读取 `name` / `fvar` / `GSUB`，TTC face 匹配，支持解压后的 WOFF/WOFF2 字节流、`.fon` 与 BMFont `.fnt` 元信息 |
| `src-tauri/src/raster.rs` | Windows `.fon`（NE / PE `RT_FONT` 容器）点阵及折线矢量字体的解析、元信息提取与预览栅格化 |
| `src-tauri/src/bmfont.rs` | AngelCode BMFont（`.fnt`，二进制 `BMF\x03` / 文本 / XML）解析、元信息提取与同目录 PNG 图集预览栅格化 |
| `src-tauri/src/webfont.rs` | WOFF 1.0（zlib）与 WOFF 2.0（Brotli + glyf/loca/hmtx 还原）纯 Rust 解码，产出标准 SFNT 字节供解析与栅格化 |
| `src-tauri/src/viewer.rs` | 字体查看器：文件/文件夹原生选择、单层目录扫描与自然排序、单字体及多 face 详情解析、拉起查看器 |
| `src-tauri/src/langs.rs` | 按字形覆盖判定语言 |
| `src-tauri/src/system_fonts.rs` | 系统字体保护清单与 `core_fonts.json` 匹配 |
| `src-tauri/src/ownership.rs` | 文件所有者判定（TrustedInstaller / SYSTEM） |
| `src-tauri/src/registry.rs` | 注册表读写、字体目录、`Inactive Fonts`、提权检测 |
| `src-tauri/src/inactive.rs` | `Inactive Fonts` 读写与比对（Windows 基础模式） |
| `src-tauri/src/mode.rs` | 动态安装卸载模式：注销注册表值 + 隔离文件，维护 `disabled.json` |
| `src-tauri/src/preview.rs` | 预览样字栅格化：cmap 映射、symbol 字体取样、PNG 编码与结果缓存 |
| `src-tauri/src/delete.rs` | 删除、待清理清单、提权子进程入口 |
| `src-tauri/src/export.rs` | 字体导出：原生保存/选择文件夹对话框、文件名清洗与重名处理 |
| `src-tauri/src/install.rs` | 字体安装：原生文件/文件夹选择、目录递归扫描与元数据解析、重复检测、用户/系统字体安装与单次 UAC 提权工作进程 |
| `src-tauri/src/elevation.rs` | 提权拉起自身子进程 |
| `src-tauri/src/file_drop.rs` | 主窗口可控 Win32 OLE `IDropTarget`：按启用标志切换 `DROPEFFECT_COPY` / `DROPEFFECT_NONE`，并在拖入/离开/松手时向前端发送 `main-file-drop` 事件 |
| `src-tauri/src/file_assoc.rs` | 字体查看器当前用户（`HKCU`）文件关联：注册/取消 `.ttf / .otf / .ttc / .otc / .woff / .woff2 / .fon / .fnt` 的 ProgID、`OpenWithProgids` 与 `RegisteredApplications`，写入内嵌于 `fontfox-viewer.exe` 的自定义格式图标并保留资源管理器缩略图预览扩展，调用 `SHChangeNotify` 刷新 |
| `src-tauri/src/fontchange.rs` | `WM_FONTCHANGE` 广播（后台线程） |
| `src-tauri/src/config.rs` | `config.ini` 解析与原子写 |
| `src-tauri/src/settings.rs` | 设置校验（枚举值、默认值） |
| `src-tauri/src/library.rs` | `library.json` 读写（收藏 / 字体单） |
| `src-tauri/src/i18n.rs` | 外挂语言包解析（`section.key`） |
| `src-tauri/src/theme.rs` | 读取系统应用明暗并后台监听系统明暗与 `config.ini` 共享设置（`Theme`、`ViewerTheme`、`ViewerFollowTheme`、`ViewerSidebarOpen`、`RowHover`、`AutoCheckUpdates`、`UpdateSource`）变化，分别推送对应事件实现多窗口同步 |
| `src-tauri/src/mica.rs` | Windows 11 Mica 支持检测与窗口效果控制 |
| `src-tauri/src/restore_dialog.rs` | 卸载恢复失败时的原生重试对话框 |
| `src-tauri/src/update.rs` | 版本检查、Release 日志与拉起 FontFox Elevator 下载会话 |
| `src-tauri/build.rs` | 编译期复制 `langBuild/*.ini` 到 `target/<profile>/lang/`，并删除目标目录中的过期语言文件 |

## IPC 命令

| 命令 | 入参 | 返回 |
| --- | --- | --- |
| `list_fonts` | — | `{ fonts, lockedFiles }`（详情字段 `families/version/copyright` 置空，按需取） |
| `font_extras` | `ids` | `[{ id, families, version, copyright }]` |
| `render_preview` | `path, faceIndex?, text, size, color, dpr, maxWidth?, maxHeight?, clipWidth?, weight?, axes?, fresh?, fallback?` | PNG data URL；缺字且不允许回退时抛 `NO_GLYPHS`，无矢量轮廓抛 `NO_VECTOR_OUTLINES`；传入 `maxWidth` 时按词/字折行（传入 `maxHeight` 时按高度上限截断行数），单行模式传入 `clipWidth` 时仅栅格化可视宽度内字形 |
| `set_fonts_hidden` | `ids, hidden` | `{ changed, errors, paths }`：动态模式下返回字体移动后的新路径 |
| `delete_fonts` | `ids` | `{ items, elevationRequired, cancelled, removedCount, lockedCount, errors }` |
| `clean_missing` | `ids` | 同上 |
| `export_fonts` | `items, labels` | 导出数量；单文件弹保存窗口，多文件弹文件夹窗口 |
| `launch_installer` | `paths?` | 主程序或查看器拉起同目录 `fontfox-installer.exe`；携带 `paths` 时写入临时 JSON 并通过 `--paths-file` 传入，跳过主页直接扫描进入确认清单 |
| `launch_viewer` | `path?, single?, faceIndex?` | 主程序拉起同目录 `fontfox-viewer.exe`；携带 `path` 时直接打开该字体或文件夹，`single` 为 `true` 时以单文件模式打开指定 `faceIndex` |
| `take_initial_viewer_launch` | — | （查看器）读取并清空命令行传入的初始打开参数（路径、`single` 模式与 `faceIndex`） |
| `pick_viewer_font` | `labels` | （查看器）原生单选字体文件对话框（含 WOFF/WOFF2），返回路径或 `null` |
| `pick_viewer_folder` | `labels` | （查看器）原生单选文件夹对话框，返回目录路径或 `null` |
| `open_viewer_target` | `path, single?, faceIndex?` | （查看器）打开单个字体文件或文件夹；`single` 为 `true` 时仅解析单文件不扫描目录，否则返回所在目录本层字体文件列表与首个字体元信息 |
| `inspect_viewer_font` | `path, faceIndex?` | （查看器）解析指定字体文件及指定 face 的完整元信息（名称、版本、版权、语言、特性、可变轴、TTC 全部 face 列表等） |
| `peek_viewer_font_name` | `path` | （查看器）轻量读取单个字体文件的展示名称（供目录项悬停提示使用） |
| `peek_viewer_font_names` | `paths` | （查看器）批量轻量读取桌面字体文件的展示名称（供目录列表后台填充悬停提示） |
| `set_theme` | `theme` | （查看器）更新主题模式（`system` / `light` / `dark`）并写回 `config.ini`：`ViewerFollowTheme` 为 `true` 时同时更新 `Theme` 与 `ViewerTheme`，否则仅更新 `ViewerTheme`，由 `theme` 监听线程同步至对应运行中窗口 |
| `set_viewer_sidebar_open` | `open` | （查看器）持久化查看器侧栏上次显示 / 隐藏状态（`ViewerSidebarOpen`）至 `config.ini` |
| `set_main_drop_enabled` | `enabled` | （主程序）动态切换主窗口原生文件拖放是否接受文件（关闭时拖放光标为系统禁用态） |
| `viewer_association_status` | — | （主程序 / 查看器）查询字体查看器当前用户文件关联状态（是否全部已关联、是否存在残留项、已关联扩展名、受 `UserChoice` 覆盖的扩展名与受支持扩展名列表） |
| `set_viewer_associations` | `appName` | （主程序 / 查看器）将全部受支持字体格式关联到同目录 `fontfox-viewer.exe`，写入对应格式图标（内嵌于 `fontfox-viewer.exe` 资源 ID `32520..32527`）并保留系统缩略图预览，返回最新状态 |
| `set_viewer_association` | `ext, appName` | （主程序）将单个受支持字体格式关联到同目录 `fontfox-viewer.exe`，写入对应格式图标并保留系统缩略图预览，返回最新状态 |
| `clear_viewer_associations` | — | （主程序）取消全部由 FontFox 写入的字体查看器文件关联并恢复系统默认，返回最新状态 |
| `clear_viewer_association` | `ext` | （主程序）取消单个受支持字体格式由 FontFox 写入的文件关联并恢复系统默认（若已无任何格式关联，同步清理应用注册项），返回最新状态 |
| `set_font_thumbnails_disabled` | `disabled` | （主程序）启用或禁用 Windows 字体文件图标缩略图（同步维护 `FontFox.Viewer.*` 与系统内置字体 ProgID 的 `IExtractImage` 缩略图处理器并写入 `DisableFontThumbnails`），触发 `SHChangeNotify` 即时生效 |
| `open_default_apps_settings` | — | （主程序 / 查看器）通过 `ms-settings:defaultapps` 打开 Windows 默认应用设置页（已注册时直达 FontFox 字体查看器条目） |
| `record_viewer_launch` | — | （查看器）原子递增 `config.ini` 中的 `ViewerLaunchCount` 并返回递增后的启动次数（用于仅在第 3 次启动时触发默认关联提示） |
| `reset_viewer_launch_count` | — | （主程序）将 `config.ini` 中的 `ViewerLaunchCount` 清零（随「重置首次功能指引」触发） |
| `launch_main_app` | — | （查看器）激活已运行的 `fontfox.exe` 主窗口至前台，未运行时启动同目录 `fontfox.exe` |
| `notify_install_done` | — | （安装程序）触发命名事件 `Local\FontFoxInstallDone`，通知正在运行的主程序刷新字体列表 |
| `take_initial_install_paths` | — | （安装程序）读取并清空命令行传入的初始文件/文件夹路径 |
| `pick_install_files` | `labels` | （安装程序）原生多选字体文件对话框，返回选中路径列表或 `null` |
| `pick_install_folder` | `labels` | （安装程序）原生单选文件夹对话框，返回选中目录路径或 `null` |
| `scan_install_sources` | `paths, isFolder` | （安装程序）扫描并解析候选字体列表（名称、样式、版本、大小、格式、目标注册表名等） |
| `scan_dropped_paths` | `paths` | （安装程序）校验拖入路径（仅允许多个文件或单个文件夹）并扫描候选字体 |
| `begin_install_session` | `asSystem` | （安装程序）初始化安装会话；安装为系统字体且未提权时拉起单个提权工作子进程（取消 UAC 返回 `ELEVATION_CANCELLED`） |
| `install_font_item` | `candidate, asSystem, overwrite` | （安装程序）安装单个字体：返回 `installed` / `duplicate`（含已有版本、大小与是否处于停用状态） / `error`；覆盖处于停用状态的字体时同步清理隔离副本/记录与 `Inactive Fonts` 条目以恢复启用 |
| `end_install_session` | `installedCount` | （安装程序）结束安装会话、关闭提权子进程并按需在后台广播 `WM_FONTCHANGE` |
| `get_settings` / `save_settings` | `settings` | 设置结构 |
| `load_library` / `save_library` | `library` | 收藏与字体单 |
| `about` | — | 版本、许可证名称与全文、NOTICE 全文、第三方许可证全文 |
| `app_info` | — | 诊断用：版本、提权状态、待清理清单、受保护字体统计、字体目录 |
| `reveal_path` | `path` | 在资源管理器中定位（系统字体目录走 `shell:Fonts`） |
| `registry_location` | `scope` | 注册表路径（侧栏展示） |
| `system_theme` | — | `light` / `dark`（读 `AppsUseLightTheme`） |
| `reveal_window` | — | 显示并聚焦当前窗口，同时向 Win32 窗口补发 `WM_SIZE` 与重绘通知，确保隐藏初始化的 WebView2 首帧即时提交画面 |
| `mica_supported` | — | 当前系统是否支持 Windows 11 Mica |
| `set_window_mica` | `mode`, `dark` | 应用 Mica（`sidebar` / `full`）或清除 |
| `load_language` | `id` | 解析后的语言包（含 `[meta] LanguageCode`） |
| `list_languages` | — | exe 同级 `lang/*.ini` 的 `{ id, name, code }` 列表 |
| `system_locale` | — | 当前 Windows 用户区域设置（BCP 47，如 `zh-CN`） |
| `update_source_available` | — | 检测系统地区（GeoID 45 / ISO2 `CN`）或系统时区（`China Standard Time`）是否为中国大陆，用于控制「更新来源」设置项显隐 |
| `check_update` | `source` | （主程序 / 查看器）`UpdateInfo \| null`：最新版本、原始 release 正文 |
| `release_notes` | `source`, `version` | 指定版本 Release 的原始正文 |
| `start_update_download` | `source`, `version` | （主程序 / 查看器）写入一次性下载会话并以普通权限拉起 `fontfox-elevator.exe`（已有更新窗口时直接激活前置） |
| `open_devtools` | — | 打开当前窗口 DevTools（需要 tauri `devtools` feature） |
| `open_url` | `url` | 用系统浏览器打开 GitHub HTTPS 链接 |
| `restore_all_fonts` | — | 恢复全部已停用字体；失败返回错误 |
| `move_disabled_to_desktop` | `paths` | 把指定隔离文件移动到桌面，返回成功数量 |
| `move_quarantined_to_desktop` | — | 把隔离目录剩余字体移动到桌面，返回成功数量 |
| `reset_user_data` | — | 删除 `%USERPROFILE%\.FontFox\` 全部内容 |
| `restart_app` | — | 重启应用 |
| `set_disable_mode` | `mode`（`windows` / `dynamic`） | `{ mode, migrated, failed, errors }`；内部完成当前模式恢复 → 切换 → 按目标模式重新停用，任一步失败则回滚并保持当前模式 |
| `reconcile_disabled` | `force?` | `{ extra, missing, reinstalledCount }`：隔离目录多出的文件、清单里丢失的文件、启动对账自动合并恢复的手动重复安装字体数量 |
| `adopt_disabled_files` | `paths` | 收编为禁用记录的数量 |
| `drop_missing_disabled` | `ids` | 移除失效记录的数量 |
| `remove_extra_disabled` | `paths` | 删除隔离目录中未登记文件的数量（仅限隔离目录内） |

错误一律以字符串形式返回，前端 `errorText()` 统一转成可读文案并以「错误」模态弹窗提示。

## 数据流

1. `list_fonts` 并发枚举两个注册表源，解析字体元数据、文件大小与创建时间；动态模式再把
   `disabled.json` 里的隔离字体并进列表（`exists` 指向隔离文件）。
2. 列表接口不返回 `families` / `version` / `copyright`，侧栏显示时用 `font_extras` 补齐。
3. `applyFilter()` 依据搜索词、导航栏视图（全部 / 收藏 / 停用 / 缺失 / 字体单）、筛选条件与排序，
   产出 `state.filtered`。
4. `rebuild()` 按当前分组依据把结果切成桶，再按字族聚合，生成虚拟列表的行模型（分组带 / 字族行 /
   字体行），同时记录 `rowKeys` / `rowHeights` / `rowOffsets` 供滚动与吸顶使用。
5. 滚动时虚拟列表只渲染可视区间；分组带的吸顶标题由 `computePin()` 依据行偏移计算。
6. 预览模式下可见行为每张样字调用一次 `render_preview`（命中缓存则同步贴图），Rust 侧渲染 PNG，
   WebView 不加载字体。

## 分组与吸顶

- 分组依据：不分组 / 启用状态 / 样式类型 / 可修改性 / 安装位置 / 安装时间。
- 不分组时列表完全平铺（不含分组带），排序直接作用于全量结果。
- 分组生效时，每个桶一条分组带；桶内沿用当前排序。
- 吸顶标题与列表内分组带共用 `.group` 结构与 `.group__sign`（加号 / 减号），
  展开状态每次滚动同步。
- 收起被吸顶的分组时，会把该组标题的偏移写回 `scrollTop`，避免内容塌缩后视口跳到下一组。

## 设置与字体单

- `config.ini`：`[general]` 存 `viewMode`、`theme`、`viewerFollowTheme`、`viewerTheme`、`language`、`showRasterFonts`、`disableFontThumbnails`、`detailOpen`、`autoDetail`、`dblClickShowDetail`、`dropAction`、`devTools`、`rowHover`、`rowStripes`、`micaMode`、`disableMode`、`disableModeNext`、`autoCheckUpdates`、`updateSource`、`updateDismissedDate`、`onboardingDone`、`ViewerLaunchCount`（预览文字只在会话内，不写入配置）；`[window]` 存主窗口与字体查看器上次的常规尺寸及最大化状态（`MainWindowWidth`、`MainWindowHeight`、`MainWindowMaximized`、`ViewerWindowWidth`、`ViewerWindowHeight`、`ViewerWindowMaximized`）。
- `library.json`：`favorites`（字体 id 列表）与 `collections`（名称、标记色、字体 id 列表）。
- 偏好改动 350ms 防抖后写入；字体单改动 250ms 防抖后写入；两者都用临时文件 + rename 原子落盘。
- 配置与字体单在 `%USERPROFILE%\.FontFox\`，随用户数据删除；语言包在 exe 同级 `lang/`，随安装目录删除。

## 语言包

- 语言包源目录为 `langBuild/<id>.ini`，`[section]` + `key=value`，`{name}` 为插值占位；`[meta] LanguageCode` 为 BCP 47 代码，用于系统语言匹配。
- 构建期复制到 `target/<profile>/lang/` 并随 `bundle.resources` 打进安装目录。
- 文案中的字面 `\n` 由前端 `t()` 转成换行；只有对话框正文、设置项描述 / 提示等段落元素启用 `white-space: pre-line`，其余单行控件不换行。
- 运行时由 Rust 解析成 `{ "section.key": "文本" }` 交给前端；**没有内置回退**，缺失键会直接
  显示键名，便于发现漏翻。
- 设置默认「使用系统语言」；先精确匹配 `LanguageCode`，简体中文区域回退 `zh-CN`，港澳区域回退 `zh-HK`，繁体区域回退 `zh-TW`，其余 `zh-*` 回退 `zh-HK`，其他语言优先同主语言，再回退 `en-US`，最后 `zh-CN`。

## 构建

- 前端：`vite build` → `dist/`，由 Tauri 打包进应用资源。
- 后端：`cargo build`（debug / release）编译 `fontfox.exe`、`fontfox-installer.exe`、`fontfox-viewer.exe` 与 `fontfox-elevator.exe`，`build.rs` 负责语言包兜底复制；`tools/apply-viewer-icon.ps1` 将 `src-tauri/icons/viewer.ico`（ID `32512`）、`src-tauri/icons/formats/*.ico`（8 个格式图标，ID `32520..32527`）以及 `.otc` / `.woff` / `.woff2` / `.fon` / `.fnt` 的多语言文件类型描述字符串表（`RT_STRING` ID `101..105`，供 `FriendlyTypeName` 跟随 Windows 系统语言解析）一并写入 `fontfox-viewer.exe`，并将 `src-tauri/icons/elevator.ico`（ID `32512`）写入 `fontfox-elevator.exe` 的 Win32 资源（保留各自原清单与版本信息），查看器窗口运行时同步加载 `src-tauri/icons/viewer.png`。
- 安装包：`tauri build` 产出 NSIS（机器级安装），通过 `src-tauri/nsis/installer.nsi` 同时打包与卸载 `fontfox.exe`、`fontfox-installer.exe`、`fontfox-viewer.exe` 和 `fontfox-elevator.exe`（缺少任一模块直接中止打包），并在选择安装目录后提供「关联文件格式」向导页（默认勾选 `.ttf .otf .ttc .otc` 与 `.woff .woff2 .fnt .fon` 两组，`/UPDATE` 更新模式自动跳过以保留现有设置）。主程序与安装模块图标来自 `bundle.icon`，字体查看器及 8 个关联格式图标均内嵌于 `fontfox-viewer.exe`，自动更新模块图标来自 `src-tauri/icons/elevator.ico` 并内嵌于 `fontfox-elevator.exe`，安装器 / 卸载器图标由 `nsis.installerIcon` / `uninstallerIcon` 指定；`installer-hooks.nsh` 负责卸载前清理文件关联与恢复字体、卸载后按「删除应用程序数据」复选框清理 `%USERPROFILE%\.FontFox\`。