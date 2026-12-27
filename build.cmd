@echo off
setlocal EnableExtensions

cd /d "%~dp0"

echo [1/3] Building release DLL...
cargo build --release
if errorlevel 1 (
    echo Build failed.
    exit /b 1
)

echo [2/3] Locating NSIS...
set "MAKENSIS="
if exist "D:\workspace\private\conime\windows\build\tools\nsis\makensis.exe" set "MAKENSIS=D:\workspace\private\conime\windows\build\tools\nsis\makensis.exe"
if not defined MAKENSIS if exist "%ProgramFiles%\NSIS\makensis.exe" set "MAKENSIS=%ProgramFiles%\NSIS\makensis.exe"
if not defined MAKENSIS if exist "%ProgramFiles(x86)%\NSIS\makensis.exe" set "MAKENSIS=%ProgramFiles(x86)%\NSIS\makensis.exe"
if not defined MAKENSIS for %%I in (makensis.exe) do set "MAKENSIS=%%~$PATH:I"
:found
if not defined MAKENSIS (
    echo NSIS not found. Install NSIS or set the MAKENSIS environment variable.
    exit /b 1
)

if not exist "dist" mkdir "dist"

echo [3/3] Packaging installer with "%MAKENSIS%"...
"%MAKENSIS%" /DPROJECTDIR="%CD%" "installer\coni.nsi"
if errorlevel 1 (
    echo Packaging failed.
    exit /b 1
)

echo Done: dist\coniWinMarkdownPreviewer-Setup.exe
echo PAUSE
pause
exit /b 0