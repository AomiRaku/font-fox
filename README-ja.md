<div align="center">

<img src="docs/img/FontFox_Logo.webp" width="144" height="144" style="display: block; margin: 0 auto;" alt="icon" />

# FontFox
### 高速で滑らか、使いやすいローカルフォントマネージャ

Made with ❤️ by 羽梦千景 Raku Inkyetta

[English](README-en.md) | [简体中文](README.md) | **日本語** | [Русский](README-ru.md)



</div>



## クイックスタート

最新版は [こちら](https://github.com/AomiRaku/font-fox/releases/latest) のリリースページからダウンロードできます。

また、リポジトリのソースコードから自分でビルドすることも可能です。



## 概要

FontFox は Windows 向けのローカルフォントマネージャです。フォントの**インストール**、**閲覧**、**プレビュー**、**詳細の確認**、**削除**、および**素早い無効化・有効化**に対応しています。

フォントのインストール時には、個別のフォントファイルを選択できるほか、フォルダーを選択して内部のすべてのフォントファイルを**自動検出**することもできます。

インストール済みフォントの**検索**、**フィルタリング**、**種類別のグループ表示**に対応しており、保護されたシステムフォントは個別に明示されます。

**お気に入り**への登録や**コレクション**の作成により、フォントをグループ単位で整理・閲覧でき、コレクション内のすべてのフォントを一括で有効化・無効化することも可能です。

フォントの無効化にはデフォルトで**動的アンインストール**方式を採用しており、Adobe などのサードパーティ製アプリでも、可能な限り再起動なしでフォント一覧を更新できます。また、**Windows 標準の非表示機能**もオプションとして選択できますが、多くのサードパーティ製アプリでは効果がありません。

さらに、主要なフォントファイル形式を関連付けて **FontFox フォントビューアー**を既定のアプリに設定でき、Windows 標準のフォントビューアーの代わりに素早くプレビュー・詳細確認・インストールを行えます。

**简体中文**、**繁體中文**、**English**、**Français**、**Русский**、**日本語**、**한국어**を内蔵しており、デフォルトではシステム言語に従います。



## 主な機能

FontFox には以下の機能が備わっています：

- フォントのインストール、閲覧、プレビュー、お気に入り登録、詳細確認、削除、素早い無効化・有効化。

- インストール済みフォントの検索、フィルタリング、グループ表示。

- コレクションを作成してフォントを分類管理。

- フォントファイルが欠損している登録情報の検出。



## 対応フォーマット

**FontFox フォントビューアー**モジュールは、フォントファイルの**既定のアプリ**として設定でき、Windows 標準のフォントビューアーに代わる快適な閲覧体験を提供します。

開くことができる形式は以下のとおりです：

- `.ttf`、`.otf`、`.ttc`、`.otc`：4 種類の一般的なフォント形式。
- `.woff`、`.woff2`：2 種類の Web フォント形式。
- `.fnt`：BMFont ゲーム用ビットマップフォントファイル。
- `.fon`：Windows 3.x 時代のシステムビットマップフォントファイル。



## スクリーンショット

![メイン画面](docs/screenshots/1001.webp)

![メイン画面](docs/screenshots/1002.webp)

![フォントビューアー](docs/screenshots/1003.webp)



## 動作環境

推奨：**Windows 11**
最低動作環境：Windows 10 1809（64 ビット）。



## 多言語対応

简体中文、English (US)、Français、Русский、日本語、한국어、繁體中文（香港 / 台灣 / 澳門 / 文言）を内蔵し、デフォルトではシステム言語に従います。言語パックは実行ディレクトリ内の `lang` フォルダーに格納されており、手動で翻訳を追加することもできます。



## 開発者向け

- 現在は初期の急速なイテレーション段階にあり、計画や変更が多いため PR は受け付けておりません。不具合の報告やご提案は Issues までお寄せください。
- 詳しい開発ドキュメントは [FontFox 開発ドキュメント](docs/development.md) をご覧ください。
- アーキテクチャについては [FontFox アーキテクチャ説明](docs/architecture.md) をご覧ください。
- UI 仕様については [FontFox UI 仕様](docs/ui-spec.md) をご覧ください。



## その他

- フォント管理機能は完全にローカルで動作し、ネットワークアクセスはアップデート確認時のみ行われます。

- 本プロジェクトは Tauri + Rust で構築されています。UI は WebView2 でレンダリングされ、内蔵ブラウザは含みません。フォントプレビューは Rust バックエンドでラスタライズされ、フロントエンドではフォントをキャッシュしません。

- アンインストール時、無効化モードが動的アンインストールモードになっている場合は、無効化されていたすべてのフォントが復元されます。

- 本プロジェクトのすべての UI と機能は作者が設計し、機能コードは Gemini の支援を受けながら実装しています。

- 本プロジェクトは完全無料で、[Apache 2.0 ライセンス](LICENSE) のもとで公開されています。サードパーティコンポーネントとデータソースについては [NOTICE](NOTICE) をご覧ください。



## リポジトリ構成

```
src/                フロントエンド：エントリ main.ts、仮想リスト、行レンダリング、詳細、メニュー、i18n など
src/assets/icons/   カスタムアイコン拡張ディレクトリ
src-tauri/src/      Rust：列挙、解析、保護判定、非表示・削除、権限昇格、設定およびコレクション保存
src-tauri/src/data/ システム内蔵フォントリスト（system_fonts.json / core_fonts.json）
langBuild/          言語パック編集用ディレクトリ（ビルド時に exe と同じ階層の lang/ へコピー）
docs/               UI 仕様、アーキテクチャ説明、開発ドキュメント、スクリーンショット
tools/              言語パックのコピー、サードパーティライセンス生成、デザイン解析スクリプト
```



## Star History

<a href="https://www.star-history.com/?repos=aomiraku%2Ffont-fox&type=date&legend=top-left">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=aomiraku/font-fox&type=date&theme=dark&legend=top-left" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=aomiraku/font-fox&type=date&legend=top-left" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=aomiraku/font-fox&type=date&legend=top-left" />
 </picture>
</a>
