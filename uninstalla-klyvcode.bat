@echo off
setlocal
title Disinstalla KlyvCode
REM Disinstalla una cartella di KlyvCode compilata (senza installatore).
REM Se hai installato KlyvCode con KlyvCode-Setup.exe usa invece Uninstall.exe o il Pannello di controllo.
REM Disinstalla KlyvCode. Non tocca i tuoi progetti, Rust, Git, ne i compilatori installati.
REM KlyvCode non si installa nel sistema. Solo se hai usato apri-con-klyvcode.bat ci sono voci nel registro dell'utente: le togliamo con le scelte 3 e 4.
REM Lascia tracce solo in queste posizioni, che questo programma ti elenca prima di cancellare.
set "HERE=%~dp0"
if "%HERE:~-1%"=="\" set "HERE=%HERE:~0,-1%"
set "CFG=%APPDATA%\KlyvCode"
REM Modalita portatile: le impostazioni stanno nella cartella "dati" accanto al programma.
if exist "%HERE%\portable.txt" set "CFG=%HERE%\dati"
set "WV1=%HERE%\KlyvCode-App.exe.WebView2"
set "WV2=%LOCALAPPDATA%\KlyvCode-App.exe"
set "TMP1=%TEMP%\lonecode-finestra"
set "TMP2=%TEMP%\lonecode-url.txt"
set "CP1=%HERE%\compilatori"
set "CP2=%LOCALAPPDATA%\KlyvCode\compilatori"

