# タブの中の移動で開いているタブに切り替わること(docs/fork/one-tab-on-move.md)を、実際のキー操作で確かめる。
param([string]$AppSource, [string]$ExeName, [string]$SampleDir, [string]$OutDir)

$ErrorActionPreference = 'Stop'
if ($env:USERNAME -ne 'WDAGUtilityAccount' -or $PSScriptRoot -ne 'C:\SandboxUi\tools\guest') {
    throw 'Windows Sandbox のゲスト専用です。'
}
. (Join-Path $PSScriptRoot 'UiTestHelpers.ps1')
Add-Type -Name Place -Namespace OneTab -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern bool SetForegroundWindow(System.IntPtr window);
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern System.IntPtr GetForegroundWindow();
'@

$logPath = Join-Path $OutDir 'guest.log'
$settings = Join-Path $env:APPDATA 'Arke'
$settingsFile = Join-Path $settings 'settings.json'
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

function Send-Keys([string]$Keys) {
    [System.Windows.Forms.SendKeys]::SendWait($Keys)
    Start-Sleep -Milliseconds 500
}

function Assert-Title([string]$Name) {
    [void](Wait-Until { $process.Refresh(); $process.MainWindowTitle -like "*$Name*" } "$Name の表示" 10 -Actual { $process.MainWindowTitle })
    $process.MainWindowTitle
}

# 1つ目のタブで First、2つ目のタブで subfolder を開き、1つ目を前面にする。
function Start-TwoTabs {
    $script:process = Start-Process -FilePath $exe -ArgumentList $folder -PassThru
    [void](Wait-Until { $process.Refresh(); $process.MainWindowHandle -ne [IntPtr]::Zero } 'ウィンドウの表示' 20)
    $script:handle = $process.MainWindowHandle
    [void](Assert-Title 'First')
    Start-Sleep -Milliseconds 800
    [void][OneTab.Place]::SetForegroundWindow($handle)
    [void](Wait-Until { [OneTab.Place]::GetForegroundWindow() -eq $handle } 'ウィンドウの前面表示' 5)
    Send-Keys '^t'; Send-Keys "$folder\subfolder"; Send-Keys '{ENTER}'
    [void](Assert-Title 'subfolder')
    Send-Keys '^1'
    [void](Assert-Title 'First')
}

function Stop-Arke {
    [void]$process.CloseMainWindow()
    if (-not $process.WaitForExit(10000)) { throw 'Arke が終了しません' }
}

try {
    New-Item -ItemType Directory -Force 'C:\App', $settings, "$folder\subfolder" | Out-Null
    Copy-Item -LiteralPath (Join-Path $AppSource $ExeName) -Destination $exe
    $values = @{
        onboarding_done = $true; whats_new_auto = $false; open_folders_in_arke = $false
        keep_running = $false; update_auto = $false; language = 'ja'
    }
    $values | ConvertTo-Json | Set-Content $settingsFile
    Start-TwoTabs

    Invoke-Step 'オフでは同じタブで開く' {
        Send-Keys 'sub'; Send-Keys '{ENTER}'
        [void](Assert-Title 'subfolder')
        Send-Keys '^2'; Send-Keys '^1'
        Assert-Title 'subfolder'
    }
    Invoke-Step '設定の行' {
        Send-Keys '^,'; Send-Keys '^f'; Send-Keys 'duplicate'; Send-Keys '{ENTER}'
        Start-Sleep -Milliseconds 800
    }
    Stop-Arke
    Remove-Item (Join-Path $settings 'session.json') -ErrorAction SilentlyContinue
    $values.one_tab_on_move = $true
    $values | ConvertTo-Json | Set-Content $settingsFile
    Start-TwoTabs

    Invoke-Step 'オンではEnterで開いているタブへ' {
        Send-Keys 'sub'; Send-Keys '{ENTER}'
        Assert-Title 'subfolder'
    }
    Invoke-Step '元のタブはそのまま' {
        Send-Keys '^1'
        Assert-Title 'First'
    }
    Invoke-Step '上へで親のタブへ' {
        Send-Keys '^2'; [void](Assert-Title 'subfolder')
        Send-Keys '%{UP}'; [void](Assert-Title 'First')
        Send-Keys '^2'
        Assert-Title 'subfolder'
    }
    Invoke-Step 'オンの設定の行' {
        Send-Keys '^,'; Send-Keys '^f'; Send-Keys 'duplicate'; Send-Keys '{ENTER}'
        Start-Sleep -Milliseconds 800
    }
}
catch {
    $steps.Add([ordered]@{ name = '準備'; ok = $false; detail = $_.Exception.Message; screenshot = $null })
    Write-Log "NG setup $($_.Exception.Message)`n$($_.ScriptStackTrace)"
}
finally {
    $appLog = Join-Path $env:LOCALAPPDATA 'Arke\arke.log'
    if (Test-Path $appLog) { Copy-Item -LiteralPath $appLog -Destination $OutDir }
    [ordered]@{ finishedAt = (Get-Date).ToString('o'); steps = $steps } |
        ConvertTo-Json -Depth 5 | Set-Content (Join-Path $OutDir 'result.json') -Encoding UTF8
    Write-Log 'end'
}
