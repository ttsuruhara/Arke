<#
.SYNOPSIS
    Windows サンドボックスの中でアプリを起動し、決まった手順で画面を確かめる。

.DESCRIPTION
    ホストのマウス・キーボード・本物のデータを使わずに画面を確かめるためのもの。
    発行 → サンドボックスの起動と接続 → ゲスト側のスクリプトの実行 → 結果の回収 → 停止、までを行う。
    リポジトリの tools/sandbox-ui/ に置く前提(リポジトリのルートは 2 つ上)。

.EXAMPLE
    pwsh -NoProfile -ExecutionPolicy Bypass -File tools/sandbox-ui/Invoke-SandboxUiTest.ps1
#>
#Requires -Version 7
[CmdletBinding()]
param(
    # 既存の target/release/arke.exe をそのまま使う。
    [switch]$SkipPublish,
    # guest フォルダーにある、ゲストで実行する確認手順。
    [ValidateSet('Run-UiTest.ps1', 'Run-SearchTermsTest.ps1', 'Run-OneTabTest.ps1', 'Run-TabAreaColorTest.ps1',
        'Run-SidebarHoverTest.ps1')]
    [string]$GuestScript = 'Run-UiTest.ps1',
    # ゲストで使う PowerShell 7(zip 版を展開したフォルダー)。ゲストには 5.1 しか無いため、読み取り専用で割り当てて使う。
    [string]$PwshDir = (Join-Path $env:USERPROFILE '.sandbox-tools\PowerShell-7'),
    # 接続切れでログオンが進まないことがあるため、待ち続けずに打ち切る。
    [int]$LogonTimeoutSeconds = 300,
    [int]$TestTimeoutSeconds = 300
)

$ErrorActionPreference = 'Stop'
# wsb の日本語のメッセージを読むため。
[Console]::OutputEncoding = [Text.Encoding]::UTF8

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$workRoot = Join-Path $repoRoot 'target\sandbox-ui'
$appDir = Join-Path $workRoot 'app'
$runDir = Join-Path $workRoot (Get-Date -Format 'yyyyMMdd-HHmmss')

$exeName = 'arke.exe'

function Publish-App {
    Push-Location $repoRoot
    try {
        & cargo build --release --locked -p arke-app --bin arke
        if ($LASTEXITCODE -ne 0) { throw "Arke のビルド失敗 ($LASTEXITCODE)" }
    } finally { Pop-Location }
}

