@echo off
cd /d "%~dp0"
set "PATH=%PATH%;%USERPROFILE%\.cargo\bin"
set "ISCC="
for %%D in ("%LOCALAPPDATA%\Programs" "%ProgramFiles(x86)%" "%ProgramFiles%") do for /d %%I in ("%%~D\Inno Setup*") do if exist "%%~I\ISCC.exe" set "ISCC=%%~I\ISCC.exe"
if not defined ISCC (
    echo ERREUR : Inno Setup n'est pas installe.
    pause
    exit /b 1
)
taskkill /IM crosshairfr.exe /F >nul 2>&1
cargo build --release
if errorlevel 1 goto erreur
"%ISCC%" installateur.iss
if errorlevel 1 goto erreur
echo.
echo REUSSI : l'installateur est pret.
explorer installateur
pause
exit /b 0
:erreur
echo.
echo ERREUR : copie le texte ci-dessus et envoie-le.
pause
exit /b 1
