#Requires -Version 7
<#
.SYNOPSIS
  Build dan terbitkan rilis TermUL versi Rust ke GitHub Releases. Panduannya di docs/RELEASE.md.

.DESCRIPTION
  Versi dibaca dari [workspace.package] di Cargo.toml, dan catatan rilis dari docs/release-notes/v<versi>.md.
  Rilis hanya dibuat dari commit di main yang bersih, sudah di-push, dan lolos CI.

  Installer ditandatangani dengan kunci update (ADR 0015). Lokasinya dari TERMUL_UPDATE_KEY, bawaannya
  ~/.tauri/termul-rust.key. Password-nya dari TAURI_SIGNING_PRIVATE_KEY_PASSWORD, atau ditanyakan.

.EXAMPLE
  pwsh tools/release.ps1 -DryRun        # build dan periksa saja; boleh dari kode yang belum di-commit
  pwsh tools/release.ps1 -Prerelease    # rilis uji, tidak ditandai Latest
  pwsh tools/release.ps1 -Draft         # periksa dulu di GitHub, lalu Publish manual
  pwsh tools/release.ps1                # rilis biasa
#>
param(
    [switch]$DryRun,
    [switch]$Prerelease,
    [switch]$Draft
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$root = Split-Path -Parent $PSScriptRoot
$desktop = Join-Path $root 'apps/desktop'
$triple = 'x86_64-pc-windows-msvc'
# Terpisah dari target/ biasa, karena opsi compiler-nya berbeda.
$buildDir = Join-Path $root 'target/rilis'
Set-Location $root

function Stop-Release([string]$Message) {
    Write-Host "GAGAL: $Message" -ForegroundColor Red
    exit 1
}

function Assert-Success([string]$What) {
    if ($LASTEXITCODE -ne 0) { Stop-Release $What }
}

function Get-LicenseTexts([string]$Dir) {
    Get-ChildItem $Dir -File | Where-Object Name -match '^(LICEN[SC]E|COPYING|NOTICE|UNLICENSE)' | Sort-Object Name
}

# Lisensi semua crate dan paket npm yang ikut di dalam aplikasi. Lisensinya mewajibkan teksnya ikut dibagikan.
function Write-ThirdPartyLicenses([string]$Path, $Metadata) {
    $used = cargo tree --locked -p termul-desktop -e normal --target $triple --prefix none --format '{p}'
    Assert-Success 'Daftar crate tidak terbaca'
    $names = [Collections.Generic.HashSet[string]]::new()
    $used | ForEach-Object { if ($_ -match '^(\S+) v(\S+)') { [void]$names.Add("$($Matches[1]) $($Matches[2])") } }
    $parts = @($Metadata.packages | Where-Object { $_.source -and $names.Contains("$($_.name) $($_.version)") } |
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
}

# Nama user dan lokasi repo di PC ini tidak boleh ikut ke file yang dibagikan.
function Assert-NoLocalPaths([string]$Path) {
    $content = [Text.Encoding]::Latin1.GetString([IO.File]::ReadAllBytes($Path))
    foreach ($private in $HOME, $root) {
        foreach ($form in $private, $private.Replace('\', '/')) {
            if ($content.Contains($form, [StringComparison]::OrdinalIgnoreCase)) {
                Stop-Release "$(Split-Path $Path -Leaf) memuat path PC ini: $form"
            }
        }
    }
}

# Tanda tangan update: installer ditandatangani untuk versi ini, supaya tanda tangannya tidak bisa dipakai untuk
# menawarkan installer lama sebagai versi lain (requireSignedVersion).
function New-UpdateSignature([string]$Installer, [string]$Version, [string]$Key) {
    $saved = $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD
    try {
        if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) {
            $secure = Read-Host 'Password kunci update' -AsSecureString
            $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Net.NetworkCredential]::new('', $secure).Password
        }
        Push-Location $desktop
        # Password lewat env, bukan argumen, supaya tidak terlihat di daftar proses.
        npx tauri signer sign --private-key-path $Key --app-version $Version $Installer | Out-Null
        $failed = $LASTEXITCODE -ne 0
        Pop-Location
        if ($failed) { Stop-Release 'Installer gagal ditandatangani. Periksa kunci dan password-nya' }
    } finally {
        $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = $saved
    }
    $signature = (Get-Content "$Installer.sig" -Raw).Trim()
    $text = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($signature))
    if ($text -notmatch "trusted comment:[^\n]*\tversion:$([regex]::Escape($Version))(\s|$)") {
        Stop-Release 'Tanda tangan tidak memuat nomor versi. Perbarui @tauri-apps/cli'
    }
    $signature
}

foreach ($tool in 'git', 'cargo', 'npm', 'gh') {
    if (-not (Get-Command $tool -ErrorAction SilentlyContinue)) { Stop-Release "$tool belum terpasang atau tidak ada di PATH" }
}
$metadata = cargo metadata --locked --format-version 1 --filter-platform $triple | ConvertFrom-Json -AsHashtable
Assert-Success 'cargo metadata gagal. Cargo.lock mungkin belum diperbarui'
$version = ($metadata.packages | Where-Object name -eq 'termul-desktop').version
$tag = "v$version"
$notes = Join-Path $root "docs/release-notes/$tag.md"
$commit = git rev-parse HEAD

if (-not (Test-Path $notes)) { Stop-Release "Catatan rilis belum ada: docs/release-notes/$tag.md" }

