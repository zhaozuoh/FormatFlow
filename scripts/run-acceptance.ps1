# FormatFlow Real Full-Format Conversion Acceptance Script (ASCII-safe for PS 5.1)
$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $PSScriptRoot
Set-Location $ProjectRoot
. "$PSScriptRoot\env.ps1"

$WorkDir = Join-Path $ProjectRoot "acceptance-tmp"
$InDir = Join-Path $WorkDir "inputs"
if (Test-Path $WorkDir) { Remove-Item $WorkDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $InDir | Out-Null

Write-Host "[1/3] Preparing real Word / PowerPoint / Excel test fixtures..." -ForegroundColor Cyan
python ".\scripts\gen-office-fixtures.py" $InDir
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

# Generate standard PPTX via PowerPoint COM so PowerPoint opens it cleanly
$PptxPath = Join-Path $InDir "sample.pptx"
$ppt = $null; $pres = $null
try {
    $ppt = New-Object -ComObject PowerPoint.Application
    $pres = $ppt.Presentations.Add(0)
    $slide = $pres.Slides.Add(1, 1)
    $slide.Shapes.Title.TextFrame.TextRange.Text = "FormatFlow PPTX Acceptance"
    $slide.Shapes.Item(2).TextFrame.TextRange.Text = "Local offline PPTX to PDF verification"
    $pres.SaveAs($PptxPath, 24)
} finally {
    if ($pres) { $pres.Close(); [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($pres) }
    if ($ppt) { $ppt.Quit(); [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($ppt) }
    [GC]::Collect(); [GC]::WaitForPendingFinalizers()
}

Write-Host "[2/3] Running FormatFlow Rust real conversion acceptance suite..." -ForegroundColor Cyan
$env:FF_ACCEPT_DIR = $WorkDir
cargo test --manifest-path src-tauri/Cargo.toml --test real_acceptance -- --ignored --nocapture
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "[3/3] Generating docs/ACCEPTANCE_REPORT.md..." -ForegroundColor Cyan
node ".\scripts\gen-acceptance-report.mjs" (Join-Path $WorkDir "acceptance-results.json") (Join-Path $ProjectRoot "docs\ACCEPTANCE_REPORT.md")
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Remove-Item $WorkDir -Recurse -Force -ErrorAction SilentlyContinue
Write-Host "Acceptance complete!" -ForegroundColor Green
