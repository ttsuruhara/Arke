# サイドバーのホバー(docs/fork/sidebar-hover-color.md)を、場所の種類とテーマごとに実際のマウスで確かめる。
# マウスを載せる前と後の画素を比べ、選んだ色を選んだ割合で重ねた色になっているかを測る。
param([string]$AppSource, [string]$ExeName, [string]$SampleDir, [string]$OutDir)

$ErrorActionPreference = 'Stop'
if ($env:USERNAME -ne 'WDAGUtilityAccount' -or $PSScriptRoot -ne 'C:\SandboxUi\tools\guest') {
    throw 'Windows Sandbox のゲスト専用です。'
}
. (Join-Path $PSScriptRoot 'UiTestHelpers.ps1')
Add-Type -Name Pointer -Namespace SidebarHover -MemberDefinition @'
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern bool SetForegroundWindow(System.IntPtr window);
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern System.IntPtr GetForegroundWindow();
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern bool SetProcessDpiAwarenessContext(System.IntPtr context);
[System.Runtime.InteropServices.DllImport("user32.dll")]
public static extern void mouse_event(uint flags, int x, int y, int data, System.UIntPtr extra);
'@
[void][SidebarHover.Pointer]::SetProcessDpiAwarenessContext([IntPtr](-4))

$logPath = Join-Path $OutDir 'guest.log'
$settings = Join-Path $env:APPDATA 'Arke'
$settingsFile = Join-Path $settings 'settings.json'
$folder = 'C:\Trial\First'
$exe = Join-Path 'C:\App' $ExeName
$steps = New-Object System.Collections.Generic.List[object]
$process = $null
$handle = [IntPtr]::Zero
# 画素の読み取りと色の丸めの誤差。
$tolerance = 3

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
    Start-Sleep -Milliseconds 400
}

function Move-Pointer([int]$X, [int]$Y) {
    [System.Windows.Forms.Cursor]::Position = [System.Drawing.Point]::new($X, $Y)
    Start-Sleep -Milliseconds 300
}

function Start-Arke([hashtable]$Look) {
    Remove-Item (Join-Path $settings 'session.json') -ErrorAction SilentlyContinue
    $values = @{
        onboarding_done = $true; whats_new_auto = $false; open_folders_in_arke = $false
        keep_running = $false; update_auto = $false; language = 'ja'; tab_layout = 'vertical'
        favorites = @('C:\Trial\Tile'); pinned = @('C:\Trial\Listed'); recycle_pinned = $true
        # ごみ箱は、場所の並びに置いたときだけ行になる。
        sidebar_foot = @('settings')
    }
    foreach ($key in $Look.Keys) { $values[$key] = $Look[$key] }
    $values | ConvertTo-Json | Set-Content $settingsFile
    $script:process = Start-Process -FilePath $exe -ArgumentList $folder -PassThru
    [void](Wait-Until { $process.Refresh(); $process.MainWindowHandle -ne [IntPtr]::Zero } 'ウィンドウの表示' 20)
    $script:handle = $process.MainWindowHandle
    [void](Wait-Until { $process.Refresh(); $process.MainWindowTitle -like '*First*' } 'First の表示' 10)
    [void][SidebarHover.Pointer]::SetForegroundWindow($handle)
    [void](Wait-Until { [SidebarHover.Pointer]::GetForegroundWindow() -eq $handle } 'ウィンドウの前面表示' 5)
    Start-Sleep -Milliseconds 600
}

function Stop-Arke {
    [void]$process.CloseMainWindow()
    if (-not $process.WaitForExit(10000)) { throw 'Arke が終了しません' }
}

# 名前が合う要素のうち、いちばん左にあるもの(サイドバーのもの)の枠。
function Find-Place([string]$Name) {
    $byName = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    Wait-Until {
        [System.Windows.Automation.AutomationElement]::FromHandle($handle).FindAll('Descendants', $byName) |
            ForEach-Object { $_.Current.BoundingRectangle } |
            Where-Object { $_.Width -gt 0 -and $_.Height -gt 0 -and -not $_.IsEmpty } |
            Sort-Object X | Select-Object -First 1
    } "$Name の表示" 4
}

