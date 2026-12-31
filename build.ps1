param([string]$FFmpeg, [switch]$Offline, [switch]$Test)
$ErrorActionPreference = 'Stop'
$previous = $env:CARGO_TARGET_DIR
Push-Location $PSScriptRoot
try {
    $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target'
    $flags = @('--release', '--locked')
    if ($Offline) { $flags += '--offline' }
    cargo build @flags
    if ($LASTEXITCODE) { throw 'Build failed' }
    if ($Test) {
        cargo test --bin VoidSnapEngine @flags
        if ($LASTEXITCODE) { throw 'Tests failed' }
    }
    $dist = Join-Path $PSScriptRoot 'dist'
    New-Item -ItemType Directory -Force $dist | Out-Null
    $package = if ($FFmpeg) { 'VoidSnap-Portable-x64' } else { 'VoidSnap-Stills-x64' }
    $bundle = Join-Path $dist $package
    if (Test-Path $bundle) {
        throw "Move the existing folder before rebuilding to avoid packing personal settings: $bundle"
    }
    New-Item -ItemType Directory $bundle | Out-Null
    Copy-Item target\release\VoidSnap.exe,target\release\VoidSnapEngine.exe,README.md,README.ru.md,BENCHMARKS.md,benchmark.ps1,THIRD-PARTY.txt -Destination $bundle
    Copy-Item scripts,docs -Recurse -Destination $bundle
    if ($FFmpeg) { Copy-Item -LiteralPath $FFmpeg -Destination "$bundle\ffmpeg.exe" }
    Set-Content "$bundle\VoidSnap.ini" 'Portable mode=On' -Encoding ASCII
    Compress-Archive -Path $bundle -DestinationPath "$dist\$package.zip" -Force
    Write-Output "$bundle\VoidSnap.exe"
} finally {
    $env:CARGO_TARGET_DIR = $previous
    Pop-Location
}
