# Arke(個人フォーク)

[Koimsurai/Arke](https://github.com/Koimsurai/Arke) の個人用フォークです。本家の
Windows 用ファイルマネージャー Arke に、手元で使うための変更を加えています。

Arke そのものの説明・機能・ダウンロード・FAQ は本家の
[README](https://github.com/Koimsurai/Arke#readme) を見てください。このフォークは
リリース(配布用のバイナリ)を出していません。

## 本家との違い

本家に対する、このフォークでの変更です。本家は正式リリース(`vX.Y.Z` のタグ)が出たときに
取り込みます。

### 機能

| 日付 | 変更 |
|---|---|
| 2026-12-12 | パスバーの各区切りを、エクスプローラーのアドレスバーのようにドラッグできる。他のプログラムにはパスとして、デスクトップやエクスプローラーにはショートカットとして(Ctrl でコピー)渡り、お気に入りやシェルフにも追加できる。フォルダーを移動することはない |
| 2026-12-12 | AVIF 画像にサムネイル、サイズ付きのプレビュー、Quick Look の画像を表示する。画像は Windows が作るため、Microsoft の AV1 Video Extension が必要。無い場合はアイコンのまま |
| 2026-12-12 | Quick Look で大きな AVIF 画像を実寸で表示し、拡大しても鮮明に保つ |

### 修正

| 日付 | 変更 |
|---|---|
| 2026-12-12 | サイドバーの高さが足りないとき、タブより下のセクションから先に縮む |

### リポジトリ

| 日付 | 変更 |
|---|---|
| 2026-12-12 | CI(`ci.yml`)の毎日の定期実行を止めた。push・PR・手動実行では動く |
| 2026-12-12 | この README をフォーク用に差し替え、翻訳版の README を削除した |
| 2026-12-12 | 本家の正式リリースを取り込むスクリプト [tools/merge-upstream.ps1](tools/merge-upstream.ps1) を追加した |

## 本家の取り込み

```powershell
pwsh tools/merge-upstream.ps1
```

`upstream`(本家)をタグごと取得し、最新の正式リリースのタグを現在のブランチへ
マージします。`-rc.1` などのプレリリースや開発中の `main` は、`-Ref v0.13.0-rc.1` や
`-Ref upstream/main` と明示したときだけ取り込みます。

マージでは、この README はフォークの版を残し、翻訳版の README は取り込まずに削除します。
それ以外で競合したときは、マージを途中で止めて知らせます。

## ソースからのビルド

Windows 10 / 11、MSVC のビルドツール、rustup が必要です。

```bash
cargo arke                     # 起動
cargo nextest run --workspace  # テスト
```

規約は [CONTRIBUTING.md](CONTRIBUTING.md)、コードの構成は
[docs/architecture.md](docs/architecture.md) にあります(どちらも本家のまま)。

## ライセンス

[AGPL-3.0](LICENSE)。第三者の通知は [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)、
依存ライブラリのライセンス本文は [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)
にあります。

Copyright © 2026 Koimsurai ([NOTICE](NOTICE))。このフォークは本家を改変したもので、
改変の内容と日付は上の「本家との違い」に記しています。
