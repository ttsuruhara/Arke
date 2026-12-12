# フォーク運用の知見

このフォーク(ttsuruhara/Arke)を保守するうえでの知見です。本家の文書には載せない内容を置きます。

### 本家の取り込みでは README.md と翻訳版 README を自動で処理する

本家は `pwsh tools/merge-upstream.ps1` で取り込む。README.md はフォーク用に書き換え、
翻訳版の README(`README.*.md`)は削除しているため、素の `git merge upstream/main` では次の問題が起きる。

- README.md は本家がよく更新するため、取り込みのたびに内容の競合になる
- 本家が翻訳版を更新すると「変更と削除の競合」(modify/delete)になる。これは
  `.gitattributes` の `merge=ours` のようなマージドライバーでは解消できない
- 本家が新しい言語の README を足すと、競合せずに黙って入ってくる

Git には特定のパスを取り込み対象から恒久的に外す機能が無いため、スクリプトで
`--no-commit` のマージをしてから、README.md を `HEAD` の版に戻し、`README.*.md` を
すべて `git rm` してからコミットしている。ほかに競合があれば、そこで止めて一覧を出す。

`.typos.toml` の翻訳版 README の除外行は、ファイルが無くても害が無く、本家も同じファイルを
更新するため、競合を増やさないようにそのまま残している。

### 本家は正式リリースのタグだけを取り込む

本家のリリースは、main 上のコミットに `vX.Y.Z`(プレリリースは `vX.Y.Z-rc.N`)のタグとして
付く。スクリプトは `-Ref` を省くと、`upstream/main` に含まれるタグのうち最新の正式リリースを
マージする。

`git tag --sort=-v:refname` は、そのままでは `v0.12.0-rc.2` を `v0.12.0` より新しいものとして
並べる。`-c versionsort.suffix=-` を付けるとプレリリースが正式版の前に並ぶ。また
`--merged upstream/main` で、本家の main に含まれるタグだけを見ている。

### PowerShell の StrictMode では空の結果の .Count で落ちる

`Set-StrictMode -Version Latest` の下では、関数が何も出力しないと戻り値は `$null` になり、
`.Count` を読むと「プロパティ 'Count' が見つかりません」で止まる。関数の中で `@()` に包んでも、
戻るときに展開されるので効かない。呼び出し側で `$x = @(Get-Something)` と包む。
