# KlyvCode – Architettura (FASE 1)

Autore del progetto: Clessio Barone. Linguaggio: **Rust** (scelta del committente, applicata a tutti i componenti).

## 1. Fattibilità

KlyvCode è fattibile come progetto a lungo termine, ma non come singola consegna: un IDE competitivo con VS Code/JetBrains richiede anni-uomo. Il piano a 10 fasi è realistico solo se ogni fase viene consegnata, testata e documentata prima della successiva.

Limiti tecnici dichiarati onestamente:
- **iOS/Android**: solo un sottoinsieme (editor, Git, AI, sincronizzazione). Debugger, sandbox OS e toolchain native non sono portabili su mobile.
- **Compatibilità VS Code**: solo parziale (temi, snippet, grammatiche TextMate, configurazioni, alcuni language server via LSP). Le estensioni che dipendono dall'API Node/Electron di VS Code non girano senza una shim dedicata: non promessa.
- **Sandbox**: l'isolamento reale dipende dall'OS (Linux: namespaces/seccomp/Landlock; macOS: Seatbelt; Windows: AppContainer/Job Objects). Nessuna protezione sarà dichiarata "completa" senza test.
- **Tutto in Rust**: scelta coerente per sicurezza e memoria. Le parti oggi dominate da altri linguaggi (language server, debug adapter, grammatiche) vengono usate come processi esterni tramite protocolli standard (LSP, DAP), non riscritte.

## 2. Linguaggio: tutto Rust

| Componente | Soluzione in Rust |
|---|---|
| Core, eventi, permessi | crate `klyvcode-core` |
| Buffer di testo, undo/redo, multi-cursor | crate `klyvcode-text` (rope/gap buffer) |
| Registro attività a prova di manomissione | crate `klyvcode-audit` (hash chain) |
| UI | `egui`/`iced` o `wgpu` + `winit` (da valutare in FASE 3) |
| Highlighting | `tree-sitter` |
| LSP / DAP | client in Rust su processi esterni |
| Git | `gix` (gitoxide) o `git2` |
| Plugin | WebAssembly (`wasmtime`), isolati per costruzione |
| Sandbox | crate dedicato per OS (`landlock`, `seccompiler`, ecc.) |
| AI | trait `ModelProvider`, backend locale (llama.cpp via FFI/`candle`) e cloud (HTTP) |
| Cifratura | `age` / `chacha20poly1305` (crate RustCrypto) |

## 3. Struttura delle cartelle

```
klyvcode/
├── Cargo.toml                 # workspace
├── ARCHITETTURA.md
├── crates/
│   ├── klyvcode-core/        # eventi, permessi, API plugin   (FASE 2) ✔
│   ├── klyvcode-text/        # buffer di testo, undo/redo     (FASE 3) ✔ base
│   ├── klyvcode-audit/       # log con hash chain             (FASE 7) ✔ base
│   ├── klyvcode-search/      # ricerca/sostituzione, globale  (FASE 3) ✔ base
│   ├── klyvcode-security/    # scanner credenziali esposte    (FASE 7) ✔ base
│   ├── klyvcode-run/         # esecuzione processi, toolchain (FASE 4) ✔ base
│   ├── klyvcode-diff/        # confronto file (Myers)         (FASE 3) ✔ base
│   ├── klyvcode-git/         # Git tramite CLI, senza rete    (FASE 5) ✔ base
│   ├── klyvcode-snapshot/    # snapshot e ripristino          (FASE 7) ✔ base
│   ├── klyvcode-sandbox/     # isolamento rete/PID (Linux)    (FASE 7) ✔ parziale
│   ├── klyvcode-plugins/     # manifesto e permessi plugin    (FASE 9) ✔ solo manifesto
│   ├── klyvcode-editor/      # schede, split, sessione        (FASE 3) ✔ solo modello
│   ├── klyvcode-cli/         # comando `klyvcode`            ✔ strumenti testuali
│   ├── klyvcode-editor/      # sessioni, split, tab           (FASE 3)
│   ├── klyvcode-ui/          # interfaccia grafica            (FASE 3)
│   ├── klyvcode-lang/        # toolchain, LSP, esecuzione     (FASE 4)
│   ├── klyvcode-debug/       # DAP, profiling                 (FASE 5)
│   ├── klyvcode-git/         # Git                            (FASE 5)
│   ├── klyvcode-ai/          # provider, agente, NL→code      (FASE 6)
│   ├── klyvcode-sandbox/     # isolamento OS                  (FASE 7)
│   ├── klyvcode-data/        # database e API client          (FASE 8)
│   └── klyvcode-plugins/     # runtime Wasm, marketplace      (FASE 9)
└── docs/
```

## 4. Principi architetturali

1. **Core minimale e a eventi**: i crate comunicano tramite bus di eventi tipizzati e API esplicite, non tramite stato globale.
2. **Permessi deny-by-default**: rete, filesystem e processi richiedono una concessione esplicita (`Permission`) registrata nel log.
3. **Operazioni importanti = piano + conferma**: l'agente AI produce un `Plan`, che passa da un `ConfirmationGate` prima dell'esecuzione.
4. **Audit append-only**: ogni azione rilevante è scritta in un registro a catena di hash; la manomissione è rilevabile.
5. **Nessuna telemetria**: non esiste codice di rete nel core.

## 5. Dipendenze

Questa sessione non ha accesso alla rete per scaricare crate. Le FASI 1–2 usano quindi **solo la libreria standard**. Le dipendenze elencate sopra (tree-sitter, wasmtime, gix, ecc.) verranno aggiunte dalla FASE 3 in poi, in un ambiente con accesso ai registry.

## 6. Rischi principali

| Rischio | Gravità | Mitigazione |
|---|---|---|
| Portata enorme | Alta | Fasi consegnabili, test per ogni crate |
| Sandbox incompleta per OS | Alta | Test di evasione, nessuna dichiarazione non verificata |
| Plugin malevoli | Alta | Wasm, permessi granulari, firma e revisione |
| Supply chain delle dipendenze | Alta | `cargo-deny`, `cargo-audit`, lockfile |
| Compatibilità VS Code | Media | Dichiarata parziale |
| Prestazioni su milioni di righe | Media | Rope, caricamento lazy, benchmark |
| Mobile limitato | Media | Sottoinsieme esplicito di funzioni |

## 7. Stato

Verificato con `cargo test --offline`: 127 test superati, 0 falliti.

| Fase | Stato |
|---|---|
| 1 Analisi e architettura | Completata (questo documento) |
| 2 Core modulare | Base implementata e testata (std-only) |
| 3 Editor | Buffer con undo/redo e multi-cursore; ricerca e sostituzione senza regex; confronto file (diff); modello di schede/split/sessione; UI non iniziata |
| 4 Compilazione/esecuzione | Rilevamento toolchain ed esecuzione con timeout; niente terminale, debug o gestione dipendenze |
| 5 Git | Status, add, commit, log, rami, merge, diff tramite `git` installato; niente push/pull/clone, niente risoluzione conflitti, niente diff visuale |
| 7 Sicurezza | Registro audit a catena di hash, scanner di credenziali, snapshot con verifica SHA-256, sandbox Linux (rete, PID, IPC isolati, verificato da test); **filesystem non isolato, nessun limite di risorse, nessuna sandbox su macOS/Windows, nessuna cifratura** |
| 9 Plugin | Manifesto con permessi dichiarati e calcolo dei permessi effettivi; **nessun runtime, marketplace o firma** |
| 6, 8, 10 | Non iniziate |

## 8. Limiti noti

- `klyvcode-run` NON è una sandbox: applica timeout, limite di output, ambiente ripulito e uccisione del gruppo di processi (solo Unix). L'isolamento reale è lavoro della FASE 7.
- `klyvcode-search`: espressioni regolari essenziali (modulo `regex`, solo std, una riga alla volta, limite di passi contro le espressioni patologiche); niente lookaround, riferimenti all'indietro o ricerche su più righe.
- `klyvcode-security` riconosce solo alcuni formati (chiavi AWS, token GitHub e Slack, chiavi private, assegnazioni letterali): può avere falsi negativi e falsi positivi.
- `klyvcode-audit` rileva le manomissioni ma non le impedisce senza un'ancora esterna.
- Bug corretto durante i test: un timeout uccideva solo il processo figlio e non i suoi discendenti, bloccando la lettura dell'output.
- `klyvcode-git` dipende dal programma `git` installato e rifiuta nomi di rami che iniziano con `-`; non gestisce la rete.
- `klyvcode-snapshot` non cifra gli snapshot e non preserva permessi dei file.
- `klyvcode-sandbox`: isola rete, PID, IPC e hostname tramite `unshare`; NON isola il filesystem e non limita CPU/RAM. Se l'isolamento non è disponibile il comando non viene eseguito. Solo Linux.
- `klyvcode-editor`: la sessione salva percorsi e cursori, non le modifiche non salvate.
- `klyvcode-plugins`: solo parsing e validazione del manifesto.
- `klyvcode-cli`: accesso testuale alle funzioni esistenti (scan, search, diff, snapshot, git, sandbox, toolchains). NON è l'IDE e non sostituisce l'interfaccia grafica.
- `klyvcode setup`: mostra i linguaggi mancanti; `setup --install` li installa con winget (solo Windows, con piano e conferma). Gli ID winget non sono verificati; Kotlin e Swift vanno installati a mano. I linguaggi NON sono inclusi nel programma.
- Nessuna «personalità»: niente battute né frasi del personaggio Lone. Gli esiti sono messaggi neutri («Operazione completata.», «Nessun risultato trovato.») e gli errori sono quelli veri del sistema, del compilatore o dell'operazione. Il saluto nella barra superiore è «Ciao {nome}» con il nome dell'account letto da `account.rs` (campo `display`, altrimenti `login`, altrimenti solo «Ciao»).
- Rilevamento toolchain: scarta i collegamenti WindowsApps che non rispondono a `--version` (tipico stub Python del Microsoft Store).
- `klyvcode-app` (`KlyvCode-IDE.exe`): applicazione che si avvia con doppio clic, senza terminale (windows_subsystem), con un server locale su 127.0.0.1 (porta casuale, token segreto, controllo Host/Origin) e la schermata nel browser predefinito. NON è una finestra nativa: una finestra nativa richiede librerie grafiche esterne. Editor a schede con numeri di riga (testo semplice, senza syntax highlighting), explorer, sicurezza, ricerca, confronto, Git, snapshot e linguaggi collegati ai crate reali. Si chiude da solo se il browser non risponde più.
- Finestra propria: `KlyvCode-IDE.exe` apre la schermata in modalità «app» di Edge (incluso in Windows 10/11) o Chrome, senza barra degli indirizzi né schede, con profilo separato; se mancano entrambi usa il browser predefinito. Verificato su Linux con Chrome; su Windows non collaudato. Non è ancora una finestra nativa Win32: serve una libreria grafica o codice Win32 non collaudabile qui.
- Scheda «Scarica linguaggi»: elenca i linguaggi del catalogo (stato rilevato nel PATH) e, su Windows, li installa con winget solo dopo conferma esplicita (`lang_install`, solo ID del catalogo, nessuna shell, timeout 30 minuti); per gli altri c'è il link di download ufficiale. Gli ID winget NON sono verificati (nessun accesso al registro winget-pkgs da qui): se uno è sbagliato winget lo segnala e non installa nulla. Catalogo fisso di 8 linguaggi: non è un negozio online di estensioni.
- Esplora risorse: pulsanti «+ Nuovo file» e «+ Cartella» (`create`: nome validato, non sovrascrive mai, solo dentro la cartella aperta).
- Linguaggi: il catalogo passa a 22 voci (rilevamento nel PATH; ID winget non verificati, come sopra) e l'utente può aggiungerne di suoi (`lang_add` / `lang_remove`, modulo `userlangs`, salvati in `linguaggi.cfg` nella cartella delle impostazioni: nome, comando da cercare nel PATH, link https, ID winget facoltativo). I campi sono validati e il comando non viene mai eseguito.
- Finestra nativa (`window/`, crate separato fuori dal workspace, `KlyvCode-App.exe`): contiene la stessa interfaccia in una finestra di Windows con l'icona di KlyvCode (tao + wry/WebView2, build.rs con embed-resource per l'icona nel file). Dipende da crate scaricati da internet, quindi NON è compilata né provata in questo ambiente (nessuna rete, nessun Windows): scritta sulla documentazione di tao 0.37 / wry 0.57. `build-windows.bat` la compila dopo la versione standard e, se fallisce, resta `KlyvCode-IDE.exe` (finestra Edge/Chrome in modalità app). Se WebView2 manca, l'interfaccia si apre nel browser predefinito. La chiusura della finestra ferma il server; «Esci» chiude la finestra entro ~300 ms.
- Editor: colori del codice (evidenziazione sintattica semplice per estensione: C-like, Python/Ruby/ecc., shell, Lua/SQL, JSON, CSS; sopra i 200.000 caratteri è disattivata) con testo trasparente sovrapposto a un livello colorato; cerca e sostituisci (Ctrl+F / Ctrl+H, F3, maiuscole sì/no, sostituisci tutto compatibile con annulla); pulsante «Esegui» (F5, modulo `runner`): salva, chiede conferma e lancia il file con l'interprete/compilatore dell'estensione (py, js, ts, go, java, rb, php, lua, pl, r, jl, exs, dart, zig, hs, swift, ps1, sh, bat, rs, c, cpp). ATTENZIONE: il programma gira con i permessi dell'utente, NON in sandbox; niente shell, massimo 30 s (120 s per compilare), nessun input da tastiera. I colori non sono un vero analizzatore del linguaggio (può sbagliare con sintassi particolari).
- Esegui rivisto: scheda «Esegui» con campo per l'input del programma (scritto sulla sua stdin, massimo 100 KB, poi la pipe si chiude), tempo massimo a scelta (10 s / 30 s / 2 min; 5-120 s lato server) e «non chiedere più conferma per questo file» valido solo finché KlyvCode è aperto (in memoria). Limiti noti: l'output compare solo a fine esecuzione (niente streaming), non c'è un pulsante «Ferma» (si ferma allo scadere del tempo), non è interattivo (serve un terminale integrato) e non è una sandbox.
- File senza estensione: «Esegui» spiega il motivo, prova a riconoscere il linguaggio dalla prima riga `#!` (python, node, bash, ruby, perl, php, lua) e c'è il pulsante «Rinomina» (`rename`: resta nella stessa cartella, nome validato, non sovrascrive). «+ Nuovo file» avvisa se il nome non ha estensione.


## 9. Miglioramento e potenziamento (versione corrente)

### Moduli aggiunti
- `klyvcode-run::session`: processi interattivi (stdin vivo, poll dell'output, Stop con terminazione dell'intero albero di processi, timeout).
- `klyvcode-app`: `procs` (Esegui / terminale / attività / debug), `fileio` (lettura/scrittura con codifica+EOL, salvataggio atomico, cronologia, bozze), `catalog` (95 linguaggi + categorie persistenti), `store` (cartella impostazioni), `api2` (API nuove: open/save, git, snapshot, ricerca, impostazioni).
- Interfaccia: `src/ui/head.html` (HTML+CSS) e `js1.js` (editor/file), `js2.js` (terminale, strumenti), `js3.js` (pannello destro, palette, impostazioni, avvio), concatenati in `server.rs`.
- Test automatici: oltre 200 nei crate (compresi controlli che ogni id usato dal JS esista e che le schede siano quelle richieste). Verifica manuale in Chromium headless: esecuzione interattiva, nuovo file, Pulisci codice+Annulla, Git, Snapshot, Cerca, palette, debugger.

