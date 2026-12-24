# Lets an installed Encore update itself for real: it finds the signed installer on a server of this machine, runs it and
# is started again by it. For CI (macOS and Linux: try-update.sh).
param([Parameter(Mandatory)] [string] $Files, [Parameter(Mandatory)] [string] $Package, [Parameter(Mandatory)] [string] $Picture)
$ErrorActionPreference = 'Stop'
$folder = New-Item -ItemType Directory -Force (Split-Path $Picture)
$program = "$env:LOCALAPPDATA\Encore\encore.exe"
$manifest = Join-Path $Files 'latest.json'
(Get-Content -Raw $manifest) -replace 'https://github\.com/[^"]*/', 'http://127.0.0.1:8123/' | Set-Content -NoNewline $manifest
$server = Start-Process python -ArgumentList '-m', 'http.server', '8123', '--bind', '127.0.0.1', '--directory', $Files -PassThru `
  -RedirectStandardError "$folder\server.log" -RedirectStandardOutput "$folder\server.out"

$p = Start-Process (Join-Path $Files $Package) -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES' -PassThru -Wait
if ($p.ExitCode) { throw "the installer ended with $($p.ExitCode)" }
# Marked, so that the new one can be told apart: bytes after a program's end change nothing for it
$new = (Get-FileHash $program).Hash
$bytes = [Text.Encoding]::ASCII.GetBytes('before')
foreach ($i in 1..30) { # Windows' virus scanner may still be reading it
  try { $file = [IO.File]::Open($program, 'Append'); break } catch { if ($i -eq 30) { Get-Process encore -ErrorAction SilentlyContinue; throw }; Start-Sleep 1 }
}
$file.Write($bytes, 0, $bytes.Length); $file.Close()

$env:ENCORE_TRY_UPDATE = 'http://127.0.0.1:8123/latest.json'
$env:RUST_LOG = 'info'
$old = Start-Process $program -PassThru -RedirectStandardError "$folder\update.err" -RedirectStandardOutput "$folder\update.log"
$updated = $false
foreach ($i in 1..120) {
  Start-Sleep 1
  if (-not $old.HasExited) { continue }
  $now = try { (Get-FileHash $program).Hash } catch { '' } # the installer may be writing it
  if ($now -eq $new) { $updated = $true; break }
}
Start-Sleep 20
$runs = @(Get-Process encore -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $old.Id })
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
[System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
$bmp.Save((Join-Path $folder (Split-Path $Picture -Leaf)))
Get-Content "$folder\update.log" | Select-String 'updates'
$runs | Stop-Process -Force
Stop-Process $server -Force
if (-not $updated) { throw "the installer didn't replace the old copy, or the old copy is still running" }
if (-not $runs) { throw "the updated Encore isn't running" }
Write-Host 'updated, and the new copy is running'
