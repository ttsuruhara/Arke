# フォルダーごとの検索語の履歴(docs/fork/folder-search-terms.md)を、実際のキー操作で確かめる。
# GPUI のテストではフォーカスが外れた通知が届かないため、その経路はここで確かめる。
param([string]$AppSource, [string]$ExeName, [string]$SampleDir, [string]$OutDir)

$ErrorActionPreference = 'Stop'
if ($env:USERNAME -ne 'WDAGUtilityAccount' -or $PSScriptRoot -ne 'C:\SandboxUi\tools\guest') {
    throw 'Windows Sandbox のゲスト専用です。'
}
. (Join-Path $PSScriptRoot 'UiTestHelpers.ps1')
Add-Type -Name Place -Namespace SearchTerms -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern bool SetWindowPos(System.IntPtr window, System.IntPtr after, int x, int y,
    int width, int height, uint flags);
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern bool SetForegroundWindow(System.IntPtr window);
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern System.IntPtr GetForegroundWindow();
'@

$logPath = Join-Path $OutDir 'guest.log'
$settings = Join-Path $env:APPDATA 'Arke'
$store = Join-Path $settings 'folder_searches.json'
$appLog = Join-Path $env:LOCALAPPDATA 'Arke\arke.log'
$folder = 'C:\Trial\First'
$exe = Join-Path 'C:\App' $ExeName
$steps = New-Object System.Collections.Generic.List[object]
$process = $null
$handle = [IntPtr]::Zero

function Write-Log([string]$message) {
    "[$(Get-Date -Format 'HH:mm:ss.fff')] $message" | Out-File $logPath -Append -Encoding UTF8
}

function Invoke-Step([string]$Name, [scriptblock]$Body) {
    $shot = "$($steps.Count + 1)-$Name.png"
    $ok = $true
    try { $detail = & $Body }
    catch { $ok = $false; $detail = $_.Exception.Message; Write-Log $_.ScriptStackTrace }
    try { Save-WindowImage $handle (Join-Path $OutDir $shot) } catch { $shot = $null }
    $steps.Add([ordered]@{ name = $Name; ok = $ok; detail = "$detail"; screenshot = $shot })
    Write-Log "$(if ($ok) { 'OK' } else { 'NG' }) $Name $detail"
}

function Get-Searches([string]$Path = $folder) {
    if (-not (Test-Path $store)) { return @() }
    $file = Get-Content $store -Raw -Encoding UTF8 | ConvertFrom-Json
    @($file.folders | Where-Object { $_.path -eq $Path } | ForEach-Object { $_.searches })
}

function Assert-Searches([string[]]$Expected) {
    $want = $Expected -join ','
    [void](Wait-Until { ((Get-Searches) -join ',') -eq $want } "履歴 [$want]" 5 -Actual { (Get-Searches) -join ',' })
    "[$want]"
}

function Set-Front([IntPtr]$Window) {
    [void][SearchTerms.Place]::SetForegroundWindow($Window)
    [void](Wait-Until { [SearchTerms.Place]::GetForegroundWindow() -eq $Window } 'ウィンドウの前面表示' 5)
}

function Send-Keys([string]$Keys) {
    [System.Windows.Forms.SendKeys]::SendWait($Keys)
    Start-Sleep -Milliseconds 500
}

function Start-Arke {
    $script:process = Start-Process -FilePath $exe -ArgumentList $folder -PassThru
    [void](Wait-Until {
        $process.Refresh()
        $process.MainWindowHandle -ne [IntPtr]::Zero -and $process.MainWindowTitle -like '*First*'
    } 'フォルダーの表示' 20 -Actual { $process.MainWindowTitle })
    $script:handle = $process.MainWindowHandle
    Start-Sleep -Milliseconds 800
    Set-Front $handle
}

function Stop-Arke {
    [void]$process.CloseMainWindow()
    if (-not $process.WaitForExit(10000)) { throw 'Arke が終了しません' }
}

