@echo off
title DesktopOrganizer (Dev)
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cd /d "%~dp0"
echo Starting DesktopOrganizer in dev mode (Vite + Tauri)...
npm run tauri dev
if errorlevel 1 (
    echo.
    echo Application exited with an error.
    pause
)