# Kunci publik di aplikasi harus pasangan kunci yang menandatangani, kalau tidak update ditolak semua pemakai.
$updateKey = $env:TERMUL_UPDATE_KEY ? $env:TERMUL_UPDATE_KEY : (Join-Path $HOME '.tauri/termul-rust.key')
$pubkey = (Get-Content (Join-Path $desktop 'src-tauri/tauri.conf.json') -Raw | ConvertFrom-Json).plugins.updater.pubkey
$signing = Test-Path $updateKey
if ($signing) {
    if ((Get-Content "$updateKey.pub" -Raw).Trim() -ne $pubkey) {
        Stop-Release "pubkey di tauri.conf.json bukan pasangan $updateKey"
    }
} elseif ($DryRun) {
    Write-Host "Kunci update tidak ada di $updateKey; installer tidak ditandatangani" -ForegroundColor Yellow
} else {
    Stop-Release "Kunci update tidak ada di $updateKey. Lihat docs/RELEASE.md"
}
if (-not $DryRun) {
    if (git status --porcelain) { Stop-Release 'Ada perubahan yang belum di-commit' }
    git fetch --quiet --tags origin
    Assert-Success 'git fetch gagal'
    if ((git rev-parse origin/main) -ne $commit) { Stop-Release 'HEAD harus sama dengan origin/main. Push atau pull dulu' }
    $releases = gh release list --limit 1000 --json tagName --jq '.[].tagName'
    Assert-Success 'Daftar rilis GitHub tidak terbaca. Cek gh auth status'
    if ($releases -contains $tag -or (git tag --list $tag)) {
        Stop-Release "$tag sudah ada. Naikkan version di Cargo.toml"
    }
    $ci = gh run list --workflow ci.yml --commit $commit --limit 1 --json status,conclusion --jq '.[0] | .status + " " + .conclusion'
    Assert-Success 'Status CI tidak terbaca'
    if ($ci -ne 'completed success') { Stop-Release "CI untuk commit ini belum lolos (status: $ci)" }
}

Write-Host "TermUL $version dari commit $($commit.Substring(0, 7))"
$out = Join-Path $buildDir 'aset'
if (Test-Path $out) { Remove-Item $out -Recurse -Force }
New-Item $out -ItemType Directory -Force | Out-Null
$licenses = Join-Path $out 'THIRD-PARTY-LICENSES.txt'
Write-ThirdPartyLicenses $licenses $metadata

# Installer ikut membawa kedua file lisensi.
$config = Join-Path $buildDir 'tauri.rilis.json'
@{ bundle = @{ resources = @{ $licenses = 'THIRD-PARTY-LICENSES.txt'; (Join-Path $root 'LICENSE') = 'LICENSE.txt' } } } |
    ConvertTo-Json -Depth 5 | Set-Content $config

$saved = $env:CARGO_TARGET_DIR, $env:CARGO_ENCODED_RUSTFLAGS
try {
    $env:CARGO_TARGET_DIR = $buildDir
    # Dipisah 0x1f, supaya path yang berisi spasi tetap utuh. Aturan terakhir yang cocok yang dipakai.
    $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$HOME=home", "--remap-path-prefix=$root=termul" -join [char]0x1f
    Push-Location $desktop
    npm run tauri -- build --config $config -- --locked
    Pop-Location
    Assert-Success 'Build gagal'
} finally {
    $env:CARGO_TARGET_DIR, $env:CARGO_ENCODED_RUSTFLAGS = $saved
}

# Isi installer terkompresi, jadi yang diperiksa exe-nya.
Assert-NoLocalPaths (Join-Path $buildDir 'release/termul-desktop.exe')
Assert-NoLocalPaths $licenses
$installer = Join-Path $buildDir "release/bundle/nsis/TermUL-Rust_${version}_x64-setup.exe"
if (-not (Test-Path $installer)) { Stop-Release "Installer tidak terbentuk: $installer" }
Copy-Item $installer $out

if ($signing) {
    $copy = Join-Path $out (Split-Path $installer -Leaf)
    $signature = New-UpdateSignature $copy $version $updateKey
    # Dibaca update_install di aplikasi; alamatnya harus aset rilis versi ini (updates.rs).
    $base = "https://github.com/egateza/termul-desktop-with-rust/releases/download/$tag"
    $manifest = [ordered]@{
        version   = $version
        pub_date  = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
        platforms = [ordered]@{
            'windows-x86_64' = [ordered]@{ signature = $signature; url = "$base/$(Split-Path $installer -Leaf)" }
        }
    }
    $manifest | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $out 'latest.json') -Encoding utf8NoBOM
}

$sums = Get-ChildItem $out -File | Sort-Object Name | ForEach-Object {
    "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant())  $($_.Name)"
}
[IO.File]::WriteAllText((Join-Path $out 'SHA256SUMS.txt'), ($sums -join "`n") + "`n")
$assets = Get-ChildItem $out -File
$assets | ForEach-Object { Write-Host ('  {0,-40} {1,8:N0} KB' -f $_.Name, ($_.Length / 1KB)) }

if ($DryRun) {
    Write-Host "Selesai tanpa menerbitkan. Hasilnya di $out" -ForegroundColor Green
    exit 0
}
# Build butuh beberapa menit. Yang diterbitkan harus tetap commit yang diperiksa di atas.
if ((git rev-parse HEAD) -ne $commit -or (git status --porcelain)) { Stop-Release 'Kode berubah selama build. Ulangi' }

$options = @('--title', "TermUL (Rust) $version", '--notes-file', $notes, '--target', $commit)
if ($Prerelease) { $options += '--prerelease' }
if ($Draft) { $options += '--draft' }
gh release create $tag @($assets.FullName) @options
Assert-Success 'gh release create gagal'
Write-Host "Selesai: $tag" -ForegroundColor Green
