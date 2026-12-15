@echo off
title DesktopOrganizer (Dev)
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
cd /d "%~dp0"
echo Spoustim DesktopOrganizer v dev rezimu (Vite + Tauri)...
npm run tauri dev
if errorlevel 1 (
    echo.
    echo Aplikace skoncila s chybou.
    pause
)