# ログオン用の接続ウィンドウだけを、サイズやフォーカスを変えずにサブ画面へ移す。
function Move-SandboxConnection {
    Add-Type -AssemblyName System.Windows.Forms
    $screen = [Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | Select-Object -First 1
    if (-not $screen) { return }
    Add-Type -Name SandboxPlacement -Namespace ArkeTest -MemberDefinition @"
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern bool SetWindowPos(System.IntPtr window, System.IntPtr after, int x, int y,
    int width, int height, uint flags);
"@
    for ($i = 0; $i -lt 60; $i++) {
        $session = Get-Process WindowsSandboxRemoteSession -ErrorAction SilentlyContinue |
            Where-Object { $_.StartTime -ge $startedAt -and $_.MainWindowHandle -ne [IntPtr]::Zero } | Select-Object -First 1
        if ($session) {
            $area = $screen.WorkingArea
            if ([ArkeTest.SandboxPlacement]::SetWindowPos($session.MainWindowHandle, 0, $area.X, $area.Y, 0, 0, 0x15)) {
                Write-Step "接続窓を $($screen.DeviceName) に移しました。"
                return
            }
        }
        Start-Sleep -Milliseconds 100
    }
    Write-Warning 'サブ画面に接続窓を移せませんでした。'
}

# サンドボックスの中の場所。空白を含めない(wsb exec のコマンド行をそのまま組み立てるため)。
$guestApp = 'C:\SandboxUi\app'
$guestTools = 'C:\SandboxUi\tools'
$guestOut = 'C:\SandboxUi\out'
$guestPwsh = 'C:\SandboxUi\pwsh'

function Write-Step([string]$message) {
    Write-Host "[$(Get-Date -Format 'HH:mm:ss')] $message"
}

function Invoke-Wsb([string[]]$arguments) {
    # wsb の失敗(ログオン前など)は終了コードで判断したいので、標準エラーで止まらないよう、ここだけ Continue にする。
    $ErrorActionPreference = 'Continue'
    $output = & wsb @arguments 2>&1 | ForEach-Object { "$_" } | Out-String
    return [pscustomobject]@{ ExitCode = $LASTEXITCODE; Output = $output.Trim() }
}

function Assert-NoRunningSandbox {
    # サンドボックスは同時に 1 台しか動かない。利用者のものを止めないよう、動いていたら始めない。
    $list = Invoke-Wsb @('list', '--raw')
    if ($list.ExitCode -ne 0) { throw "wsb が使えません: $($list.Output)" }
    $running = @(($list.Output | ConvertFrom-Json).WindowsSandboxEnvironments)
    if ($running.Count -gt 0) { throw "ほかのサンドボックスが動いています(wsb list)。閉じてから実行してください。" }
}

function New-SandboxConfig {
    $folders = @(
        @{ Host = $appDir; Guest = $guestApp; ReadOnly = 'true' },
        @{ Host = $PSScriptRoot; Guest = $guestTools; ReadOnly = 'true' },
        @{ Host = $runDir; Guest = $guestOut; ReadOnly = 'false' },
        @{ Host = $PwshDir; Guest = $guestPwsh; ReadOnly = 'true' }
    )
    # ホスト側のパスは利用者の環境しだいで & や < を含みうるので、XML 用に変換して埋め込む。
    $mapped = ($folders | ForEach-Object {
            "<MappedFolder><HostFolder>$([Security.SecurityElement]::Escape($_.Host))</HostFolder><SandboxFolder>$($_.Guest)</SandboxFolder><ReadOnly>$($_.ReadOnly)</ReadOnly></MappedFolder>"
        }) -join ''
    # vGPU は必ず切る。有効だとログオン中に dwm.exe が落ち続け、「接続が失われました」で止まる。
    return "<Configuration><vGPU>Disable</vGPU><Networking>Disable</Networking><ClipboardRedirection>Disable</ClipboardRedirection><MappedFolders>$mapped</MappedFolders></Configuration>"
}

function Wait-Logon([string]$id) {
    # wsb start だけではログオンされない。接続して ExistingLogin でコマンドが通るまで待つ。
    $deadline = (Get-Date).AddSeconds($LogonTimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        $probe = Invoke-Wsb @('exec', '--id', $id, '-r', 'ExistingLogin', '-c', 'cmd /c exit 0')
        if ($probe.ExitCode -eq 0) { return }
        Start-Sleep -Seconds 5
    }
    throw "サンドボックスに $LogonTimeoutSeconds 秒以内にログオンできませんでした。接続の窓に「接続が失われました」が出ていないか確かめてください。"
}

function Invoke-GuestTest([string]$id) {
    $command = "$guestPwsh\pwsh.exe -NoProfile -ExecutionPolicy Bypass -File $guestTools\guest\$GuestScript -AppSource $guestApp -ExeName $exeName -SampleDir $guestTools\sample -OutDir $guestOut"
    # wsb exec はゲストのプロセスが終わるまで戻らないため、別プロセスで動かして待つ時間に上限を付ける。
    $argumentLine = "exec --id $id -r ExistingLogin -c `"$command`""
    # wsb の出力(「次のプロセスはコード 0 で終了しました」など)は結果の表示に混ぜず、ログに残す。
    $wsbLog = Join-Path $runDir 'wsb-exec.log'
    $process = Start-Process wsb -ArgumentList $argumentLine -WindowStyle Hidden -PassThru -RedirectStandardOutput $wsbLog -RedirectStandardError "$wsbLog.err"
    # ハンドルを一度取っておかないと、終わった後の ExitCode が空になることがある。
    $null = $process.Handle
    if (-not $process.WaitForExit($TestTimeoutSeconds * 1000)) {
        $process.Kill()
        throw "ゲスト側の確認が $TestTimeoutSeconds 秒以内に終わりませんでした。"
    }
    # 成否の判定は result.json で行う。wsb exec が失敗した(ゲストのスクリプトを始められなかった)ときだけ知らせる。
    if ($process.ExitCode -ne 0) {
        Write-Host "wsb exec の終了コード $($process.ExitCode)(詳細: $wsbLog)" -ForegroundColor Yellow
    }
}

function Show-Result {
    $resultPath = Join-Path $runDir 'result.json'
    if (-not (Test-Path $resultPath)) {
        throw "result.json がありません。ゲスト側のログを見てください: $(Join-Path $runDir 'guest.log')"
    }

    $result = Get-Content $resultPath -Raw -Encoding UTF8 | ConvertFrom-Json
    foreach ($step in $result.steps) {
        $mark = if ($step.ok) { 'OK  ' } else { 'NG  ' }
        Write-Host "$mark$($step.name)  $($step.detail)"
    }
    $failed = @($result.steps | Where-Object { -not $_.ok }).Count
    Write-Host ''
    Write-Host "成功 $(@($result.steps).Count - $failed) / $(@($result.steps).Count)  出力先: $runDir"
    return $result.steps.Count -gt 0 -and $failed -eq 0
}

$sandboxId = $null
$startedAt = $null
$connect = $null
$passed = $false
try {
    Assert-NoRunningSandbox
    if (-not (Test-Path (Join-Path $PwshDir 'pwsh.exe'))) {
        throw "ゲスト用の PowerShell 7 がありません: $(Join-Path $PwshDir 'pwsh.exe')(zip 版を展開して置くか、-PwshDir で場所を指定してください)"
    }
    if (-not $SkipPublish) {
        Write-Step '発行中...'
        Publish-App
    }
    $binary = Join-Path $repoRoot 'target\release\arke.exe'
    if (-not (Test-Path -LiteralPath $binary)) {
        throw "発行物がありません: $binary (-SkipPublish を外して実行してください)"
    }
    New-Item -ItemType Directory -Force $appDir | Out-Null
    Copy-Item -LiteralPath $binary -Destination $appDir -Force
    New-Item -ItemType Directory -Force $runDir | Out-Null

    Write-Step 'サンドボックスを起動中...'
    $startedAt = Get-Date
    $start = Invoke-Wsb @('start', '--raw', '--config', (New-SandboxConfig))
    if ($start.ExitCode -ne 0) { throw "サンドボックスを起動できません: $($start.Output)" }
    $sandboxId = ($start.Output | ConvertFrom-Json).Id

    Write-Step "接続中(ID $sandboxId)。接続の窓が開きます(大きさは変えないでください)..."
    # wsb connect は窓を閉じるまで戻らないため、待たずに起動する。
    $connect = Start-Process wsb -ArgumentList "connect --id $sandboxId" -WindowStyle Hidden -PassThru
    Move-SandboxConnection
    Wait-Logon $sandboxId

    Write-Step 'ログオンしました。ゲスト側の確認を実行中...'
    Invoke-GuestTest $sandboxId
    $passed = Show-Result
}
catch {
    Write-Host "失敗: $($_.Exception.Message)" -ForegroundColor Red
    Write-Host "出力先: $runDir"
}
finally {
    # 途中で失敗しても、サンドボックスを残さない。
    if ($sandboxId) {
        Write-Step 'サンドボックスを停止中...'
        $stop = Invoke-Wsb @('stop', '--id', $sandboxId)
        if ($stop.ExitCode -ne 0) {
            $passed = $false
            Write-Host "停止できませんでした: $($stop.Output)" -ForegroundColor Yellow
        }
    }
    if ($connect -and -not $connect.HasExited) { $connect.Kill() }
    # 停止しても接続の窓(WindowsSandboxRemoteSession)は残り、「接続に失敗しました(0x80070002)」を出すため閉じる。
    # 利用者が別に開いたサンドボックスの窓は閉じないよう、この実行の後に起動したものに限る。
    if ($sandboxId -and $startedAt) {
        Get-Process WindowsSandboxRemoteSession -ErrorAction SilentlyContinue |
            Where-Object { $_.StartTime -ge $startedAt } |
            ForEach-Object { Stop-Process -Id $_.Id -ErrorAction SilentlyContinue }
    }
}

if (-not $passed) { exit 1 }
