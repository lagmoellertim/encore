# Tests the Windows installer on a real Windows, with a small program standing in for encore.exe.
# It installs and removes Encore for the current user: run it only on a machine without Encore (CI).
#
# Usage: test.ps1 -Setup <our setup.exe> -Previous <a Tauri-built setup.exe> -Version <ours> -Shots <folder> [-Msi <0.2.0's MSI>]
param(
  [Parameter(Mandatory)] [string] $Setup,
  [Parameter(Mandatory)] [string] $Previous,
  [Parameter(Mandatory)] [string] $Version,
  [Parameter(Mandatory)] [string] $Shots,
  [string] $Msi
)
$ErrorActionPreference = 'Stop'
$Setup = Resolve-Path $Setup; $Previous = Resolve-Path $Previous
New-Item -ItemType Directory -Force $Shots | Out-Null; $Shots = Resolve-Path $Shots

$default = "$env:LOCALAPPDATA\Encore"
$entries = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
$key = "$entries\de.lagmoellertim.encore_is1"
$earlier = "$entries\Encore"
$menu = [Environment]::GetFolderPath('Programs') + '\Encore.lnk'
$desktop = [Environment]::GetFolderPath('Desktop') + '\Encore.lnk'
$data = "$env:APPDATA\de.lagmoellertim.encore"
$started = "$env:TEMP\encore-started.txt"
$failed = 0

