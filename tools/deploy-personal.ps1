#!/usr/bin/env pwsh
<#
.SYNOPSIS
    普段使いの Arke を main の最新に入れ替え、同じコミットの個人ビルドのリリースを起動する。

.DESCRIPTION
    1. main にいて、未コミットの変更もプッシュ漏れも無いことを確かめる。リリースの説明文の
       更新漏れも、ビルドの前に調べる
    2. リリースビルドを作り、HEAD のコミットが入っていることを確かめる
    3. 今の exe を target/arke-before-<コミット>.exe に控え、動いている Arke を終了して入れ替え、
       動いていたなら起動し直す
    4. HEAD の CI が成功するのを待ち、personal-build.yml を起動する(公開は GitHub 側で続く)

    途中で止まったら、原因を直してもう一度実行する。入れ替えとリリースは、同じコミットで
    済んでいれば飛ばす。

    入れ替える場所は、この PC の git の設定から読む:
        git config --local arke.appDir <arke.exe のあるフォルダー>

.PARAMETER AppDir
    普段使いの arke.exe があるフォルダー。省くと git の設定 arke.appDir。

.PARAMETER SkipRelease
    入れ替えだけを行い、リリースしない。

.PARAMETER CiTimeoutMinutes
    CI の終わりを待つ上限(分)。

.PARAMETER WhatIf
    確認とビルドだけを行い、入れ替えもリリースの起動もしない。

.EXAMPLE
    pwsh tools/deploy-personal.ps1

.EXAMPLE
    pwsh tools/deploy-personal.ps1 -SkipRelease
#>
[CmdletBinding(SupportsShouldProcess)]
param(
    [string]$AppDir,
    [switch]$SkipRelease,
    [ValidateRange(1, 180)]
    [int]$CiTimeoutMinutes = 40
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

$Repo = 'ttsuruhara/Arke'
$ReleaseWorkflow = 'personal-build.yml'
$CiWorkflow = 'ci.yml'
$QuitTimeoutSeconds = 30
$CiPollSeconds = 30
# プッシュした直後は CI の実行がまだ一覧に出ないので、この時間までは待つ
$CiStartTimeoutMinutes = 3

function Invoke-Tool([string]$Name) {
    # 失敗したら止める外部コマンドの呼び出し。出力は呼び出し元へ返す
    $output = & $Name @args
    if ($LASTEXITCODE -ne 0) { throw "$Name $($args -join ' ') が失敗しました(終了コード $LASTEXITCODE)" }
    $output
}

function Write-Step([string]$Message) {
    Write-Host "[$(Get-Date -Format 'HH:mm:ss')] $Message"
}

function Get-LiveExe {
    $dir = $AppDir ? $AppDir : (& git config --get arke.appDir)
    if (-not $dir) {
        throw '入れ替える場所が分かりません。git config --local arke.appDir <フォルダー> で設定するか、-AppDir で渡してください'
    }
    $exe = Join-Path $dir 'arke.exe'
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw "普段使いの exe がありません: $exe" }
    (Get-Item -LiteralPath $exe).FullName
}

function Assert-Pushed {
    # 普段使いとリリースが同じコミットになるように、GitHub の main と同じ状態だけを受け付ける
    $branch = Invoke-Tool git branch --show-current
    if ($branch -ne 'main') { throw "main で実行してください(今は '$branch')" }
    if (Invoke-Tool git status --porcelain) { throw 'コミットしていない変更があります' }
    Invoke-Tool git fetch --quiet --tags origin main
    if ((Invoke-Tool git rev-parse HEAD) -ne (Invoke-Tool git rev-parse origin/main)) {
        throw 'main が origin/main と違います。プッシュするか git pull --ff-only してから実行してください'
    }
}

function Assert-SameCommit([string]$Commit) {
    if ((Invoke-Tool git rev-parse HEAD) -ne $Commit -or (Invoke-Tool git status --porcelain)) {
        throw 'ビルドの間にリポジトリが変わりました。もう一度実行してください'
    }
}

function Assert-BuiltFrom([string]$Exe, [string]$Short) {
    $text = [System.Text.Encoding]::Latin1.GetString([System.IO.File]::ReadAllBytes($Exe))
    if (-not $text.Contains($Short)) { throw "$Exe に $Short が入っていません" }
}

function Test-SameFile([string]$Left, [string]$Right) {
    (Get-FileHash -LiteralPath $Left).Hash -eq (Get-FileHash -LiteralPath $Right).Hash
}

function Copy-Verified([string]$From, [string]$To) {
    Copy-Item -LiteralPath $From -Destination $To -Force
    if (-not (Test-SameFile $From $To)) { throw "写しが一致しません: $To" }
}

function Get-RunningArke([string]$Exe) {
    Get-Process arke -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe }
}

function Stop-Arke([string]$Exe) {
    # Arke 自身に終わらせる。強制終了はしない
    Start-Process -FilePath $Exe -ArgumentList '--quit' -Wait
    $deadline = (Get-Date).AddSeconds($QuitTimeoutSeconds)
    while (Get-RunningArke $Exe) {
        if ((Get-Date) -ge $deadline) {
            throw "Arke が $QuitTimeoutSeconds 秒たっても終わりません。進行中の操作や開いている確認が無いか見てください"
        }
        Start-Sleep -Milliseconds 300
    }
}