try {
    New-Item -ItemType Directory -Force 'C:\App', $settings, "$folder\subfolder" | Out-Null
    Copy-Item -LiteralPath (Join-Path $AppSource $ExeName) -Destination $exe
    foreach ($name in 'alpha.txt', 'alphabet.txt', 'beta.txt', 'gamma.txt', 'delta.jpg') {
        $name | Set-Content (Join-Path $folder $name)
    }
    @{
        onboarding_done = $true; whats_new_auto = $false; open_folders_in_arke = $false
        keep_running = $false; update_auto = $false; language = 'ja'
    } | ConvertTo-Json | Set-Content (Join-Path $settings 'settings.json')
    Start-Arke

    Invoke-Step '下キーで一覧へ移ると記録' {
        Send-Keys '^f'; Send-Keys 'alpha'; Send-Keys '{DOWN}'
        Assert-Searches 'alpha'
    }
    Invoke-Step '打ち足すと置き換え' {
        Send-Keys '^f'; Send-Keys '{END}'; Send-Keys 'bet'; Send-Keys '{TAB}'
        Assert-Searches 'alphabet'
    }
    Invoke-Step 'Escと0件は記録しない' {
        Send-Keys '{ESC}'; Send-Keys '^f'; Send-Keys 'gamma'; Send-Keys '{ESC}'
        Send-Keys '^f'; Send-Keys 'zzz'; Send-Keys '{TAB}'; Start-Sleep -Milliseconds 800
        Assert-Searches 'alphabet'
    }
    Invoke-Step '別のウィンドウへ切り替えても記録しない' {
        Send-Keys '{ESC}'; Send-Keys '^f'; Send-Keys 'del'
        # サンドボックスにはメモ帳が無いので、このスクリプトの窓へ切り替える。
        $other = New-Object System.Windows.Forms.Form
        $other.Show()
        Set-Front $other.Handle
        [System.Windows.Forms.Application]::DoEvents()
        Start-Sleep -Milliseconds 1200
        $during = (Get-Searches) -join ','
        $other.Close()
        Set-Front $handle
        if ($during -ne 'alphabet') { throw "切り替え中に記録された: $during" }
        Send-Keys '{ESC}'
        Assert-Searches 'alphabet'
    }
    Invoke-Step 'Enterでフォルダーを開くと記録' {
        Send-Keys '^f'; Send-Keys 'subf'; Send-Keys '{ENTER}'
        [void](Wait-Until { $process.Refresh(); $process.MainWindowTitle -like '*subfolder*' } '開く' 10)
        $detail = Assert-Searches 'subf', 'alphabet'
        if (@(Get-Searches "$folder\subfolder").Count) { throw '開いた先に記録された' }
        Send-Keys '^f'
        $detail
    }
    Invoke-Step '空の検索ボックスに候補' {
        Send-Keys '{ESC}'; Send-Keys '%{UP}'
        [void](Wait-Until { $process.Refresh(); $process.MainWindowTitle -like '*First*' } '戻る' 10)
        Send-Keys '^f'; Send-Keys '%{DOWN}'; Send-Keys '{DOWN}'
    }
    Invoke-Step 'Deleteで消す' {
        Send-Keys '{DELETE}'
        Assert-Searches 'alphabet'
    }
    Invoke-Step 'Enterで選ぶと検索' {
        Send-Keys '{ENTER}'
    }
    Invoke-Step '小さいウィンドウに候補5件' {
        Send-Keys '{ESC}'
        foreach ($text in 'beta', 'gamma', 'type:image delta', 'alpha.txt') {
            Send-Keys '^f'; Send-Keys $text; Send-Keys '{DOWN}'; Send-Keys '{ESC}'
        }
        $detail = Assert-Searches 'alpha.txt', 'type:image delta', 'gamma', 'beta', 'alphabet'
        [void][SearchTerms.Place]::SetWindowPos($handle, [IntPtr]::Zero, 0, 0, 760, 560, 0x14)
        Start-Sleep -Milliseconds 500
        Send-Keys '^f'
        $detail
    }
    Invoke-Step '記録した直後に閉じても残る' {
        Send-Keys 'txt'
        [System.Windows.Forms.SendKeys]::SendWait('{DOWN}')
        Start-Sleep -Milliseconds 100
        Stop-Arke
        $detail = Assert-Searches 'txt', 'alpha.txt', 'type:image delta', 'gamma', 'beta'
        Start-Arke
        Send-Keys '^f'
        $detail
    }
    Invoke-Step '壊れたファイルでも起動' {
        Stop-Arke
        'broken{' | Set-Content $store
        Start-Arke
        Send-Keys '^f'; Send-Keys 'beta'; Send-Keys '{DOWN}'
        if (-not (Select-String -Path $appLog -SimpleMatch 'is not a folder searches file' -Quiet)) { throw '警告がログにない' }
        Assert-Searches 'beta'
    }
    Invoke-Step '設定の行' {
        [void][SearchTerms.Place]::SetWindowPos($handle, [IntPtr]::Zero, 0, 0, 1200, 760, 0x14)
        Send-Keys '{ESC}'; Send-Keys '^,'; Send-Keys '^f'; Send-Keys 'history'; Send-Keys '{DOWN 5}'; Send-Keys '{ENTER}'
        Start-Sleep -Milliseconds 800
    }
}
catch {
    $steps.Add([ordered]@{ name = '準備'; ok = $false; detail = $_.Exception.Message; screenshot = $null })
    Write-Log "NG setup $($_.Exception.Message)`n$($_.ScriptStackTrace)"
}
finally {
    foreach ($file in $appLog, $store) { if (Test-Path $file) { Copy-Item -LiteralPath $file -Destination $OutDir } }
    [ordered]@{ finishedAt = (Get-Date).ToString('o'); steps = $steps } |
        ConvertTo-Json -Depth 5 | Set-Content (Join-Path $OutDir 'result.json') -Encoding UTF8
    Write-Log 'end'
}
