#Requires -Version 7
<#
.SYNOPSIS
  Mengumpulkan lisensi semua crate dan paket npm yang ikut di dalam aplikasi untuk satu target. Lisensinya mewajibkan
  teksnya ikut dibagikan. Dipakai tools/release.ps1 (Windows) dan .github/workflows/macos.yml.

.EXAMPLE
  pwsh tools/third-party-licenses.ps1 -Triple aarch64-apple-darwin -Path THIRD-PARTY-LICENSES.txt
#>
param(
    [Parameter(Mandatory)][string]$Triple,
    [Parameter(Mandatory)][string]$Path
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$root = Split-Path -Parent $PSScriptRoot
$desktop = Join-Path $root 'apps/desktop'

function Assert-Success([string]$What) {
    if ($LASTEXITCODE -ne 0) {
        Write-Host "GAGAL: $What" -ForegroundColor Red
        exit 1
    }
}

function Get-LicenseTexts([string]$Dir) {
    Get-ChildItem $Dir -File | Where-Object Name -match '^(LICEN[SC]E|COPYING|NOTICE|UNLICENSE)' | Sort-Object Name
}

Push-Location $root
try {
    $metadata = cargo metadata --locked --format-version 1 --filter-platform $Triple | ConvertFrom-Json -AsHashtable
    Assert-Success 'cargo metadata gagal. Cargo.lock mungkin belum diperbarui'
    $used = cargo tree --locked -p termul-desktop -e normal --target $Triple --prefix none --format '{p}'
    Assert-Success 'Daftar crate tidak terbaca'
} finally {
    Pop-Location
}
$names = [Collections.Generic.HashSet[string]]::new()
$used | ForEach-Object { if ($_ -match '^(\S+) v(\S+)') { [void]$names.Add("$($Matches[1]) $($Matches[2])") } }
$parts = @($metadata.packages | Where-Object { $_.source -and $names.Contains("$($_.name) $($_.version)") } |
        ForEach-Object {
            @{ Name = "$($_.name) $($_.version)"; License = $_.license; Url = $_.repository
                Dir = Split-Path $_.manifest_path }
        })

$npm = npm ls --prefix $desktop --omit=dev --all --parseable
Assert-Success 'node_modules tidak cocok dengan package-lock.json. Jalankan npm ci di apps/desktop'
$parts += @($npm | Select-Object -Skip 1 | ForEach-Object {
        $package = Get-Content (Join-Path $_ 'package.json') -Raw | ConvertFrom-Json -AsHashtable
        $url = $package.repository -is [string] ? $package.repository : $package.repository.url
        @{ Name = "$($package.name) $($package.version)"; License = $package.license; Url = $url; Dir = $_ }
    })

$text = [Text.StringBuilder]::new()
[void]$text.AppendLine("TermUL memakai $($parts.Count) komponen pihak ketiga berikut, tanpa diubah.")
[void]$text.AppendLine('Kode sumber masing-masing tersedia di alamat yang tercantum.')
foreach ($part in $parts | Sort-Object { $_.Name }) {
    [void]$text.AppendLine("`n$('=' * 100)`n$($part.Name)`nLisensi: $($part.License)`nSumber: $($part.Url)")
    foreach ($file in Get-LicenseTexts $part.Dir) {
        [void]$text.AppendLine("`n--- $($file.Name)`n`n$((Get-Content $file.FullName -Raw).Trim())")
    }
}
[IO.File]::WriteAllText($Path, $text.ToString().ReplaceLineEndings("`r`n"))
Write-Host "Lisensi $($parts.Count) komponen dikumpulkan"
