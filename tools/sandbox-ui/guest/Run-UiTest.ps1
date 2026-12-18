# サンドボックスの中で動く側(ホストから割り当てた PowerShell 7 で動かす。BOM 付き UTF-8 で保存する)。
# 見本データを用意してアプリを起動し、手順ごとに確かめて撮影し、result.json に書く。
# ホストの Invoke-SandboxUiTest.ps1 から wsb exec -r ExistingLogin で呼ばれる。
#Requires -Version 7
param(
    [Parameter(Mandatory)][string]$AppSource,
    [Parameter(Mandatory)][string]$ExeName,
    [Parameter(Mandatory)][string]$SampleDir,
    [Parameter(Mandatory)][string]$OutDir
)

$ErrorActionPreference = 'Stop'
if ($env:USERNAME -ne 'WDAGUtilityAccount' -or $PSScriptRoot -ne 'C:\SandboxUi\tools\guest') {
    throw 'Windows Sandbox のゲスト専用です。'
}
. (Join-Path $PSScriptRoot 'UiTestHelpers.ps1')

$logPath = Join-Path $OutDir 'guest.log'
# アプリが exe の隣に書く場合に備え、読み取り専用の割り当てから書ける場所へ写して起動する。
$appDir = 'C:\App'
$trialRoot = 'C:\Trial'
$steps = New-Object System.Collections.Generic.List[object]

function Write-Log([string]$message) {
    "[$(Get-Date -Format 'HH:mm:ss.fff')] $message" | Out-File $logPath -Append -Encoding UTF8
}

function Invoke-Step([string]$Name, [scriptblock]$Body) {
    # 1 つの手順の失敗で残りを止めない(どこまで動くかを一度に見たい)。結果と理由は result.json に残す。
    # $Body には撮影先のパスが渡る。戻り値(文字列)が result.json の detail になる。
    $shot = "$($steps.Count + 1)-$Name.png"
    try {
        $detail = & $Body (Join-Path $OutDir $shot)
        $steps.Add([ordered]@{ name = $Name; ok = $true; detail = "$detail"; screenshot = $shot })
        Write-Log "OK $Name $detail"
    }
    catch {
        $message = $_.Exception.Message
        $trace = $_.ScriptStackTrace
        # 失敗した時点の画面も残す(手順の中で撮る前に失敗した場合)。調べるときに一番役立つ。
        $path = Join-Path $OutDir $shot
        if ($script:handle -and -not (Test-Path $path)) {
            try { Save-WindowImage $script:handle $path } catch { $shot = $null }
        }
        $steps.Add([ordered]@{ name = $Name; ok = $false; detail = $message; screenshot = $shot })
        Write-Log "NG $Name $message`n$trace"
    }
}

function Assert-Equal($Expected, $Actual, [string]$What) {
    if ("$Expected" -ne "$Actual") { throw "$What が違います(期待: $Expected、実際: $Actual)" }
}

$expect = Get-Content (Join-Path $SampleDir 'expectations.json') -Raw | ConvertFrom-Json
$log = Join-Path $env:LOCALAPPDATA 'Arke\arke.log'
$settings = Join-Path $env:APPDATA 'Arke'
$process = $null
$handle = $null

function Wait-Folder([string]$Name) {
    [void](Wait-Until {
        $process.Refresh()
        if ($process.HasExited) { throw "Arke が終了しました ($($process.ExitCode))" }
        $process.MainWindowHandle -and $process.MainWindowTitle -like "*$Name*"
    } "フォルダー $Name の表示" 20 -Actual { $process.MainWindowTitle })
    $script:handle = $process.MainWindowHandle
    Start-Sleep -Milliseconds 600
}

try {
    New-Item -ItemType Directory -Force $appDir, $settings | Out-Null
    $exe = Join-Path $appDir $ExeName
    Copy-Item -LiteralPath (Join-Path $AppSource $ExeName) -Destination $exe
    Write-Log "SHA256 $((Get-FileHash $exe).Hash)"
    foreach ($folder in 'First', 'Second', 'Third') {
        New-Item -ItemType Directory -Force "$trialRoot\$folder" | Out-Null
        $folder | Set-Content "$trialRoot\$folder\$folder.txt"
    }
    @{
        onboarding_done = $true
        whats_new_auto = $false
        open_folders_in_arke = $true
        keep_running = $true
        update_auto = $false
        single_window = $true
    } | ConvertTo-Json | Set-Content (Join-Path $settings 'settings.json')
    $process = Start-Process -FilePath $exe -ArgumentList "$trialRoot\First" -PassThru
    Invoke-Step '起動' {
        param($shot)
        Wait-Folder 'First'
        Save-WindowImage $handle $shot
        Assert-Equal $expect.first $process.MainWindowTitle '起動直後のタイトル'
        $process.MainWindowTitle
    }
    Invoke-Step '関連付けから開く' {
        param($shot)
        $key = 'HKCU:\Software\Classes\Folder\shell\open\command'
        [void](Wait-Until {
            (Test-Path $key) -and (Get-Item $key).GetValue('') -like "*$exe*"
        } 'Arke の関連付け' -Actual { Get-Content $log -Tail 3 })
        Invoke-Item -LiteralPath "$trialRoot\Second"
        Wait-Folder 'Second'
        Save-WindowImage $handle $shot
        Assert-Equal $expect.second $process.MainWindowTitle 'シェル経由のタイトル'
        [void](Wait-Until {
            (Select-String -Path $log -SimpleMatch 'takeover: early path on' -Quiet) -and
            (Select-String -Path $log -SimpleMatch 'folder COM: open handed over: Delivered' -Quiet)
        } '監視と COM 経由の受信' -Actual { Get-Content $log -Tail 4 })
        $process.MainWindowTitle
    }
    Invoke-Step 'エクスプローラーから引き継ぐ' {
        param($shot)
        Start-Process -FilePath "$env:WINDIR\explorer.exe" -ArgumentList "$trialRoot\Third"
        Wait-Folder 'Third'
        Save-WindowImage $handle $shot
        Assert-Equal $expect.third $process.MainWindowTitle '引き継いだフォルダーのタイトル'
        [void](Wait-Until {
            Select-String -Path $log -Pattern 'takeover: early: ended .*Third' -Quiet
        } 'Explorer 起動直後の引き継ぎ' -Actual { Get-Content $log -Tail 5 })
        $process.MainWindowTitle
    }
}
catch {
    $steps.Add([ordered]@{ name = '準備'; ok = $false; detail = $_.Exception.Message; screenshot = $null })
    Write-Log "NG setup $($_.Exception.Message)`n$($_.ScriptStackTrace)"
}
finally {
    if (Test-Path $log) { Copy-Item -LiteralPath $log -Destination $OutDir }
    [ordered]@{ finishedAt = (Get-Date).ToString('o'); steps = $steps } |
        ConvertTo-Json -Depth 5 | Set-Content (Join-Path $OutDir 'result.json') -Encoding UTF8
    Write-Log 'end'
}
