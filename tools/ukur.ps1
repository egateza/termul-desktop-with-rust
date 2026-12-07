# Mengukur RAM dan CPU sebuah aplikasi beserta semua proses anaknya (WebView2 ikut dihitung). Hanya membaca.
#   pwsh tools/ukur.ps1 TermUL            versi Java
#   pwsh tools/ukur.ps1 termul-desktop    versi Rust
param(
    [Parameter(Mandatory)][string]$Name,
    [int]$Seconds = 5
)
$ErrorActionPreference = 'Stop'

$all = Get-CimInstance Win32_Process
$ids = @($all | Where-Object Name -eq "$Name.exe" | ForEach-Object ProcessId)
if (-not $ids) { throw "$Name tidak sedang berjalan" }
do {
    $count = $ids.Count
    $children = $all | Where-Object { $_.ParentProcessId -in $ids } | ForEach-Object ProcessId
    $ids = @($ids + $children | Select-Object -Unique)
} while ($ids.Count -gt $count)

function Get-CpuSeconds { (Get-Process -Id $ids -ErrorAction SilentlyContinue | Measure-Object CPU -Sum).Sum }
$before = Get-CpuSeconds
Start-Sleep -Seconds $Seconds
$cpu = (Get-CpuSeconds) - $before
$memory = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $_.IDProcess -in $ids }

[pscustomobject]@{
    Aplikasi        = $Name
    Proses          = $ids.Count
    # Working set privat: RAM fisik yang tidak dibagi, sama dengan kolom Memory di Task Manager.
    'RAM (MB)'      = [math]::Round(($memory | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB)
    'Commit (MB)'   = [math]::Round(($memory | Measure-Object PrivateBytes -Sum).Sum / 1MB)
    'CPU (% 1 core)' = [math]::Round($cpu / $Seconds * 100)
}
