<p align="center"><a href="https://clessio0713.github.io/KlyvCode/"><img src="docs/presentazione-0.2.27.png" alt="KlyvCode: apri qualsiasi codice, con un solo programma"></a></p>

Pagina di presentazione: https://clessio0713.github.io/KlyvCode/

KlyvCode v.0.2.30
Ambiente di sviluppo (IDE) per Windows e Linux, gratuito e open source, di Clessio Barone.

KlyvCode serve per scrivere, eseguire e correggere programmi in molti linguaggi, in un'unica finestra. È pensato sia per chi programma da tempo sia per studenti, docenti e principianti.

Scaricare e installare
- Vai su Releases (a destra in questa pagina) e scarica l'ultima versione.
- KlyvCode-Setup.exe: doppio clic e segui le domande. Lo trovi poi nel menu Start.
- KlyvCode-windows-x64.zip: la versione senza installazione. Estrai lo zip in una cartella e avvia KlyvCode-App.exe.
- Serve Windows 10 o 11 a 64 bit. Se Windows mostra «Windows ha protetto il PC», clicca Ulteriori informazioni → Esegui comunque (il programma non è ancora firmato digitalmente).
- Linux (dalla v.0.2.27): KlyvCode-x86_64.AppImage, un solo file che non si installa. Rendilo eseguibile (`chmod +x KlyvCode-x86_64.AppImage`) e avvialo: l'interfaccia si apre in Chrome o Chromium in modalità app, se ci sono, altrimenti nel browser predefinito. Serve una distribuzione a 64 bit con glibc 2.34 o successiva (Ubuntu 22.04, Debian 12, Fedora 36 o più recenti). Su Linux l'aggiornamento automatico non c'è: si scarica il nuovo AppImage. Per crearlo da soli: `./crea-appimage.sh`.
- I compilatori non sono dentro il download: li installi quando vuoi da CodeFlow → Installa compilatori, una casella per linguaggio.

