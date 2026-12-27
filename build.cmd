@echo off
rem Builds dist\ActiveScreen.exe from the Rust workspace.
setlocal
cd /d "%~dp0"
cargo build --release --bin ActiveScreen
if errorlevel 1 exit /b 1
if not exist "dist" mkdir "dist"
copy /Y "target\x86_64-pc-windows-msvc\release\ActiveScreen.exe" "dist\ActiveScreen.exe" >nul
if errorlevel 1 exit /b 1
echo Built dist\ActiveScreen.exe
