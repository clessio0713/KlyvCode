@echo off
REM Esegue tutti i test di LoneCode e scrive il risultato in test-rapporto.txt
cd /d "%~dp0"
echo Test di LoneCode in corso: possono servire alcuni minuti...
cargo test --release --workspace --no-fail-fast > test-rapporto.txt 2>&1
echo CODICE DI USCITA %errorlevel% >> test-rapporto.txt
echo Fatto: il risultato e in test-rapporto.txt
