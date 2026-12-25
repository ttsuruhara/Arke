# フォーク運用の知見

このフォーク(ttsuruhara/Arke)を保守するうえでの知見です。本家の文書には載せない内容を置きます。

### フォルダーの並べ替えは先読みと通常移動の両方で決める

本家 0.15 から、未設定のフォルダーは「サブフォルダーにも適用」にチェックがある上位フォルダーの表示だけを
引き継ぐ([`FolderViews::resolve`](../crates/app/src/folder_views.rs))。フォーク独自の
[並べ替えの継承](fork/folder-sort-inheritance.md)は、このとき外した。
[`opening_options` と `take_resolved`](../crates/app/src/explorer/folder_view.rs) の判定がずれると、
起動時に同じフォルダーを二度読み込む。変更時は `tests::open_ahead` の列挙回数も確認する。

### フォルダーの監視でプロセスの終了を待つには SYNCHRONIZE が必要

`arke.log` に `0xC000070A` と `thread takeover` が残り、ダンプの例外引数の先頭が
`0xC0000022` (アクセス拒否) なら、[終了監視の登録](../crates/platform/src/windows/takeover.rs)を確認する。
`OpenProcess` が照会専用でしか成功しない場合、そのハンドルを
[`RegisterWaitForSingleObject`](https://learn.microsoft.com/windows/win32/api/winbase/nf-winbase-registerwaitforsingleobject)
に渡すと、戻り値を検査する前に Windows が例外を送出することがある。
本家 0.13.0 は同じ原因(#1410)を、登録の前に待ち時間 0 の `WaitForSingleObject` で試し、
`WAIT_FAILED` なら登録しない形で直している。0.14.0 の取り込みでこのフォークの修正は本家の実装に置き換えた。

### ファイル選択の背景と共通のアクセント色

[theme.rs](../crates/ui/src/theme.rs) の `a_signal_wash` はファイル選択以外にも使う。
カスタム色では `wash_strength` が標準色と同じ背景コントラストになるよう不透明度を逆算するため、
明るい色を選んでも選択行がその分明るくなるとは限らない。黒テーマで共通値を 10% から 15% にすると、
通常文字とのコントラストは計算上約 9.67:1 から約 8.77:1 になり、共通色のテスト基準 9.5:1 を下回る。
ファイル選択だけの調整は [専用の `file_selection`](fork/file-selection-opacity.md) で行う。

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

### サイドバーの高さ配分は flex の縮み係数の差と前フレームの計測で決める

縦タブの高さ自動調整([sidebar/fit.rs](../crates/app/src/workspace/sidebar/fit.rs))では、
「下側の一覧 → 上側の一覧 → タブ」と順に縮めるために、縮み係数を 1e10・1e5・1 と大きく
離している。taffy は縮み量を「係数 × 基準の高さ」の比で配り、最小の高さに達した要素を固定して
配り直すので、係数の差が十分大きければ実質的に順番に縮む。

お気に入りの確保高さのように、別の要素の最小値に応じて変わる条件は、flex だけでは表せない。
そこで前フレームの高さを `canvas` の記録係で測り、値が変わったときだけ
`request_animation_frame` で描き直す。なお `Window::refresh` は描画中に呼んでも無視される。

共有できる高さを「3枠の高さの合計」だけで求めてはいけない。内容がサイドバーからはみ出している
低いウィンドウでは、合計が実際の空きより大きくなる。すると大きすぎる最小値がそのまま保たれ、
タブが画面外に押し出される(お気に入りのドラッグのテストで判明した)。末尾の空き領域の余りを
足し、列の下端からはみ出した分を引く。

### Windows Sandbox でフォルダーを開くテスト

`wsb` CLI と、展開済みの zip 版 PowerShell 7 (`%USERPROFILE%\.sandbox-tools\PowerShell-7\pwsh.exe`、
別の場所なら `-PwshDir` でフォルダーを指定) を用意する。既存のサンドボックスがある場合は開始しない。
`pwsh -NoProfile -File tools/sandbox-ui/Invoke-SandboxUiTest.ps1` でリリースビルドし、
`-SkipPublish` を付けると既存の `target/release/arke.exe` を使う。
`-GuestScript Run-SearchTermsTest.ps1` を付けると、フォルダーごとの検索語の記録と候補を実際のキー操作で確かめる。
`-GuestScript Run-OneTabTest.ps1` は、タブの中の移動で開いているタブに切り替わることを確かめる。
`-GuestScript Run-TabAreaColorTest.ps1` は、タブ欄の背景色をタブの置き場所とテーマごとに撮る。
接続窓は起動後にサブ画面へ移す。

ネットワーク・クリップボード・仮想 GPU を無効にし、ゲストだけで設定と見本フォルダーを作る。
直接起動、シェルの関連付け、`explorer.exe` の起動を順に試し、タイトルとログを照合する。
`target/sandbox-ui/<日時>/` に各画面の PNG、`result.json`、ログが残る。
ホスト固有の登録や権限は再現しない。照会専用ハンドルの確認には
`cargo nextest run --locked -p arke-platform -E 'test(windows::takeover::)'` を使う。

### リリースの説明文を書く前に、前回の個人ビルドのタグを取り込む

個人ビルドのタグは GitHub 側で付くので、`git fetch origin` だけでは手元に無いことがある。無いまま
`tools/personal-release-notes.ps1` を実行すると、前回のビルドを1つ古いものと取り違え、公開済みの
説明文に書き足してしまう(2026-12-25 に起きた)。先に `git fetch --tags origin` を実行し、
`gh release list --repo ttsuruhara/Arke` の先頭と、出力の「変更一覧」のリンクの起点が同じか確かめる。

### Windows でのテストの実行と失敗の切り分け

全体は `cargo nextest run --locked --workspace --no-fail-fast --retries 0` で流す。
`cargo test -p arke-app --lib` では、直列でも同じプロセスの状態が次のテストに残り、
以前は約 2,170 件中約 65 件が失敗した。nextest は 1 件ずつ別プロセスで実行する。

- サンドボックス内では C ドライブの認識や名前付きパイプ、ごみ箱の操作などで失敗することがある。
  `190a2868` では失敗・時間切れの 34 件中 31 件が通常の Windows 環境で通った。
- 全体で失敗したテストは、同じコマンドに `--test-threads 1 -E 'test(=テスト名)'` を足して
  切り分ける。新規フォルダーの名前変更待ちと設定検索の `every_page_is_searched` は単独で通った。
  設定検索は [既定の制限時間](../.config/nextest.toml)の 30 秒に達することがある。
  この PC では `--test-threads 8` を指定すると両方とも全体実行で通った。
- 漢字の並び順は Windows の地域設定に従う。たとえば日本語環境では「照片.png」が
  「報告_2.docx」より前に来る。[一覧のテスト](../crates/app/src/tests/listing.rs)では
  全項目の表示、フォルダー優先、数字の自然順を確認する。漢字を含むファイル名の順序は
  [コアのテスト](../crates/core/src/collate.rs)で同じ名前を使い、`StrCmpLogicalW` と照合する。

### 設定の行を足すと、設定検索の中国語テストが言語を巻き込んで落ちることがある

`tests::settings_search::chinese_and_english_find_the_same_setting` は、言語を繁体字中国語に
切り替えたうえで、「隱藏的項目」と英語の `hidden ITEMS` の最初の検索結果が同じかを確かめる。
新しい行の英語名が両方の語に当たると(例: `Hidden items' name color`)、ページ順で先に出て
このテストが落ちる。しかも言語が戻らないまま終わるので、並列で走っている設定検索の他のテストも
検索欄を見つけられずに落ちる。行の名前は既存の行と同じ語の組を含まないようにする
(隠しファイルの文字色では `Hidden file text color` にした)。

### テストのウィンドウは blur を送らない

`cx.on_blur` で受ける処理(入力欄から離れたら入力途中を捨てる、など)は GPUI のテストでは
発火しない。別の要素へフォーカスを移しても同じ。テストでは Enter と Esc の経路だけを確かめ、
フォーカスが外れたときの動作は実機で確かめる。

実機で確かめて分かった罠: `on_blur` のリスナーは描画の終わりの Focus 段階で呼ばれ、そこでの
`cx.notify()` は次のフレームを要求しない(`third_party/gpui-pre/src/window.rs` の
`invalidate_view` は描画段階が `None` のときだけウィンドウを dirty にする)。そのため、リスナー
の中で入力欄の文字を書き換えても、次にキーを押すまで古い文字が画面に残る。リスナーの中でフォーカス
を動かす場合は gpui が描き直すので起きない(`place_rename.rs`)。状態を変えるだけなら
`cx.defer_in(window, …)` で描画の後に回す(設定パネルの隠しファイル色のカラーコード欄)。

### 検索パネルは高くなると上へずれて検索ボックスを覆う

検索パネルは `snap_to_window_with_margin` で置くので、下に収まらない高さになると上へずれ、入力中の
検索ボックスを隠す(760×560 のウィンドウで「最近の検索」5件を出して起きた)。パネルに行を足すときは
最小のウィンドウ(720×480)で確かめる。候補の件数は `recent_searches.rs` の `fit_recent_searches` が
ウィンドウの高さから決めるので、ほかの節の高さを変えたら `panel_height` も直す。

### 設定の lenient は型の既定値へ戻すので、既定がオンの bool は専用の型にする

`settings/read.rs` の `lenient` に載せた設定は、値が読めないとき `T::default()` に戻る。素の `bool`
だと既定がオンの設定でも不正な値でオフになるため、`settings/color_choice.rs` の `OnByDefault`
(`#[serde(transparent)]`、`Default` が `true`)で包む。`plain` に載せると、不正な値1つで設定ファイル
全体の読み込みが失敗する点にも注意する。
