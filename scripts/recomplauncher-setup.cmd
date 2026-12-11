@echo off
rem Setup step for RecompLauncher (see recomplauncher.json, "prepare"). It runs without a window.
rem It installs the runtimes VODKA needs beside vodka.exe through scripts\get-runtimes.ps1, which
rem verifies every file and skips the ones that are already there, so running it again after an
rem update is quick. The player's own files are never touched.
rem
rem   --nvidia  adds NVIDIA DLSS and Streamline (the player accepted NVIDIA's license by ticking it)
rem   --fsr     adds AMD FidelityFX
setlocal EnableExtensions
rem SHIFT below also shifts %0, so keep this script's folder first.
set "HERE=%~dp0"
set "COMPONENTS=D3D12,SDL3"

:next
if "%~1"=="" goto run
if /i "%~1"=="--nvidia" set "COMPONENTS=%COMPONENTS%,DLSS,Streamline"
if /i "%~1"=="--fsr" set "COMPONENTS=%COMPONENTS%,FSR"
shift
goto next

:run
echo progress 0.05 Checking the runtimes VODKA needs
powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "try { & '%HERE%get-runtimes.ps1' -Destination '%HERE%..' -Components %COMPONENTS% } catch { Write-Output $_.Exception.Message; exit 1 }"
if errorlevel 1 goto failed
echo progress 1 Runtimes ready
exit /b 0

:failed
echo Could not download or verify the runtimes. Check your internet connection, then press Set Up again.
exit /b 1
