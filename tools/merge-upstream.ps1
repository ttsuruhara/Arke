#!/usr/bin/env pwsh
<#
.SYNOPSIS
    本家(upstream)の最新の正式リリースを現在のブランチへマージする。フォーク用の README と CLAUDE.md を保ち、翻訳版の README は取り込まない。

.DESCRIPTION
    1. upstream をタグごと取得し、-Ref をコミットせずにマージする。-Ref を省くと、本家の main に
       含まれる最新の正式リリースのタグ(vX.Y.Z。-rc.1 などのプレリリースは除く)を使う
    2. README.md と CLAUDE.md はこのブランチの版に戻し(本家の変更は取り込まない)、README.md の
       「本家との違い」に取り込んだ日の行を足す
    3. ルートの翻訳版 README(README.*.md)は、本家で更新されても新しく足されても削除する
    4. ほかに競合が無ければマージをコミットする。残っていれば一覧を出して止める
       (解消して git commit するか、git merge --abort で取り消す)

.PARAMETER Ref
    マージするコミット。省くと本家の最新の正式リリースのタグ。プレリリースや本家の main を
    取り込みたいときは v0.13.0-rc.1 や upstream/main を渡す。

.PARAMETER NoFetch
    git fetch upstream を省く(ローカルの参照だけで試すとき)。

.EXAMPLE
    pwsh tools/merge-upstream.ps1

.EXAMPLE
    pwsh tools/merge-upstream.ps1 -Ref v0.13.0-rc.1
#>
[CmdletBinding()]
param(
    [string]$Ref,
    [switch]$NoFetch
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# ルートの翻訳版 README。README.md 自体には当たらない
$TranslatedReadmes = ':(glob)README.*.md'
# フォーク用に書いたファイル。マージではこのブランチの版を保つ
$ForkFiles = @('README.md', 'CLAUDE.md')
# 本家の正式リリースのタグ。v0.13.0-rc.1 のようなプレリリースには当たらない
$ReleaseTagPattern = '^v\d+\.\d+\.\d+$'
$UpstreamMain = 'upstream/main'

function Invoke-Git {
    # 失敗したら止める git 呼び出し。出力は呼び出し元へ返す
    $output = & git @args
    if ($LASTEXITCODE -ne 0) {
        throw "git $($args -join ' ') が失敗しました(終了コード $LASTEXITCODE)"
    }
    $output
}

function Get-UnmergedPaths {
    Invoke-Git diff --name-only --diff-filter=U
}

function Assert-ReadyToMerge {
    if (Test-Path (Join-Path (Invoke-Git rev-parse --git-dir) 'MERGE_HEAD')) {
        throw 'マージの途中です。git commit で終えるか git merge --abort で取り消してから実行してください'
    }
    if (Invoke-Git status --porcelain --untracked-files=no) {
        throw '未コミットの変更があります。コミットか退避をしてから実行してください'
    }
}

function Remove-TranslatedReadmes {
    # 競合中(本家が更新、こちらは削除)のものも、本家が新しく足したものも消す
    $paths = @(@(Invoke-Git ls-files -- $TranslatedReadmes) | Sort-Object -Unique)
    if ($paths.Count -eq 0) { return }
    Invoke-Git rm -q -f -- @paths | Out-Null
    Write-Host "翻訳版の README を削除しました: $($paths -join ', ')"
}

function Get-LatestReleaseTag {
    # 本家の main に含まれるタグだけを見る(フォーク側で付けたタグを拾わない)。
    # versionsort.suffix=- で v1.0.0-rc.1 を v1.0.0 より前に並べる
    $tags = @(Invoke-Git -c versionsort.suffix=- tag -l 'v*' --merged $UpstreamMain --sort=-v:refname)
    $latest = $tags | Where-Object { $_ -match $ReleaseTagPattern } | Select-Object -First 1
    if (-not $latest) {
        throw "$UpstreamMain に正式リリースのタグが見つかりません"
    }
    $latest
}

function Restore-ForkFiles {
    Invoke-Git checkout HEAD -- @ForkFiles | Out-Null
}

function Add-ImportRow {
    # README の「機能」の表の先頭に、取り込んだ日(日本時間)の行を足す
    $name = $Ref -match '^v\d' ? $Ref.Substring(1) : "の $Ref($(Invoke-Git rev-parse --short $target))"
    $today = [DateTimeOffset]::UtcNow.ToOffset([timespan]::FromHours(9)).ToString('yyyy-MM-dd')
    $path = Join-Path (Get-Location) 'README.md'
    $readme = [System.IO.File]::ReadAllText($path)
    $header = [regex]::Match($readme, '(?m)^### 機能\r?\n\r?\n\| 日付 \| 変更 \|(\r?\n)\|---\|---\|\r?\n')
    if (-not $header.Success) {
        Write-Warning 'README.md に「機能」の表が見つからないため、取り込みの行を足せませんでした'
        return
    }
    $row = "| $today | 本家 $name を取り込んだ |$($header.Groups[1].Value)"
    [System.IO.File]::WriteAllText($path, $readme.Insert($header.Index + $header.Length, $row))
    Invoke-Git add -- README.md | Out-Null
}

function Write-NextSteps {
    Write-Host @'
個人ビルドの前に、日本語で書いてください:
  - README.md の「本家との違い」: 足した行に、フォーク独自の機能で変わった点を書き足す(無ければそのまま)
  - docs/fork/release-notes.md: リリースに載せる説明文を、今回の主な変更に書き直す
'@
}

Set-Location (Invoke-Git rev-parse --show-toplevel)
Assert-ReadyToMerge

if (-not $NoFetch) {
    Invoke-Git fetch upstream --tags | Out-Null
}
if (-not $Ref) {
    $Ref = Get-LatestReleaseTag
    Write-Host "本家の最新リリース $Ref を取り込みます。"
}
$target = Invoke-Git rev-parse --verify --quiet "$Ref^{commit}"

& git merge-base --is-ancestor $target HEAD
if ($LASTEXITCODE -eq 0) {
    Write-Host "$Ref は取り込み済みです。"
    exit 0
}

# 競合すると git merge は 1 を返す。その場合も MERGE_HEAD があれば続ける
& git merge --no-ff --no-commit $Ref
$mergeExit = $LASTEXITCODE
if (-not (Test-Path (Join-Path (Invoke-Git rev-parse --git-dir) 'MERGE_HEAD'))) {
    throw "git merge $Ref を始められませんでした(終了コード $mergeExit)"
}

Restore-ForkFiles
Add-ImportRow
Remove-TranslatedReadmes

# 関数の戻り値は空だと $null になるため、配列に包んで数える
$conflicts = @(Get-UnmergedPaths)
if ($conflicts.Count -gt 0) {
    Write-Warning "README と CLAUDE.md 以外で競合しています。解消して git commit するか、git merge --abort で取り消してください:"
    $conflicts | ForEach-Object { Write-Warning "  $_" }
    Write-NextSteps
    exit 1
}

Invoke-Git commit --no-edit | Out-Null
Write-Host "$Ref をマージしました: $(Invoke-Git log -1 --format='%h %s')"
Write-NextSteps
