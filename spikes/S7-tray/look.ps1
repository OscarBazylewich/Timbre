# Spike S7: the owner's look at the test tray's menu and balloons (DECISION.md, "The owner's look").
# Only after the owner said yes: it puts a test icon in the owner's taskbar, and a balloon may play Windows'
# notification sound. It changes no setting, file or key of the app's: no hotkey, no window, a test AppUserModelID.
#
#     powershell -NoProfile -ExecutionPolicy Bypass -File spikes\S7-tray\look.ps1 [-Mode windows|light|dark]
param(
    [ValidateSet("windows", "light", "dark")]
    [string] $Mode = "windows"
)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$exe = Join-Path $here "target\release\s7-tray.exe"
if (-not (Test-Path $exe)) {
    Write-Host "Building the test tray (a few minutes the first time)..."
    Push-Location $here
    try { cargo build --release } finally { Pop-Location }
}
Write-Host @"

The test tray is starting: a new icon next to the clock, the same picture as AutoEQ Studio's.
Its tooltip's first line says "AutoEQ Studio (test)". (It may be in the hidden icons: the arrow by the clock.)

  1. Point at the test icon: the tooltip shows the test device and its EQ.
  2. Right-click it: the menu in the demos' look. Move the mouse over the items, and try the arrow keys.
  3. Choose "Truthear GATe (HMS II.3)": a notification says the new EQ (it may play Windows' sound).
  4. Right-click again and choose "EQ off, to compare": the icon turns grey and a notification says it.
     Right-click once more: "EQ off, to compare" has its tick, after the hotkey's words.
  5. "Open AutoEQ Studio" does nothing here (no window in this test).
  6. Choose "Exit AutoEQ Studio" to end the test.

"@
$arguments = @("--look")
if ($Mode -ne "windows") { $arguments += @("--mode", $Mode) }
$process = Start-Process -FilePath $exe -ArgumentList $arguments -PassThru
$process.WaitForExit()
Write-Host "The test tray has ended (exit code $($process.ExitCode))."
