# CLAUDE.md

このリポジトリは [Koimsurai/Arke](https://github.com/Koimsurai/Arke) の個人用フォークです。
README.md は本家のものではなく、フォーク用に書き直したものです。

## README の「本家との違い」を更新する

機能の追加・修正・リポジトリ(CI、ワークフロー、スクリプトなど)の変更をしたら、同じコミット
(少なくとも同じ push)で README.md の「本家との違い」にある該当する表へ1行足してください。

- 表は「機能」「修正」「リポジトリ」の3つ。変更の種類に合うものに入れる
- 行は `| 日付 | 変更 |`。日付は日本時間(JST)の `YYYY-MM-DD`
- 文体は既存の行に合わせる。利用者から見て何が変わるかを、日本語の平叙文で書く
- 同じ日の行がある変更を直したときは、新しい行を足さずにその行を書き直してよい。別の日に変えたときは、
  前の日付の行に書き足さず、変えた日の行を新しく足す
- 本家を取り込んだときは、[tools/merge-upstream.ps1](tools/merge-upstream.ps1) が「機能」の表に
  「本家 X.Y.Z を取り込んだ」の行を足す。取り込みに合わせてフォーク独自の機能を変えた・置き換えた・
  外したときは、その行に書き足すか、取り込んだ日の行を足して、取り込んだ本家のバージョンも書く

## ビルドを公開しない

このフォークのビルド(`arke.exe` など)は、Releases にも Actions の成果物にも置かないでください。本家の
[TRADEMARK.md](TRADEMARK.md) は、ビルドを公開しないフォークに限って Arke の名前を使えるとしています。
公開するなら、先に別の名前とロゴにします。

## 普段使いの Arke の入れ替え

普段使いの Arke を更新するときは、手で写さずに `pwsh -NoProfile -File tools/deploy-personal.ps1` を使ってください。
プッシュ済みの main をビルドして入れ替えます(試すだけなら `-WhatIf`)。

- 動いている Arke を終了して起動し直すので、ユーザーに頼まれたときだけ実行する
- ビルドに10分ほどかかるので、バックグラウンドで実行する

## コミットメッセージ

コミットの説明文(件名と本文)は日本語で書いてください。件名の先頭の種類(`feat:`、`fix:` など)は
Conventional Commits のまま英語にします([tools/check-commit-msg.sh](tools/check-commit-msg.sh) が確かめるため)。
同じスクリプトは件名を 72 バイトまでとして数えるので(日本語は1文字3バイト)、件名は種類を除いて
日本語20文字ほどに収めてください。

## その他の規約

コードの規約は [CONTRIBUTING.md](CONTRIBUTING.md)、構成は
[docs/architecture.md](docs/architecture.md) を参照してください(どちらも本家のまま)。

## Windows Sandbox での画面確認

`pwsh -NoProfile -File tools/sandbox-ui/Invoke-SandboxUiTest.ps1` でビルドから
フォルダーの起動・関連付け・引き継ぎの確認まで行う。ビルド済みなら `-SkipPublish` を付ける。
必要な環境と出力先は [Windows Sandbox の手順](docs/KNOWLEDGE.md#windows-sandbox-でフォルダーを開くテスト)を参照。
