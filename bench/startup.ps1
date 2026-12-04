<#
Measures LawyerX's start-up without showing anything or taking any key: a temporary
settings folder with every hotkey cleared and the first-run window already dismissed,
no tray icon, the release build. Prints the app's own "ready" line and the time from
launch to ready seen from outside, for each run.

  .\bench\startup.ps1            10 runs
  .\bench\startup.ps1 -Runs 20
#>
param([int]$Runs = 10)
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root 'target\release\lawyerx.exe'
if (-not (Test-Path $exe)) { throw "build first: cargo build --release -p lawyerx" }
$home_ = Join-Path ([IO.Path]::GetTempPath()) ("lx-startup-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Force $home_ | Out-Null
@'
{ "welcomed": true, "hotkeys": { "region": "", "fullscreen": "", "window": "", "palette": "", "record": "", "record_gif": "", "last_region": "" }, "history": false, "index_text": false }
'@ | Set-Content (Join-Path $home_ 'settings.json') -Encoding utf8
$env:LAWYERX_HOME = $home_
$env:LAWYERX_TEST_NOTRAY = '1'
$env:LAWYERX_TEST_NOSOUND = '1'
$env:LAWYERX_TEST_NOFOCUS = '1'
$results = @()
for ($i = 0; $i -lt $Runs; $i++) {
    $log = Join-Path $home_ 'logs\lawyerx.log'
    Remove-Item $log -ErrorAction SilentlyContinue
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $p = Start-Process -FilePath $exe -PassThru -WindowStyle Hidden
    $line = $null
    while ($sw.ElapsedMilliseconds -lt 5000 -and -not $line) {
        if (Test-Path $log) { $line = Get-Content $log -ErrorAction SilentlyContinue | Where-Object { $_ -match 'ready in' } | Select-Object -First 1 }
        if (-not $line) { Start-Sleep -Milliseconds 2 }
    }
    $outside = $sw.ElapsedMilliseconds
    & $exe quit
    $p.WaitForExit(3000) | Out-Null
    if (-not $p.HasExited) { $p.Kill() }
    $inside = if ($line -match 'ready in ([\d.]+) ms') { [double]$Matches[1] } else { $null }
    $results += [pscustomobject]@{ Run = $i + 1; InApp = $inside; Outside = $outside; Detail = ($line -replace '^.*ready in [\d.]+ ms since process start ', '') }
    Start-Sleep -Milliseconds 300
}
$results | Format-Table -AutoSize
$in = ($results | Where-Object InApp | Sort-Object InApp).InApp
if ($in) { "in-app ready: median {0:N1} ms (min {1:N1}, max {2:N1})" -f $in[[int]($in.Count / 2)], $in[0], $in[-1] }
Remove-Item -Recurse -Force $home_ -ErrorAction SilentlyContinue
