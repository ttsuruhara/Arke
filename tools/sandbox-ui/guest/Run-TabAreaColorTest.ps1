# タブ欄の背景色(docs/fork/tab-area-color.md)を、タブの置き場所とテーマごとに撮る。色は画像を見て確かめる。
param([string]$AppSource, [string]$ExeName, [string]$SampleDir, [string]$OutDir)

$ErrorActionPreference = 'Stop'
if ($env:USERNAME -ne 'WDAGUtilityAccount' -or $PSScriptRoot -ne 'C:\SandboxUi\tools\guest') {
    throw 'Windows Sandbox のゲスト専用です。'
}
. (Join-Path $PSScriptRoot 'UiTestHelpers.ps1')
Add-Type -Name Place -Namespace TabArea -MemberDefinition @'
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

function Start-Arke([hashtable]$Look) {
    Remove-Item (Join-Path $settings 'session.json') -ErrorAction SilentlyContinue
    $values = @{
        onboarding_done = $true; whats_new_auto = $false; open_folders_in_arke = $false
        keep_running = $false; update_auto = $false; language = 'ja'
    }
    foreach ($key in $Look.Keys) { $values[$key] = $Look[$key] }
    $values | ConvertTo-Json | Set-Content $settingsFile
    $script:process = Start-Process -FilePath $exe -ArgumentList $folder -PassThru
    [void](Wait-Until { $process.Refresh(); $process.MainWindowHandle -ne [IntPtr]::Zero } 'ウィンドウの表示' 20)
    $script:handle = $process.MainWindowHandle
    [void](Assert-Title 'First')
    Start-Sleep -Milliseconds 800
    [void][TabArea.Place]::SetForegroundWindow($handle)
    [void](Wait-Until { [TabArea.Place]::GetForegroundWindow() -eq $handle } 'ウィンドウの前面表示' 5)
    Send-Keys '^t'; Send-Keys "$folder\subfolder"; Send-Keys '{ENTER}'
    Assert-Title 'subfolder'
}

function Stop-Arke {
    [void]$process.CloseMainWindow()
    if (-not $process.WaitForExit(10000)) { throw 'Arke が終了しません' }
}

try {
    New-Item -ItemType Directory -Force 'C:\App', $settings, "$folder\subfolder" | Out-Null
    Copy-Item -LiteralPath (Join-Path $AppSource $ExeName) -Destination $exe
    $places = [ordered]@{
        '縦' = @{ tab_layout = 'vertical' }
        '専用の行' = @{ tab_layout = 'horizontal'; tab_strip_place = 'own_row' }
        'タイトルバー' = @{ tab_layout = 'horizontal'; tab_strip_place = 'title_bar' }
    }
    $colors = [ordered]@{ dark = @('default', '#1f3a5f'); light = @('#cfe0f5') }
    foreach ($theme in $colors.Keys) {
        foreach ($color in $colors[$theme]) {
            foreach ($place in $places.Keys) {
                $look = @{ theme = $theme; tab_area_background = $color } + $places[$place]
                Invoke-Step "$place-$theme-$($color.TrimStart('#'))" { Start-Arke $look }
                Stop-Arke
            }
        }
    }
    Invoke-Step '設定の行' {
        [void](Start-Arke (@{ theme = 'dark'; tab_area_background = '#808080' } + $places['縦']))
        Send-Keys '^,'; Send-Keys '^f'; Send-Keys 'tab area'; Send-Keys '{ENTER}'
        Start-Sleep -Milliseconds 800
    }
    Stop-Arke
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
