Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class SandboxUiNative {
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    public struct RECT { public int Left, Top, Right, Bottom; }
}
'@
function Wait-Until([scriptblock]$Condition, [string]$What, [int]$TimeoutSeconds = 15, [scriptblock]$Actual) {
    # 時間切れのとき、$Actual があればその結果(実際の値)を理由に添える。何が違ったかが result.json だけで分かる。
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        $value = & $Condition
        if ($value) { return $value }
        Start-Sleep -Milliseconds 250
    }
    $suffix = if ($Actual) { "(実際: $((& $Actual) -join ' / '))" } else { '' }
    throw "$TimeoutSeconds 秒待っても $What になりませんでした$suffix。"
}

function Save-WindowImage([IntPtr]$Handle, [string]$Path) {
    # PrintWindow はほかの窓に隠れていても撮れる。2 = PW_RENDERFULLCONTENT(DirectX で描く窓も写す)。
    $rect = New-Object SandboxUiNative+RECT
    [void][SandboxUiNative]::GetWindowRect($Handle, [ref]$rect)
    $bitmap = New-Object System.Drawing.Bitmap ($rect.Right - $rect.Left), ($rect.Bottom - $rect.Top)
    try {
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $hdc = $graphics.GetHdc()
        $ok = [SandboxUiNative]::PrintWindow($Handle, $hdc, 2)
        $graphics.ReleaseHdc($hdc)
        $graphics.Dispose()
        if (-not $ok) { throw "PrintWindow が失敗しました: $Path" }
        $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    }
    finally {
        $bitmap.Dispose()
    }
}
