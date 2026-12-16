@echo off
cd /d "%~dp0"
title KlyvCode
if not exist "%~dp0klyvcode.exe" (
  echo Non trovo klyvcode.exe in questa cartella.
  echo Prima esegui build-windows.bat, poi riapri questo file.
  pause
  exit /b 1
)
set "PATH=%~dp0;%PATH%"
REM Compilatori portatili di KlyvCode (cartella "compilatori"): solo per questa finestra
for /f "usebackq delims=" %%l in (`"%~dp0klyvcode.exe" compilatori --cmd`) do %%l
echo.
echo  KlyvCode - terminale
echo.
echo  Prova questi comandi:
echo    klyvcode toolchains
echo    klyvcode compilatori
echo    klyvcode scan C:\percorso\cartella
echo    klyvcode search C:\percorso\cartella testo
echo    klyvcode           (elenco di tutti i comandi)
echo.
cmd /k