Cosa sa fare
- Editor: colori della sintassi, numeri di riga, schede, cerca e sostituisci (anche su più file), più cursori, minimappa, percorso nel codice (progetto › file › classe › metodo), modelli di codice con Tab, formatta al salvataggio, vista divisa modificabile, cronologia degli appunti (solo in memoria), zoom, temi, salvataggio automatico, ripristino delle schede aperte.
- Interfaccia in 10 lingue (Centro Impostazioni → Lingua): italiano, inglese UK e US, spagnolo, francese, tedesco, portoghese, russo, cinese, giapponese; dalla v.0.2.1 si traduce tutta l'interfaccia, compresi i messaggi del programma (non il codice né l'output). Centro Impostazioni con colori indipendenti per le quattro aree.
- Navigazione: cerca simbolo in tutto il progetto, vai alla definizione e all'implementazione, gerarchia del tipo e delle chiamate (con il server dei linguaggi o con l'indice dei simboli di KlyvCode).
- Catalogo linguaggi: 95 linguaggi riconosciuti dall'estensione del file (Python, C, C++, C#, Java, JavaScript, TypeScript, Rust, Go, Kotlin, Swift, PHP, Ruby, Dart, HTML, CSS, SQL, Lua, R, Assembly, Visual Basic, PowerShell, Bash e molti altri).
- Esegui (F5): compila ed esegue il file con i compilatori veri, mostra l'output, accetta l'input da tastiera e si ferma con Stop. Gli errori compaiono nel pannello Problemi con la riga giusta.
- Esegui per il web: pagine HTML, CSS e JavaScript da browser nell'anteprima integrata (con le altre pagine, i file collegati e gli errori della pagina); pagine PHP con il server PHP locale; progetti React, Vue, Angular, Svelte, Vite, TypeScript e server Node.js con il loro script `dev`/`start`, solo su questo PC. Se mancano le dipendenze propone npm install.
- Installa compilatori: per tutti i 95 linguaggi, con winget o in versione portatile dal sito ufficiale (controllata con SHA-256). Per i linguaggi che non hanno bisogno di niente, la finestra spiega perché.
- Server dei linguaggi (LSP): se sul PC c'è il server ufficiale del linguaggio (pyright, rust-analyzer, gopls, clangd, jdtls, typescript-language-server e altri), completamento, definizione, riferimenti, rinomina e azioni rapide capiscono tipi e import. Parte solo con la tua conferma e ogni modifica si vede prima di applicarla.
- Correttore: trova gli errori mentre scrivi, li spiega con parole semplici e propone la correzione, che si applica solo dopo averla vista.
- Debugger: punti di interruzione (anche con una condizione o alla N-esima volta), passo passo, variabili, valori accanto alla riga ferma, watch e pausa sulle eccezioni (Python, JavaScript con Node.js, Java con jdb, C, C++, Rust e Go con gdb). Per Python c'è anche il debugger visuale, che va avanti e indietro tra i passi.
- Diagrammi di flusso disegnati dal codice.
- Converti codice (in CodeFlow): riscrive un programma Python in JavaScript, TypeScript, PHP, Java, Go, Rust, C, C#, Visual Basic o in una pagina web HTML analizzandone struttura e tipi, controlla il risultato con il compilatore vero e, se lo chiedi, confronta l'esecuzione dei due programmi. L'originale non viene toccato; quello che non si può convertire viene segnalato con la riga.
- Crea interfaccia grafica (in CodeFlow, dalla v.0.2.6): analizza il programma Python e crea una finestra con campi e pulsanti collegati davvero ai suoi input() e alle sue funzioni, come pagina web, Python tkinter o Java Swing, con progettista e anteprima; i file vanno in una cartella nuova e si provano con Esegui.
- CodeFlow: la gestione del codice e delle versioni, con Git come motore. Clona e crea repository, stage, commit, cronologia, rami, merge e conflitti, pull e push con conferma, annulla modifiche, metti da parte (stash), versioni di un file, attività del progetto e snapshot di sicurezza prima delle operazioni rischiose.
- Palette dei comandi (Ctrl+Maiusc+P), terminale, confronto tra file, attività e test.
- CodeFlow (Altri strumenti): calcolatrice, convertitori, strumenti per JSON, XML e SQL, crea programma (un .exe o una cartella pronta da distribuire), aggiornamenti.
- Universal Developer Hub (dalla v.0.2.16, pulsante Strumenti): 41 strumenti con ricerca, preferiti e cronologia: formattatori e validatori (JSON, XML, YAML, SQL, CSS, HTML, JS), regex, confronto testi, JSON Schema/diff/JSONPath, CSV/JSON → SQL, API Studio (HTTP, GraphQL, raccolte, OpenAPI, generazione di codice), cURL, URL, Playground HTML/CSS/JS, SVG, JWT, hash e HMAC, chiavi SSH, UUID, dati di prova, timestamp, cron, MIME, colori e contrasto, codice in immagine, visualizzatore esadecimale, Auto-Detect del progetto e, dalla v.0.2.17, Database Explorer (SQLite, PostgreSQL, MySQL, MariaDB, SQL Server), Performance Analyzer (tempo, CPU, memoria, profiler per funzione), copertura del codice (Python, JavaScript, Go) e client WebSocket.
- Catalogo API (dalla v.0.2.28, nel Hub): circa 2800 API pubbliche dall'elenco public-apis, consultabili anche senza rete, con categorie, filtri, controllo dei collegamenti, esempi di codice in 9 linguaggi (chiave da variabile d'ambiente), prova nell'API Studio, API personalizzate con esportazione e importazione, chiavi cifrate (Windows) inserite solo quando la richiesta parte.
- Intelligenza artificiale facoltativa (spenta finché non la accendi): Claude, ChatGPT/Codex, Gemini, Mistral, DeepSeek, servizi compatibili OpenAI e Ollama in locale; agenti Claude Code, Codex, Gemini CLI e Copilot CLI aperti nel terminale. Anteprima di ogni invio, chiavi cifrate, codice ricevuto mai eseguito da solo.
- Estensioni JavaScript (dalla v.0.2.17): installazione da cartella, attivazione con approvazione delle funzioni, esecuzione in un riquadro isolato senza rete né file.
- KlyvCode Guide (pulsante ?): 52 tutorial per Beginner, Education, Developer e IA con evidenziazione dell'interfaccia vera, ricerca per domande, progressi e ripresa.
- Tre modalità: Developer, Education (laboratorio con esercizi e verifica automatica; classi, compiti, consegne, correzioni e registro con il server della scuola) e Beginner (interfaccia semplice, guide, esempi).
- Manuale in italiano dentro il programma (F1).
- Apri con KlyvCode da Esplora file; una sola finestra anche aprendo più file.
- Aggiornamenti da questa pagina, solo quando lo chiedi, controllati con SHA-256 e con ritorno alla versione precedente se qualcosa va storto.

Sicurezza e privacy
- Nessuna telemetria: KlyvCode non manda niente su internet se non lo chiedi tu.
- Non esegue mai da solo i file che apri.
- La disinstallazione toglie il programma ma non i tuoi progetti né le tue impostazioni.

Dire la tua
Hai trovato un errore o hai un'idea? Apri una Issue in questa pagina: cosa hai fatto, cosa ti aspettavi, cosa è successo.

Per chi vuole compilarlo
Serve Rust (rustup.rs). Su Windows: doppio clic su build-windows.bat. Il manuale completo è in docs/MANUALE.md.
