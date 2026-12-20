# Release-only Windows desktop workload. Write exclusively into a new local directory.
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$OutputDirectory,
    [switch]$Stress,
    [ValidateSet('default','dx12','vulkan')][string]$Backend='default'
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).Path
$root = (New-Item -ItemType Directory -Path $OutputDirectory).FullName
$flags = @()
if ($Backend -ne 'default') { $flags += "--$Backend" }
function Measure-AxiomWindow([string]$name, [string[]]$options) {
    $stdout = Join-Path $root "$name.tsv"
    $stderr = Join-Path $root "$name.log"
    $child = Start-Process -FilePath $exe -ArgumentList ($flags + $options) -PassThru -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $peak = 0
    $private = 0
    $watch = [Diagnostics.Stopwatch]::StartNew()
    while (!$child.WaitForExit(50)) {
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
function Write-AxiomFixture([string]$name,[string]$line,[int]$size) {
    $path = Join-Path $root "$name.txt"
    $unit = [Text.Encoding]::UTF8.GetBytes($line)
    $block = [Text.Encoding]::UTF8.GetBytes($line * 512)
    $stream = [IO.File]::Open($path,[IO.FileMode]::CreateNew)
    try {
        while ($size -ge $block.Length) {$stream.Write($block); $size -= $block.Length}
        while ($size -ge $unit.Length) {$stream.Write($unit); $size -= $unit.Length}
        $stream.Write([Text.Encoding]::ASCII.GetBytes(' ' * $size))
    } finally {$stream.Dispose()}
    Measure-AxiomWindow $name @('--bench', ('"' + $path + '"'))
}
"case`tpeak_ws`tpeak_private`tcpu_ms`twall_ms`texit" | Set-Content -LiteralPath (Join-Path $root 'resources.tsv')
Measure-AxiomWindow 'probe' @('--probe')
$source = "fn main() { println!(`"Әлем`"); }`r`n`tlet é = `"👩🏽‍💻`";`n// عربي abc שלום 中文 한글 日本語`n"
$sizes = @(10KB,100KB,1MB,10MB)
if ($Stress) {$sizes += 100MB}
foreach ($n in $sizes) { Write-AxiomFixture "source-$n" $source $n }
Write-AxiomFixture 'short' "a`n" 1MB
Write-AxiomFixture 'long' "a" 1MB
Write-AxiomFixture 'baseline' $source ([Text.Encoding]::UTF8.GetByteCount($source)*256)
Measure-AxiomWindow 'busy' @('--busy')
Measure-AxiomWindow 'selections' @('--many')
