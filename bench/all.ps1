<#
Runs every headless benchmark and writes one dated report to bench\results\. Nothing is
shown on screen, no key is taken, the clipboard is not touched: the benchmarks read the
screen, encode, decode, and start LawyerX with a temporary settings folder, no hotkeys and
no tray icon.

  .\bench\all.ps1
#>
$ErrorActionPreference = 'Continue'
$root = Split-Path $PSScriptRoot -Parent
Set-Location $root
$env:CARGO_BUILD_JOBS = '6'
$stamp = Get-Date -Format 'yyyy-MM-dd-HHmm'
$out = Join-Path $root "bench\results\headless-$stamp.md"
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
$lines = New-Object System.Collections.Generic.List[string]
$lines.Add("# Headless benchmarks, $stamp")
$lines.Add('')
$lines.Add("Machine: $((Get-CimInstance Win32_Processor).Name.Trim()), $([math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)) GB. Other work may be running; compare medians.")
$lines.Add('')
$lines.Add("Commit: $(git rev-parse --short HEAD)")
$lines.Add('')

function Run-Bench([string]$title, [string]$package, [string]$filter, [string]$pattern, [switch]$NotIgnored) {
    $lines.Add("## $title")
    $lines.Add('')
    $lines.Add('```')
    $args_ = @('test', '-p', $package, '--release', $filter, '--', '--nocapture', '--test-threads', '1')
    if (-not $NotIgnored) { $args_ += '--ignored' }
    $result = & cargo @args_ 2>&1 | Select-String -Pattern $pattern | ForEach-Object { $_.Line }
    foreach ($r in $result) { $lines.Add($r) }
    $lines.Add('```')
    $lines.Add('')
}

cargo build --release -p lawyerx 2>&1 | Out-Null
Run-Bench 'Release to clipboard' 'lx-platform' 'release_path' 'monitor |readback|prepare|pixel|DIB'
Run-Bench 'PNG encoding' 'lx-platform' 'png_speed' 'x\d+$|png crate|parallel|size:'
Run-Bench 'Hotkey path' 'lx-platform' 'hotkey_path' 'median'
Run-Bench 'First duplication frame' 'lx-platform' 'first_frame' 'first real'
Run-Bench 'GIF conversion' 'lx-platform' 'gif_conversion' 'clip at'
Run-Bench 'Video decode formats' 'lx-platform' 'decode_formats' 'frames in'
Run-Bench 'OCR' 'lx-platform' 'ocr_timing' 'create engine'
Run-Bench 'NV12 conversion' 'lx-core' 'yuv_speed' 'per frame|allocating'
Run-Bench 'GIF encoding, one core vs all' 'lx-core' 'clip_speed' 'clip:|threads' -NotIgnored
Run-Bench 'Window first frames' 'lawyerx' 'first_frames' 'first frame'
Run-Bench 'Overlay frame' 'lawyerx' 'overlay_frame_cost' 'overlay frame'

$lines.Add('## Start-up')
$lines.Add('')
$lines.Add('```')
& (Join-Path $PSScriptRoot 'startup.ps1') -Runs 10 2>&1 | Select-String 'in-app ready' | ForEach-Object { $lines.Add($_.Line) }
$lines.Add('```')
$lines.Add('')
$lines.Add('## Idle')
$lines.Add('')
$lines.Add('```')
& (Join-Path $PSScriptRoot 'idle.ps1') -Settle 6 -Watch 10 2>&1 | ForEach-Object { $lines.Add("$_") }
$lines.Add('```')

$lines | Set-Content $out -Encoding utf8
"report: $out"