echo.
echo ================== Disinstalla KlyvCode ==================
echo.
echo Cartella di KlyvCode:  %HERE%
echo.
echo Cosa posso togliere:
echo   [1] Impostazioni e dati di KlyvCode
echo       %CFG%
echo       (profili, cartelle recenti, repository recenti, cronologia locale dei file,
echo        recupero dopo chiusura improvvisa, estensioni)
echo   [2] Dati della finestra (WebView2) e file temporanei di KlyvCode
echo   [3] Programma: KlyvCode-App.exe, KlyvCode-IDE.exe, klyvcode.exe, le cartelle "target"
echo       e la voce "Apri con KlyvCode" di Windows (se l'hai aggiunta)
echo   [4] TUTTO: [1] + [2] + [5] + l'intera cartella di KlyvCode (anche codice sorgente e questo file)
echo   [5] Compilatori portatili scaricati da KlyvCode (cartelle "compilatori")
echo       %CP1%
echo       %CP2%
echo   [0] Esci senza cancellare niente
echo.
echo NON viene mai toccato: i tuoi progetti, le cartelle ".lonecode-snapshots" e ".lonecode"
echo dentro i progetti, Rust, Git e i compilatori installati con winget o a mano
echo (quelli si tolgono da Impostazioni - App).
echo.
set "SCELTA="
set /p SCELTA=Scegli 0, 1, 2, 3, 4 o 5 e premi Invio: 
if "%SCELTA%"=="0" goto fine
if "%SCELTA%"=="1" goto conferma
if "%SCELTA%"=="2" goto conferma
if "%SCELTA%"=="3" goto conferma
if "%SCELTA%"=="4" goto conferma
if "%SCELTA%"=="5" goto chiedi
echo Scelta non valida. Non ho cancellato niente.
goto fine

:conferma
REM controlli di sicurezza: la cartella deve essere davvero quella di KlyvCode
if "%SCELTA%"=="1" goto chiedi
if "%SCELTA%"=="2" goto chiedi
set "OK="
if exist "%HERE%\Cargo.toml" if exist "%HERE%\build-windows.bat" set "OK=1"
if exist "%HERE%\KlyvCode-App.exe" set "OK=1"
if exist "%HERE%\KlyvCode-IDE.exe" set "OK=1"
if not defined OK (
  echo Questa cartella non sembra quella di KlyvCode. Non cancello niente.
  goto fine
)
:chiedi
echo.
echo Chiudi prima KlyvCode se e aperto.
set "SI="
set /p SI=Per confermare scrivi SI e premi Invio (qualsiasi altra cosa annulla): 
if /I not "%SI%"=="SI" (
  echo Annullato. Non ho cancellato niente.
  goto fine
)
echo.
tasklist /FI "IMAGENAME eq KlyvCode-App.exe" 2>nul | find /I "KlyvCode-App.exe" >nul && (
  echo KlyvCode-App.exe e ancora aperto: chiudilo e riprova.
  goto fine
)
tasklist /FI "IMAGENAME eq KlyvCode-IDE.exe" 2>nul | find /I "KlyvCode-IDE.exe" >nul && (
  echo KlyvCode-IDE.exe e ancora aperto: chiudilo e riprova.
  goto fine
)

if "%SCELTA%"=="1" call :dati
if "%SCELTA%"=="2" call :finestra
if "%SCELTA%"=="3" call :registro
if "%SCELTA%"=="3" call :programma
if "%SCELTA%"=="4" call :registro
if "%SCELTA%"=="4" call :dati
if "%SCELTA%"=="4" call :finestra
if "%SCELTA%"=="4" call :compilatori
if "%SCELTA%"=="5" call :compilatori
if "%SCELTA%"=="4" call :tutto
goto fine

:registro
reg delete "HKCU\Software\Classes\Applications\KlyvCode-App.exe" /f >nul 2>&1
reg delete "HKCU\Software\Classes\*\shell\KlyvCode" /f >nul 2>&1
reg delete "HKCU\Software\Classes\KlyvCode.File" /f >nul 2>&1
for %%E in (py pyw java cs go scala sc rb hs ex exs erl hrl fs fsx ml mli clj cljs nim cr groovy gvy rkt scm ss lisp lsp cl vb pas pp adb ads f90 f95 f03 for cob cbl html htm css scss sass less js mjs cjs ts mts cts jsx tsx php vue svelte coffee wat wast graphql gql c h cpp cc cxx hpp hh hxx rs zig asm s d m mm vhd vhdl odin swift kt kts dart smali sh bash zsh fish ps1 psm1 bat cmd vbs lua pl pm raku p6 tcl awk ahk sql plsql pks pkb cypher cql rq sparql prisma r jl wl wls sas do ado ipynb mojo md markdown json jsonc yaml yml toml xml xsd xsl xslt ini cfg conf csv tsv tex sty rst adoc asciidoc proto svg properties tf hcl nix dockerfile makefile mk cmake gitignore env txt) do reg delete "HKCU\Software\Classes\.%%E\OpenWithList\KlyvCode-App.exe" /f >nul 2>&1
for %%E in (py pyw java cs go scala sc rb hs ex exs erl hrl fs fsx ml mli clj cljs nim cr groovy gvy rkt scm ss lisp lsp cl vb pas pp adb ads f90 f95 f03 for cob cbl html htm css scss sass less js mjs cjs ts mts cts jsx tsx php vue svelte coffee wat wast graphql gql c h cpp cc cxx hpp hh hxx rs zig asm s d m mm vhd vhdl odin swift kt kts dart smali sh bash zsh fish ps1 psm1 bat cmd vbs lua pl pm raku p6 tcl awk ahk sql plsql pks pkb cypher cql rq sparql prisma r jl wl wls sas do ado ipynb mojo md markdown json jsonc yaml yml toml xml xsd xsl xslt ini cfg conf csv tsv tex sty rst adoc asciidoc proto svg properties tf hcl nix dockerfile makefile mk cmake gitignore env txt) do reg delete "HKCU\Software\Classes\.%%E\OpenWithProgids" /v KlyvCode.File /f >nul 2>&1
echo Tolta la voce "Apri con KlyvCode" da Windows (se c'era).
exit /b 0

:dati
if not exist "%CFG%\" echo Nessun dato di KlyvCode in %CFG%
if exist "%CFG%\" rd /s /q "%CFG%" && echo Tolto: %CFG%
if exist "%CFG%\" echo Non sono riuscito a togliere: %CFG%
exit /b 0

:finestra
for %%D in ("%WV1%" "%WV2%" "%TMP1%") do if exist "%%~D\" rd /s /q "%%~D" && echo Tolto: %%~D
if exist "%TMP2%" del /q "%TMP2%" && echo Tolto: %TMP2%
for /d %%D in ("%TEMP%\lonecode-run-*") do rd /s /q "%%~D" 2>nul
exit /b 0

:programma
for %%F in ("%HERE%\KlyvCode-App.exe" "%HERE%\KlyvCode-IDE.exe" "%HERE%\klyvcode.exe") do if exist "%%~F" del /q "%%~F" && echo Tolto: %%~F
for %%D in ("%HERE%\target" "%HERE%\window\target") do if exist "%%~D\" rd /s /q "%%~D" && echo Tolto: %%~D
exit /b 0

:compilatori
REM solo cartelle "compilatori" scritte da KlyvCode (contengono percorsi.txt)
for %%D in ("%CP1%" "%CP2%") do (
  if exist "%%~D\percorsi.txt" (
    rd /s /q "%%~D" && echo Tolto: %%~D
  ) else (
    if exist "%%~D\" echo Non tocco %%~D: non contiene percorsi.txt, non sembra di KlyvCode.
  )
)
exit /b 0

:tutto
REM la cartella non puo cancellare se stessa mentre questo file e in esecuzione:
REM si lancia un comando separato che aspetta qualche secondo e poi la toglie.
echo La cartella di KlyvCode verra tolta tra pochi secondi: %HERE%
start "" /min cmd /c "ping 127.0.0.1 -n 4 >nul & rd /s /q "%HERE%""
exit /b 0

:fine
echo.
if "%SCELTA%"=="4" goto chiudi
pause
endlocal
exit /b 0

:chiudi
echo Fatto. Puoi chiudere questa finestra.
endlocal
exit
