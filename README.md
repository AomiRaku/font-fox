<div align="center">
<img src="docs/img/FontFox_Logo.webp"  width="144" height="144" style="display: block; margin: 0 auto;" alt="icon" />

# FontFox 字狐
### 快速流畅且易用的本地字体管理器

Made with ❤️ by 羽梦千景 Raku Inkyetta

[English](README-en.md) | **简体中文** | [日本語](README-ja.md) | [Русский](README-ru.md)



</div>





## 快速开始

下载请点击 [此处](https://github.com/AomiRaku/font-fox/releases/latest) 访问最新发布版页面。

也可从仓库源码自行编译构建。




## 简述

FontFox 是一款 Windows 平台的本地字体管理器，支持**安装**、**浏览**、**预览效果**、**查看详情**、**删除**，以及**快速停用和启用**字体。

安装字体时，可直接选择字体文件，或选择文件夹以**自动识别**其中的全部字体文件。

支持对已安装字体进行**搜索**、**筛选**和**按类型分组显示**，并对受保护的系统字体单独标注。

可**收藏字体**或创建**字体单**，将字体归类以便成组管理与查看，也可一键批量启用或停用字体单内的全部字体。

停用字体默认采用**动态卸载**方式，使 Adobe 等第三方软件尽可能无需重启即可刷新字体列表；同时也提供 **Windows 自带隐藏**方式可选，但该方式对大多数第三方软件无效。

此外，FontFox 支持关联常见字体文件格式，将 **FontFox 字体查看器**设为默认打开方式，替代系统字体查看器，方便快速预览、查看详情与安装字体。

内置**简体中文**、**繁體中文**、**English**、**Français**、**Русский**、**日本語**、**한국어**，默认跟随系统语言。




## 功能

FontFox 包含以下功能：

- 安装字体、浏览和预览字体、收藏字体、查看字体详情、删除字体、快速禁用和启用字体。

- 搜索、筛选、分组查看已安装字体。

- 创建字体单，分类管理字体。

- 检查出缺失了字体文件的字体注册信息。



## 支持的格式

FontFox 字体查看器模块 可作为字体文件的**默认打开方式**，替代 Windows 默认字体查看器，以获取更佳的体验。

支持打开的格式包括：

- `.ttf`  `.otf`  `.ttc`  `.otc` 四种常见的字体格式。
- `.woff`  `.woff2` 两种网页字体格式。
- `.fnt` BMFont 游戏位图字体文件。
- `.fon` Windows 3.x 早期的点阵字体文件。



## 界面截图

![主界面](docs/screenshots/1001.webp)

![主界面](docs/screenshots/1002.webp)

![字体查看器](docs/screenshots/1003.webp)



## 系统版本支持

推荐使用 **Windows 11** ；
最低支持 Windows 10 1809（64 位）。




## 多语言

内置简体中文、English (US)、Français、Русский、日本語、한국어、繁體中文（香港 / 台灣 / 澳門 / 文言）；默认跟随系统语言。语言包存放于软件运行目录 `lang` 文件夹内，可手动添加翻译。




## 开发者

- 目前正在初期快速迭代中，计划与改动较多，暂时不开放 PR。如有问题或建议，可在 Issues 中提出。
- 详细开发文档，请参阅 [FontFox 开发文档](docs/development.md) 。
- 架构相关，请参阅 [FontFox 架构说明](docs/architecture.md) 。
- UI规范相关，请参阅 [FontFox UI 规范](docs/ui-spec.md) 。



## 其他

- 字体管理功能完全本地运行；仅检查更新时会访问网络。

- 本项目以 Tauri + Rust 构建。界面由 WebView2 渲染，无内置浏览器。字体预览由后端 Rust 栅格化，前端不缓存字体。

- 卸载时，若禁用模式处于动态卸载模式，则会恢复所有已停用字体。

- 本项目所有 UI 与功能由我设计，功能代码由我辅助 Gemini 实现。

- 本项目完全免费，采用 [Apache 2.0 协议](LICENSE) ，第三方组件与数据来源见 [NOTICE](NOTICE)。



## 仓库目录结构

```
src/                前端：入口 main.ts、虚拟列表、行渲染、详情、菜单、i18n等
src/assets/icons/   自绘图标扩展目录
src-tauri/src/      Rust：枚举、解析、保护判定、隐藏/删除、提权、设置与字体单存储
src-tauri/src/data/ 系统内置字体清单（system_fonts.json / core_fonts.json）
langBuild/          语言包编辑目录（构建时会复制到 exe 同级 lang/）
docs/               UI 规范、架构说明、开发文档、截图
tools/              语言包复制、第三方许可证生成、设计稿解析脚本
```




## Star History

<a href="https://www.star-history.com/?repos=aomiraku%2Ffont-fox&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=aomiraku/font-fox&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=aomiraku/font-fox&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=aomiraku/font-fox&type=date&legend=top-left" />
 </picture>
</a>

