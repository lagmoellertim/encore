# Starts a packaged Encore, checks that it's still running after a while and takes a picture of the screen.
# For CI: the pipeline runs it on what it installed.
param([Parameter(Mandatory)] [string] $Program, [Parameter(Mandatory)] [string] $Picture)
$ErrorActionPreference = 'Stop'
$folder = New-Item -ItemType Directory -Force (Split-Path $Picture)
$log = Join-Path $folder 'encore.log'
$env:RUST_LOG = 'info'
$p = Start-Process $Program -PassThru -RedirectStandardError $log -RedirectStandardOutput "$log.out"
$handle = $p.Handle # keeps the exit code readable
Start-Sleep 20
$running = -not $p.HasExited
$p.Refresh()
if ($running) { Write-Host "window: '$($p.MainWindowTitle)', $([int]($p.WorkingSet64 / 1MB)) MB" }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# The window by itself too: something else can cover it (Windows' own first questions, on GitHub's ARM machines).
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Win {
  public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out Rect r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr w, IntPtr dc, uint flags);
}
'@
if ($running -and $p.MainWindowHandle -ne [IntPtr]::Zero) {
  $r = New-Object Win+Rect
  [Win]::GetWindowRect($p.MainWindowHandle, [ref] $r) | Out-Null
  Write-Host "at $($r.Left),$($r.Top) to $($r.Right),$($r.Bottom)"
  $own = New-Object System.Drawing.Bitmap ($r.Right - $r.Left), ($r.Bottom - $r.Top)
  $g = [System.Drawing.Graphics]::FromImage($own)
  $dc = $g.GetHdc()
  [Win]::PrintWindow($p.MainWindowHandle, $dc, 2) | Out-Null # 2: what the graphics card drew
  $g.ReleaseHdc($dc)
  $own.Save((Join-Path $folder "window-$(Split-Path $Picture -Leaf)"))
}
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
[System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
$bmp.Save((Join-Path $folder (Split-Path $Picture -Leaf)))
if ($running) { $p.Kill() }
Get-Content $log, "$log.out" -TotalCount 60
if (-not $running) { throw "Encore ended by itself with $($p.ExitCode) (0x$('{0:X8}' -f $p.ExitCode))" }
if ($p.MainWindowTitle -ne 'Encore') { throw 'Encore has no window' }