### Dati e sicurezza
Impostazioni in `%APPDATA%\KlyvCode` (o `KLYVCODE_CONFIG_DIR`): profiles, workspace, recent, catalogo, history/, recovery/, extensions/. Per progetto: `.klyvcode/tasks.json`, `.klyvcode-snapshots/`. Il server ascolta solo su 127.0.0.1 con token casuale; CSP restrittiva; nessuna richiesta di rete se non l'AI HUB quando lo usi esplicitamente.

### Parti incomplete (per ognuna: cosa manca / perché / cosa serve / soluzione compatibile)
1. ~~**Terminale senza PTY**~~ risolto nella v.0.2.23 (vedi sotto). Resta: il pannello «Esegui» usa ancora le pipe (output separato tra normale ed errori).
2. **Debugger solo Python (pdb)**. Perché: C/C++/Rust richiedono gdb/lldb con protocollo MI/DAP. Serve: gdb/lldb installato + client DAP. Soluzione: un adattatore che avvii `gdb --interpreter=mi` dietro la stessa sessione.
3. **Estensioni solo elencate**. Perché: manca il motore isolato. Serve: runtime WebAssembly (`wasmtime`) con permessi dichiarati nel manifesto. Soluzione: eseguire i moduli .wasm con host-function limitate.
4. **Finestra nativa (`window/`, tao+wry) non verificata**: richiede crate scaricati; si usa Edge/Chrome in modalità app (`KlyvCode-IDE.exe`). Soluzione: compilare sul tuo PC con `build-windows.bat` e riferire eventuali errori.
5. **Attività su Windows non provate qui** (il sandbox è Linux): `cmd.exe /Q /D` e `taskkill` sono implementati ma non testati. Soluzione: provarli sul tuo PC.
6. **Evidenziazione sintattica e Funzioni a espressioni regolari**, non parser: possibili errori su codice insolito. Soluzione: tree-sitter (crate) per i linguaggi principali.
7. **Selezione a colonna**: funziona (Alt+Maiusc+frecce, Alt+trascina) come rettangolo di testo con modifica su più righe; NON sono veri cursori multipli e le righe più corte non si «vedono» riempite. Perché: la textarea del browser non supporta più cursori. Serve: un editor come CodeMirror 6 (libreria JS locale). Soluzione: sostituire il livello di editing mantenendo tema e design.
8. **Installazione automatica dei compilatori**: solo via winget dopo tua conferma, o link ufficiali; mai di nascosto.
9. **Git**: stage/unstage/commit/ramo/diff/log/conflitti segnalati; non c'è merge/rebase guidati né push/pull (rete spenta). Soluzione: usare il terminale o aggiungere comandi con conferma esplicita.
10. **Ripristino snapshot** non annullabile da un solo clic: si torna indietro ripristinando lo snapshot di sicurezza creato prima.

