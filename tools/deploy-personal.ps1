#!/usr/bin/env pwsh
<#
.SYNOPSIS
    普段使いの Arke を main の最新に入れ替える。

.DESCRIPTION
    1. main にいて、未コミットの変更もプッシュ漏れも無いことを確かめる
    2. リリースビルドを作り、HEAD のコミットが入っていることを確かめる
    3. 今の exe を target/arke-before-<コミット>.exe に控え、動いている Arke を終了して入れ替え、
       動いていたなら起動し直す(ウィンドウが無く常駐だけだったなら、常駐だけに戻す)

    途中で止まったら、原因を直してもう一度実行する。同じコミットで入れ替えが
    済んでいれば飛ばす。

    入れ替える場所は、この PC の git の設定から読む:
        git config --local arke.appDir <arke.exe のあるフォルダー>

.PARAMETER AppDir
    普段使いの arke.exe があるフォルダー。省くと git の設定 arke.appDir。

.PARAMETER WhatIf
    確認とビルドだけを行い、入れ替えない。

.EXAMPLE
    pwsh tools/deploy-personal.ps1
#>
[CmdletBinding(SupportsShouldProcess)]
param(
    [string]$AppDir
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

$QuitTimeoutSeconds = 30
$StartTimeoutSeconds = 20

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
    # 普段使いの exe のコミットを後からたどれるように、GitHub の main と同じ状態だけを受け付ける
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

function Test-WindowOpen([string]$Exe) {
    # トレイに常駐しているだけなら、どのプロセスにもウィンドウが無い
    [bool](Get-RunningArke $Exe | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero })
}

function Start-Arke([string]$Exe, [bool]$Background) {
    # explorer 経由なら、このスクリプトを動かしたアプリが終わっても巻き込まれない
    if (-not $Background) {
        Start-Process explorer.exe -ArgumentList "`"$Exe`""
        return
    }
    # explorer へは引数を渡せないので、引数の入ったショートカットを開かせる
    $link = Join-Path (Get-Location) 'target/arke-start-background.lnk'
    try {
        $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
        $shortcut.TargetPath = $Exe
        $shortcut.Arguments = '--background'
        $shortcut.Save()
        Start-Process explorer.exe -ArgumentList "`"$($shortcut.FullName)`""
        $deadline = (Get-Date).AddSeconds($StartTimeoutSeconds)
        while (-not (Get-RunningArke $Exe)) {
            if ((Get-Date) -ge $deadline) {
                Write-Warning "Arke が $StartTimeoutSeconds 秒たっても起動しません。手で起動してください: $Exe"
                return
            }
            Start-Sleep -Milliseconds 300
        }
    }
    finally {
        Remove-Item -LiteralPath $link -Force -ErrorAction SilentlyContinue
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
    $hadWindow = Test-WindowOpen $Live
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
        # 入れ替えに失敗しても、動いていた Arke は戻す
        if ($wasRunning -and -not (Get-RunningArke $Live)) {
            Start-Arke $Live (-not $hadWindow)
        }
    }
}

Set-Location (Invoke-Tool git rev-parse --show-toplevel)
$live = Get-LiveExe
Assert-Pushed
$commit = Invoke-Tool git rev-parse HEAD
$short = $commit.Substring(0, 8)

Write-Step "$short をビルドしています(10分ほどかかります)"
Invoke-Tool cargo build --release --locked -p arke-app --bin arke
$built = (Get-Item -LiteralPath 'target/release/arke.exe').FullName
Assert-SameCommit $commit
Assert-BuiltFrom $built $short

Update-LiveExe $built $live $short
