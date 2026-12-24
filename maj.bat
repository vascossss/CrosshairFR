@echo off
cd /d "%~dp0"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin"
taskkill /IM crosshairfr.exe /F >nul 2>&1
cargo build --release
if errorlevel 1 (
    echo.
    echo ERREUR : copie le texte ci-dessus et envoie-le.
    pause
    exit /b 1
)
start "" "target\release\crosshairfr.exe"
