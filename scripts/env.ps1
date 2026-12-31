# FormatFlow D-Drive Build Environment Script
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$env:RUSTUP_HOME = "D:\dev\rust\rustup"
$env:CARGO_HOME = "D:\dev\rust\cargo"
$env:CARGO_TARGET_DIR = "D:\dev\rust\targets\formatflow"
$env:npm_config_cache = "D:\dev\rust\npm-cache"
$env:TEMP = "D:\dev\rust\tmp"
$env:TMP = $env:TEMP
New-Item -ItemType Directory -Force -Path $env:CARGO_TARGET_DIR, $env:npm_config_cache, $env:TEMP | Out-Null
$env:Path = "D:\dev\rust\cargo\bin;D:\dev\msys64\ucrt64\bin;$env:Path"
