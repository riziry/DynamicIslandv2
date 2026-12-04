@echo off
setlocal
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0build.ps1" release
if errorlevel 1 (echo BUILD FAILED & exit /b 1)
echo OK: DynamicIsland.exe (Rust + Qt 6 QML)