function Get-Pixel([int]$X, [int]$Y) {
    $rect = New-Object SandboxUiNative+RECT
    [void][SandboxUiNative]::GetWindowRect($handle, [ref]$rect)
    $path = Join-Path $env:TEMP 'pixel.png'
    Save-WindowImage $handle $path
    $image = [System.Drawing.Bitmap]::new($path)
    try { $image.GetPixel($X - $rect.Left, $Y - $rect.Top) } finally { $image.Dispose() }
}

# $Rgb を $Percent % で重ねた色になるか($Rgb が $null なら、その色にならないこと)を測る。
function Test-Hover([string]$Name, [int[]]$Rgb, [int]$Percent, [switch]$Unchanged) {
    $place = Find-Place $Name
    # 文字とアイコンを避けて、角丸の内側の左端を読む。
    $x = [int]($place.X + 4); $y = [int]($place.Y + $place.Height / 2)
    $away = [int]($place.X + 700)
    Move-Pointer $away 5
    $before = Get-Pixel $x $y
    Move-Pointer ([int]($place.X + $place.Width / 2)) $y
    $after = Get-Pixel $x $y
    $base = $before.R, $before.G, $before.B
    $seen = $after.R, $after.G, $after.B
    $want = 0..2 | ForEach-Object { [int][Math]::Round($base[$_] + ($Rgb[$_] - $base[$_]) * $Percent / 100) }
    $off = (0..2 | ForEach-Object { [Math]::Abs($seen[$_] - $want[$_]) } | Measure-Object -Maximum).Maximum
    $text = "$Name 前 $($base -join ',') 後 $($seen -join ',') 選んだ色なら $($want -join ',')"
    if ($Unchanged) {
        if ($off -le $tolerance) { throw "選んだ色になっています: $text" }
    } elseif ($off -gt $tolerance) { throw "色が違います: $text" }
    $text
}

try {
    New-Item -ItemType Directory -Force 'C:\App', $settings, $folder, 'C:\Trial\Tile', 'C:\Trial\Listed' | Out-Null
    Copy-Item -LiteralPath (Join-Path $AppSource $ExeName) -Destination $exe
    # 補助関数の引数($Name、$Condition など)と同じ名前の変数は、渡したブロックの中で隠れるので使わない。
    $blue = 0, 120, 212
    $places = 'ホーム', 'Listed', 'Tile', 'ごみ箱'
    foreach ($theme in 'dark', 'light') {
        $look = @{ theme = $theme; sidebar_hover_color = '#0078d4'; sidebar_hover_opacity = 25 }
        Invoke-Step "$theme-起動" { Start-Arke $look }
        foreach ($place in $places) { Invoke-Step "$theme-$place" { Test-Hover $place $blue 25 } }
        Stop-Arke
    }
    Invoke-Step '折りたたみ-起動' {
        Start-Arke @{ theme = 'dark'; sidebar_collapsed = $true; sidebar_hover_color = '#0078d4'; sidebar_hover_opacity = 25 }
    }
    foreach ($place in 'ホーム', 'Listed', 'Tile') { Invoke-Step "折りたたみ-$place" { Test-Hover $place $blue 25 } }
    Invoke-Step '折りたたみ-設定ボタンは変わらない' { Test-Hover '設定' $blue 25 -Unchanged }
    Stop-Arke
    Invoke-Step '既定-起動' { Start-Arke @{ theme = 'dark' } }
    # 黒テーマの既定: 行は文字色の 4.5%、タイルは 8%。割合は整数で渡すので、近い値で比べる。
    Invoke-Step '既定-Listed' { Test-Hover 'Listed' @(205, 208, 213) 4 }
    Invoke-Step '既定-Tile' { Test-Hover 'Tile' @(205, 208, 213) 8 }
    Stop-Arke
    Invoke-Step '設定の行' {
        Start-Arke @{ theme = 'dark'; dark_shade = 'gray'; sidebar_hover_opacity = 25 }
        Send-Keys '^,'; Send-Keys '^f'; Send-Keys 'sidebar hover'; Send-Keys '{ENTER}'
        # 見出し・見本・注意・濃さ・色が1画面に入る所まで送る(0x0800 = ホイール)。
        $rect = New-Object SandboxUiNative+RECT
        [void][SandboxUiNative]::GetWindowRect($handle, [ref]$rect)
        Move-Pointer ([int]($rect.Left + 1000)) ([int]($rect.Top + 330))
        1..5 | ForEach-Object { [SidebarHover.Pointer]::mouse_event(0x0800, 0, 0, -120, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80 }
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