### 9.1 Funzioni aggiunte nella seconda passata (con i loro limiti)
- **Ripiegamento (Code Folding)**: blocchi a graffe/parentesi, per rientro (Python, YAML…), titoli Markdown e `#region`. Limiti: analisi testuale, non parser; mentre un blocco è ripiegato l'editor è in sola lettura (il testo vero non viene toccato): si espande per modificare.
- **Vista divisa**: mostra un secondo file affiancato, in sola lettura (si sceglie dal menu); per modificarlo lo si attiva. Limite: un solo editor scrivibile per volta. Soluzione: due editor indipendenti (richiede il cambio del livello di editing).
- **Macro**: registra testo, movimenti del cursore e comandi di modifica (commenta, duplica/elimina/sposta riga, rientro); salvate nel profilo; mai comandi di sistema. Limite: non registra selezioni col mouse né cancellazioni «a parola».
- **Suggerimenti / IntelliSense**: parole chiave, funzioni/classi/variabili/moduli/membri realmente presenti nei file aperti, con firma e commento; suggerimento dei parametri dentro le chiamate. Limite: nessuna conoscenza di librerie esterne o della libreria standard (non c'è un language server). Soluzione: client LSP (pyright, rust-analyzer, clangd…) su stdin/stdout, senza crate, usando il parser JSON già presente.
- **Navigazione**: vai alla definizione/dichiarazione (F12, Ctrl+clic), trova riferimenti (Maiusc+F12), rinomina simbolo con anteprima. Limite: ricerca testuale nei file aperti e nella cartella, non semantica. Soluzione: LSP.
- **Correzioni rapide** (Ctrl+.): organizza import (Python/Rust/JS/Java/Kotlin), spazi finali, riga finale, tab↔spazi, estrai variabile, estrai funzione (senza parametri: avviso), rinomina; sempre con anteprima. Correzioni del compilatore solo per Rust (cargo, `MachineApplicable`).
- **Diagnostica (Problemi)**: usa i controlli reali (py_compile, node --check, cargo check, go vet, gcc/g++ -fsyntax-only, sh -n, php -l, ruby -c, luac -p).
- **Test Explorer**: trova i test di Python, Rust, Go, JS/TS; esegue tutti o uno con pytest (ripiega su unittest), cargo test, go test, npm test; legge l'output vero e porta alla riga che fallisce. Limite: Java/C#/C++ non ancora; per JS i singoli test dipendono dal formato dell'output.
- **Debug**: variabili locali, call stack, Debug Console, passo/entra/esci, breakpoint ricordati per progetto. Solo Python.
- **Workspace**: più cartelle (le ricerche le guardano tutte), impostazioni di progetto (profilo da attivare, breakpoint), file aperti ripristinati.
- **Profili**: modelli (Python, Rust, C/C++, Java, Web, Altri), rinomina, elimina con conferma. «Estensioni attive» per profilo: non applicabile finché le estensioni non vengono eseguite.
- **Timeline**: versioni locali, snapshot che contengono il file e commit Git, con confronto e ripristino con conferma (le modifiche non salvate vanno prima in una bozza).
- **Schede**: menu contestuale (chiudi altre/tutte, copia percorso, sposta, vista divisa), riapri l'ultima chiusa. **Tema**: 4 varianti scure.

## 9.2 Esegui C# e rilevamento account

- **C# (`.cs`)**: `runner.rs::plan_csharp` compila in una cartella temporanea (cancellata a fine esecuzione o dopo un errore) e non tocca il file dell'utente. Ordine: SDK .NET (`dotnet build` con un `.csproj` temporaneo che include il file originale per percorso assoluto, funziona con spazi), poi `csc`, poi `mcs`+`mono`. Errori di compilazione nel pannello Output; input da tastiera con il campo del pannello (`Console.ReadLine()`). **Limite:** senza PTY, `Console.ReadKey()` e simili falliscono (stdin non è una console). **Non provato su Windows reale né con un SDK .NET vero** (la sandbox non ha dotnet): i test usano un `dotnet` finto. Il progetto temporaneo usa `net{versione SDK}.0` con `ImplicitUsings`.
- **Account** (`account.rs`): su Windows `GetUserNameW`, `GetUserNameExW(NameDisplay)`, `SHGetKnownFolderPath(FOLDERID_Profile)`; altrove variabili d'ambiente e `/etc/passwd`. Nome visualizzato, login e nome cartella restano distinti. Nessun dato esce dal computer. **Il ramo API Windows compila solo su Windows e non è stato eseguito qui**; la logica comune è coperta da test con account finti (spazi, accenti, caratteri speciali).

### 9.3 Esegui per i linguaggi del Catalogo

`runner.rs::plan_for` ora copre ogni linguaggio del Catalogo che ha un comando di esecuzione reale: interpreti (Scala, Elixir, Erlang/escript, OCaml, Clojure, Racket, Guile, Common Lisp, CoffeeScript, TSX via Deno, Mojo, Wolfram, VBScript, AutoHotkey, SQL via sqlite3, Sass, Less, Kotlin script), compilatori generici in cartella temporanea (`Kind::Build`: Kotlin, Pascal/fpc, Ada/gnatmake, Fortran/gfortran, COBOL/cobc, D, Nim, Crystal, Odin), e .NET (C#, Visual Basic con progetto temporaneo, F# con `dotnet fsi`). **Non provati con i compilatori veri** (la sandbox non li ha): i test usano compilatori finti e controllano comandi, errori, cartelle temporanee e che accanto al sorgente non resti nulla.

Restano NON eseguibili, con un messaggio che spiega perché (`why_not`): HTML/CSS/Vue/Svelte/SVG/JSX (browser o bundler), Assembly/Objective-C/VHDL/Smali (collegamento o simulatore specifici), Jupyter/SAS/Stata/PL-SQL/Cypher/SPARQL/Prisma/GraphQL (serve un server o un ambiente dedicato), e i formati di testo/configurazione (Markdown, JSON, YAML, TOML, XML, INI, CSV, LaTeX, rST, AsciiDoc, Protobuf, Properties, Terraform, Nix, Dockerfile).

### 9.4 Colori del logo per linguaggio

- `logo.rs`: palette ufficiale (8 colori), assegnazione linguaggio → 1-3 categorie per tutti i 95 linguaggi del catalogo (tabella in `COLORI-LOGO.md`), validazione di estensioni e categorie dei linguaggi aggiunti, API `logo_map`, `lang_add` (con `exts`/`cats`) e `lang_logo` (modifica successiva). `userlangs.rs` salva estensioni e categorie in `linguaggi.cfg` (ora nella cartella delle impostazioni di KlyvCode, quindi anche con `KLYVCODE_CONFIG_DIR`).
- Rendering: UNA sola sagoma, `assets/logo-mask.png`, colorata via CSS `mask` con campiture piatte (punti di arresto uguali = nessuna sfumatura; 2 colori a metà, 3 a terzi, taglio diagonale). Nessuna immagine per linguaggio. `ui/js_logo.js` aggiorna intestazione, schermata iniziale e icona della scheda del browser a ogni apertura/cambio scheda/nuovo file/rinomina/cambio linguaggio (clic sul nome del linguaggio nel piè di pagina o comando «Linguaggio: cambia per questa scheda…»).
- **Limiti:** (1) il logo originale è un'immagine con sfumature e bagliori: nelle varianti la sagoma è ricavata da quell'immagine (non è un vettore disegnato a mano) e le sfaccettature interne, che erano solo luminosità, diventano un unico colore piatto; il bordo destro conserva l'irregolarità dell'originale. (2) Il cambio manuale del linguaggio vale per la scheda finché è aperta, non viene ricordato al riavvio. (3) La finestra nativa e l'icona dell'eseguibile restano il logo originale (le icone di Windows non cambiano a runtime). (4) Le categorie dei linguaggi del catalogo sono fisse nel codice; solo quelle dei linguaggi aggiunti dall'utente si modificano dall'interfaccia.

### 9.5 Rimozione di AI HUB e delle battute (versione attuale)

- **AI HUB rimosso del tutto**: `ai.rs`, `js_ai.js`, la scheda, il pulsante nel piè di pagina, il comando nella palette, le API `ai_*`, la preferenza `ai-hub.cfg`, i test e la dipendenza usata solo da lui. Nessuna richiesta di rete resta nel programma.
- **Battute rimosse del tutto**: `persona.rs` non esiste più (nessun altro modulo lo usava), né `Mood`, né le righe su stderr, né `KLYVCODE_QUIET`. Il messaggio di chiusura è «KlyvCode è stato chiuso. Puoi chiudere questa scheda.»
- **Colori dell'interfaccia** dalla palette del logo attuale (rosso #FA160B, arancio #FD8201, giallo #FDD405, verde #38E356, azzurro #15F0F1, magenta #F50276), usata per pulsante principale, bordo e nome in alto. Il cambio colore del logo per linguaggio (§9.4) non è stato toccato.

### 9.6 Git: clonazione e gestione delle repository

- **Un solo Git**: `klyvcode-git` (programma `git` vero) per stato, rami, commit, merge, conflitti, cronologia; `gitnet.rs` prepara le operazioni di rete (clone, fetch, pull, push) e `procs.rs` (`net_start`) le esegue come processi con avanzamento e «Annulla».
- **Sicurezza**: ogni operazione di rete mostra prima il comando esatto e parte solo con conferma. Indirizzi con opzioni, `ext::` o password incorporate sono rifiutati. Il token si usa una volta, passa solo nell'ambiente del processo (mai in argomenti, indirizzo o file), con i gestori di credenziali disattivati per quel comando. Senza token vale il gestore delle credenziali di Git o la chiave/agente SSH. Nessun prompt nel terminale.
- **Clone**: cartella esistente non vuota mai sovrascritta; clone fallito o annullato non lascia cartelle a metà; un clone riuscito non viene mai toccato. Al termine: riepilogo (linguaggi, file di configurazione, dipendenze) e «Apri in KlyvCode».
- **Push**: anteprima dei commit; si invia solo se HEAD non è cambiato dopo l'anteprima; mai forzato.
- **Recenti**: `repos.cfg` nella cartella delle impostazioni; si vedono quelle spostate o sparite; «Togli dall'elenco» non cancella nulla dal disco.
- **Comandi**: «Git: Clona repository…», «Git: Repository recenti…», «Git: Apri repository locale…» (Ctrl+Shift+P), pannello laterale e scheda Git (Fetch, Pull, Push, unisci ramo, cronologia, conflitti).
- **Non verificato**: clone/push verso GitHub/GitLab/Bitbucket reali, SSH e Git Credential Manager (non c'è rete né Windows in questo ambiente): provati con Git vero su repository locali.

### 9.7 Debugger gdb, LSP, remoti Git, indietro/avanti

- **Debugger gdb (C, C++, Rust):** `procs.rs::gdb_start` compila con `-g -O0` in una cartella temporanea (poi cancellata) e avvia gdb vero con i breakpoint scelti. Stesso pannello di Python: riga evidenziata, variabili (`info args/locals`), stack (`bt`), console, continua/passo/sopra/esci. Serve gdb installato (su Windows MSYS2/MinGW). L'output del programma può comparire a blocchi (buffer del C su pipe).
- **LSP (`lsp.rs`, solo std):** usa i server veri se installati: pyright, rust-analyzer, gopls, typescript-language-server, clangd. Parte solo dopo conferma, gira con i permessi dell'utente e si ferma all'uscita. Offre definizione, riferimenti, informazioni sul simbolo (Ctrl+Alt+I), rinomina semantica con anteprima, diagnostica (nella lista Problemi, con l'origine) e suggerimenti (Ctrl+Spazio). Senza server resta la ricerca testuale, e i messaggi lo dicono. Provato con pyright reale; gli altri server non sono stati provati qui.
- **Remoti Git:** «Collega server remoto…» e «Aggiungi/togli remoto…» (non contattano la rete; togliere chiede conferma).
- **Indietro/avanti:** Alt+Sinistra / Alt+Destra dopo «vai alla definizione».


### 9.8 Versione 0.1.16: revisione, sicurezza, strumenti, Esegui, Auto-Updater

Versione: unica fonte `[workspace.package] version` in `Cargo.toml` (letta come `klyvcode_app::VERSION`); `version.rs` confronta le versioni e applica la regola «dopo 0.x.50 → 0.(x+1).0» (la versione va solo avanti). Titolo della finestra e intestazione: «KlyvCode v.0.2.17». `window/Cargo.toml` va tenuto uguale a mano (è fuori dal workspace).

Nuovi moduli: `klyvcode-security/{code,deps,files,score}.rs`, `klyvcode-audit::file` (registro su file con catena), `klyvcode-search::regex` e `search_dir_ex`, `klyvcode-diff::{side_by_side,stats}`, `klyvcode-snapshot::{meta,set_meta,delete,list_all,size,compare_snapshots}`, `klyvcode-app/{security,updater,version,runhist}.rs`, interfaccia `ui/js_sec.js`, `ui/js_update.js`.

| Funzione | Stato |
|---|---|
| Versione unica e formato «v.X.Y.Z» | COMPLETATO E VERIFICATO (test + schermata) |
| Scheda Git → Utili (Repository / Gestione Git / Altri strumenti) | COMPLETATO E VERIFICATO (interfaccia provata con Chromium) |
| Sicurezza: credenziali, analisi statica, dipendenze locali, file, punteggio, registro, 5 aree | COMPLETATO E VERIFICATO su progetti di prova con credenziali FITTIZIE |
| Sicurezza: vulnerabilità note delle dipendenze | IMPLEMENTATO MA NON COMPLETAMENTE VERIFICATO: lancia `cargo audit` / `npm audit` / `pip-audit` (rete, solo su richiesta); qui gli strumenti non sono installati |
| Sicurezza: sandbox | PARZIALE (dichiarato nell'interfaccia): su Windows nessun isolamento di rete o filesystem e nessun limite di memoria/CPU; attivi: chiusura dell'albero dei processi, tempo massimo, ambiente ridotto, conferma |
| Cerca: regex, filtri, interruzione, codifiche, file saltati | COMPLETATO E VERIFICATO (test + interfaccia) |
| Confronta: affiancato/unificato, schede, disco, snapshot, navigazione | COMPLETATO E VERIFICATO; copiare una modifica da un lato all'altro: NON IMPLEMENTATO |
| Snapshot: nome/descrizione, rinomina, elimina, confronto tra snapshot, non validi, ripristino con ritorno automatico | COMPLETATO E VERIFICATO (il ritorno automatico è provato solo con errori simulati nei test del crate) |
| Esegui: configurazioni per file, stato, Riesegui, doppia istanza, cronologia, problemi dall'output | COMPLETATO E VERIFICATO su Linux (Python); sistema di compilazione/esecuzione NON riscritto |
| Pannello Problemi unificato (diagnostica, LSP, Esegui, Test, filtri, risolti) | COMPLETATO E VERIFICATO per Esegui/Python; Test → Problemi IMPLEMENTATO MA NON COMPLETAMENTE VERIFICATO |
| Impostazioni per categorie con ricerca; sessione e cartella predefinita | COMPLETATO E VERIFICATO (persistenza dopo il riavvio provata) |
| Scorciatoie: ricerca, conflitti, ripristino | COMPLETATO (conflitti già impediti prima; ora anche evidenziati e ripristino totale) |
| Nuovo progetto, diagnostica interna, pulizia temporanei rimasti | COMPLETATO E VERIFICATO |
| Auto-Updater (GitHub Releases, SHA-256, backup, journal, rollback, conferma di avvio) | IMPLEMENTATO MA NON COMPLETAMENTE VERIFICATO: provato con pacchetti finti, errori simulati e reali, programmi di prova; NON provato con una release vera su GitHub né su Windows (qui `api.github.com` risponde 403 dal proxy) |
| Estensioni: installazione, attivazione, aggiornamento | NON IMPLEMENTATO: esiste solo il manifesto con permessi (`klyvcode-plugins`). Manca un ambiente isolato per eseguire codice di terzi (es. WebAssembly con wasmtime): senza, attivare estensioni vorrebbe dire eseguire codice non controllato |
| Firma digitale degli aggiornamenti | NON IMPLEMENTATO: serve una chiave di firma del progetto e la sua verifica (es. minisign/ed25519) senza librerie esterne qui disponibili |
| Word wrap, famiglia del carattere, salvataggio automatico | NON IMPLEMENTATO: l'editor attuale non va a capo (allineamento righe/colori) e il salvataggio automatico è stato evitato per non sovrascrivere file senza volontà dell'utente |

Limiti dell'analisi statica: regole per linguaggio riga per riga (non flusso dei dati); i risultati «da verificare» possono essere falsi positivi, e possono sfuggire vulnerabilità scritte su più righe.

### 9.9 Fase 1 del piano «Master v.0.1.16»: protezione dei dati

- `guard.rs`: classifica la cartella (progetto / cartella personale / disco o cartella di sistema) e stima file e dimensione. Snapshot: rifiutato su disco, sistema e cartella personale; conferma oltre 20.000 file o 500 MB. Scansione di sicurezza e ricerca: rifiutate su disco e sistema, conferma sulla cartella personale. Ripristino snapshot: rifiutato su queste cartelle. Interfaccia: dialogo «Cartella molto grande» (prefisso `CONFERMA:` nella risposta). Verificato con test e con l'interfaccia (Chromium).
- `window/Cargo.lock`: copiato dalla compilazione riuscita sul PC Windows dell'utente (tao 0.37.3, wry 0.57.4, webview2-com 0.39.1, embed-resource 3.0.12): le prossime compilazioni usano le stesse versioni. `build-windows.bat` non usa `--locked`, così il cambio di versione di KlyvCode non blocca la compilazione.
- Non coperto: la riga di comando `klyvcode snapshot` (richiede comunque un percorso scritto a mano) non ha ancora questo controllo.

### 9.10 Fase 2: integrazione con Windows

- `instance.rs`: una sola finestra. Il primo avvio crea `instance.lock`, avvia il server e scrive `instance.txt` (porta, pid, token dedicato, diverso da quello dell'interfaccia). Un avvio successivo con dei file li invia a `POST /ipc/open` (intestazione `X-LC-IPC`; rifiutato se arriva da una pagina web, cioè con `Origin`) e termina; l'interfaccia li apre entro 1,5 s (mai eseguiti) e la finestra nativa torna in primo piano (`set_minimized(false)` + `set_focus()`). Avvii contemporanei: gli altri aspettano fino a 6 s la registrazione del primo. Istanza chiusa male: il file rimasto non risponde e si apre una finestra nuova. Verificato con test (server reale, token sbagliato, Origin, file con spazi e accenti, file inesistente) e con tre avvii contemporanei del programma vero (resta un solo processo). Su Windows la parte della finestra (primo piano) NON è verificata da me.
- Argomenti di avvio letti con `args_os` (nessun arresto con caratteri non validi), fino a 50 file.
- `apri-con-klyvcode.bat`: ProgID `KlyvCode.File` con icona e comando `"exe" "%1"`, `OpenWithProgids` e `OpenWithList` per le estensioni del catalogo, scelta 3 «Controlla» che mostra l'exe registrato; la scelta 2 e il disinstallatore tolgono tutto (anche il ProgID). Non verificato da me su Windows.
- Modalità portatile: `portable.txt` accanto all'exe → `dati\` lì accanto (`store::portable_dir`). Verificata con il programma vero su Linux (niente scritto nella cartella personale).
- Corretto: il messaggio «Aperto da Windows» usava gli oggetti invece dei nomi dei file.

### 9.11 Fase 3: editor in stile Notepad++

- `ui/js_edit.js`: zoom (impostazione `fontSize`, 8–32), caratteri speciali (`showWs`: decorazioni solo nel livello colorato, il testo non cambia; sopra 200.000 caratteri disattivate), formatta documento, salvataggio automatico (`autoSave`: off/delay/blur, `autoSaveSecs`; si sospende per il file se è cambiato sul disco).
- `format.rs`: formattatori reali via standard input (ruff, black, autopep8, rustfmt, gofmt, clang-format, prettier), JSON interno; errore di sintassi → testo lasciato com'è. Verificati qui ruff, rustfmt, gofmt, clang-format; prettier e i nomi `.cmd` di Windows non verificati su Windows.
- Conversione fine riga e codifica: esisteva (barra di stato), ora anche nella palette.
- Non fatto in questa fase: più cursori veri (resta la modifica a colonna), a capo automatico.

### 9.12 Installatore e disinstallatore (`crates/klyvcode-setup`)

- `KlyvCode-Setup.exe` / `Uninstall.exe`: stesso programma (std, FFI Win32: TaskDialogIndirect con pulsanti «SI»/«ANNULLA» se c'è comctl32 v6 — manifesto incorporato con il linker MSVC —, altrimenti MessageBox; SHBrowseForFolderW per la cartella; ShellExecuteW «runas» per l'amministratore). Registro con `reg.exe` (argomenti separati, nessuna shell); collegamenti `.lnk` con PowerShell/WScript.Shell e percorsi passati come variabili d'ambiente.
- `file_installati.txt` (`FILE=`, `SHORTCUT=`, `REG=`, `REGVAL=`): il disinstallatore cancella solo voci consentite (file del pacchetto nella cartella `DIR=` che deve coincidere con quella del disinstallatore; solo `KlyvCode.lnk`; solo chiavi di KlyvCode in un elenco fisso), le altre righe vengono ignorate. Si autocancella passando da una copia temporanea in `%TEMP%`.
- Pannello di controllo: `Software\Microsoft\Windows\CurrentVersion\Uninstall\KlyvCode` (HKLM se installato da amministratore, altrimenti HKCU) con DisplayName, versione, editore, icona, dimensione, UninstallString.
- Bug corretto: `apri-con-klyvcode.bat` (fase 2) registrava KlyvCode anche per .bat/.cmd/.ps1/.vbs/.ahk e Windows chiedeva con quale app aprirli invece di eseguirli. Ora questi tipi sono esclusi (`catalog::SCRIPT_EXTS`, verificato da un test) e sia lo script sia l'installatore ripuliscono la vecchia registrazione.
- Installato in una cartella non scrivibile: i dati della finestra WebView2 vanno in `%LOCALAPPDATA%\KlyvCode\WebView2` (`WEBVIEW2_USER_DATA_FOLDER`).
- Verificato su Linux con il programma vero (installazione in una cartella con spazi, ANNULLA che non tocca nulla, SI che toglie solo i file elencati e lascia un file dell'utente, elenco manomesso che non può cancellare altro). NON compilato né provato da me su Windows: finestre, UAC, registro, collegamenti e Pannello di controllo vanno verificati sul PC.
- Limite: l'aggiornamento automatico in `C:\Program Files` richiede i permessi di amministratore (l'Auto-Updater lo dice e non installa); in una cartella tua funziona come prima.

### 9.13 Crea programma (`package.rs`, `pe.rs`, `ui/js_pkg.js`)

Prepara `dist\Nome` accanto al progetto con il programma in versione Release e i file che servono per avviarlo su altri PC. Il risultato è una cartella e non un unico .exe gigante. Il .zip è facoltativo e viene creato senza compressione (metodo store), con un writer interno.
- C/C++: gcc/g++ o clang con `-O2` (con gcc su Windows anche `-static-libgcc` / `-static-libstdc++`; `-mwindows` per i programmi senza console). Rust: `cargo build --release` in `target/klyvcode-pacchetto`, oppure `rustc -O`; con MSVC il runtime C viene incluso (`+crt-static`). Go: `go build -trimpath -ldflags "-s -w"`.
- Per questi .exe nativi `pe.rs` legge le DLL importate, sia normali sia «delay-load». Il controllo continua anche sulle DLL copiate. Si cercano nella cartella del compilatore e nel PATH, e una DLL va bene solo se è per lo stesso processore. Le DLL di Windows non vengono copiate (API set, elenco noto, System32). Il runtime di Visual C++ diventa un requisito scritto nel resoconto. Le DLL non trovate sono elencate come mancanti.
- Python: PyInstaller `--onedir` (se manca lo dice, con il comando per installarlo; KlyvCode non scarica nulla). JavaScript: copia di node.exe, dello script (o del progetto con package.json) e un avviatore `Nome.cmd`. Java: javac → jar → `jpackage --type app-image` (Java incluso). C#: `dotnet publish --self-contained -r win-x64` senza single-file.
- Sicurezza: si scrive solo in `dist\Nome` e `dist\Nome.zip`. Una cartella esistente viene sostituita solo se contiene `pacchetto-info.txt` firmato «Creato da KlyvCode». Le cartelle di sistema sono rifiutate. Il lavoro si fa in una cartella temporanea, cancellata anche in caso di errore. Il programma creato non viene mai avviato. Il lavoro gira in sottofondo (`pkg_start` / `pkg_status`), con un solo lavoro alla volta e la conferma esplicita.
- Verificato su Linux: compilazione C reale, pacchetto Node.js reale, lettura di un vero .exe Windows prodotto da clang+lld-link, .zip controllato con `unzip -t`. Da provare su Windows: PyInstaller, jpackage, dotnet publish, copia delle DLL di MinGW.
- Linguaggi aggiunti: compilati nativi della tabella `NATIVE` (Zig, Haskell/ghc, Dart, Swift, Free Pascal, Ada/gnatmake, Fortran/gfortran, COBOL/cobc, D/ldc2-dmd, Nim, Crystal, Odin, OCaml) con argomenti Release in `native_args` e controllo delle DLL; Kotlin (`kotlinc -include-runtime`) e Scala (`scala-cli package --assembly`) seguiti da jpackage; VB.NET e F# con `dotnet publish`; TypeScript con `deno compile`; Ruby con OCRAN; Perl con `pp`; Lua e PHP copiando l'interprete (e la cartella di PHP se è portatile) con un avviatore `.cmd`; PowerShell con un avviatore; Racket con `raco exe` + `raco distribute`. Ogni altra estensione che il runner esegue ha un motivo in `unsupported_reason` (controllato da un test).
- Verificato con strumenti reali su Linux: Go, Rust, Java con jpackage, PHP, C e Node.js.
- Altri sistemi (`cross.rs`): `Target` (windows-x64, linux-x64/arm64, mac-x64/arm64) con le corrispondenze per Go (GOOS/GOARCH, CGO_ENABLED=0), Zig (`-target`, musl su Linux = statico), C/C++ (`zig cc/c++`), Rust (`cargo zigbuild`, solo Linux/Windows), .NET (`-r` linux-x64/osx-arm64…), Deno (`--target`), e .jar con avviatore per Java/Kotlin/Scala. Le librerie si leggono dal file prodotto: per ELF le voci DT_NEEDED, per Mach-O LC_LOAD_DYLIB (anche nei file universali), per PE la tabella delle importazioni. Il resoconto dice se il programma è statico, se usa solo librerie di sistema o quali librerie vanno installate, e controlla che il processore sia giusto. Il .zip per Linux e Mac ha gli attributi Unix (0755 per i programmi). Verificato su Linux compilando davvero con Go per Mac ARM64/Intel, Linux ARM64 e Windows, con controllo del formato, delle librerie e dei permessi nello .zip.

### 9.14 Fase 4: Compila Debug/Release, Watch, suggerimento parametri, anteprima HTML

- `package::build_local` (API `pkg_build`, con conferma): C/C++ (`-g -O0` oppure `-O2 -DNDEBUG`, con gcc su Windows anche `-static-libgcc`), Rust (`rustc -g`/`-O` oppure `cargo build [--release]`), Go (`-gcflags=all=-N -l` oppure `-trimpath -ldflags "-s -w"`), in `build/debug|release`. L'interfaccia porta gli errori nel pannello Problemi con `probFromRun`.
- Watch (`js5.js`): `DQ.watch` (salvato in localStorage, facoltativo), valutato a ogni fermata con `p` (pdb) o `print` (gdb), sulla stessa coda di comandi del debugger. Lo stack di gdb (`#n f () at file:riga`) è cliccabile.
- Suggerimento parametri (`js4.js`): simboli dei file aperti, poi `STD_SIGS` (funzioni comuni per linguaggio), poi LSP `textDocument/signatureHelp` (`lsp.rs`, tipo `signature`, etichette testuali o con posizioni UTF-16), solo se il server è già attivo e con un ritardo di 350 ms.
- Anteprima (`preview.rs`): `GET /preview/<id>/<percorso>` con `id` casuale (128 bit), solo file dentro la cartella della pagina (percorso canonico, niente `..`, unità o barre rovesciate, massimo 32 MB). La pagina principale è il testo dell'editor. Le risposte hanno `Content-Security-Policy: sandbox allow-scripts allow-forms allow-modals` (origine isolata, senza allow-same-origin) e solo risorse locali. La pagina di KlyvCode ammette riquadri solo da `'self'` (`frame-src 'self'`). Le azioni di KlyvCode restano protette dal token e dal controllo dell'origine. Se la pagina è nella cartella personale o di sistema, si serve solo la pagina.
- Verificato con Playwright sull'interfaccia vera: anteprima con CSS e aggiornamento mentre si scrive, accesso a `parent` bloccato, suggerimento per `sorted(`, Watch con pdb reale (valori a una fermata), Compila Debug di un file C.

### 9.15 Punto 4 del Prompt Master: editor (errori in linea, selezione multipla)

- Errori: `probsOf(t)` unisce `PROB.list` (controllo del file e LSP) e `PROB.extra` (Esegui, Compila, Test). `probOv` aggiunge al livello `#ov` i segni `pe`/`pw` (sottolineatura ondulata con un colore proprio, visibile anche sul testo trasparente del livello), mentre `probGutter` li segna nel margine. `probRepaint` viene chiamato da `probSet` e alla fine di `diagRun`. Con F8 e Maiusc+F8 ci si sposta tra i problemi, e `probCaret` mostra il messaggio della riga del cursore.
- Selezione multipla (`MS` in `js_edit.js`): elenco di intervalli sulla stessa textarea. Ogni modifica è una sola `replaceRange` sull'area che va dal primo all'ultimo punto, quindi Ctrl+Z la annulla in un passo. Si esce con Esc, con le frecce, con un clic o con una modifica che arriva da altrove. I tasti modificatori da soli vengono ignorati, così Ctrl+D ripetuto non chiude la selezione.

### 9.16 Punto 5 del Prompt Master: Catalogo linguaggi

- `catinfo.rs` (API `cat_info`): la scheda di un linguaggio si costruisce da `runner::plan_for` e `why_not` (esecuzione), `format::formatter_info` (formattatori e stato), `lsp::server_for` (diagnostica), `package::lang_for` e `unsupported_reason` (Crea programma) e `setup::CATALOG` (dove installare). Ogni strumento è cercato nel PATH. Un test controlla che ogni voce del Catalogo abbia una scheda completa.
- Colori della sintassi (`js1.js`, `LANGS`): aggiunte le famiglie mancanti (VB/VBScript, Pascal, COBOL, Fortran .for, Erlang, SQL procedurale e SPARQL, WebAssembly testo, GraphQL, Smali, AutoHotkey, Wolfram, Stata, Markdown, Dockerfile, Jupyter, estensioni secondarie). Le parole chiave non distinguono maiuscole e minuscole (`ci`) per i linguaggi che lo prevedono. Un test controlla che ogni estensione del Catalogo abbia i colori, tranne CSV/TSV, rst e AsciiDoc (solo testo).

### 9.17 Punto 6 del Prompt Master: comandi e pulsanti

- Un solo pulsante Esegui, in alto accanto a Salva ed Esci. Gli altri «▶» sono comandi diversi: un'attività o un test. «Pulisci codice» (il «Reset All Code» del Prompt Master, nome italiano scelto da Clessio) sta accanto a Nuovo file, Cartella e Rinomina. Un test della pagina controlla che le cose restino così.
- «Pulisci codice»: agisce solo sulla scheda attiva, chiede conferma e non tocca il file sul disco. Si annulla con Ctrl+Z o con «Annulla» nel messaggio. Prima di svuotare salva una copia nella bozza di recupero. **Corretto:** con il salvataggio automatico acceso, l'editor vuoto veniva salvato sul disco dopo pochi secondi. Adesso aspetta (`t.clearHold`) finché non riprendi a scrivere o salvi tu.
- Palette: aggiunti «Vista: cambia tema…» e «Vista: pannello Debug», chiesti dal punto 8.1. Il comando dei parametri spiega cosa fare se il cursore non è dentro una chiamata.
- Doppioni voluti: nelle Impostazioni ci sono collegamenti a Catalogo, Compilatori e Aggiornamenti, che fanno da menu. La palette elenca tutti i comandi.

### 9.18 Punto 7 del Prompt Master: Notepad++

Già presenti prima: ricerca nel file e nei file, selezione multipla e a colonna, macro, Confronta, codifiche, fine riga, caratteri speciali, temi e personalizzazione, schede (menu col tasto destro, riapri l'ultima chiusa, chiudi le altre), file grandi (fino a 16 MB; oltre 200 KB i colori si spengono e lo dice la barra in basso).
Aggiunto in `js_p7.js`:
- `replaceInFiles` usa la regex costruita da `SRCH`. Legge i file chiusi con `open` e li scrive con `save` (controllo `mtime` + cronologia locale). Per i file aperti attiva la loro scheda e fa `replaceRange` (un passo di annulla). Si rifiuta se la ricerca è parziale o vecchia.
- `linesOp` lavora sulle righe e conserva l'a capo finale. Segnalibri in `t.marks` (`bmGutter` nel margine). Schede trascinabili (`tabDragInstall`).
- Plugin: le estensioni sono elencate e controllate, ma non vengono eseguite. Manca il motore isolato (WebAssembly), che non c'è senza rete e senza dipendenze nuove. Resta un limite dichiarato.

### 9.19 Punto 8 del Prompt Master: VS Code

Già presenti prima: palette (Ctrl+Maiusc+P), completamento testuale e LSP, informazioni (hover), suggerimento parametri, diagnostica, vai alla definizione/dichiarazione, riferimenti, rinomina, ricerca globale, vai alla riga, F8 tra gli errori, Confronta, terminale integrato (cartella, interruzione, input), attività, debugger, Git, Test Explorer, workspace a più cartelle, Timeline (scheda Cronologia: cronologia locale + snapshot + commit Git), temi e impostazioni. Le estensioni sono elencate ma non vengono eseguite.
Aggiunto:
- API `list_files` (`api2.rs`): elenco dei file del progetto. Salta le cartelle generate, si ferma a 20.000 file e a 12 livelli, rifiuta la cartella personale e le cartelle di sistema.
- `js_p8.js`: `quickPick` è un elenco con filtro «a lettere sparse» (`fuzzyScore`) e frecce. Lo usano `quickOpen` (Ctrl+P, cache di 30 s per cartella) e `gotoSymbol` (Ctrl+Maiusc+O nel file, Ctrl+T nei file aperti, da `symbolsOf`). `localSymbolInfo` è il ripiego dell'hover senza server dei linguaggi.

### 9.20 Punto 9 del Prompt Master: Visual Studio

Già presenti prima: progetti (nuovo progetto, impostazioni di progetto, workspace), Compila Debug/Release, debugger con breakpoint, Watch e stack, Problemi con F8, Test Explorer, refactoring (rinomina semantica, correzioni rapide con anteprima), navigazione, analisi statica (Sicurezza: credenziali, codice, dipendenze, file; diagnostica dei compilatori e dei server dei linguaggi), configurazioni (per file: argomenti, cartella, variabili; Debug/Release), diagnostica interna.
Aggiunto:
- `deplist.rs` (API `deps_list`): legge i manifesti fino a 3 livelli, salta le cartelle generate e rifiuta la cartella personale e quelle di sistema. Per ogni ecosistema dà i comandi ufficiali (installa / aggiorna / aggiungi). `js_p9.js` li esegue con `task_start` solo dopo la conferma, e il nome del pacchetto è controllato.
- Profiler: `python -m cProfile -s cumulative <file>` via `task_start` (percorso tra virgolette). Per gli altri linguaggi non c'è un profiler integrato: lo si dice e si indica lo strumento dell'ecosistema.

### 9.21 Punto 10 del Prompt Master: apertura dei file da Windows (ricontrollo)

Già presente (Fase 2 e installatore): ProgID `KlyvCode.File` con icona e comando `"…\KlyvCode-App.exe" "%1"` (percorsi con spazi), `OpenWithProgids` per le estensioni del Catalogo (mai per .bat/.cmd/.ps1/.vbs/.ahk), «Apri con» via `Applications\KlyvCode-App.exe`. La disinstallazione toglie solo le voci annotate in `file_installati.txt`; senza installatore lo fanno `apri-con-klyvcode.bat` / `uninstalla-klyvcode.bat`. Argomenti letti con `args_os`: un carattere non valido non manda in crash, il percorso viene segnalato come non trovato. Istanza unica con canale IPC protetto da token (`/ipc/open`, niente richieste dalle pagine web). Gli avvii contemporanei passano dal blocco `instance.lock`. I file non vengono mai eseguiti.
Corretto in questa fase:
- Oltre 50 file in una volta: prima quelli in più venivano ignorati senza dirlo; adesso compare «altri N file non aperti» (`MAX_OPEN_AT_ONCE`).
- Un file arrivato da Windows ma non apribile (binario, troppo grande, illeggibile): prima il suo messaggio veniva coperto da quello successivo. Adesso tutti i problemi sono raccolti in un'unica finestra, insieme all'elenco dei file aperti (`openFile` con `{quiet: true}`).
- Lo stesso file aperto due volte con maiuscole o barre diverse (Windows) apriva due schede. Adesso `samePath` le considera uguali e attiva la scheda esistente, senza ricaricare né perdere le modifiche non salvate.

### 9.22 Punto 11 del Prompt Master: Git

Già presente: stato e modifiche, stage/unstage, commit (con conferma), cronologia e diff dei commit, rami (nuovo, cambio con avviso se ci sono modifiche non salvate), merge con conflitti («nostra»/«loro», completa, annulla: tutto con conferma), remoti (aggiungi/togli), clone, fetch, pull e push con anteprima di cosa parte e conferma (`gitnet.rs`), token mai salvati in chiaro.
Aggiunto:
- `Repo::delete_branch`: mai il ramo attuale e `--` prima del nome (che è controllato). Senza force Git rifiuta un ramo con commit non uniti; l'interfaccia chiede una seconda conferma esplicita prima di `-D`. Si eliminano solo i rami locali, mai quelli sul server. API `git_branch_delete` (conferma obbligatoria).
- `klyvcode_git::explain`: ai messaggi di git più comuni (in inglese) viene aggiunta una riga «→» con la spiegazione in italiano e cosa fare (identità mancante, niente da salvare nel commit, cambio di ramo che sovrascriverebbe file, conflitti, autenticazione, host non raggiungibile, push rifiutato, index.lock…). Vale per ogni errore Git mostrato.

### 9.23 Punto 12 del Prompt Master: scheda Utili e strumenti

`ui/js_p12.js`, tutto lato pagina, senza rete:
- `calcEval` è un parser a discesa ricorsiva, **senza eval**: precedenza, `^`/`**` associativi a destra, `!`, funzioni e costanti in elenco chiuso, numeri 0x/0b/0o, errori con la posizione.
- `unitConvert` (tabelle per categoria e temperatura con la sua formula) e `jsonParse` (errore con riga e colonna).
- `csvParse` (RFC 4180, separatore «,» o «;» riconosciuto) e `jsonToCsv`/`csvToJson`.
- `xmlFormat` usa `DOMParser` in modalità XML, che non esegue script e segnala `parsererror`.
- `sqlTokens`/`sqlFormat`/`sqlMinify` lasciano intatti stringhe e commenti.
- Base64 UTF-8, URL, HTML, `crypto.subtle` per gli hash, UUID v4 crittografico, `genClass` (nomi e tipi controllati).
- `QUICKREF` contiene i riferimenti rapidi.

Test: `tests_js/strumenti.test.js` (eseguito con Node.js dal test Rust `developer_tools_functions_pass_their_js_tests`, se Node.js c'è) + prova sull'interfaccia vera (XML formattato e rimesso nell'editor, SHA-256 di «abc», calcolatrice).

### 9.24 Punto 13 del Prompt Master: tre modalità

- `js_p13.js`: l'impostazione `mode` sta nel profilo attivo e vale `developer` di default. `applyMode`, chiamato da `applySettings`, imposta `body[data-mode]` e l'etichetta `#modeb`, e ricostruisce le schede in basso (`toolVisible`) e quelle a destra (`rightVisible`). In Beginner Utili mostra `utiliBeginner`. Lo stato e il codice che lavora sono gli stessi per tutte le modalità: cambia solo cosa si vede.
- Aiuti: `guideDialog` (passi con azioni vere), `examplesDialog` (crea un file nuovo, mai sovrascrive), `PROJECT_TEMPLATES` + `writeTemplate` in «Nuovo progetto», `explainError` (tabella `ERRX` con circa 40 messaggi comuni di Python, JS, C/C++, Java, C#, Rust, Go) mostrato nel pannello Problemi quando `modeExplains()`, `beginnerHint` (prossimo passo).
- **Errore trovato e corretto:** la stringa «</script>» dentro il modello della pagina web chiudeva il tag `<script>` della pagina e fermava tutta l'interfaccia. Ora è scritta «<\/script>», e il test `javascript_never_closes_the_script_tag_early` lo impedisce per il futuro.
- Il laboratorio didattico è al §9.25.

### 9.25 Punto 14 del Prompt Master: laboratorio didattico

- `lab.rs`: formato `*.lclab.json` (`parse` con limiti: 2 MB, 1–200 esercizi, 1–30 casi), confronto (`matches`: esatto con spazi finali ignorati, contiene, numeri, maiuscole), `check` (prepara una volta con `runner::prepare`, poi un `klyvcode_run::run` per caso con l'input del caso e un tempo massimo), `collection_json` (la soluzione esce solo con `teacher=1`). API `lab_load`, `lab_parse`, `lab_check` (`path` dello studente, oppure `solution=1`: la soluzione scritta in una cartella temporanea `klyvcode-lab-<pid>-n`, cancellata dopo). Senza `confirm=1` non esegue nulla.
- `js_p14.js`: pannello destro `lab` (`rLab`), file di lavoro dello studente creati con `create` (mai sovrascritti), progressi con `proj_set/proj_get name=lab` (aggiunto a `PROJ_NAMES`), CSV nuovo con `csvCell`, editor del docente come ciclo di finestre (`labEditor` + `labEditExercise`), perché `dialog` chiude quella aperta.
- Collaborazione in rete non implementata di proposito (vedi README).

### 9.26 Punto 15 del Prompt Master: correttore intelligente

- `checker.rs` (solo libreria standard): `mask` riscrive il sorgente con stringhe e commenti sostituiti da spazi (colonne invariate) per famiglia di linguaggio (Python; C-like con regex JS, template `${}`, stringhe grezze C++, separatori 1'000, char/lifetime Rust, verbatim C#; Ruby; Lua). Su questo testo lavorano `brackets` (pila con recupero: una «}» chiude le ( [ rimaste aperte e le segnala), `python`, `clike`, `ruby_lua`, `duplicates`. Ogni `Finding` ha riga, colonna, livello, codice, messaggio, spiegazione e una `Fix` facoltativa fatta di sostituzioni di righe intere con il testo atteso (`old`): se la riga è cambiata la correzione non si applica. `safe` indica le correzioni che non cambiano l'intenzione (usate da «Correggi tutto»).
- Falsi allarmi: provato con `LC_SCAN=<cartella> cargo test -p klyvcode-app checker::scan -- --ignored --nocapture` sulla libreria standard di Python 3.11–3.13 (≈1800 file: restano solo avvisi di stile — except generici, default mutabili, import usati per ri-esportare), sugli header C/C++ di sistema (≈1300 file: 26 «;» dubbi in macro di libstdc++, livello avviso), su ≈400 file JavaScript di node_modules e sull'interfaccia di KlyvCode (0 segnalazioni).
- API `smart_check {name, text}`; `js_p15.js`: `smartEdited` (chiamato da `onEdited` e da `activate`, pausa 700 ms, risultati scartati se nel frattempo il testo è cambiato), `probSet("Correttore", …)`, `smartApply` (anteprima con `applyEdit`), `smartFixAll`, `smartWhy`, `smartQuickActions` in Ctrl+.; impostazione `smartOff`.

### 9.27 Punto 16 del Prompt Master: debugger visuale e diagrammi di flusso

- `flow.rs`: usa `checker::code_view` (stringhe e commenti già tolti). Python: istruzioni logiche (righe unite finché le parentesi sono aperte), poi analisi per rientri (if/elif/else, for/while/else, try/except/finally, with, match/case, def, class → funzioni «Classe.metodo», blocchi su una riga). Linguaggi con graffe: token con riga/colonna, analizzatore a discesa ricorsiva (if/else, while, for, do-while, loop, switch/case, try/catch, return/throw, break/continue), riconoscimento di funzioni (anche Go con ricevitore, Rust con generici, frecce JavaScript) e contenitori (class, impl, namespace…), fine istruzione anche a fine riga per JS/Go/Kotlin/Swift; righe del preprocessore escluse. Limite 600 blocchi. Provato senza errori su ≈1600 file reali (`LC_SCAN=… cargo test -p klyvcode-app flow::scan -- --ignored`), ≈0,5 s ogni 500 file.
- `visual.rs`: registratore Python (`sys.settrace`, solo libreria standard) scritto in una cartella temporanea ed eseguito con `klyvcode_run::run` (ambiente pulito, stdin dato, tempo massimo): per ogni evento line/return/exception del file salva riga, pila delle funzioni del file con variabili (repr ≤160 caratteri, ≤60 per funzione), lunghezza dell'output; `input()` riscrive il valore letto nell'output. Limite passi → `limit`. API `vis_trace` (serve `confirm=1`) e `vis_flow`.
- `js_p16.js`: impaginazione del diagramma con estensioni sinistra/destra dall'asse (rami Sì/No affiancati, ritorno dei cicli a sinistra, uscita a destra, do-while con ritorno in alto), SVG con colori concreti (così l'esportazione è uguale a quello che vedi); pannello `flow` (`rFlow`, aggiornato da `onEdited` dopo 0,9 s); `visualPlayer` con tasti ← → Home End.

### 9.28 Punto 17 del Prompt Master: documentazione

- `docs/MANUALE.md`: manuale per l'utente, unica fonte; incluso nel programma con `include_str!` (`docgen::MANUAL`, API `doc_manual`) e mostrato da `manualDialog` (`js_p17.js`, Markdown semplice reso con nodi DOM, niente HTML dal testo). Il test `project_document_and_stubs` controlla che i capitoli principali ci siano. Va aggiornato insieme al README a ogni funzione nuova.
- `docgen.rs`: funzioni dai diagrammi di `flow.rs` (stesso analizzatore), commenti di documentazione: docstring Python dopo l'intestazione (con rientro tolto), altrimenti il blocco di commenti subito sopra (`/** */`, `///`, `//`, `#` in Python) saltando annotazioni e attributi; descrizione del file (docstring del modulo, `//!`, primo commento se non appartiene alla prima funzione). `project` (Markdown/HTML con escape, ancore, riepilogo, JSON delle funzioni mancanti; cartelle generate e nascoste escluse; ≤1500 file da ≤1 MB; cartelle di sistema e cartella personale rifiutate), `stub` (parametri dalla firma per famiglia di linguaggio, valore restituito dedotto, posizione d'inserimento sopra le annotazioni o sotto l'intestazione Python), `readme`. API `doc_project`, `doc_stub`, `doc_readme`.
- Interfaccia: `docFunction` (applyEdit con anteprima), `docProject`, `docReadme`, `createUnique` (nome, nome-2…: mai sovrascrivere). F1 = manuale; «Aiuto: scorciatoie e limiti noti» resta nella palette.

### 9.29 Punto 18 del Prompt Master: prestazioni

- Editor a finestra (`js1.js`): `viewWin` (righe visibili ± 150, solo oltre 600 righe), `lineIndex`/`rowAt`/`lineCount` (indice degli inizi riga per gli ultimi due testi, ricerca binaria), `mlStart` (intervalli dei commenti a blocco e delle stringhe `…` su più righe, con una regex costruita dalle regole del linguaggio, per cominciare a colorare dal punto giusto), `spacer` (le righe non disegnate sono due `div` della stessa altezza: **non** il padding, che con `box-sizing:border-box` allungava il riquadro e impediva lo scorrimento — errore trovato dallo screenshot, non dal confronto del testo), `winStale` in `syncScroll` per ridisegnare scorrendo. `updateOv` e il margine usano la stessa finestra; `foldRegionsLazy` (400 ms dopo l'ultima modifica oltre 30.000 caratteri).
- Terminale (`js2.js`): `appendChunks` con `DocumentFragment`, un solo controllo di `scrollHeight`, `TERM_MAX_NODES` 40.000, pezzi uniti fino a 16 KB, taglio della memoria con un solo `splice` (prima `shift` in un ciclo: tempo quadratico); `pollAll` non ferma più il timer mentre l'unico processo è occupato.
- `perf.rs`: conteggio e tempo delle richieste (escluse `proc_poll` e `perf_info`), le 10 più lente, memoria del processo (Linux `/proc/self/status`, Windows `tasklist`), API `perf_info`; `PERF` nell'interfaccia (ultimi 60 disegni e tasti) in «Aiuto: diagnostica interna».
- Script di misura usati (Playwright): apertura, disegno, tasto (due frame), 10 scorrimenti, Correttore, diagramma su file da 300, 3.000 e 15.000 funzioni; programma che stampa 200.000 righe.

### 9.30 Punto 19 del Prompt Master: sicurezza di KlyvCode

- `selfcheck.rs`: `private_temp_dir` (nome `<prefisso>-<pid>-<n>-<12 caratteri casuali>`, `create_dir` esclusivo, 0700 su Unix; usata da `runner::temp_run_dir`, `package::work_dir`, laboratorio, debugger visuale), `harden_dir`, `write_private` (0600), `at_startup` (indirizzo in `indirizzo.txt` nella cartella delle impostazioni, cartella 0700, vecchio `klyvcode-url.txt` tolto solo se è di KlyvCode; chiamato da `main.rs` e `window/src/main.rs`), `is_sensitive` (= `klyvcode_security::files::sensitive_kind`), `report` (11 controlli; segreti nelle impostazioni con `klyvcode_security::scan`, valori mai mostrati), `delete_sensitive_copies` (solo dentro `history/` e `recovery/`, con `confirm=1`, evento nel registro). API `self_report`, `self_clean`.
- `fileio::save`: niente `hist_push` per i file riservati; `draft_save` (API) li ignora. `procs::task_start`: i `.cmd/.bat` si avviano direttamente (escape di Rust per cmd.exe) e `batch_args_ok` rifiuta & | < > ^ % ! " e a capo. `runPath` (`js2.js`): configurazione mostrata nella conferma, `runEnvRisky`, il «non chiedere più» vale per file + configurazione.
- Verificati e già a posto: server solo su 127.0.0.1, token con confronto a tempo costante, Host/Origin, anteprima con CSP sandbox e senza «..», nessun innerHTML con testo non filtrato nell'interfaccia, token Git mai salvati e rifiutati negli indirizzi, estrazione degli aggiornamenti con tar/unzip (che rifiutano «..») dopo il controllo SHA-256.

### 9.31 Punto 20 del Prompt Master: aggiornamenti

- `updater.rs`: `installer_mode` (c'è `file_installati.txt` o la cartella non è scrivibile) → `download_verify_setup` (asset `KlyvCode-Setup.exe` + `.sha256` della stessa release, indirizzi solo sotto `github.com/<repo>/releases/download/`, SHA-256, intestazione «MZ», versione più recente) e `update_install` lo avvia con `--dir <cartella>` (nessuna shell; l'installatore chiede l'elevazione da solo); l'interfaccia chiede conferma e chiude KlyvCode (`quitNow`). Cartella normale: `plan_files` (coppie destinazione/sorgente, alias `KlyvCode.exe` ← `KlyvCode-App.exe`, VERSION per ultimo), controllo che il programma in uso sia nel pacchetto, `restart` accetta solo se il file di conferma contiene la versione nuova. `Config.skip` + API `update_skip`; `novita.txt` (versione + note) scritto all'installazione e mostrato una volta (`news` in `update_info`, `update_news_seen`). `ALLOWED` con `KlyvCode.exe`, `klyvcode-terminale.bat`, `GUIDA-AGGIORNAMENTI.md`.
- Non provato qui: download reale da GitHub e installatore su Windows (i test usano un finto GitHub e file finti).


## Compilatori portatili (punto 21)

`klyvcode-run::bundled`: legge `compilatori/percorsi.txt` (righe `lingua<TAB>PATH<TAB>cartella` e `lingua<TAB>ENV<TAB>VARIABILE<TAB>cartella`, solo percorsi relativi dentro `compilatori`, solo `RUSTUP_HOME`, `CARGO_HOME`, `JAVA_HOME`, `DOTNET_ROOT`) e all'avvio di KlyvCode, della finestra e della riga di comando mette le cartelle all'inizio del PATH del processo. Cartelle guardate: accanto all'exe e `%LOCALAPPDATA%\KlyvCode\compilatori`. `refresh_path_from_registry` rilegge il PATH di Windows dopo winget. `klyvcode-app::compilers`: elenco per «Installa compilatori» (`comp_list`), esecuzione di `scarica-compilatori.ps1` (incluso nel programma con `include_str!`, scritto in una cartella temporanea privata e cancellato dopo). `setup.rs`: per ogni linguaggio winget, script portatile o solo link. `crea-pacchetto-completo.ps1` crea le parti di «KlyvCode completo» sotto i 2 GB.

## Navigazione da IDE, modelli di codice, formatta al salvataggio (v.0.1.44, Fase 1 del piano «livello JetBrains»)

- `symbols.rs` (solo std): indice dei simboli del progetto. Una passata per riga: per Python, Ruby e Lua i contenitori seguono il rientro; per i linguaggi a graffe una pila di `{`/`}` su righe ripulite da commenti e stringhe (`clean_line`). Ogni simbolo ha nome, tipo, riga di inizio e fine, contenitore, classi base (`extends`, `implements`, `class A(B)`, `: Base`, `impl Trait for Tipo`, `trait A: B + C`). Cache per file (percorso, data, dimensione) in un `Mutex` statico: si rileggono solo i file cambiati. Salta `LIST_SKIP` (node_modules, target, build…) e le cartelle nascoste; massimo 20.000 file, 1,5 MB per file. API: `sym_project` (ricerca con punteggio: uguale > inizio > contiene > iniziali CamelCase/snake > sottosequenza), `sym_hierarchy` (alberi su/giù con protezione dai cicli), `sym_impls`, `sym_file` (simboli di un testo, per il percorso nel codice).
- `lsp.rs`: nuovi tipi di richiesta `implementation`, `workspace_symbol`, `calls` (`textDocument/prepareCallHierarchy` + `callHierarchy/incomingCalls|outgoingCalls`); capacità dichiarate nell'`initialize`. Un errore JSON-RPC -32601 porta il codice nel messaggio e `not_supported` lo trasforma in «X non sa …».
- `nodedbg.rs`: `ndbg_setvar` usa `Debugger.setVariableValue` nello scope (local/closure/catch/block) che contiene il nome; per le globali un'assegnazione. Gli oggetti degli scope mandati da V8 alla fermata sono copie: dopo una modifica (`State.changed`) i valori si rileggono con `evaluateOnCallFrame`. Limite di V8 (Node 22): una variabile locale semplice, non catturata da funzioni interne, può non essere usata dal programma dopo la modifica; l'interfaccia lo dice.
- `ui/js_nav.js`: percorso nel codice (`#crumbs`, aggiornato da `onCaret` con 250 ms di attesa; i simboli del file arrivano da `sym_file` solo quando il testo cambia), Cerca simbolo nel progetto (indice + `workspace_symbol` se il server è già acceso, senza doppioni), Vai all'implementazione (LSP se acceso, poi indice), Gerarchia del tipo (indice), Gerarchia delle chiamate (LSP, livelli espandibili anche in file non aperti).
- `ui/js_tpl.js`: modelli di codice (`TPL_BUILTIN` per 8 linguaggi + `liveTemplates` nel profilo; `${n:testo}`, `${0}`, `\t`; Tab copia il punto attuale nei punti con lo stesso numero), `fmtBeforeSave` chiamato da `saveTab` (solo la scheda corrente, un passo di annulla, cursore e scorrimento mantenuti; il salvataggio automatico non formatta), `dbgSetVar` (pdb `!x = v`, gdb `set var`, Node `ndbg_setvar`).

## Lingua dell'interfaccia e restyle (v.0.1.50)

- Il restyle di Freebuff (pacchetto «KlyvCode-restyle-0.1.49», costruito sulla v.0.1.44) è stato unito alla v.0.1.45 come commit a sé: `head.html` (grafica), `js_settings.js` (Centro Impostazioni, colori delle quattro aree in `settings.areas`, caratteri, densità, animazioni), modifiche a `js1.js`, `js2.js`, `js3.js`, `server.rs`.
- Language Pack: `ui/lang/<codice>.tsv`, una riga per testo (`italiano<TAB>traduzione`; `^` davanti = vale anche come inizio di un testo più lungo). `server.rs` li mette nella pagina come `<script type="text/plain" id="lcpack-<codice>">` prima dell'unico script eseguibile (`head.html` non apre più `<script>`). Lingue: it (originale), en (UK), en-US (UK con l'ortografia americana), es, fr, de, pt (Brasile), ru, zh (semplificato), ja.
- `js_i18n.js`: traduce i nodi di testo e gli attributi `title`/`placeholder`/`aria-label` di tutta la pagina (`document.body`, dalla v.0.2.1), mai in `pre`, `code`, `textarea`, `.mono`, `.nt` (contenuto dell'utente), editor, terminale e output. Ordine di ricerca: testo intero, poi chiavi `^` (inizio di testo), poi i «pezzi di frase» (chiavi di almeno due parole e 6 caratteri, in un'unica espressione regolare dal più lungo, con confini di parola) sostituiti dentro il testo: così si traducono anche i messaggi composti e quelli che arrivano dal server Rust. I pacchetti v.0.2.1 hanno circa 3.100 testi, estratti dai sorgenti JS e Rust (non dai test); restano fuori di proposito esempi di codice, parole chiave, nomi di file e il testo dei file generati (README dei pacchetti, documentazione generata). Ogni nodo ricorda in una `WeakMap` il testo italiano di partenza, così il cambio di lingua è reversibile senza dizionari inversi; un `MutationObserver` traduce i nodi nuovi. `LC_T()` serve alla palette dei comandi (nomi tradotti, ricerca in entrambe le lingue). La scelta sta nel profilo (`settings.lang`, su disco) e in `localStorage` per l'avvio immediato; `applySettings()` chiama `LC_LANG.sync()`.
- La lingua si sceglie nel Centro Impostazioni (categoria Lingua, elenco da `LC_LANG.list()`); nella barra in alto non c'è un selettore. Versione 16,2 px e modalità 14,2 px (+2 punti).

## Esegui per il web (v.0.2.0)

- `webrun.rs`: `detect(file, cartella di lavoro)` decide il tipo (`static`, `php`, `npm`, `needs_project`, `orphan_css`, `program`) e lo stato (`ok`, `no_tool`, `missing_deps`, `project_error`), con radice da servire, pagina d'ingresso, elenco delle pagine, framework riconosciuti (da `package.json` e dai file di configurazione), script npm (`dev` > `start` > `serve` > `preview`) e dipendenze mancanti (`node_modules/<nome>/package.json`). API `web_detect` e `web_open_external` (solo indirizzi 127.0.0.1/localhost).
- `preview.rs`: l'anteprima accetta una radice (che deve contenere il file), una pagina d'ingresso anche virtuale (pagina di prova per CSS e JavaScript) e `net=1` (CSP con `https:` per le CDN). Ogni pagina HTML riceve uno script che manda a KlyvCode (postMessage `{lcpv:1,k,m,u}`) errori, risorse mancanti e console; gli script locali ricevono `crossorigin` e le risposte `Access-Control-Allow-Origin: null`, così gli errori non diventano «Script error.». File e cartelle nascosti: 403.
- `procs.rs` `web_start`: con conferma, `php -S 127.0.0.1:<porta> -t <radice>` (attende che la porta risponda) oppure `npm run <script>` con `PORT`/`HOST=127.0.0.1`/`BROWSER=none` e, per Vite/Svelte/Angular/Vue CLI/Next, le opzioni di porta e host; `mode=install` esegue `npm install`. Il processo è un normale processo di esecuzione (terminale, Stop).
- `ui/js_web.js`: `webRunTry` (chiamata da `runPath` prima della strada normale), dialoghi, attesa dell'indirizzo che il server scrive nel terminale, pannello Anteprima (`rPrev`) con elenco pagine, Ricarica, Apri nel browser, Consenti risorse da internet, Ferma il server, log degli errori. La CSP della finestra consente riquadri solo da `'self'`, `http://127.0.0.1:*` e `http://localhost:*`.

## Convertitore: TypeScript e pagina web (v.0.2.2)

- `gen_js::Gen` con `ts = true` produce TypeScript: tipi da `infer` (`ts_ty`: int/float → number, list → T[], dict → Map<K, V>, classe → nome; misto/sconosciuto → any), attributi dichiarati nella classe (non quelli ereditati), `new Map<K, V>`, funzioni di supporto con parametri `any` (`ts_helper`), `catch (e: any)` e frecce con parametri `any` (`ts_untyped`, salta stringhe e commenti), `declare const require, process, Buffer, module`. Verifica: `tsc --target es2022 --module commonjs --noEmitOnError` (`verify::TSC_ARGS`), passa anche con strict (predefinito nelle versioni recenti).
- `gen_html::page`: il JavaScript di `gen_js` dentro una pagina; `console`, `process` (stdout, exit), `require.main`/`module` ridefiniti per scrivere nel riquadro `#out`; `__input` sostituito con `window.prompt`; errori non gestiti in rosso (`pyType: messaggio`); `</` diventa `<\/` dentro lo script. Verifica: `node --check` sul programma della pagina (`gen_html::script_of`).
- Test di equivalenza: `python_to_typescript_programs_compile_and_behave_the_same` (tsc + node) e `python_to_html_pages_behave_the_same` (pagina eseguita in Node con un documento finto); provata anche una pagina vera in Chromium (Playwright) con le finestre di input.

## Convertitore: PHP (v.0.2.3)

- `gen_php.rs` + `php_rt.php` (incluso con `include_str!`). Il supporto sta nello spazio dei nomi `KlyvCode\Py` (prima nel file, così le sue classi esistono quando il programma parte), il programma in `Programma` con `use function`/`use` solo di ciò che usa. Valori: `PyList` e `PyDict` (oggetti, quindi condivisi come in Python; chiavi del dizionario codificate per tipo, ordine di inserimento), int e float di PHP (così 2.0 resta decimale), stringhe UTF-8 contate per caratteri con `preg_split('//u')` (niente mbstring obbligatorio; `py_upper`/`py_lower` la usano se c'è). Operazioni con tipi noti scritte direttamente (`+`, `.`, `===`, `<`), le altre con le funzioni `py_*`. Eccezioni di Python come classi (`ValueError`… derivano da `PyException`; `except Exception` → `\Throwable`); errori non gestiti: messaggio su stderr e codice di uscita 1 come Python; gli avvisi di PHP diventano `RuntimeError`. Variabili del programma lette nelle funzioni → `global`. Stampa dei decimali: `py_float_repr` (cifre più corte di `var_export` con `serialize_precision=-1`, poi regole di Python); `round` con pareggio al pari sul valore decimale esatto (`sprintf %.NF`). Verifica: `php -l`; test `python_to_php_programs_behave_the_same` su tutti i programmi di prova (output ed esito uguali).

## Education (v.0.2.4)

- `edu/crypto.rs`: casuale del sistema (BCryptGenRandom / /dev/urandom), HMAC-SHA-256 e PBKDF2-HMAC-SHA-256 (210.000 iterazioni, sale di 16 byte per account) con lo SHA-256 di `klyvcode-audit`; confronto a tempo costante; codici leggibili per password temporanee e recupero.
- `edu/db.rs`: modello e permessi (tutti nel backend). Utenti (ruolo admin/teacher/student, stato active/pending/disabled, impronta della password e del codice di recupero, blocco dopo 5 errori), sessioni (solo l'impronta SHA-256 del token, scadenza 30 giorni di inattività), classi, compiti (raccolta del Laboratorio completa; allo studente `lab::collection_json(…, false)` senza soluzioni), consegne, correzioni, messaggi, attività (heartbeat), registro delle azioni, identificativi delle richieste già eseguite (le richieste rimandate non si duplicano). File `edu.json` scritto in modo atomico, schema con numero di versione (migrazioni dopo una copia), copie giornaliere (20) e ripristino automatico se il file è danneggiato; dati di uno schema più nuovo non vengono toccati.
- `edu/net.rs`: server HTTP (`0.0.0.0`, porta 8740; `POST /edu/<azione>`, token in `Authorization: Bearer`, richieste con `Origin` rifiutate) avviato da `klyvcode edu-server`. Client nel server locale di KlyvCode: `edu_info`, `edu_server_set`, `edu_login`, `edu_logout`, `edu_call`, `edu_sync`, `edu_lab_file`, `edu_dropped_clear`; token salvato con DPAPI su Windows (0600 altrove); coda su disco per consegne, messaggi e correzioni; copie delle risposte per la consultazione senza rete.
- UI: `ui/js_edu.js` (pannello Classe con la schermata di collegamento, area studente, area docente a schede), integrazione con il Laboratorio (`LAB.edu`, «Consegna al docente»).
- Test: `edu::crypto` (vettori RFC 4231 e PBKDF2), `edu::db` (permessi, consegne, registro, messaggi, password, recupero, blocco, file danneggiato, schema più nuovo), `edu::net` (server e due client veri sulla rete locale, coda senza rete, riavvio del server con account e sessioni conservati); prova completa nell'interfaccia con due KlyvCode e il server avviato da `klyvcode edu-server`.

## Interfaccia grafica automatica (v.0.2.6)

- `convert/gui.rs`: `analyze` (stesso parser e stessa analisi dei tipi del convertitore) trova gli `input()` (domanda, conversione int/float, ciclo, risposte previste dai confronti `x == "s"` / `x in (...)`), le funzioni con i tipi dei parametri, messaggi, errori, chiamate, variabili del programma principale usate dalle funzioni. `Spec` è la descrizione dell'interfaccia; `apply_user` accetta dal progettista solo modifiche che lasciano ogni controllo collegato (tipi di controllo compatibili con il tipo del parametro, nessun campo di input tolto). `library(m)` è il programma senza la parte principale (definizioni, import, variabili con valori senza chiamate): serve ai pulsanti delle funzioni.
- Generatori: `gui_web.rs` (index.html, stile.css, logica.js = codice di `gen_js` chiuso in `programma(io)` e `libreria(io)`, interfaccia.js = collegamenti), `gui_py.rs` (un file tkinter che carica `../originale/x.py` senza modificarlo, con `exec` del programma intero o della parte filtrata con `ast`; tkinter importato solo per la finestra; `--prova casi.json` prova la logica, `--prova-finestra` la finestra vera), `gui_java.rs` (un file `XGui.java` con l'interfaccia Swing, il programma convertito e la sua libreria; `Py.HOOK` collega `input()` ai campi, `System.exit` diventa `XGui.esci`; `--prova casi.txt` riempie i controlli, preme i pulsanti e stampa il risultato).
- Il campo di un `input()` si riconosce dalla domanda; le domande calcolate usano i campi senza domanda nell'ordine. Il valore viene scritto nel riquadro dopo la domanda, come alla tastiera.
- `gui_api.rs`: API `gui_analyze`, `gui_preview` (pagina unica con stile e script dentro, mostrata in un iframe con `sandbox="allow-scripts"`) e `gui_build` (cartella nuova `nome-interfaccia[-N]`, file creati con `create_new`, controllo con node/python/javac). UI in `ui/js_gui.js`.
- Prove: `convert/gui_tests.rs` esegue lo stesso programma con gli stessi valori e gli stessi pulsanti nelle tre interfacce (pagina con un mini DOM in Node.js, Python senza finestra, Java Swing vero sotto Xvfb) e confronta il testo che compare con quello atteso, uguale all'esecuzione del programma originale.

## Convertitore Python → Go (v.0.2.8)

- `convert/gen_go.rs` + `convert/go_rt.go` (supporto aggiunto in fondo al file generato, sempre intero così gli import sono tutti usati). Tipi come Java: int64, float64, `*List[T]`, `*Dict[K, V]` (generici, Go 1.21+). Variabili locali dichiarate all'inizio della funzione (solo quelle assegnate nella funzione) con `_ = []any{…}` perché Go rifiuta le variabili non usate; le variabili del programma sono variabili del pacchetto.
- try/except/finally: una funzione `func() (c_ int)` con `defer` (finally) e `defer recover` (except); break/continue/return dentro il try (fuori dai suoi cicli) restituiscono 1/2/3 e il valore va in `r_`; dopo la chiamata un `if c_ == …` rifà il salto. `Frame` tiene il conto dei cicli aperti dentro il try.
- Classi: struct con la classe base incorporata (embedding); se una classe ha sottoclassi i suoi valori hanno il tipo interfaccia `CI` (metodi visibili + `base_C()` per gli attributi) e la radice tiene `self_` (l'oggetto vero) per chiamare da un metodo della base un metodo ridefinito. Eccezioni del programma: solo il nome e la classe base in `pyParents`.
- Prove: `python_to_go_programs_behave_the_same` compila con `go build` ed esegue i 15 programmi di `PROGRAMS` confrontandoli con Python.

## Convertitore Python → Rust (v.0.2.9)

- `convert/gen_rust.rs` + `convert/rust_rt.rs` (il supporto è testo aggiunto in fondo al file generato, non un modulo del progetto). Tipi: i64, f64, bool, String, `List<T>` e `Dict<K, V>` (dentro `Rc<RefCell<…>>`, così sono condivisi come in Python; il dizionario tiene l'ordine di inserimento e un indice `HashMap<HK, usize>`). Il tratto `PyV` dà repr/str/uguaglianza/ordine/chiave per ogni valore.
- Variabili locali: tutte all'inizio della funzione con `Default::default()`; i parametri sono `mut`. Le variabili del programma sono `thread_local!` con le funzioni `G_x()` (legge) e `G_x_set(v)` (scrive), così una funzione le vede come in Python. Le espressioni danno sempre valori posseduti: una variabile non Copy si usa con `.clone()` (per liste, dizionari e oggetti è la copia del riferimento).
- try/except/finally: il corpo è una chiusura `|| -> i32` dentro `catch_unwind`; ogni except è un'altra chiusura; break/continue/return restituiscono 1/2/3 (valore in `r_`) e dopo il blocco un `if c_ == …` rifà il salto. finally sta fuori dalle chiusure, poi `resume_unwind` se l'eccezione non è stata gestita. `py_top` installa un gancio di panic muto e scrive l'errore come Python.
- Classi: ogni famiglia (radice + sottoclassi) è un solo tipo `R(Rc<RefCell<RD>>)` con il campo `cls_` (classe vera) e tutti gli attributi della famiglia; attributi con `get_x()`/`set_x(v)` (il prestito del RefCell dura solo dentro la funzione); ogni metodo ha un'implementazione per classe (`C__m`) e un metodo `m` che sceglie con `match self.cls_()`; super() chiama direttamente l'implementazione della base.
- Prove: `python_to_rust_programs_behave_the_same` compila con `rustc --edition 2021` ed esegue i 16 programmi di `PROGRAMS` confrontandoli con Python.

## Convertitore Python → C (v.0.2.10)

- `convert/gen_c.rs` + `convert/c_rt.c`: il supporto è diviso dalla riga `// ==== IMPLEMENTAZIONE ====`; le dichiarazioni (tipi `Val`, `PyT`, `List`, `Dict`, `PyExc`, `PyTry` e i prototipi `py_*`) vanno in testa al file, le funzioni in fondo. Ordine del file: dichiarazioni del supporto, struct delle classi, prototipi di tutte le funzioni, descrizioni dei tipi composti (`static const PyT T_l_i = {'l', &T_i, 0, 0};`), variabili globali del programma, funzioni, `main`, implementazione del supporto.
- Valori: liste e dizionari tengono `Val` (union di int64_t, double, bool, char*, void*) e la descrizione del tipo degli elementi; il generatore impacchetta (`py_vi(x)`…) e spacchetta (`(v).i`, `((List*)(v).p)`) secondo il tipo dedotto. Testo: `char*` UTF-8 mai modificato; lunghezza, indici e sezioni contano i caratteri. La memoria non viene liberata (calloc senza free).
- Eccezioni: `PyTry` con `setjmp` in una pila (`py_tries`); `py_throw` fa `longjmp` al try più vicino o, senza try, scrive l'errore come Python ed esce con 1. Un try: corpo nel ramo `setjmp == 0`, gli except dentro un secondo `setjmp` (così un errore in un except fa comunque eseguire finally), poi finally, poi `py_throw(x)` se l'errore non è stato gestito e i codici di break/continue/return (`cN_`, salto con `goto oN_`/`hN_`). Le variabili locali (e i parametri, copiati) di una funzione con try sono `volatile`.
- Comprensioni con le «statement expression» di GNU C `({ … })`: serve GCC o Clang. Classi: una struct per famiglia con `cls_`, implementazioni `C__m(R *self, …)`, scelta `R_m` con `strcmp(self->cls_, …)`, costruttori `C_new`, testo dell'oggetto `R__pystr`.
- None per gli oggetti (v.0.2.13): `Ty::join(Obj, None) = Obj`, quindi un attributo o una variabile che vale None o un oggetto ha il tipo della classe. Go e Java usano nil/null; TypeScript `null!` (il tipo resta la classe); Rust `R(Option<Rc<RefCell<RD>>>)` con `R(None)`, `is_none_()` e `d()` che dà AttributeError sul riferimento vuoto; C `NULL`, `PY_NN(p)` (statement expression con `__typeof__`) prima di ogni `->` che non sia `self`, e il controllo anche nelle funzioni che scelgono il metodo.
- Prove: `python_to_c_programs_behave_the_same` compila con `gcc -std=gnu11 … -lm` ed esegue i 16 programmi; a mano sono stati provati anche con `-O2` (GCC e Clang) e con AddressSanitizer/UBSan senza errori.

## Convertitori Python → C# e Python → Visual Basic, interfaccia Windows Forms (v.0.2.14)

- `convert/gen_cs.rs` + `cs_rt.cs`, `convert/gen_vb.rs` + `vb_rt.vb`: stessa struttura. Tutto il programma sta nella classe statica / nel modulo `Programma` (nome da `Options::main_class` se diverso da «Main»): variabili del programma come campi pubblici statici, funzioni pubbliche, classi annidate (vedono campi e funzioni senza nome davanti), `Main` che chiama `Run` (le istruzioni del programma) dentro un try che scrive l'errore come Python (`Py.Top`). Classi vere: virtual/override (Overridable/Overrides), costruttore con `: base(…)`/`MyBase.New(…)` quando super().__init__ è la prima istruzione, costruttore protetto senza parametri per le sottoclassi che non chiamano la base. Eccezioni native con filtro (`catch (Exception xN) when (Py.Exc(xN).Is("ValueError"))`), `Py.Exc` traduce le eccezioni .NET (DivideByZero, Overflow, ArgumentOutOfRange…) nei nomi di Python. I cicli su una lista usano l'indice (la lista può cambiare mentre si scorre, come in Python); in Visual Basic l'indice avanza all'inizio del giro così `Continue While` non lo salta.
- Visual Basic: nomi riservati tra `[ ]`, nomi che differiscono solo per maiuscole da una classe o funzione rinominati con `_`, testi con `vbLf`/`ChrW` invece delle sequenze `\n`, `Exit/Continue For|While|Do` secondo il ciclo aperto.
- `runner::csproj_for`/`vbproj_for`: se il file usa `System.Windows.Forms` il progetto è `WinExe` per `net{N}.0-windows` con `UseWindowsForms` (e per VB `MyType Empty`, `StartupObject Interfaccia.Finestra`).
- `convert/gui_dotnet.rs`: un solo file con il programma convertito (`Programma`, Main rinominato `Avvia`), la libreria (`Libreria`, da `gui::library`), le descrizioni generate (`CAMPI`, `FUNZIONI`, `Invoca` che chiama `Libreria.f(...)` con i tipi giusti) e la parte fissa della finestra (`CS_WINDOW`/`VB_WINDOW`: controlli secondo il tipo, input() dai campi con `Py.InputHook`, stampa catturata con `Console.SetOut`, `sys.exit` → `PyQuit` con `Py.Gui`).
- Prove: `python_to_csharp_programs_behave_the_same` e `python_to_visual_basic_programs_behave_the_same` convertono sempre i 17 programmi senza errori e, con l'SDK .NET, li compilano ed eseguono confrontandoli con Python; `dotnet_winforms_interfaces_are_generated` crea le due interfacce e, con l'SDK, le compila.
- Verifica su Windows (v.0.2.15, .NET 9.0.318): i tre test passano; le due finestre di prova sono state compilate, aperte e usate a mano (campi, «Esegui il programma», errori, pulsanti delle funzioni). Errori trovati e corretti in quella prova: nel supporto C# una variabile di ciclo `i` con lo stesso nome di una variabile di pattern (`a is long i`) e `Len()` (long) assegnato a un int; nel supporto Visual Basic i `For Each x In …` senza tipo riusavano le variabili globali del programma con lo stesso nome (ora `For Each x As T`); nella finestra VB il campo `uscita` coincideva con la costante `USCITA` (VB non distingue maiuscole: ora `casellaUscita`); una domanda ripetuta in un ciclo ora ha una casella su più righe.

## v.0.2.16: Universal Developer Hub, IA facoltativa, KlyvCode Guide

- `ai.rs` (nuovo): servizi IA (anthropic, openai, gemini, mistral, deepseek, custom compatibile OpenAI, ollama) con quattro formati di chiamata; configurazione in `ai.json` (spenta per impostazione predefinita); chiavi da sessione, file cifrato DPAPI (`ai-chiave-<id>.bin`, solo Windows) o variabile d'ambiente; `ready()` rifiuta ogni invio prima di qualunque connessione se l'IA o il servizio sono spenti; curl con intestazioni passate da stdin (`--config -`, la chiave non compare nella riga di comando), `--proto =https` salvo localhost; registro `ai-registro.txt` senza contenuti; agenti (claude, codex, gemini, copilot) aperti in una finestra del terminale di sistema solo con IA accesa e conferma. API: `ai_status`, `ai_set`, `ai_key_set`, `ai_key_clear`, `ai_models`, `ai_chat` (richiede `confirm=1`), `ai_agents`, `ai_agent_open`, `ai_log`. Prove con server HTTP finti (e Ollama vero se `LC_TEST_OLLAMA`).
- `devtools.rs` (nuovo): `http_request` (curl, intestazioni da stdin, corpo da file temporaneo, risposta max 5 MB, `confirm=1`), `hex_dump` (finestra di 64 KB, sola lettura), `save_new_bytes` (crea solo file nuovi, mai sovrascrivere), `ssh_keygen` (ssh-keygen ufficiale, senza sovrascrivere), `auto_detect` (sola lettura, salta node_modules/target/.git…).
- `edu::net::protect` diventa `pub(crate)` per riusare DPAPI.
- UI: `js_tools2.js` (funzioni pure degli strumenti, provate da `tests_js/hub.test.js` via Node), `js_hub.js` (registro dei moduli `hubModule({id,name,cat,desc,version,deps,perms,ui,test})`, finestra del Hub, permessi di rete per host e sessione, autotest), `js_ai.js` (pagina Impostazioni → Intelligenza artificiale e assistente con anteprima), `js_guide.js` (50 tutorial, 139 passi con selettore dell'elemento reale, ricerca, progressi, suggerimenti). I vecchi strumenti di `js_p12.js` sono avvolti come moduli del Hub.
- Catalogo: aggiunti Makefile, CMake, Gitignore, ENV e Testo (95 linguaggi); l'editor riconosce per nome Dockerfile, Makefile, CMakeLists.txt, .gitignore, .env*, .editorconfig.
- Grafica: testo della versione (`.ver`) 15,2 → 14,2 px e nomi delle sezioni (`.modeb`) 13,2 → 12,2 px; nient'altro cambiato.
- Correzioni: `rExt` non duplica più le righe con due aggiornamenti ravvicinati; nel JavaScript della pagina non compare mai `<script` o `</script>` letterale (prova nel server).
- Traduzioni: 682 nuove voci nei 9 pacchetti; i testi lunghi dei tutorial restano in italiano.

## v.0.2.17: Database Explorer, prestazioni, copertura, WebSocket, debugger Java e Go, estensioni eseguibili

- `dbx.rs` (nuovo): connessioni (`db-connessioni.json`, senza password), password in memoria o DPAPI (`db-password-<id>.bin`); i programmi ufficiali fanno il lavoro (SQLite con Python `sqlite3` o `sqlite3 -csv`, `psql --csv`, `mysql --batch`, `sqlcmd -s US -W`), con la password solo come variabile d'ambiente (PGPASSWORD, MYSQL_PWD, SQLCMDPASSWORD); `is_read_only` classifica il comando e le letture girano in sola lettura imposta dal database (SQLite `mode=ro`, `default_transaction_read_only`, `START TRANSACTION READ ONLY`, SQL Server in transazione annullata); le scritture richiedono `confirm=1`. API `db_list`, `db_save`, `db_delete`, `db_pw_set`, `db_pw_clear`, `db_tables`, `db_columns`, `db_relations`, `db_preview`, `db_query`, `db_export`. Prove: SQLite vero; PostgreSQL vero se `LC_TEST_PG`.
- `perfx.rs` (nuovo): `measure` esegue il programma preparato da `runner::prepare` e legge tempo reale, CPU e memoria massima dal sistema (Unix `wait4` con WNOHANG; Windows `GetProcessTimes` e `K32GetProcessMemoryInfo`); profiler cProfile (Python) e `--cpu-prof` di V8 (Node.js) con tempo proprio per funzione; copertura con coverage.py o `trace` (Python), `NODE_V8_COVERAGE` (blocco più interno che contiene la riga, offset UTF-16), `go test -coverprofile`. API `perf_bench`, `perf_profile`, `cov_run` (tutte con `confirm=1`).
- `jdbdrv.rs` (nuovo): debugger Java. Il programma parte con `-agentlib:jdwp=...,suspend=y,address=127.0.0.1:<porta>` come processo normale (terminale e input), `jdb -attach` è comandato da un thread che riconosce prompt ed eventi (Breakpoint hit, Step completed, Exception occurred, The application exited); classi e righe da `javap -l` per «stop at Classe:riga»; condizioni e conteggi calcolati con `print`; espone le stesse API `ndbg_*` di Node.js (instradate a jdbdrv se l'id è una sessione Java). Go usa il percorso gdb con `go build -gcflags=all=-N -l`.
- `extx.rs` (nuovo) e `klyvcode-plugins`: il manifesto accetta `description`, `main` (un file .js nella cartella) e `api` (`editor.read`, `editor.write`, `commands`, `notify`). Installazione da cartella in copia (con scambio atomico), aggiornamento, disinstallazione solo dentro la cartella delle estensioni, attivazione legata all'impronta SHA-256 di manifesto + codice (`ext-stato.json`): se cambia, l'estensione si spegne. `ext_code` consegna solo il codice approvato.
- `frames.rs` (nuovo): due pagine isolate servite dal server: `/tool/ws` (CSP `sandbox allow-scripts; connect-src ws: wss:`) per il client WebSocket e `/tool/ext` (CSP `connect-src 'none'`) per il motore delle estensioni; parlano con la pagina principale solo con `postMessage`, e la pagina controlla `event.source` e i permessi approvati a ogni chiamata.
- UI: `js_hub2.js` (moduli db, ws, perf, cov e motore/gestione delle estensioni); finestre una sopra l'altra in `dialog()` (permessi e conferme chiesti da uno strumento non chiudono più il Hub); debugger: `dbgProto()` per Node.js e Java.
- Traduzioni: 521 nuove voci per pacchetto, compresi i testi lunghi dei tutorial della guida.

## v.0.2.18: KlyvCode (nuovo nome), barra dei menu, migrazione delle impostazioni

- Nome: il programma si chiama KlyvCode in interfaccia, documenti, installatore, eseguibili (`KlyvCode.exe`, `klyvcode` da riga di comando), percorsi dati e indirizzo GitHub (`clessio0713/KlyvCode`). Dalla v.0.2.21 anche i nomi interni (crate e cartelle `crates/klyvcode-*`, variabili d'ambiente `KLYVCODE_*`, file temporanei, cartelle di progetto `.klyvcode/` e `.klyvcode-snapshots/`).
- Il nome precedente resta solo nel codice di compatibilità, mai nell'interfaccia: migrazione delle impostazioni (`store.rs`), compilatori già scaricati (`klyvcode-run::bundled::default_roots`), nomi degli eseguibili delle installazioni vecchie (`updater.rs`), voce di disinstallazione vecchia (`klyvcode-setup`), cartelle di progetto vecchie (`klyvcode_snapshot::adopt_old_project_dirs`, che le rinomina alla prima apertura), alias delle estensioni (`frames.rs`), import delle impostazioni esportate (`js_settings.js`) e delle sessioni dell'editor (`klyvcode-editor`).
- `store.rs`: `migrate_from_old_name` copia la cartella delle impostazioni della versione precedente in `<base>/KlyvCode.migrazione`, confronta percorsi e dimensioni di tutti i file con l'originale, scrive il file di resoconto della migrazione e rinomina in `KlyvCode`; l'originale resta. Gira una volta per processo e non fa nulla se `KlyvCode` esiste già. Non copia i file della sessione in corso (`instance.txt`, `instance.lock`, `indirizzo.txt`, `finestra/`): con la versione precedente ancora aperta i file verrebbero consegnati a lei. Se la copia fallisce, per quell'avvio si usa la cartella vecchia e al prossimo avvio si riprova. Prova: `migration_copies_old_settings_once_and_keeps_the_original`.
- `klyvcode-setup`: a fine installazione avvisa se nel registro c'è ancora la voce di disinstallazione della versione precedente (non la tocca).
- Limite noto: le versioni precedenti alla 0.2.18 cercano gli aggiornamenti nella repository col nome precedente, che non esiste più; per loro serve un download a mano una volta.
- UI: `js_menu.js` (nuovo, ultimo file della pagina) costruisce `#menubar` da `MENU_DEF` (ogni voce è un id di `CMDS`; voci senza comando non compaiono); clic per aprire, Esc/frecce, sottomenu a più livelli; `menuHidden`/`menuCustom` nel profilo; layout salvati (`layouts`, `layoutActive`); barra laterale nascondibile (`sideHidden`) e ridimensionabile (`sideW`, 180-600 px, maniglia `#sidegrip`). `#app` ha una riga in più (`auto`) per la barra dei menu.
- Colori che a volte non restavano salvati: le impostazioni si scrivono 250 ms dopo l'ultima modifica e l'uscita subito dopo le perdeva. Ora `flushProfiles()` le scrive prima di `quit` e `pagehide` le invia con `fetch(..., {keepalive: true})`.
- Logo ufficiale vettoriale `assets/logo.svg` (ricostruito da `logo.webp`); pagina di presentazione `docs/index.html` (GitHub Pages dalla cartella `docs`) con `docs/logo.svg` e `docs/presentazione-0.2.27.png` in cima al README.
- Traduzioni: 155 nuove voci nei 9 pacchetti (menu, personalizzazione, layout).

## v.0.2.19: progetto per il debug (F5) del codice convertito, in tutti i linguaggi

- `runner::ide_project(file)` (era `vs_project`): scrive accanto al file il progetto che serve a Visual Studio / VS Code per avviare il debug con F5 e restituisce come aprirlo. `.vb`/`.cs`: `<file>.vbproj`/`.csproj` (stesso modello di `vbproj_for`/`csproj_for`, `Compile Include` relativo, .NET da `dotnet --version`, 8 se manca). `.rs`: `Cargo.toml` con `[[bin]] path`. `.go`: `go.mod` (`go 1.21`: il codice convertito usa `min`/`max`). `.c`: `CMakeLists.txt` (`m` solo fuori da MSVC). `.java`: `pom.xml` (`sourceDirectory .`, include solo il file, release 17). `.js`: `package.json`. `.ts`: `deno.json` (Esegui usa Deno). `.html`: `.vscode/launch.json` (Edge). `.php`: `composer.json`. Nome del pacchetto: il nome del file in minuscolo con i trattini. Scrive con `create_new`: non sovrascrive mai. Le stringhe nei manifest sono quotate con `json_str` (valide anche in TOML).
- API `ide_project`; UI `ideProject()` in `js2.js` (fuori da `js_convert.js`, che non deve contenere salvataggi), comando `vsproj` nel menu Esegui e pulsante nel resoconto della conversione per tutti i linguaggi d'arrivo.
- `convert/gui_api.rs::api_build`: per VB, C# e Java scrive anche il progetto accanto alla finestra.
- `Cargo.toml` con `[workspace]` vuoto: il progetto resta a sé anche se la cartella sta dentro un altro progetto Rust (sul PC la prova dentro `klyvcode20` falliva). `CMakeLists.txt` con C11 e, per MSVC, `/utf-8` e `_CRT_SECURE_NO_WARNINGS`.
- C convertito in C11 standard, così compila anche col compilatore di Visual Studio (MSVC, provato sul PC): `PY_NN` (macro con `({ })` e `__typeof__`, estensioni di gcc) diventa la funzione `py_nn()` con il cast al tipo dell'oggetto scritto da `gen_c.rs`; `py_mul` controlla il superamento dei 64 bit senza `__builtin_mul_overflow`. Il codice di prova compila con `gcc -std=c11 -pedantic-errors`.
- Correzione: in VB un array vuoto (`FUNZIONI` di un programma senza funzioni) veniva scritto `{` riga vuota `}` e non compilava (BC30201); ora `vb_list` scrive `{}`.
- Prove: `ide_project_next_to_the_file_relative_and_never_overwritten`; `ide_project_builds_every_converted_language` (converte «cerca il numero» in ogni linguaggio, scrive il progetto e lo compila con cargo, go, cmake, javac, node --check, php -l quando ci sono); `dotnet_gui_folder_has_a_visual_studio_project`.

## v.0.2.19: tre modalità distinte, pannello strumenti, aspetto

- Regole per modalità tutte in `ui/js_p13.js`: `MODE_MENUS` (menu in alto), `MODE_TOOLS` (schede in basso), `BEGINNER_RIGHT` / `EDU_RIGHT` (pannello destro), `EDU_CMD` (comandi didattici, nascosti in Developer anche dalla palette). Le leggono `menuVisible` (in `buildMenubar`), `cmdVisible` (in `menuItems` e nella palette di `js3.js`), `toolVisible` (in `buildTabs`), `rightVisible` (in `renderRight`, che mette la classe `hl` su Laboratorio e Classe in Education). CodeFlow (`formGit`) mostra `utiliBeginner` in Beginner ed Education. `welcomeRender` scrive i tre pulsanti della schermata iniziale (`WELCOME_ACTS`); `applyMode` nasconde il pulsante Strumenti in Beginner.
- Pannello strumenti (`#tools`, `js2.js`): parte con la classe `off` (altezza 0 e `visibility:hidden`, così resta nella griglia e la barra di stato non si sposta; la riga della griglia è `auto`). `toolsShow(on)` lo apre/chiude; lo aprono solo `openTool` (comandi), il comando `toolstog` e il tour della guida (`guideFind("#tools")`), mai `showOut`: all'avvio CodeFlow scrive già nel pannello. `toolsKeep` riparte a ogni pointerdown/pointermove/keydown/input/wheel/focusin sul pannello e a ogni cambio di `#out` (MutationObserver), e dopo `TOOLS_IDLE_MS` (60 s) lo chiude. Pulsante `#toolsx`.
- Temi (`js5.js`): `THEMES` ha anche `areas` (colori delle aree se l'utente non li ha scelti, letti da `scAreaMap`), `acc` (accento del tema se l'utente non ne ha scelto uno) e `light` (classe `body.theme-light`, con le regole in fondo a `head.html` per le superfici scure scritte a mano). Nuovi: «Chiaro soft», «Educazione (pastello)». `applyLookSettings` calcola `--acc-ink` dalla luminosità dell'accento; `.btn.primary` usa l'accento pieno.
- Densità: «Comoda» si chiama Ampia (il valore salvato resta `comoda`) e cambia anche la grandezza del testo; senza scelta Beginner ed Education usano `comoda`.
- Toast in basso a destra con `data-kind` (ok/warn/err/info) dedotto dal testo (shortcut segnato nel codice); file attivo `.rec.on` nella barra laterale; catalogo con `.inst.yes/.no`; `body.running` evidenzia «In esecuzione…» e il pulsante Esegui; header a 48 px; raggi 8-10 px.

## v.0.2.20: pannello destro come il pannello strumenti

- `idleCloser(el, isOpen, close, busy)` in `js2.js`: chiusura dopo `PANEL_IDLE_MS` (60 s) senza pointerdown/pointermove/keydown/input/wheel/focusin sul pannello; la usano `#tools` (più il MutationObserver su `#out`) e `#rside`.
- `showRight` (`js3.js`): pulsante `#rsidex`; `rightKeep` con `busy` = scheda Debug aperta con `DBG.id` attivo. All'avvio `loadProfiles` applica il layout salvato con `right: false`.
- Schede: `BASE_RIGHT` (Funzioni, Cronologia, Problemi, Anteprima, Flusso) per Beginner e Developer, tutte in Education. `RT_CMD` = ultima scheda chiesta da un comando: in Developer compare anche se non è tra quelle fisse (`rightExtraOk`: mai Laboratorio e Classe), così Debug, Test, Attività ed Estensioni restano raggiungibili.

## v.0.2.21: un solo nome, KlyvCode

- Crate e cartelle `crates/klyvcode-*`, eseguibili `klyvcode-ide`, `klyvcode`, `klyvcode-setup`, variabili d'ambiente `KLYVCODE_*` (per esempio `KLYVCODE_CONFIG_DIR`, `KLYVCODE_PAYLOAD_DIR`), file temporanei `klyvcode-*`, cartelle di progetto `.klyvcode/` e `.klyvcode-snapshots/`, file di impostazioni esportate `klyvcode-impostazioni.json`.
- Progetti creati con la versione precedente: `klyvcode_snapshot::adopt_old_project_dirs` rinomina le loro cartelle alla prima apertura (`ls`, `proj_file`, archivio degli snapshot, riga di comando), mai sopra una cartella nuova che esiste già. Prova: `old_project_dirs_are_renamed_never_over_new_ones`.
- La migrazione delle impostazioni scrive `migrato-dalla-versione-precedente.txt`; la funzione si chiama `migrate_from_old_name`.

## v.0.2.22: repository senza versioni pubblicate

- `updater::check`: il 404 di GitHub su `releases/latest` (repository senza release) diventa `NO_RELEASE`; `update_check` lo mostra come «aggiornato» con il messaggio «Nessuna versione pubblicata su github.com/… per ora», non come errore, e non lo scrive in `update.log`.

## v.0.2.23: terminale con pseudo-terminale reale

- `klyvcode-run/src/pty.rs` (solo libreria standard e chiamate di sistema, nessun crate nuovo): ConPTY su Windows (`CreatePseudoConsole` + `CreateProcessW` con `PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE`, collegamento `raw-dylib` a kernel32, Windows 10 1809+), `posix_openpt`/`TIOCSCTTY`/`TIOCSWINSZ` su Linux; altrove errore e ripiego sulle pipe.
- `Session::spawn_pty(programma, argomenti, cfg, colonne, righe)`, `resize`, `is_pty`. Su Windows la console virtuale si chiude quando il processo esce (altrimenti l'output resterebbe aperto). Su Linux `setsid` mette tutto in un gruppo nuovo: «Stop» ferma anche i figli.
- `procs.rs`: `term_start` usa il pseudo-terminale (`TERM=xterm-256color`, `cols`/`rows` facoltativi); se il sistema non lo offre usa le pipe con `TERM=dumb` e lo dice (`pty_note`). Nuova chiamata `proc_resize`.
- Interfaccia: xterm.js 5.5.0 + addon-fit 0.10.0 (MIT, `ui/vendor/`, licenza in `LICENSE-xterm.txt`), nello stesso `<script>` della pagina. I tasti vanno al processo così come sono (frecce, Tab, Ctrl+C, Ctrl+D); Ctrl+Maiusc+C copia, Ctrl+V incolla; il pannello ridimensionato manda righe e colonne al processo. Il terminale non viene tradotto (`#txt` in `SKIP` di `js_i18n.js`). I collegamenti nel terminale vengono copiati negli appunti (`linkHandler`), mai aperti.
- Prove: `pty_session_is_a_real_terminal_with_size_input_and_resize`, `stopping_a_pty_session_ends_the_whole_process_group`, `terminal_is_a_real_pseudo_terminal_and_follows_the_panel_size` (Linux), `conpty_session_runs_cmd_interactively_and_ends` (solo Windows), più una prova nel browser: colori ANSI, `stty size` uguale a xterm prima e dopo il ridimensionamento, python interattivo, Ctrl+C e Ctrl+D.

## v.0.2.24: Computer Vision Studio e DevOps (moduli dell'Hub)

- Entrambi sono moduli dell'Hub (`hubModule`, si spengono da Hub → Moduli, comandi nella palette), con UI in `ui/js_cv.js` e `ui/js_devops.js`; nessuna dipendenza Rust nuova.
- `cvstudio.rs`: API `cv_check`, `cv_install_cmd`, `cv_op`, `cv_examples`, `cv_example_write`. Le operazioni sono in `cvstudio/ops.py` (OpenCV per Python, richiesta JSON su stdin): mai sopra l'originale né sopra un risultato precedente (suffisso -2, -3…), anteprima JPEG in base64. Catalogo `EXAMPLES` con 13 esempi in `cvstudio/examples/` (`create_new`: non sovrascrive). Prova `real_opencv_operations_and_examples_work`: operazioni vere su immagine e video ed esecuzione di ogni esempio Python tranne la webcam (si salta se OpenCV manca).
- `devops.rs`: lettore YAML proprio (mappe, liste, flusso `[...]`/`{...}`, testi `|`/`>` con indicatori, ancore e tag ignorati, più documenti, errori con la riga); provato anche su 397 file YAML reali accettati da PyYAML, tutti letti. Controlli per Kubernetes, Compose e Application di Argo CD. Cronologia con `klyvcode-git` (`log_path`, `show`) e `klyvcode-diff`. Argo CD: trait `Http` (curl con il token sullo standard input), `/api/v1/applications`, `.../managed-resources` (drift), `.../sync` (prima `dryRun`, sempre `prune:false`), `.../rollback`; impostazioni in `devops-argo.json`, token in `devops-argo-token.bin` cifrato con DPAPI (solo Windows) o in memoria; registro `devops-attivita.log`.
- Prove: nel browser contro un server Argo CD finto in HTTPS (certificato autofirmato): elenco, differenze, prova a secco e sincronizzazione arrivano alle API giuste con il token; il token non finisce in chiaro in nessun file.

## v.0.2.25: debugger con il protocollo standard DAP

- `dap.rs`: client del Debug Adapter Protocol (messaggi `Content-Length` + JSON, richieste con `seq`, eventi `initialized`/`stopped`/`continued`/`exited`/`terminated`), stesse API `ndbg_*` di Node.js e Java (`ndbg_wait`, `ndbg_state`, `ndbg_cmd`, `ndbg_eval`, `ndbg_setvar`, `ndbg_break`). Primo adattatore: debugpy per Python (`python -m debugpy --listen 127.0.0.1:PORTA --wait-for-client`, poi `attach`); il programma resta una sessione normale (output e input nel terminale).
- `procs.rs::debug_start`: per `.py` usa DAP se `import debugpy` funziona, altrimenti pdb (o pdb se si passa `pdb=1`). La risposta ha `"proto":"dap"` e l'interfaccia usa il debugger strutturato (`DBG.kind = "dap"`).
- Il conteggio «fermati alla N-esima volta» lo fa KlyvCode (debugpy, con condizione e conteggio insieme, ignora la condizione). Prova: `real_dap_python_debugger_with_debugpy` (condizione + conteggio, variabili, espressione, modifica di una variabile, passo dentro, eccezione non gestita, output nel terminale).

## v.0.2.26: Invio nel terminale di Windows

- Provato sul PC: il terminale ConPTY funziona (`conpty_session_runs_cmd_interactively_and_ends`), ma i comandi mandati con «\n» (console del debugger, prove) non partivano: la console di Windows prende Invio come «\r». `Session::write` nelle sessioni con pseudo-terminale su Windows trasforma «\r\n» e «\n» in «\r» (`crlf_to_cr`, con prova).

## v.0.2.27: AppImage per Linux

- KlyvCode girava già su Linux (server locale e interfaccia nel browser in modalità app; tutte le prove si fanno su Linux). Nuovi: `crea-appimage.sh` (compila `klyvcode-ide` e `klyvcode`, prepara `target/KlyvCode.AppDir` con `packaging/linux/AppRun`, `klyvcode.desktop` e l'icona, poi usa appimagetool) e `.github/workflows/appimage.yml`, che a ogni release pubblicata crea l'AppImage su Ubuntu 22.04 (glibc 2.35) e la allega alla release.
- Gli eseguibili dipendono solo da libc (minimo reale glibc 2.34: i simboli 2.39 sono deboli). La finestra nativa (`window/`, WebView2) resta solo per Windows.
- `updater.rs`: su Linux `update_download` rifiuta i pacchetti per Windows e rimanda al nuovo AppImage.
- Editor nuovo facoltativo: CodeMirror 6 (MIT) in un solo file `ui/vendor/codemirror.js` (esbuild da `vendor/codemirror-entry.js`, oggetto globale `CM`, analizzatori Lezer al posto di Tree-sitter). `ui/js_cm.js` crea per la scheda un contenitore che si comporta come la textarea (`value`, `selectionStart/End`, `setSelectionRange`, `setRangeText`, `scrollTop`, evento `input` solo per le modifiche dell'utente), così il resto dell'interfaccia non cambia; `paintInner` per queste schede aggiorna solo breakpoint e riga del debugger (`cmRefresh`). Impostazione `cmEditor`, spenta: l'editor classico resta il predefinito finché non arriva alla parità.

## v.0.2.28: Catalogo API

- `apicat.rs`: legge il README di public-apis (MIT; copia in `apicat/public-apis-README.md`, licenza in `apicat/LICENSE-public-apis.txt`, commit in `apicat/SORGENTE.txt`): sezioni `### Categoria` con tabelle `API | Description | Auth | HTTPS | CORS` (le tabelle degli sponsor sono ignorate). `apicat_list` restituisce TSV (cache `apicat-cache.md` nella cartella delle impostazioni se presente, altrimenti la copia inclusa); `apicat_update` (solo `confirm=1`) scarica la sorgente con il client HTTP esistente e la tiene solo se contiene almeno 100 API; `apicat_reset` torna alla copia inclusa.
- Chiavi: `apikey_set/list/del`; su Windows `apikeys/NOME.bin` cifrato con DPAPI (`edu::net::protect`), altrove solo in memoria. Non tornano mai all'interfaccia: `http_request` passa le intestazioni a `apicat::fill_keys`, che sostituisce `{{chiave:NOME}}` subito prima di curl (dallo standard input); chiave mancante = richiesta non inviata.
- `ui/js_apicat.js`: modulo del Hub `apicat` (Esplora, Categorie, Salvate, Personalizzate, API Tester = il Client HTTP esistente, Richieste recenti = la sua cronologia, Chiavi, Impostazioni). Dati nelle impostazioni: `apiFav`, `apiCustom`, `apiChecks`, `apiSource`. Esempi di codice da modelli locali in 9 linguaggi, chiave da variabile d'ambiente. Il Client HTTP avvisa quando l'indirizzo è `http://` non locale.

## v.0.2.29: Git su Windows

- `klyvcode-git` non imposta più `GIT_CONFIG_NOSYSTEM`: stato, differenze, rami e merge usano la stessa configurazione di `gitnet` (clone, pull). Prima, con `core.autocrlf=true` nella configurazione di sistema (Git per Windows), un file clonato e non toccato poteva risultare modificato e il cambio di ramo bloccarsi.
- I test di `klyvcode-git`, `gitnet` e il test reale di clone, push e pull girano anche su Windows (prima solo su Unix).

## v.0.2.30: Git, programmi e debugger su Windows

- `klyvcode-run::find_working` su Windows preferisce `NOME.exe`, `NOME.cmd`, `NOME.bat` al file senza estensione: gli strumenti di npm hanno accanto uno script per Linux che Windows non sa avviare (errore 193).
- `find_working` sceglie prima un `.exe`, anche se viene dopo nel PATH; `find_binary` accetta solo programmi veri (Crea programma, PHP per il web, Python con script su più righe).
- `klyvcode-git` legge anche la configurazione personale di Git (`CONFIG_VARS`), come il clone; `PLAIN_OUTPUT` e `--no-ext-diff` tolgono le preferenze che cambierebbero l'output letto. I commit di KlyvCode restano non firmati.
- «Esegui» avvia i file `.bat` e `.cmd` direttamente, non con `cmd /c file`: un nome con `&` non diventa un secondo comando. I percorsi con `%` o `^` vengono rifiutati.
- I test di processi, sessioni, terminale, attività, server dei linguaggi (server finto), C#, compilazione generica e riavvio dopo l'aggiornamento girano anche su Windows (`test_shell`: `sh` o `cmd`).
- `guard::real_path`: percorso completo senza nomi abbreviati (`RUNNER~1`) né prefisso `\\?\`; lo usano i debugger, la copertura di Node.js e l'avvio di PHP e npm. Con il percorso abbreviato i breakpoint non scattavano, con `\\?\` «php -S» rispondeva 500.
- Debug su Windows: jdb si collega con `SocketAttach` (`-attach` lì significa memoria condivisa); i comandi di gdb stanno in file `-x` (alcuni gdb.exe MinGW perdono le virgolette); Rust per MSVC viene rifiutato con una spiegazione, perché gdb non legge i PDB.
- Convertitore Java: la verifica chiede un JDK 11 o più recente (`verify::javac_major`).

## v.0.2.31: grandezza della finestra

- `store::WindowPlace`: grandezza, posizione e stato ingrandito della finestra in `finestra.txt` (cartella delle impostazioni). La finestra nativa salva quando sta ferma e alla chiusura; `fit` la adatta agli schermi collegati (se finirebbe fuori, resta la grandezza ma non la posizione).
- `klyvcode-ide` (Edge, Chrome o Chromium in modalità app) riceve la grandezza dalla pagina (`win_place`, file `finestra-browser.txt`) e la passa con `--window-size` oppure `--start-maximized` all'avvio dopo: il browser da solo non la ricorda.
