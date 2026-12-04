<#
Measures LawyerX at rest: memory, threads, handles and CPU time once start-up and the
overlay warm-up are over. Nothing is shown and no key is taken (temporary settings with
every hotkey cleared, no tray).

  .\bench\idle.ps1              settle 6 s, then watch CPU for 10 s
#>
param([int]$Settle = 6, [int]$Watch = 10)
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root 'target\release\lawyerx.exe'
$home_ = Join-Path ([IO.Path]::GetTempPath()) ("lx-idle-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Force $home_ | Out-Null
@'
{ "welcomed": true, "hotkeys": { "region": "", "fullscreen": "", "window": "", "palette": "", "record": "", "record_gif": "", "last_region": "" } }
'@ | Set-Content (Join-Path $home_ 'settings.json') -Encoding utf8
$env:LAWYERX_HOME = $home_
$env:LAWYERX_TEST_NOTRAY = '1'
$env:LAWYERX_TEST_NOSOUND = '1'
$env:LAWYERX_TEST_NOFOCUS = '1'
$p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
Start-Sleep -Seconds $Settle
$p.Refresh()
$cpu0 = $p.TotalProcessorTime
$ws = $p.WorkingSet64; $priv = $p.PrivateMemorySize64
Start-Sleep -Seconds $Watch
$p.Refresh()
$cpu = ($p.TotalProcessorTime - $cpu0).TotalMilliseconds
"working set {0:N1} MB, private {1:N1} MB, {2} threads, {3} handles, CPU {4:N0} ms over {5} s" -f ($ws / 1MB), ($priv / 1MB), $p.Threads.Count, $p.HandleCount, $cpu, $Watch
& $exe quit
$p.WaitForExit(3000) | Out-Null
if (-not $p.HasExited) { $p.Kill() }
Remove-Item -Recurse -Force $home_ -ErrorAction SilentlyContinue
