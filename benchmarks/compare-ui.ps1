#Requires -Version 7.2
# Read only local synthetic --capture-probe output. Never create or promote a reference.
param(
    [Parameter(Mandatory)][string] $Reference,
    [Parameter(Mandatory)][string] $Candidate,
    [ValidateRange(0, 32)][int] $ChannelTolerance = 0,
    [ValidateRange(0.0, 0.01)][double] $MaxChangedFraction = 0
)
$ErrorActionPreference = 'Stop'
function Read-AxiomFrames([string] $File) {
    $item = Get-Item -LiteralPath $File
    if ($item.Length -gt 128MB) { throw 'Capture exceeds comparison budget' }
    $frames = @{}
    $passed = $false
    foreach ($line in [IO.File]::ReadLines($item.FullName)) {
        if ($line -eq "status`tpassed") { $passed = $true }
        if (!$line.StartsWith("bgra`t")) { continue }
        $tag, $step, $w, $h, $hex = $line.Split([char]9)
        if ($step -notin '0','12','15','18','19' -or $frames.ContainsKey($step) -or
            [int]$w -lt 1 -or [int]$w -gt 4096 -or [int]$h -lt 1 -or [int]$h -gt 4096 -or
            $hex.Length -ne 8 * [int]$w * [int]$h) {
            throw 'Invalid frame or duplicate step'
        }
        $frames[$step] = @{ Width = $w; Height = $h; Pixels = [Convert]::FromHexString($hex) }
    }
    if (!$passed -or $frames.Count -ne 5) { throw 'Incomplete or failed capture' }
    return $frames
}
$before = Read-AxiomFrames $Reference
$after = Read-AxiomFrames $Candidate
foreach ($step in '0','12','15','18','19') {
    $a, $b = $before[$step], $after[$step]
    if ($a.Width -ne $b.Width -or $a.Height -ne $b.Height) { throw "Size changed at step $step" }
    $pixels = $a.Pixels.Length / 4
    $changed = 0
    if (![Linq.Enumerable]::SequenceEqual($a.Pixels, $b.Pixels)) {
        for ($i = 0; $i -lt $a.Pixels.Length; $i += 4) {
            for ($j = $i; $j -lt $i + 4; $j++) {
                if ([Math]::Abs([int]$a.Pixels[$j] - [int]$b.Pixels[$j]) -gt $ChannelTolerance) {
                    $changed++
                    break
                }
            }
            if ($changed -gt $pixels * $MaxChangedFraction) {
                throw "Review required at step $step near pixel $($i / 4), tolerance exceeded"
            }
        }
    }
    "Step $step matched with $changed of $pixels pixels beyond channel tolerance"
}
