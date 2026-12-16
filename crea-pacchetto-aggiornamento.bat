@echo off
REM Crea il pacchetto di aggiornamento di KlyvCode da pubblicare in una release GitHub.
REM Prima esegui build-windows.bat. Risultato nella cartella "pacchetto-release":
REM   KlyvCode-windows-x64.zip          (i programmi + file VERSION)
REM   KlyvCode-windows-x64.zip.sha256   (impronta SHA-256 da pubblicare insieme)
REM   KlyvCode-Setup.exe + .sha256      (per chi ha installato KlyvCode con l'installatore)
cd /d "%~dp0"
if not exist KlyvCode-App.exe goto manca
if not exist klyvcode.exe goto manca
REM klyvcode.exe deve essere il programma a riga di comando (meno di 3 MB), non la finestra di KlyvCode
for %%f in (klyvcode.exe) do if %%~zf GTR 3000000 goto scambiato
set "VER="
REM La versione si legge da Cargo.toml (senza avviare nessun programma)
for /f "tokens=3" %%v in ('findstr /b /c:"version = " Cargo.toml') do set "VER=%%~v"
if not defined VER goto manca
set "VER=%VER:v.=%"
echo Versione: %VER%
if exist pacchetto-release rmdir /s /q pacchetto-release
mkdir pacchetto-release\contenuto
copy /Y KlyvCode-App.exe pacchetto-release\contenuto\ >nul
copy /Y klyvcode.exe pacchetto-release\contenuto\ >nul
if exist KlyvCode-IDE.exe copy /Y KlyvCode-IDE.exe pacchetto-release\contenuto\ >nul
copy /Y apri-con-klyvcode.bat pacchetto-release\contenuto\ >nul
copy /Y uninstalla-klyvcode.bat pacchetto-release\contenuto\ >nul
if exist klyvcode-terminale.bat copy /Y klyvcode-terminale.bat pacchetto-release\contenuto\ >nul
if exist GUIDA-AGGIORNAMENTI.md copy /Y GUIDA-AGGIORNAMENTI.md pacchetto-release\contenuto\ >nul
copy /Y README.md pacchetto-release\contenuto\ >nul
> pacchetto-release\contenuto\VERSION echo version=%VER%
>> pacchetto-release\contenuto\VERSION echo platform=windows-x64
powershell -NoProfile -ExecutionPolicy Bypass -Command "Compress-Archive -Path 'pacchetto-release\contenuto\*' -DestinationPath 'pacchetto-release\KlyvCode-windows-x64.zip' -Force; $h=(Get-FileHash 'pacchetto-release\KlyvCode-windows-x64.zip' -Algorithm SHA256).Hash.ToLower(); Set-Content -Path 'pacchetto-release\KlyvCode-windows-x64.zip.sha256' -Value ($h + '  KlyvCode-windows-x64.zip') -Encoding ascii; Write-Host ('SHA-256: ' + $h)"
if errorlevel 1 goto errore
rmdir /s /q pacchetto-release\contenuto
if not exist KlyvCode-Setup.exe goto nosetup
copy /Y KlyvCode-Setup.exe pacchetto-release\ >nul
powershell -NoProfile -ExecutionPolicy Bypass -Command "$h=(Get-FileHash 'pacchetto-release\KlyvCode-Setup.exe' -Algorithm SHA256).Hash.ToLower(); Set-Content -Path 'pacchetto-release\KlyvCode-Setup.exe.sha256' -Value ($h + '  KlyvCode-Setup.exe') -Encoding ascii; Write-Host ('SHA-256 installatore: ' + $h)"
if errorlevel 1 goto errore
goto fatto
:nosetup
echo ATTENZIONE: manca KlyvCode-Setup.exe ^(lo crea build-windows.bat^): chi ha installato KlyvCode con l'installatore non potra' aggiornare dal programma.
:fatto
echo.
echo FATTO. Nella release GitHub "v.%VER%" carica TUTTI i file della cartella pacchetto-release.
echo Guida completa: GUIDA-AGGIORNAMENTI.md
pause
exit /b 0
:scambiato
echo.
echo klyvcode.exe qui e' la finestra di KlyvCode, non il programma a riga di comando
echo ^(succedeva con crea-KlyvCode-exe.bat delle versioni fino alla 0.1.35^).
echo Lancia di nuovo build-windows.bat, poi questo file.
pause
exit /b 1

:manca
echo Mancano KlyvCode-App.exe o klyvcode.exe: esegui prima build-windows.bat.
pause
exit /b 1
:errore
echo Creazione del pacchetto non riuscita.
pause
exit /b 1
