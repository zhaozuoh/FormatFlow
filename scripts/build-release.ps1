# FormatFlow Release Build & Packaging Script (D-Drive Cache)
$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot
. "$PSScriptRoot\env.ps1"

Write-Host "[1/4] Building frontend..." -ForegroundColor Cyan
npm run build
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[2/4] Running Rust unit tests..." -ForegroundColor Cyan
cargo test --manifest-path src-tauri/Cargo.toml --lib
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[3/4] Building Tauri release & NSIS installer..." -ForegroundColor Cyan
npx tauri build --bundles nsis
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[4/4] Packaging portable EXE, ZIP, and NSIS installer into dist-release..." -ForegroundColor Cyan
$OutDir = Join-Path $ProjectRoot "dist-release"
$PortableDir = Join-Path $OutDir "FormatFlow-Portable"
if (Test-Path $PortableDir) { Remove-Item $PortableDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $OutDir, $PortableDir | Out-Null

$ReleaseExe = Join-Path $env:CARGO_TARGET_DIR "release\formatflow.exe"
if (Test-Path $ReleaseExe) {
    Copy-Item $ReleaseExe (Join-Path $PortableDir "FormatFlow.exe") -Force
    $WebViewDll = Get-ChildItem (Join-Path $env:CARGO_TARGET_DIR "release\build") -Recurse -Filter "WebView2Loader.dll" -ErrorAction SilentlyContinue | Where-Object { $_.FullName -match 'x64' } | Select-Object -First 1
    if ($WebViewDll) {
        Copy-Item $WebViewDll.FullName (Join-Path $PortableDir "WebView2Loader.dll") -Force
    }
    # Bundle pdfium.dll alongside portable exe if present on machine
    $PdfiumCand = @(
        "C:\Python315\Lib\site-packages\pypdfium2_raw\pdfium.dll",
        "C:\Python313\Lib\site-packages\pypdfium2_raw\pdfium.dll",
        "D:\dev\pdfium\pdfium.dll"
    ) | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($PdfiumCand) {
        Copy-Item $PdfiumCand (Join-Path $PortableDir "pdfium.dll") -Force
    }
    New-Item -ItemType Directory -Force -Path (Join-Path $PortableDir "data") | Out-Null
    if (Test-Path (Join-Path $ProjectRoot "README.md")) {
        Copy-Item (Join-Path $ProjectRoot "README.md") (Join-Path $PortableDir "README.md") -Force
    }
    Start-Sleep -Seconds 1
    $ZipPath = Join-Path $OutDir "FormatFlow-1.0.0-portable-x64.zip"
    if (Test-Path $ZipPath) { Remove-Item $ZipPath -Force }
    Compress-Archive -Path "$PortableDir\*" -DestinationPath $ZipPath -Force
}

$NsisDir = Join-Path $env:CARGO_TARGET_DIR "release\bundle\nsis"
if (Test-Path $NsisDir) {
    Get-ChildItem $NsisDir -Filter "*.exe" | ForEach-Object {
        Copy-Item $_.FullName (Join-Path $OutDir $_.Name) -Force
    }
}

Write-Host "Build complete! Artifacts in $OutDir" -ForegroundColor Green
Get-ChildItem $OutDir
