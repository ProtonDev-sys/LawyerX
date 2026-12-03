<#
Runs LawyerX for development with settings that keep it out of the way:
its own settings folder (.dev-home), only the given monitor, no keyboard focus,
and a pretend pointer. Always start and drive development builds through this
script; a debug build refuses to start without these settings.

  tools\dev.ps1 start            start the resident app (hidden)
  tools\dev.ps1 region           send a command to it (region, window, fullscreen, edit, show, settings, cancel)
  tools\dev.ps1 stop             quit it
  tools\dev.ps1 snap <name>      save .dev-home\<name>.png of the test monitor
  tools\dev.ps1 log              print the app log with window titles removed
#>
param(
    [Parameter(Position = 0)][string]$Command = 'start',
    [Parameter(Position = 1)][string]$Arg = 'snap',
    [switch]$Release,
    [string]$Monitors = 'DISPLAY1',
    [string]$Cursor = '-1500,600',
    [int]$Scale = 2
)
$root = Split-Path $PSScriptRoot -Parent
$env:LAWYERX_HOME = Join-Path $root '.dev-home'
$env:LAWYERX_MONITORS = $Monitors
$env:LAWYERX_TEST_NOFOCUS = '1'
$env:LAWYERX_TEST_CURSOR = $Cursor
$env:LAWYERX_TEST_CAPTURABLE = '1'
$exe = Join-Path $root ('target\' + $(if ($Release) { 'release' } else { 'debug' }) + '\lawyerx.exe')
switch ($Command) {
    'start' { Start-Process -FilePath $exe -WindowStyle Hidden }
    'stop' { & $exe quit; Start-Sleep -Milliseconds 400; Get-Process lawyerx -ErrorAction SilentlyContinue | Stop-Process -Force }
    'snap' { & (Join-Path $root 'target\release\latency.exe') snap (Join-Path $env:LAWYERX_HOME "$Arg.png") --scale $Scale --monitor 0 }
    'log' { Get-Content (Join-Path $env:LAWYERX_HOME 'logs\lawyerx.log') | ForEach-Object { $_ -replace 'from ".*?" \[', 'from "<title>" [' } }
    default { & $exe $Command }
}