function Update-LiveExe([string]$Built, [string]$Live, [string]$Short) {
    if (Test-SameFile $Built $Live) {
        Write-Step '普段使いはもうこのビルドです'
        return
    }
    if (-not $PSCmdlet.ShouldProcess($Live, "$Short のビルドに入れ替える")) { return }

    $backup = Join-Path (Get-Location) "target/arke-before-$Short.exe"
    # 同じコミットでやり直したときは、最初に控えた入れ替え前の exe を残す
    if (-not (Test-Path -LiteralPath $backup)) { Copy-Verified $Live $backup }
    $staged = "$Live.new"
    Copy-Verified $Built $staged

    $wasRunning = [bool](Get-RunningArke $Live)
    try {
        if ($wasRunning) {
            Write-Step 'Arke を終了しています'
            Stop-Arke $Live
        }
        Move-Item -LiteralPath $staged -Destination $Live -Force
        Write-Step "入れ替えました(前の exe: $backup)"
    }
    finally {
        Remove-Item -LiteralPath $staged -Force -ErrorAction SilentlyContinue
        # 入れ替えに失敗しても、動いていた Arke は戻す。explorer 経由なら、このスクリプトを
        # 動かしたアプリが終わっても巻き込まれない
        if ($wasRunning -and -not (Get-RunningArke $Live)) {
            Start-Process explorer.exe -ArgumentList "`"$Live`""
        }
    }
}

function Get-CiRun([string]$Commit) {
    # 新しい順に並ぶ。やり直した実行があれば、その結果を見る
    $json = Invoke-Tool gh run list --repo $Repo --workflow $CiWorkflow --commit $Commit --limit 1 --json 'status,conclusion,url'
    ($json -join "`n") | ConvertFrom-Json | Select-Object -First 1
}

function Wait-Ci([string]$Commit) {
    $started = Get-Date
    while ($true) {
        $run = Get-CiRun $Commit
        $minutes = ((Get-Date) - $started).TotalMinutes
        if ($run -and $run.status -eq 'completed') {
            if ($run.conclusion -ne 'success') { throw "CI が成功していないため、リリースしません($($run.conclusion)): $($run.url)" }
            Write-Step 'CI は成功しています'
            return
        }
        if (-not $run -and $minutes -ge $CiStartTimeoutMinutes) { throw "$Commit の CI が見つかりません" }
        if ($minutes -ge $CiTimeoutMinutes) { throw "CI が $CiTimeoutMinutes 分以内に終わりませんでした: $($run.url)" }
        Write-Step "CI を待っています($([int]$minutes) 分経過)"
        Start-Sleep -Seconds $CiPollSeconds
    }
}

function Test-Released([string]$Commit) {
    # タグは personal-<日付>-<先頭7文字>。日付をまたいでやり直しても、同じコミットは一度だけ
    [bool](Invoke-Tool git ls-remote --tags origin "refs/tags/personal-*-$($Commit.Substring(0, 7))")
}

function Test-ReleaseRunning([string]$Commit) {
    $json = Invoke-Tool gh run list --repo $Repo --workflow $ReleaseWorkflow --commit $Commit --json 'status'
    [bool](($json -join "`n") | ConvertFrom-Json | Where-Object status -NE 'completed')
}

function Start-Release([string]$Commit) {
    if ((Test-Released $Commit) -or (Test-ReleaseRunning $Commit)) {
        Write-Step 'このコミットの個人ビルドは、公開済みか実行中です'
        return
    }
    if (-not $PSCmdlet.ShouldProcess($Repo, "$ReleaseWorkflow を起動してリリースを公開する")) { return }

    Wait-Ci $Commit
    # 起動すると main の先頭がビルドされる。待つ間に main が進んでいたら、入れ替えた版とずれる
    $remote = (Invoke-Tool git ls-remote origin refs/heads/main) -split '\s+' | Select-Object -First 1
    if ($remote -ne $Commit) { throw '待っている間に main が進みました。もう一度実行してください' }
    Invoke-Tool gh workflow run $ReleaseWorkflow --repo $Repo --ref main | Out-Null
    Write-Step "個人ビルドを起動しました: https://github.com/$Repo/actions/workflows/$ReleaseWorkflow"
}

Set-Location (Invoke-Tool git rev-parse --show-toplevel)
$live = Get-LiveExe
Assert-Pushed
$commit = Invoke-Tool git rev-parse HEAD
$short = $commit.Substring(0, 8)
if (-not $SkipRelease) {
    # 足りなければここで止まる。長いビルドのあとで気づかないように先に調べる
    # -WhatIf が中の ForEach-Object にも効いて確認が抜けるので、ここだけ切る(読むだけの処理)
    & {
        $WhatIfPreference = $false
        & (Join-Path $PSScriptRoot 'personal-release-notes.ps1') -Repo $Repo | Out-Null
    }
}

Write-Step "$short をビルドしています(10分ほどかかります)"
Invoke-Tool cargo build --release --locked -p arke-app --bin arke
$built = (Get-Item -LiteralPath 'target/release/arke.exe').FullName
Assert-SameCommit $commit
Assert-BuiltFrom $built $short

Update-LiveExe $built $live $short
if (-not $SkipRelease) { Start-Release $commit }
