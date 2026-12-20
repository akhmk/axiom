# Release-only Windows desktop workload. Write exclusively into a new local directory.
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$Stress,
    [string]$BaselineExecutable,
    [ValidateRange(1,100)][int]$Pairs=6,
    [ValidateSet('default','dx12','vulkan')][string]$Backend='default'
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).Path
$root = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$flags = @()
if ($Backend -ne 'default') { $flags += "--$Backend" }
function Measure-AxiomWindow([string]$name, [string[]]$options, [string]$binary=$exe) {
    $stdout = Join-Path $root "$name.tsv"
    $stderr = Join-Path $root "$name.log"
    $child = Start-Process -FilePath $binary -ArgumentList ($flags + $options) -PassThru -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $peak = 0
    $private = 0
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $period = if ($BaselineExecutable) { 15 } else { 50 }
    while (!$child.WaitForExit($period)) {
        if ($watch.Elapsed.TotalSeconds -gt 100) {
            $child.Kill()
            throw "$name timed out"
        }
        $child.Refresh()
        if (!$child.HasExited) {
            $peak = [Math]::Max([long]$peak,$child.WorkingSet64)
            $private = [Math]::Max([long]$private,$child.PrivateMemorySize64)
        }
    }
    $child.WaitForExit()
    "$name`t$peak`t$private`t$($child.TotalProcessorTime.TotalMilliseconds)`t$($watch.ElapsedMilliseconds)`t$($child.ExitCode)" | Add-Content -LiteralPath (Join-Path $root 'resources.tsv')
    if ($child.ExitCode -ne 0 -or (Get-Content -LiteralPath $stdout -Tail 1) -ne "status`tpassed") {throw "$name failed"}
    Write-Output "$name passed"
}
function Write-AxiomFixture([string]$name,[string]$line,[int]$size,[switch]$PrepareOnly) {
    $path = Join-Path $root "$name.txt"
    $unit = [Text.Encoding]::UTF8.GetBytes($line)
    $block = [Text.Encoding]::UTF8.GetBytes($line * 512)
    $stream = [IO.File]::Open($path,[IO.FileMode]::CreateNew)
    try {
        while ($size -ge $block.Length) {$stream.Write($block); $size -= $block.Length}
        while ($size -ge $unit.Length) {$stream.Write($unit); $size -= $unit.Length}
        $stream.Write([Text.Encoding]::ASCII.GetBytes(' ' * $size))
    } finally {$stream.Dispose()}
    if (!$PrepareOnly) { Measure-AxiomWindow $name @('--bench', ('"' + $path + '"')) }
}
"case`tpeak_ws`tpeak_private`tcpu_ms`twall_ms`texit" | Set-Content -LiteralPath (Join-Path $root 'resources.tsv')
$source = "fn main() { println!(`"Әлем`"); }`r`n`tlet é = `"👩🏽‍💻`";`n// عربي abc שלום 中文 한글 日本語`n"
if ($BaselineExecutable) {
    $baseline = (Resolve-Path -LiteralPath $BaselineExecutable).Path
    Write-AxiomFixture 'paired' $source 1MB -PrepareOnly
    $options = @('--bench', ('"' + (Join-Path $root 'paired.txt') + '"'))
    foreach ($i in 1..$Pairs) {
        if ($i % 2) { Measure-AxiomWindow "before-$i" $options $baseline }
        Measure-AxiomWindow "after-$i" $options
        if (!($i % 2)) { Measure-AxiomWindow "before-$i" $options $baseline }
    }
    return
}
Measure-AxiomWindow 'probe' @('--probe')
$sizes = @(10KB,100KB,1MB,10MB)
if ($Stress) {$sizes += 100MB}
foreach ($n in $sizes) { Write-AxiomFixture "source-$n" $source $n }
Write-AxiomFixture 'short' "a`n" 1MB
Write-AxiomFixture 'long' "a" 1MB
Write-AxiomFixture 'baseline' $source ([Text.Encoding]::UTF8.GetByteCount($source)*256)
Measure-AxiomWindow 'busy' @('--busy')
Measure-AxiomWindow 'selections' @('--many')
if ($Stress) {
    # Exercise instance growth and atlas pressure with mixed display coverage.
    Write-AxiomFixture 'dense' (('abcdef' * 12) + "`n") 100KB
    $ideographs = -join (0..2047 | ForEach-Object {
        [char](0x4e00 + $_)
        if ($_ % 32 -eq 31) { "`n" }
    })
    Write-AxiomFixture 'coverage' $ideographs 100KB
}
