#!/usr/bin/env pwsh
<#
.SYNOPSIS
    個人ビルドのリリースに載せる日本語の説明文を作る。README.md と説明文の更新漏れがあれば止める。

.DESCRIPTION
    前回の個人ビルド(HEAD に含まれる最新の personal-* タグ)から HEAD までを見る。

    1. README.md の「本家との違い」に、前回のビルドの日付以降の行が足されているか確かめる
    2. docs/fork/release-notes.md が前回から変わっていれば、その内容を説明文にする
       (本家を取り込む前に書いたままなら、変わっていないものとみなす)
    3. 変わっていなければ、README.md に足された行から説明文を作る。ただし本家を取り込んだときは
       本家の主な変更が抜けるので止める
    4. 前回からの変更一覧、本家を取り込んだときは変更履歴、最後に個人用ビルドの断り書きを付ける

    personal-build.yml から呼ばれる。手元で実行すると、説明文を画面で確かめられる。

.PARAMETER Tag
    リリースのタグ。省くと今日(日本時間)の日付と HEAD から作る。

.PARAMETER Repo
    リンクに使う GitHub のリポジトリ。

.PARAMETER OutFile
    説明文を書き出すファイル。省くと画面に出す。

.PARAMETER Force
    更新漏れがあっても、警告だけ出して続ける。

.EXAMPLE
    pwsh tools/personal-release-notes.ps1
