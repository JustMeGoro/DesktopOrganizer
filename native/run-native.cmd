@echo off
setlocal
title DesktopOrganizer Native
set "DIR=%~dp0target\release"
set "EXE="
for /f "delims=" %%F in ('dir /b /o-d "%DIR%\DesktopOrganizer-v*.exe" 2^>nul') do (
    if not defined EXE set "EXE=%DIR%\%%F"
)
if not defined EXE (
    echo Binarka zatim neexistuje, kompiluji release verzi...
    call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul
    cargo build --release --manifest-path "%~dp0Cargo.toml"
    if errorlevel 1 (
        pause
        exit /b 1
    )
    for /f "delims=" %%F in ('dir /b /o-d "%DIR%\DesktopOrganizer-v*.exe" 2^>nul') do (
        if not defined EXE set "EXE=%DIR%\%%F"
    )
)
for /f "tokens=1" %%P in ('tasklist /fi "imagename eq DesktopOrganizer*" /nh 2^>nul ^| findstr /i "DesktopOrganizer"') do (
    taskkill /f /im "%%P" >nul 2>&1
)
start "" "%EXE%"
