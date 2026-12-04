param(
    [string]$Mode = "build"
)

$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

# Qt 6 (mingw_64) and its MinGW toolchain. QT_DIR / MINGW_BIN win; otherwise the newest Qt 6
# under %USERPROFILE%\Qt or C:\Qt (where the Qt online installer puts it), and the MinGW in its Tools.
function Find-QtDir {
    if ($env:QT_DIR -and (Test-Path $env:QT_DIR)) { return $env:QT_DIR }
    foreach ($root in @((Join-Path $env:USERPROFILE "Qt"), "C:\Qt")) {
        if (-not (Test-Path $root)) { continue }
        $hit = Get-ChildItem $root -Directory -Filter "6.*" |
            Sort-Object { try { [version]$_.Name } catch { [version]"0.0" } } -Descending |
            ForEach-Object { Join-Path $_.FullName "mingw_64" } |
            Where-Object { Test-Path (Join-Path $_ "include") } |
            Select-Object -First 1
        if ($hit) { return $hit }
    }
    throw "Qt 6 (mingw_64) not found under %USERPROFILE%\Qt or C:\Qt. Install it with the Qt online installer, or set QT_DIR."
}

function Find-MingwBin([string]$Qt) {
    if ($env:MINGW_BIN -and (Test-Path $env:MINGW_BIN)) { return $env:MINGW_BIN }
    $tools = Join-Path (Split-Path (Split-Path $Qt -Parent) -Parent) "Tools"
    $hit = Get-ChildItem $tools -Directory -Filter "mingw*_64" -ErrorAction SilentlyContinue |
        Sort-Object Name -Descending |
        ForEach-Object { Join-Path $_.FullName "bin" } |
        Where-Object { Test-Path (Join-Path $_ "g++.exe") } |
        Select-Object -First 1
    if ($hit) { return $hit }
    throw "MinGW-w64 not found in $tools. Install it with the Qt online installer, or set MINGW_BIN."
}

$QtDir = Find-QtDir
$MingwBin = Find-MingwBin $QtDir

$env:QT_DIR = $QtDir
$env:MINGW_BIN = $MingwBin
$env:PATH = "$QtDir\bin;$MingwBin;$env:PATH"

function Deploy-QtRuntime([string]$TargetExe) {
    $WinDeploy = Join-Path $QtDir "bin\windeployqt.exe"
    if (-not (Test-Path $WinDeploy)) {
        $WinDeploy = Join-Path $QtDir "bin\windeployqt6.exe"
    }
    $OutDir = Split-Path -Parent $TargetExe
    $BridgeDll = Join-Path $OutDir "di_qt_bridge.dll"
    & $WinDeploy --dir $OutDir --no-translations --no-opengl-sw --no-system-d3d-compiler --qmldir "$PSScriptRoot\qml" $BridgeDll
    if ($LASTEXITCODE -ne 0) {
        throw "windeployqt failed with exit code $LASTEXITCODE"
    }
    foreach ($dll in @("libgcc_s_seh-1.dll", "libstdc++-6.dll", "libwinpthread-1.dll")) {
        $src = Join-Path $MingwBin $dll
        if (Test-Path $src) {
            Copy-Item -Force $src (Join-Path $OutDir $dll)
        }
    }
    if (Test-Path "$PSScriptRoot\fonts") {
        $dstFonts = Join-Path $OutDir "fonts"
        New-Item -ItemType Directory -Force $dstFonts | Out-Null
        Copy-Item -Force "$PSScriptRoot\fonts\*" $dstFonts
    }
    if (Test-Path "$PSScriptRoot\DynamicIsland.ico") {
        Copy-Item -Force "$PSScriptRoot\DynamicIsland.ico" (Join-Path $OutDir "DynamicIsland.ico")
    }
}

function Stop-RunningIsland {
    $running = Get-Process -Name "DynamicIsland" -ErrorAction SilentlyContinue
    if ($running) {
        if (Test-Path "$PSScriptRoot\DynamicIsland.exe") {
            & "$PSScriptRoot\DynamicIsland.exe" --ipc quit 2>$null | Out-Null
            Start-Sleep -Milliseconds 400
        }
        Get-Process -Name "DynamicIsland" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
        Start-Sleep -Milliseconds 150
    }
}

switch ($Mode) {
    "check" {
        cargo check
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    "build" {
        Stop-RunningIsland
        cargo build
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    "deploy-debug" {
        Stop-RunningIsland
        cargo build
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        Deploy-QtRuntime "$PSScriptRoot\target\debug\DynamicIsland.exe"
    }
    "release" {
        Stop-RunningIsland
        cargo build --release
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        Deploy-QtRuntime "$PSScriptRoot\target\release\DynamicIsland.exe"
        Copy-Item -Force "$PSScriptRoot\target\release\DynamicIsland.exe" "$PSScriptRoot\DynamicIsland.exe"
        if ($env:LOCALAPPDATA) {
            $InstDir = Join-Path $env:LOCALAPPDATA "Programs\DynamicIsland"
            $InstExe = Join-Path $InstDir "DynamicIsland.exe"
            if (Test-Path $InstExe) {
                Copy-Item -Force "$PSScriptRoot\target\release\DynamicIsland.exe" $InstExe
                if (Test-Path "$PSScriptRoot\target\release\di_qt_bridge.dll") {
                    Copy-Item -Force "$PSScriptRoot\target\release\di_qt_bridge.dll" (Join-Path $InstDir "di_qt_bridge.dll")
                }
            }
        }
    }
    "setup" {
        # Single-file installer: the release zip built into a small setup exe (see setup/).
        # Needs dist\DynamicIsland-v<version>.zip, so release.bat runs this after packing it.
        $ver = (Select-String -Path "$PSScriptRoot\Cargo.toml" -Pattern '^version\s*=\s*"([^"]+)"').Matches[0].Groups[1].Value
        $zip = "$PSScriptRoot\dist\DynamicIsland-v$ver.zip"
        if (-not (Test-Path $zip)) {
            throw "$zip not found: run release.bat (it packs the zip, then builds the setup)"
        }
        $env:DI_SETUP_PAYLOAD = $zip
        cargo build --release --manifest-path "$PSScriptRoot\setup\Cargo.toml"
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        $out = "$PSScriptRoot\dist\DynamicIsland-Setup-v$ver.exe"
        Copy-Item -Force "$PSScriptRoot\setup\target\release\DynamicIsland-Setup.exe" $out
        Write-Host ("OK: dist\DynamicIsland-Setup-v{0}.exe  ({1:N1} MB)" -f $ver, ((Get-Item $out).Length / 1MB))
    }
    default {
        throw "Unknown Mode: $Mode (expected check, build, deploy-debug, release, or setup)"
    }
}