#>
[CmdletBinding()]
param(
    [string]$Tag,
    [string]$Repo = 'ttsuruhara/Arke',
    [string]$OutFile,
    [switch]$Force
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

$NotesPath = 'docs/fork/release-notes.md'
$TagPattern = '^personal-(\d{4}-\d{2}-\d{2})-[0-9a-f]+$'

function Invoke-Git {
    # 失敗したら止める git 呼び出し。出力は呼び出し元へ返す
    $output = & git @args
    if ($LASTEXITCODE -ne 0) {
        throw "git $($args -join ' ') が失敗しました(終了コード $LASTEXITCODE)"
    }
    $output
}

function Get-FileAt([string]$Commit, [string]$Path) {
    # そのコミットに無いファイルは空文字にする
    if (-not (Invoke-Git ls-tree --name-only $Commit -- $Path)) { return '' }
    @(Invoke-Git show "${Commit}:$Path") -join "`n"
}

function Get-PreviousTag {
    # HEAD 自身のタグ(同じコミットを作り直したとき)は前回とみなさない
    $tags = @(Invoke-Git tag -l 'personal-*' --merged HEAD --no-contains HEAD --sort=-creatordate)
    $previous = $tags | Where-Object { $_ -match $TagPattern } | Select-Object -First 1
    if (-not $previous) {
        throw '前回の個人ビルドのタグ(personal-*)が見つかりません。git fetch --tags をしてから実行してください'
    }
    $previous
}

function Get-DifferenceRows([string]$Readme) {
    # 「本家との違い」の表の行を、表の名前(機能・修正・リポジトリ)と一緒に返す
    $inside = $false
    $table = ''
    foreach ($line in $Readme -split "`n") {
        if ($line -match '^## (.+)$') { $inside = $Matches[1].Trim() -eq '本家との違い' }
        elseif ($inside -and $line -match '^### (.+)$') { $table = $Matches[1].Trim() }
        elseif ($inside -and $line -match '^\| (\d{4}-\d{2}-\d{2}) \| (.+) \|\s*$') {
            [pscustomobject]@{ Table = $table; Date = $Matches[1]; Text = $Matches[2]; Line = $line.Trim() }
        }
    }
}

function Get-ArkeVersion([string]$Commit) {
    if ((Get-FileAt $Commit 'Cargo.toml') -notmatch '(?m)^version = "([^"]+)"') {
        throw "$Commit の Cargo.toml に version が見つかりません"
    }
    $Matches[1]
}

function Get-WrittenNotes([string]$Previous, [string]$Version) {
    # 前回から変わっていない説明文は前回の分なので使わない
    $text = Get-FileAt 'HEAD' $NotesPath
    if ($text -eq (Get-FileAt $Previous $NotesPath)) { return '' }
    # 本家を取り込む前に書いた説明文も、取り込んだ変更が抜けているので使わない
    if ((Get-ArkeVersion (Invoke-Git log -1 --format=%H HEAD -- $NotesPath)) -ne $Version) { return '' }
    ($text -replace '(?s)<!--.*?-->', '').Trim()
}

function Format-Rows($Rows) {
    $lines = @('### 更新内容')
    foreach ($table in $Rows.Table | Select-Object -Unique) {
        $lines += @('', "#### $table", '')
        $lines += $Rows | Where-Object Table -EQ $table | ForEach-Object { "- $($_.Text)" }
    }
    $lines -join "`n"
}

function Resolve-Links([string]$Text, [string]$SourcePath) {
    # リリースのページでは相対リンクが切れるので、このビルドのファイルへの URL に直す
    $base = [uri]"https://github.com/$Repo/blob/$Tag/$SourcePath"
    [regex]::Replace($Text, '\]\((?![a-z]+:|#)([^)\s]+)\)', {
            param($match)
            "]($([uri]::new($base, $match.Groups[1].Value).AbsoluteUri))"
        })
}

function Get-ChangelogLink([string]$Version) {
    # GitHub の見出しのアンカーは、英数字とハイフン以外を除いて空白をハイフンにしたもの
    $pattern = "(?m)^## ($([regex]::Escape($Version))(?: .*)?)$"
    if ((Get-FileAt 'HEAD' 'CHANGELOG.md') -notmatch $pattern) { return }
    $anchor = ($Matches[1].Trim().ToLowerInvariant() -replace '[^a-z0-9 -]', '') -replace ' ', '-'
    "[v$Version の詳しい変更履歴（英語）](https://github.com/$Repo/blob/$Tag/CHANGELOG.md#$anchor)"
}

function Write-Problem([string]$Message) {
    if ($env:GITHUB_ACTIONS -eq 'true') {
        Write-Host "::$($Force ? 'warning' : 'error')::$Message"
    }
    else {
        Write-Warning $Message
    }
}

Set-Location (Invoke-Git rev-parse --show-toplevel)

if (-not $Tag) {
    $today = [DateTimeOffset]::UtcNow.ToOffset([timespan]::FromHours(9)).ToString('yyyy-MM-dd')
    $Tag = "personal-$today-$((Invoke-Git rev-parse HEAD).Substring(0, 7))"
}
$previous = Get-PreviousTag
$previousDate = [regex]::Match($previous, $TagPattern).Groups[1].Value
Write-Host "前回の個人ビルド: $previous"

# 前の日付の行を書き直しただけのものは、今回の変更に数えない
$oldLines = @(Get-DifferenceRows (Get-FileAt $previous 'README.md') | ForEach-Object Line)
$newRows = @(Get-DifferenceRows (Get-FileAt 'HEAD' 'README.md') |
        Where-Object { $_.Date -ge $previousDate -and $_.Line -notin $oldLines })
$version = Get-ArkeVersion 'HEAD'
$imported = $version -ne (Get-ArkeVersion $previous)
$written = Get-WrittenNotes $previous $version

$problems = @()
if ($newRows.Count -eq 0) {
    $problems += "README.md の「本家との違い」に、$previous より後の行がありません。変更した日の行を足してください"
}
if ($imported -and -not $written) {
    $problems += "本家 $version を取り込んでいますが、$NotesPath を取り込んだあとに書き直していません。本家の主な変更を日本語で書いてください"
}
$problems | ForEach-Object { Write-Problem $_ }
if ($problems.Count -gt 0 -and -not $Force) {
    throw 'README.md か説明文の更新が足りないため止めました'
}

$body = if ($written) { Resolve-Links $written $NotesPath }
elseif ($newRows.Count -gt 0) { Resolve-Links (Format-Rows $newRows) 'README.md' }
else { '変更点は下の一覧を見てください。' }

$links = @("[前回の公開版からの変更一覧](https://github.com/$Repo/compare/$previous...$Tag)")
if ($imported) { $links += @(Get-ChangelogLink $version) }

$notes = @(
    $body
    $links -join ' · '
    'このフォークの個人用プレリリースです。本家 Arke の正式リリースではありません。'
) -join "`n`n"

if ($OutFile) {
    [System.IO.File]::WriteAllText($ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($OutFile), "$notes`n")
}
else {
    $notes
}
