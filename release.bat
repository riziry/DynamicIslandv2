@echo off
rem Builds a fresh release DynamicIsland.exe (Rust + Qt 6 QML) with windeployqt runtime,
rem packs it, with LICENSE and the third-party notices, into dist\DynamicIsland-v<version>.zip,
rem and builds that zip into the single-file installer dist\DynamicIsland-Setup-v<version>.exe.
setlocal
cd /d "%~dp0"

for /f "usebackq delims=" %%v in (`powershell -NoProfile -Command "(Select-String -Path Cargo.toml -Pattern '^version\s*=\s*.([0-9.]+).').Matches[0].Groups[1].Value"`) do set VER=%%v
if "%VER%"=="" (echo Could not read version from Cargo.toml & exit /b 1)
echo Releasing v%VER%

tasklist /FI "IMAGENAME eq DynamicIsland.exe" | find /I "DynamicIsland.exe" >nul
if not errorlevel 1 (
  echo Closing the running island...
  if exist "%~dp0DynamicIsland.exe" start "" /wait "%~dp0DynamicIsland.exe" --ipc quit
  ping -n 3 127.0.0.1 >nul
  taskkill /IM DynamicIsland.exe /F >nul 2>&1
  ping -n 2 127.0.0.1 >nul
)

powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1" release || exit /b 1

powershell -NoProfile -Command ^
  "$v=(Get-Item 'target\release\DynamicIsland.exe').VersionInfo.ProductVersion;" ^
  "if ($v -ne '%VER%') { Write-Host ('Built exe reports version ' + $v + ', expected %VER%. Not packing.'); exit 1 };" ^
  "$stage='dist\DynamicIsland'; if (Test-Path $stage) { Remove-Item -Recurse -Force $stage };" ^
  "New-Item -ItemType Directory -Force $stage | Out-Null;" ^
  "foreach ($it in Get-ChildItem -Force 'target\release') { if ($it.Name -notin @('build','deps','examples','incremental') -and -not $it.Name.StartsWith('.') -and $it.Extension -notin @('.d','.pdb','.rlib')) { Copy-Item -Recurse -Force $it.FullName (Join-Path $stage $it.Name) } };" ^
  "Copy-Item -Force 'LICENSE' (Join-Path $stage 'LICENSE.txt');" ^
  "Copy-Item -Recurse -Force 'third-party' (Join-Path $stage 'third-party');" ^
  "$z='dist\DynamicIsland-v%VER%.zip'; if (Test-Path $z) { Remove-Item -Force $z };" ^
  "Compress-Archive -Path ($stage + '\*') -DestinationPath $z;" ^
  "Remove-Item -Recurse -Force $stage;" ^
  "Write-Host ('OK: ' + $z + '  (' + [math]::Round((Get-Item $z).Length/1MB,1) + ' MB)')"
if errorlevel 1 exit /b 1

rem The single-file installer: the zip above, built into dist\DynamicIsland-Setup-v<version>.exe
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1" setup || exit /b 1

echo.
echo Next: on GitHub create a release with tag v%VER% and attach
echo   dist\DynamicIsland-Setup-v%VER%.exe  (installer)
echo   dist\DynamicIsland-v%VER%.zip        (portable)