function Check([string] $what, [bool] $ok) {
  if ($ok) { Write-Host "  ok    $what" } else { Write-Host "::error::$what"; $script:failed++ }
}
function Wait-For([scriptblock] $until, [int] $seconds = 30) {
  $end = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $end) { if (& $until) { return $true }; Start-Sleep -Milliseconds 200 }
  return $false
}
function Run([string] $file, [string] $arguments) {
  $p = Start-Process $file -ArgumentList $arguments -PassThru
  if (-not $p.WaitForExit(120000)) { $p.Kill(); throw "$file $arguments never ended" }
  return $p.ExitCode
}
function Stop-Encore {
  Get-Process encore -ErrorAction SilentlyContinue | Stop-Process -Force
  Remove-Item $started -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 500
}
function Uninstall([string] $dir) {
  # The uninstaller goes on from a copy in %TEMP%, so its own exit comes too early
  Start-Process "$dir\unins000.exe" -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES' -Wait
  Wait-For { -not (Test-Path $key) -and -not (Test-Path "$dir\unins000.exe") } | Out-Null
  Start-Sleep -Milliseconds 500
}
# Setup and its uninstaller show their windows from a copy in %TEMP%
function Windows-Of-Setup { Get-Process | Where-Object { $_.MainWindowTitle -eq 'Encore' -and $_.ProcessName -ne 'encore' } }
function Target([string] $lnk) { (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath }
function AppId([string] $lnk) {
  (New-Object -ComObject Shell.Application).NameSpace((Split-Path $lnk)).ParseName((Split-Path $lnk -Leaf)).ExtendedProperty('System.AppUserModel.ID')
}
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
# A picture of the screen. With 'vermilion' it also returns how far the installer's bar is.
function Shot([string] $name, [string] $measure) {
  $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  [System.Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $bmp.Save("$Shots\$name.png")
  if ($measure) {
    # The longest run of the bar's colour in the lower half (the logo in the upper half has it too)
    $longest = 0
    for ($y = [int]($b.Height * 0.55); $y -lt $b.Height * 0.8; $y += 2) {
      $run = 0
      for ($x = 0; $x -lt $b.Width; $x++) {
        $c = $bmp.GetPixel($x, $y)
        if ([Math]::Abs($c.R - 0xEC) + [Math]::Abs($c.G - 0x4A) + [Math]::Abs($c.B - 0x26) -lt 12) { $run++; if ($run -gt $longest) { $longest = $run } } else { $run = 0 }
      }
    }
    $longest
  }
}

Write-Host 'A fresh, silent install'
Check 'ends without an error' ((Run $Setup '/VERYSILENT /SUPPRESSMSGBOXES') -eq 0)
Check 'encore.exe is there' (Test-Path "$default\encore.exe")
Check 'files in folders are there' (Test-Path "$default\licenses\test.txt")
Check 'Installed apps shows the version' ((Get-ItemProperty $key).DisplayVersion -eq $Version)
Check 'the publisher has its umlaut' ((Get-ItemProperty $key).Publisher -eq "Tim-Luca Lagm$([char]0xF6)ller")
Check 'the size is written' ((Get-ItemProperty $key).EstimatedSize -gt 1000)
Check 'Start menu shortcut' ((Target $menu) -eq "$default\encore.exe")
Check 'desktop shortcut' ((Target $desktop) -eq "$default\encore.exe")
Check 'the shortcut has the app id' ((AppId $menu) -eq 'de.lagmoellertim.encore')
Check 'Encore was not started' (-not (Test-Path $started))

Write-Host 'Removing it'
New-Item -ItemType Directory -Force $data | Out-Null; Set-Content "$data\keep.txt" 'scores'
Uninstall $default
Check 'the folder is gone' (-not (Test-Path $default))
Check 'the entry is gone' (-not (Test-Path $key))
Check 'the shortcuts are gone' (-not (Test-Path $menu) -and -not (Test-Path $desktop))
Check 'scores and settings stay' (Test-Path "$data\keep.txt")

Write-Host 'One click: opened by hand'
$p = Start-Process $Setup -PassThru
Check 'its window comes up' (Wait-For { Windows-Of-Setup })
$filled = foreach ($i in 1..8) { Shot "install-$i" 'vermilion'; Start-Sleep -Milliseconds 250 }
Write-Host "  the bar, in pixels: $filled"
Check 'it ends by itself' ($p.WaitForExit(120000))
# Windows on ARM at GitHub shows its first-run page over everything, so there is nothing to see there
if ($env:PROCESSOR_ARCHITECTURE -ne 'ARM64') {
  Check 'the bar fills step by step' (@($filled | Where-Object { $_ -gt 0 } | Select-Object -Unique).Count -ge 2)
}
Check 'Encore starts' (Wait-For { Test-Path $started })
Check 'from its folder' ((Get-Content $started -First 1).TrimEnd('\') -eq $default)

Write-Host 'Again, with Encore running: it closes that one'
$old = (Get-Process encore).Id
Remove-Item $started
Check 'ends without an error' ((Run $Setup '/SILENT') -eq 0)
Check 'the running one was closed' (-not (Get-Process -Id $old -ErrorAction SilentlyContinue))
Check 'without /R nothing starts' (-not (Test-Path $started))

Write-Host 'An update, with another program in front'
$front = Add-Type -PassThru -Namespace Test -Name Front -MemberDefinition '
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);'
function In-Front { $id = 0; [void]$front::GetWindowThreadProcessId($front::GetForegroundWindow(), [ref]$id); $id }
$other = Start-Process notepad -PassThru
Wait-For { $other.Refresh(); $other.MainWindowHandle -ne 0 } 10 | Out-Null
[void](New-Object -ComObject WScript.Shell).AppActivate($other.Id); Start-Sleep 1
Write-Host "  in front before: $((Get-Process -Id (In-Front)).Name)"
$p = Start-Process $Setup -ArgumentList '/P /UPDATE /R' -PassThru
$came = Wait-For { (Windows-Of-Setup).Id -contains (In-Front) } 20
Shot 'update-in-front'
Check 'the update ends' ($p.WaitForExit(120000))
Check 'Encore starts again' (Wait-For { Test-Path $started })
# Not on ARM: the first-run page again
if ($env:PROCESSOR_ARCHITECTURE -ne 'ARM64') { Check 'Setup came in front' $came }
Get-Process notepad -ErrorAction SilentlyContinue | Stop-Process -Force
Stop-Encore

Write-Host 'The uninstaller by hand'
Start-Process "$default\unins000.exe"
Check 'it asks' (Wait-For { Windows-Of-Setup })
Start-Sleep -Milliseconds 500; Shot 'uninstall'
Windows-Of-Setup | Stop-Process -Force; Start-Sleep 1
Stop-Encore
Uninstall $default

foreach ($dir in @($default, "$env:USERPROFILE\Party games\Encore f$([char]0xFC)r alle")) {
  Write-Host "Taking over a Tauri install in $dir"
  Check 'the earlier version installs' ((Run $Previous "/S /D=$dir") -eq 0)
  $before = (Get-Item "$dir\encore.exe").Length
  Check 'it is the earlier version' ((Get-ItemProperty $earlier).DisplayVersion -eq '0.5.0')
  # Exactly how its updater starts the new installer
  Check 'the update ends without an error' ((Run $Setup '/P /UPDATE /R /ARGS --one "two words"') -eq 0)
  Check 'encore.exe is the new one' ((Get-Item "$dir\encore.exe").Length -ne $before)
  Check 'the version is the new one' ((Get-ItemProperty $key).DisplayVersion -eq $Version)
  Check 'it stayed in its folder' ((Get-ItemProperty $key).InstallLocation.TrimEnd('\') -eq $dir)
  Check 'there is one entry' (@(Get-ChildItem $entries | Where-Object { $_.GetValue('DisplayName') -like 'Encore*' }).Count -eq 1)
  Check 'the shortcut still works' ((Target $menu) -eq "$dir\encore.exe")
  Check 'Encore starts again' (Wait-For { Test-Path $started })
  Check 'with its arguments' ((Get-Content $started)[1] -eq '--one|two words')
  Stop-Encore
  Uninstall $dir
  $left = @(Get-ChildItem -Recurse -File $dir -ErrorAction SilentlyContinue | ForEach-Object FullName)
  Check "nothing is left behind: $left" (-not (Test-Path $dir))
}

if ($Msi) {
  Write-Host 'Taking over the MSI of 0.2.0'
  Check 'the MSI installs' ((Run 'msiexec.exe' "/i `"$(Resolve-Path $Msi)`" /qn") -eq 0)
  $machine = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall'
  $there = { @(Get-ChildItem $machine | Where-Object { $_.GetValue('DisplayName') -eq 'Encore' }).Count }
  Check 'it has an entry' ((& $there) -eq 1)
  Check 'the update ends without an error' ((Run $Setup '/P /UPDATE /R') -eq 0)
  Check 'the MSI is gone' ((& $there) -eq 0)
  Check 'Encore starts again' (Wait-For { Test-Path $started })
  Check 'from the new folder' ((Get-Content $started -First 1).TrimEnd('\') -eq $default)
  Stop-Encore
  Uninstall $default
}

if ($failed) { Write-Host "$failed checks failed"; exit 1 }
Write-Host 'All checks passed'
