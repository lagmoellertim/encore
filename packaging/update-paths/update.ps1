# Takes an installed 0.5.0 through a whole update to the new installer, driven by its keys as a person would.
# stand-in.sh ran before. For CI (macOS and Linux: update.sh).
param([Parameter(Mandatory)] [string] $Files, [Parameter(Mandatory)] [string] $Pictures)
$ErrorActionPreference = 'Stop'
$folder = (New-Item -ItemType Directory -Force $Pictures).FullName
$program = "$env:LOCALAPPDATA\Encore\encore.exe"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$shell = New-Object -ComObject WScript.Shell
$script:step = 0
function Picture($name) {
  $script:step++
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save("$folder\$script:step-$name.png")
}
function Key($keys) { [void]$shell.AppActivate($old.Id); [System.Windows.Forms.SendKeys]::SendWait($keys) }

$p = Start-Process "$Files\old\encore-0.5.0-windows-x64-setup.exe" -ArgumentList '/S' -PassThru -Wait
if ($p.ExitCode) { throw "0.5.0's installer ended with $($p.ExitCode)" }
$before = (Get-FileHash $program).Hash
$env:RUST_LOG = 'info'
$old = Start-Process $program -PassThru -RedirectStandardError "$folder\encore.err" -RedirectStandardOutput "$folder\encore.log"
Start-Sleep 30
Picture 'menu'
Key '{ENTER}' # an empty library: the menu starts on Settings
Start-Sleep 5
foreach ($i in 1..7) { Key '{PGDN}'; Start-Sleep -Milliseconds 700 }
Start-Sleep 1
Picture 'about'
Key '{ENTER}'
Start-Sleep 3
Picture 'card'
Key '{ENTER}'
$updated = $false
foreach ($i in 1..180) {
  Start-Sleep 1
  if ($i -eq 8) { Picture 'installing' }
  if (-not $old.HasExited -or -not (Test-Path "$env:LOCALAPPDATA\Encore\unins000.exe")) { continue }
  $now = try { (Get-FileHash $program).Hash } catch { '' }
  if ($now -and $now -ne $before) { $updated = $true; break }
}
Start-Sleep 25
Picture 'new'
Add-Type -Namespace Test -Name Front -MemberDefinition '
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);'
$front = 0
[void][Test.Front]::GetWindowThreadProcessId([Test.Front]::GetForegroundWindow(), [ref]$front)
$runs = @(Get-Process encore -ErrorAction SilentlyContinue | Where-Object { $_.Id -ne $old.Id })
$entries = @(Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | Where-Object { "$($_.DisplayName)" -like 'Encore*' })
$entries | Format-List PSChildName, DisplayName, DisplayVersion, UninstallString
Get-Content "$folder\encore.log", "$folder\encore.err" -ErrorAction SilentlyContinue | Select-Object -Last 40
Get-Content "$env:RUNNER_TEMP\release-page.log" -ErrorAction SilentlyContinue | Select-Object -Last 20
if (-not $updated) { throw "0.5.0 wasn't replaced, or is still running" }
if (-not $runs) { throw "the new version isn't running" }
if ($runs.Id -notcontains $front) { throw "the new version isn't in front: $((Get-Process -Id $front).Name) is" }
if ($entries.Count -ne 1) { throw "Windows lists Encore $($entries.Count) times" }
$runs | Stop-Process -Force
Write-Host 'updated from 0.5.0, and the new version runs'

# The updated copy is used for an evening
uv run --project tests/app pytest tests/app --slow --out "$folder\evening" --expect-version $env:VERSION --encore $program
if ($LASTEXITCODE) { throw 'the updated copy failed its tests' }
