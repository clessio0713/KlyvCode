/* ===================== KlyvCode Guide – Il tuo assistente per imparare a utilizzare KlyvCode =====================
   Centro di assistenza interattivo: tutorial passo passo per Beginner, Education e Developer (più l'AI facoltativa),
   ricerca con domande in italiano, progressi separati per sezione, preferiti, ripresa delle guide interrotte e
   livello delle spiegazioni. I tutorial usano l'interfaccia VERA: ogni passo indica l'elemento da usare
   (evidenziato sullo schermo) e, se serve, lo rende visibile prima (apre il pannello giusto). Un test automatico
   controlla che ogni elemento citato esista davvero. Funziona tutto senza AI e senza internet. */

const GUIDE_SECS = [["beginner", "Beginner", "Per chi comincia da zero: concetti e primi passi, con parole semplici"], ["education", "Education", "Per studenti e docenti: lezioni, esercizi, verifiche, classi e compiti"], ["developer", "Developer", "Per chi programma: editor, strumenti, conversioni, Git, test, debug, build"], ["ai", "AI (facoltativa)", "Solo se decidi di usarla: provider, chiavi, assistente e agenti"]];
const GUIDE = [];
/* G(id, sezione, titolo, scopo, dove si trova, passi, esempio, risultato atteso, errori [[errore, soluzione]], altro) */
function G(id, sec, title, scopo, dove, steps, esempio, atteso, errori, x) { GUIDE.push(Object.assign({id, sec, title, scopo, dove, steps, esempio, atteso, errori}, x || {})); }
/* passo: [testo, elemento (selettore CSS) o null, preparazione (rende visibile l'elemento) o null, dettaglio per il livello «dettagliato»] */
const prepTool = (id) => () => { if (typeof openTool === "function") openTool(id); };
const prepRight = (id) => () => showRight(true, id);

/* ---------------- BEGINNER ---------------- */
G("b-prog", "beginner", "Che cos'è la programmazione", "Capire cosa vuol dire programmare prima di cominciare.", "Concetto generale: lo provi nell'editor, al centro della finestra.", [
  ["Programmare vuol dire scrivere istruzioni precise che il computer esegue una dopo l'altra, dall'alto in basso.", null],
  ["Le istruzioni si scrivono qui, nell'editor: è il grande riquadro al centro.", "#code", null, "Un'istruzione per riga è la regola più semplice; le righe rientrate (spostate a destra) appartengono al blocco sopra."],
  ["Quando il programma è pronto, il pulsante «▶ Esegui» lo fa partire e il risultato compare in basso.", "#run"]
], "print(\"Ciao!\")   ← un programma Python di una riga: scrive Ciao! sullo schermo", "Sai che un programma è una lista di istruzioni e dove scriverla in KlyvCode.", [["Pensare che il computer «capisca» cosa intendi", "Il computer fa esattamente ciò che scrivi: ogni virgola e parentesi conta."]], {terms: [["Programma", "elenco di istruzioni per il computer"], ["Istruzione", "un ordine singolo, di solito una riga"], ["Eseguire", "far fare al computer le istruzioni"]], tags: "programmazione programmare cosa significa iniziare"});
G("b-langs", "beginner", "Che cosa sono i linguaggi di programmazione", "Sapere perché esistono tanti linguaggi e dove vederli in KlyvCode.", "Pannello in basso → scheda «Catalogo».", [
  ["Un linguaggio di programmazione è un insieme di parole e regole per scrivere istruzioni: Python, JavaScript, C, Java…", null],
  ["KlyvCode ne riconosce più di 90: li trovi nel Catalogo, nel pannello in basso.", "#tform", prepTool("cat"), "Ogni riga del Catalogo dice se il linguaggio si può eseguire sul tuo computer e, con «⤓ Scarica», porta alla pagina ufficiale per installarlo."],
  ["Per iniziare va benissimo Python: è leggibile e si usa ovunque, dalla scuola all'intelligenza artificiale.", null]
], "Python:  print(\"Ciao\")\nJavaScript:  console.log(\"Ciao\")\nC:  printf(\"Ciao\\n\");", "Sai che i linguaggi sono diversi modi di scrivere istruzioni e dove vederli tutti.", [["Voler imparare tanti linguaggi insieme", "Impara bene il primo: i concetti (variabili, cicli, funzioni) valgono per tutti."]], {terms: [["Linguaggio", "le regole con cui si scrive il codice"], ["Sintassi", "come si scrive (parole, simboli, ordine)"]], tags: "linguaggi linguaggio quale python javascript catalogo"});
G("b-file", "beginner", "Che cos'è un file di codice", "Capire che il codice si salva in file, come i documenti.", "Le schede sopra l'editor mostrano i file aperti.", [
  ["Il codice si scrive in un file di testo con un nome, per esempio «ciao.py». Ogni file aperto ha una scheda.", "#tabs"],
  ["Il contenuto del file è quello che vedi nell'editor.", "#code"],
  ["In basso a destra KlyvCode mostra il linguaggio riconosciuto dal nome del file.", "#slang"]
], "ciao.py  →  un file Python\nindex.html  →  una pagina web\nmain.c  →  un programma in C", "Sai che ogni programma vive in uno o più file e dove vederli.", [["Scrivere codice in Word o in un programma di videoscrittura", "Usa un editor di codice come KlyvCode: Word aggiunge formattazione che rompe il codice."]], {terms: [["File", "un contenitore di testo con un nome, salvato sul disco"], ["Scheda", "la linguetta con il nome del file aperto"]], tags: "file codice cos'è"});
G("b-ext", "beginner", "Che cosa sono le estensioni dei file", "Capire la parte del nome dopo il punto e perché è importante.", "Si sceglie quando crei un file con «+ Nuovo file».", [
  ["L'estensione è la parte finale del nome dopo il punto: .py per Python, .js per JavaScript, .html per le pagine web.", null],
  ["Con «+ Nuovo file» scegli il linguaggio e KlyvCode aggiunge da solo l'estensione giusta.", "#nf"],
  ["Dall'estensione KlyvCode capisce i colori del codice e come eseguirlo; il linguaggio riconosciuto è scritto qui.", "#slang", null, "Alcuni file hanno un nome fisso senza estensione, come Dockerfile o Makefile: KlyvCode li riconosce lo stesso."]
], "saluti.py (Python) · pagina.html (web) · dati.json (dati)", "Sai leggere un'estensione e lasciare che KlyvCode la metta giusta.", [["Salvare «programma.py.txt»", "Togli il .txt finale: il file deve finire con .py."], ["Cambiare estensione e aspettarsi che cambi linguaggio", "Il contenuto deve essere scritto in quel linguaggio."]], {terms: [["Estensione", "le lettere dopo l'ultimo punto del nome"]], tags: "estensioni estensione .py punto nome file"});
G("b-proj", "beginner", "Che cos'è un progetto", "Capire che un progetto è una cartella con i suoi file.", "Campo della cartella, in alto a sinistra.", [
  ["Un progetto è una cartella che contiene i file di un programma (codice, immagini, dati).", null],
  ["La cartella di lavoro si scrive qui, poi si preme «Vai».", "#cwd", null, "Puoi anche creare un progetto nuovo da un modello: palette dei comandi → «Progetto: nuovo…»."],
  ["I file del progetto compaiono nella colonna di sinistra.", "#side"]
], "C:\\Users\\Nome\\Progetti\\gioco  →  contiene main.py, immagini/, README.md", "Sai che lavori sempre dentro una cartella di progetto.", [["Salvare i file sparsi sul Desktop", "Crea una cartella per ogni progetto: tutto resta in ordine."]], {terms: [["Cartella", "contenitore di file"], ["Progetto", "la cartella con tutto il necessario per un programma"]], tags: "progetto cartella cos'è"});
G("b-use", "beginner", "Come è fatto KlyvCode", "Orientarsi nella finestra: dove sono le cose principali.", "Tutta la finestra.", [
  ["A sinistra: la cartella di lavoro e i file.", "#side"],
  ["Al centro: l'editor, dove scrivi.", "#code"],
  ["In alto: «▶ Esegui» fa partire il programma, «Salva» salva il file.", "#run"],
  ["«Comandi» apre l'elenco di tutto quello che KlyvCode sa fare, con una ricerca.", "#pal", null, "Scorciatoia: Ctrl+Maiusc+P."],
  ["«?» apre questa guida in qualunque momento.", "#helpbtn"],
  ["In basso: il pannello con Catalogo, CodeFlow e gli altri strumenti.", "#tools"]
], "", "Sai dove sono editor, file, Esegui, Salva, comandi e guida.", [["Perdersi tra i pulsanti", "Usa «Comandi» e scrivi cosa vuoi fare (es. «nuovo file»)."]], {tags: "orientarsi interfaccia come usare klyvcode finestra"});
G("b-first", "beginner", "Come creare il primo file", "Creare un file di codice nella tua cartella.", "In alto a sinistra: campo cartella e «+ Nuovo file».", [
  ["Scrivi la cartella di lavoro (es. Documenti\\Prove) e premi «Vai».", "#cwd"],
  ["Premi «+ Nuovo file».", "#nf"],
  ["Scegli il linguaggio (es. Python) e scrivi il nome, per esempio «ciao». L'estensione si aggiunge da sola.", "#nf", null, "Se un file con quel nome esiste già, KlyvCode non lo sovrascrive: te lo dice."],
  ["Il file si apre in una nuova scheda: puoi scrivere.", "#tabs"]
], "Nome: ciao  →  diventa ciao.py", "Hai un file vuoto aperto, pronto per il codice.", [["Nessuna cartella scelta", "Prima scrivi la cartella e premi «Vai»."], ["Nome con caratteri strani (/ : * ?)", "Usa solo lettere, numeri, - e _."]], {tags: "creare creo nuovo file python primo come creo un file"});
G("b-choose", "beginner", "Come scegliere un linguaggio", "Scegliere il linguaggio giusto per quello che vuoi fare.", "Catalogo (pannello in basso) e finestra «+ Nuovo file».", [
  ["Per imparare: Python. Per pagine web: HTML, CSS e JavaScript. Per videogiochi e programmi veloci: C#, C++ o Rust.", null],
  ["Nel Catalogo vedi se il linguaggio si può già eseguire sul tuo computer.", "#tform", prepTool("cat"), "Se manca il compilatore, «⤓ Scarica» apre la pagina ufficiale; KlyvCode non installa niente senza chiedere."],
  ["Quando crei il file con «+ Nuovo file» scegli quel linguaggio.", "#nf"]
], "Voglio fare calcoli e piccoli giochi → Python\nVoglio un sito → HTML + CSS + JavaScript", "Hai scelto un linguaggio e sai se è pronto da usare.", [["Scegliere un linguaggio non installato", "Guarda il Catalogo: dice cosa manca e dove scaricarlo."]], {tags: "scegliere linguaggio quale inizio"});
G("b-write", "beginner", "Come scrivere il primo programma", "Scrivere ed eseguire un programma che saluta.", "Editor al centro.", [
  ["Crea o apri un file Python (vedi «Come creare il primo file»).", "#nf"],
  ["Scrivi nell'editor: print(\"Ciao, mondo!\")", "#code", null, "print è una funzione: scrive sullo schermo quello che sta tra le parentesi. Le virgolette dicono che è un testo."],
  ["Salva con «Salva» (o Ctrl+S).", "#save"],
  ["Premi «▶ Esegui»: in basso compare Ciao, mondo!", "#run"]
], "nome = input(\"Come ti chiami? \")\nprint(\"Ciao,\", nome)", "Vedi il saluto scritto nel terminale in basso.", [["Virgolette non chiuse", "Ogni \" aperta va chiusa."], ["Print con la P maiuscola", "Python distingue maiuscole e minuscole: si scrive print."]], {tags: "scrivere primo programma ciao mondo hello world"});
G("b-save", "beginner", "Come salvare il lavoro", "Non perdere le modifiche.", "Pulsante «Salva» in alto.", [
  ["Il pallino ● sulla scheda vuol dire «modifiche non salvate».", "#tabs"],
  ["Premi «Salva» oppure Ctrl+S.", "#save", null, "Ogni salvataggio conserva anche la versione precedente: si ritrova in Pannello → Cronologia."],
  ["Se KlyvCode si chiude all'improvviso, al riavvio propone le bozze delle modifiche non salvate.", null]
], "", "Il pallino sparisce: il file è salvato sul disco.", [["Chiudere senza salvare", "KlyvCode chiede conferma prima di chiudere un file non salvato."]], {tags: "salvare salvo lavoro ctrl+s"});
G("b-open", "beginner", "Come aprire un progetto", "Riprendere un lavoro già iniziato.", "Campo cartella in alto a sinistra e «Apri file…».", [
  ["Scrivi la cartella del progetto e premi «Vai».", "#go"],
  ["Oppure usa «Apri file…» per scegliere un file preciso.", "#opn"],
  ["KlyvCode ricorda l'ultima cartella e i file aperti per la volta successiva.", null]
], "", "I file del progetto sono di nuovo davanti a te.", [["Cartella sbagliata", "Controlla il percorso nel campo in alto."]], {tags: "aprire apro progetto cartella riprendere"});
G("b-run", "beginner", "Come eseguire un programma", "Far partire il programma e vedere il risultato.", "Pulsante «▶ Esegui» in alto.", [
  ["Apri il file da eseguire.", "#tabs"],
  ["Premi «▶ Esegui» (o F5): KlyvCode salva e avvia il programma.", "#run", null, "Funziona per i linguaggi installati sul computer (il Catalogo dice quali). Le pagine HTML si aprono nell'anteprima integrata."],
  ["Il risultato compare nel terminale in basso; se il programma chiede qualcosa, scrivi la risposta e premi Invio.", "#term", () => { if ($("term").hidden && typeof showTerm === "function") showTerm(true); }]
], "", "Vedi l'output del programma nel terminale.", [["«Comando non trovato»", "Manca l'interprete o il compilatore: guarda il Catalogo."], ["Il programma non finisce mai", "Premi Maiusc+F5 per fermarlo: forse c'è un ciclo infinito."]], {tags: "eseguire eseguo avviare run f5 programma"});
G("b-errors", "beginner", "Come interpretare gli errori", "Capire cosa dice un messaggio di errore.", "Pannello laterale → «Problemi».", [
  ["Quando c'è un errore, la riga sbagliata viene sottolineata in rosso.", "#code"],
  ["Il pannello «Problemi» elenca gli errori con una spiegazione in italiano e cosa provare.", "#rbody", prepRight("prob"), "In modalità Beginner ed Education le spiegazioni sono sempre accese; in Developer si attivano nelle impostazioni."],
  ["Leggi l'ultima riga del messaggio: dice il tipo di errore (es. NameError) e spesso il numero di riga.", null]
], "NameError: name 'nme' is not defined  →  hai scritto nme invece di nome", "Sai trovare la riga e il motivo dell'errore.", [["Leggere solo la prima riga del messaggio", "In Python la parte più utile è l'ultima riga."]], {terms: [["Errore di sintassi", "il codice è scritto male (manca qualcosa)"], ["Errore in esecuzione", "il codice è scritto bene ma qualcosa va storto mentre gira"]], tags: "errori errore interpretare capire messaggio"});
G("b-fix", "beginner", "Come correggere errori semplici", "Risolvere gli errori più comuni da solo.", "Editor e pannello «Problemi».", [
  ["Premi F8 per andare all'errore successivo nel file.", "#code"],
  ["Controlla: parentesi e virgolette chiuse, due punti «:» dopo if/for/def, rientri uguali, nomi scritti uguali.", null],
  ["Correggi, salva ed esegui di nuovo.", "#run"],
  ["Il Correttore (palette «Correttore: controlla il file aperto») trova anche errori prima di eseguire.", "#pal"]
], "if x > 3\n    print(x)   ← manca «:» dopo la condizione: if x > 3:", "Il programma parte senza errori.", [["Correggere a caso", "Cambia una cosa alla volta e riprova."]], {tags: "correggere correggo errori semplici risolvere"});
G("b-examples", "beginner", "Come utilizzare gli esempi", "Partire da programmi già pronti e commentati.", "Palette dei comandi → «Aiuto: esempi commentati…».", [
  ["Apri «Comandi» e cerca «esempi».", "#pal"],
  ["Scegli un esempio: viene creato come file nuovo nella tua cartella (niente viene sovrascritto).", null, null, "Gli esempi sono in Python, JavaScript, C, C++, Java, C#, Rust e HTML, con commenti che spiegano ogni riga."],
  ["Premi «▶ Esegui» per provarlo, poi cambialo per vedere cosa succede.", "#run"]
], "", "Hai un esempio funzionante da modificare.", [["Nessuna cartella di lavoro", "Scegli prima la cartella in alto a sinistra."]], {action: ["Apri gli esempi", () => examplesDialog()], tags: "esempi esempio usare pronti"});
G("b-next", "beginner", "Passare da Beginner a Developer", "Sbloccare gradualmente gli strumenti avanzati.", "Etichetta della modalità, in alto accanto alla versione.", [
  ["La modalità attuale è scritta qui: clic per cambiarla.", "#modeb"],
  ["Education aggiunge gli strumenti completi mantenendo le spiegazioni; Developer è l'ambiente completo.", "#modeb", null, "I file, i progetti e le impostazioni restano uguali: cambia solo cosa vedi."],
  ["Prosegui con la Developer Guide quando ti senti pronto.", "#helpbtn"]
], "", "Usi la modalità più adatta a te e sai come tornare indietro.", [["Passare a Developer troppo presto", "Puoi tornare a Beginner in qualsiasi momento."]], {tags: "passare developer modalità avanzato education"});

/* ---------------- EDUCATION ---------------- */
G("e-access", "education", "Accedere a Education", "Collegarsi al server della scuola come studente o docente.", "Pannello laterale → «Classe».", [
  ["Apri il pannello laterale sulla scheda «Classe».", "#rbody", prepRight("edu")],
  ["Scrivi l'indirizzo del server scolastico (te lo dà la scuola) e le tue credenziali.", "#rbody", prepRight("edu"), "Il server è quello dedicato della scuola, non il PC del docente. Il primo docente che si registra diventa amministratore e autorizza gli altri."],
  ["Dopo l'accesso vedi la tua classe, i compiti e i messaggi.", "#rtabs", prepRight("edu")]
], "", "Sei collegato e vedi la tua area (studente o docente).", [["Server non raggiungibile", "Controlla di essere sulla rete della scuola; le consegne restano in coda e partono quando la rete torna."], ["Password dimenticata", "Usa «Recupera» o chiedi al docente amministratore."]], {role: "tutti", tags: "accedere accesso education login classe server scuola"});
G("e-nav", "education", "Muoversi in Education", "Sapere dove sono lezioni, esercizi e classe.", "Pannello laterale: schede «Laboratorio» e «Classe».", [
  ["Le schede del pannello laterale portano a Laboratorio (esercizi) e Classe (compiti, messaggi).", "#rtabs", prepRight("lab")],
  ["La guida «Primi passi», gli esempi commentati e i riferimenti rapidi sono nella palette dei comandi.", "#pal"],
  ["Il pulsante «?» apre questa guida sulla sezione Education.", "#helpbtn"]
], "", "Sai passare tra esercizi, classe e materiali.", [["Non vedo le schede", "Premi «Pannello» in alto per aprire il pannello laterale."]], {role: "tutti", tags: "navigare muoversi education dove"});
G("e-topics", "education", "Argomenti, lezioni e materiale di studio", "Trovare spiegazioni ed esempi per studiare.", "Palette dei comandi e Universal Developer Hub.", [
  ["«Aiuto: Primi passi» e «Aiuto: esempi commentati» sono lezioni pratiche pronte.", "#pal"],
  ["I «Riferimenti rapidi» (nel Hub) riassumono la sintassi di Python, JavaScript, C, Rust, Git, SQL e regex.", "#hubbtn"],
  ["La scheda di ogni linguaggio nel Catalogo spiega come si esegue e cosa serve.", "#tform", prepTool("cat")]
], "", "Hai a portata di mano lezioni, esempi e promemoria.", [["Cercare tutto su internet", "Gli esempi locali funzionano anche senza rete."]], {role: "studenti", tags: "argomenti lezioni materiale studio materiali consultare"});
G("e-paths", "education", "Percorsi didattici (raccolte di esercizi)", "Seguire un percorso di esercizi in ordine.", "Pannello laterale → «Laboratorio».", [
  ["Apri il Laboratorio.", "#rbody", prepRight("lab")],
  ["«Apri raccolta…» carica il percorso preparato dal docente (file .lclab.json); «Crea la raccolta di esempio» ne prepara uno di prova in Python.", "#rbody", prepRight("lab"), "Ogni raccolta ha esercizi con testo, codice di partenza, suggerimenti e casi di prova."],
  ["Gli esercizi sono in ordine: ○ da fare, ◐ iniziato, ✓ superato.", "#rbody", prepRight("lab")]
], "", "Hai un percorso aperto e vedi i tuoi progressi.", [["La raccolta non si apre", "Deve essere un file .lclab.json valido: chiedi al docente."]], {role: "studenti", action: ["Crea la raccolta di esempio", () => labSample()], tags: "percorsi didattici percorso raccolta esercizi laboratorio"});
G("e-exercise", "education", "Svolgere un esercizio", "Risolvere un esercizio del Laboratorio.", "Laboratorio → esercizio → «Apri / inizia».", [
  ["Scegli l'esercizio nell'elenco e leggi il testo.", "#rbody", prepRight("lab")],
  ["Premi «Apri / inizia»: si apre il file con il codice di partenza.", "#rbody", prepRight("lab")],
  ["Scrivi la soluzione nell'editor e salva.", "#code"]
], "", "Il tuo programma è pronto da verificare.", [["Cancellare il codice di partenza per errore", "Ctrl+Z annulla; la cronologia del file conserva le versioni salvate."]], {role: "studenti", tags: "svolgere esercizio fare come svolgo un esercizio"});
G("e-check", "education", "Verificare le risposte", "Controllare se la soluzione è giusta.", "Laboratorio → «Verifica».", [
  ["Premi «Verifica»: KlyvCode esegue il tuo programma con gli input del docente e confronta l'output con quello atteso.", "#rbody", prepRight("lab"), "La verifica è vera: il programma viene davvero compilato ed eseguito per ogni caso di prova."],
  ["Per ogni caso vedi se è superato e, se no, la differenza tra il tuo output e quello atteso.", "#rbody", prepRight("lab")],
  ["Correggi e verifica di nuovo: conta il punteggio migliore.", "#run"]
], "", "Vedi quali casi sono superati e il punteggio.", [["Output quasi giusto ma non accettato", "Controlla spazi, maiuscole e a capo: alcuni esercizi li confrontano in modo esatto."]], {role: "studenti", tags: "verificare verifica risposte controllare soluzione giusta"});
G("e-explain", "education", "Spiegazioni e suggerimenti", "Ricevere aiuto quando sei bloccato.", "Laboratorio → «Suggerimento»; pannello «Problemi».", [
  ["«Suggerimento» mostra un aiuto alla volta, preparato dal docente.", "#rbody", prepRight("lab")],
  ["Gli errori del programma hanno una spiegazione in italiano nel pannello Problemi.", "#rbody", prepRight("prob")],
  ["Il diagramma di flusso (scheda «Flusso») mostra il percorso del programma.", "#rtabs", prepRight("flow")]
], "", "Hai capito dove sbagliavi senza ricevere la soluzione già pronta.", [["Usare tutti i suggerimenti subito", "Prova prima da solo: i suggerimenti sono graduali."]], {role: "studenti", tags: "spiegazioni suggerimenti aiuto bloccato"});
G("e-progress", "education", "Controllare i progressi", "Vedere a che punto sei.", "Laboratorio (punteggio) e Classe (risultati).", [
  ["Nel Laboratorio vedi punteggio e esercizi superati.", "#rbody", prepRight("lab")],
  ["«Esporta risultati (CSV)» salva i risultati in un file.", "#rbody", prepRight("lab")],
  ["Nella scheda Classe trovi i risultati delle consegne corrette dal docente.", "#rbody", prepRight("edu")],
  ["I progressi di questa guida sono in Impostazioni → Guida e tutorial.", "#setbtn"]
], "", "Sai quanti esercizi hai superato e come stai andando.", [["Risultati diversi su un altro PC", "I risultati del Laboratorio restano su questo computer; quelli delle consegne sul server della scuola."]], {role: "studenti", tags: "progressi controllo controllare risultati punteggio come controllo i progressi"});
G("e-submit", "education", "Studenti: consegnare un compito", "Mandare la soluzione al docente.", "Classe → compito → Laboratorio → «Consegna al docente».", [
  ["Nella scheda Classe apri il compito assegnato.", "#rbody", prepRight("edu")],
  ["Svolgi e verifica gli esercizi nel Laboratorio.", "#rbody", prepRight("lab")],
  ["Premi «Consegna al docente»: se la rete manca, la consegna parte appena torna (senza duplicati).", "#rbody", prepRight("lab")]
], "", "La consegna risulta inviata nella scheda Classe.", [["Consegnare il file sbagliato", "Prima di consegnare controlla il file aperto nell'esercizio."]], {role: "studenti", tags: "consegnare consegna compito inviare docente studente"});
G("e-teacher", "education", "Docenti: classi, compiti e correzioni", "Organizzare il lavoro della classe.", "Palette → «Education: area docente» e «Laboratorio: nuova raccolta».", [
  ["Accedi come docente nella scheda Classe: l'area docente gestisce classi, studenti, compiti, consegne, registro e messaggi.", "#rbody", prepRight("edu"), "Le funzioni dei docenti sono visibili solo agli account docente autorizzati dall'amministratore."],
  ["Crea gli esercizi con «Laboratorio: nuova raccolta (docente)…»: testo, codice di partenza, suggerimenti e casi di prova.", "#pal"],
  ["Assegna la raccolta come compito, poi correggi le consegne dall'area docente.", "#pal"]
], "", "La classe ha un compito con verifica automatica e tu vedi le consegne.", [["Studenti che non vedono il compito", "Controlla di averlo assegnato alla classe giusta."]], {role: "docenti", action: ["Nuova raccolta (docente)", () => labEditor(null)], tags: "docenti docente classi compiti correzioni insegnante area docente"});

/* ---------------- DEVELOPER ---------------- */
G("d-mode", "developer", "Aprire Developer", "Usare l'ambiente completo per programmatori.", "Etichetta della modalità, in alto.", [
  ["Clic sulla modalità e scegli «Developer».", "#modeb"],
  ["In Developer vedi tutti gli strumenti: terminale, debugger, Git, sicurezza, snapshot, test, Hub.", "#tools"]
], "", "Sei in modalità Developer.", [["Strumenti nascosti", "In Beginner alcuni pannelli sono nascosti di proposito."]], {tags: "developer aprire modalità"});
G("d-files", "developer", "Creare e aprire file", "Lavorare su file singoli o multipli.", "In alto a sinistra e palette.", [
  ["«+ Nuovo file» crea un file scegliendo il linguaggio.", "#nf"],
  ["«Apri file…» (Ctrl+O) apre file singoli; Ctrl+P cerca un file del progetto per nome.", "#opn"],
  ["Ogni file ha la sua scheda; i file binari o non testuali vengono riconosciuti e non rovinati.", "#tabs", null, "I file molto grandi o binari si aprono in modo protetto; per vederne i byte c'è il Visualizzatore esadecimale nel Hub."]
], "", "Hai i file che ti servono aperti in schede.", [["Aprire un file binario come testo", "Usa il Visualizzatore esadecimale."]], {tags: "creare aprire file multipli developer"});
G("d-langs", "developer", "Riconoscimento dei linguaggi e Catalogo", "Sapere come KlyvCode riconosce i formati.", "Piede della finestra (linguaggio) e Catalogo.", [
  ["Il linguaggio del file aperto è scritto qui; clic per cambiarlo solo per questa scheda.", "#slang"],
  ["Il Catalogo elenca linguaggi, formati e file di progetto (Dockerfile, Makefile, CMakeLists.txt, .gitignore, .env…), con strumenti e stato.", "#tform", prepTool("cat"), "Il catalogo è espandibile: puoi aggiungere linguaggi tuoi e spostarli tra categorie."]
], "", "Sai cosa riconosce KlyvCode e cosa serve per eseguire ogni linguaggio.", [["Linguaggio sbagliato", "Clic sul nome del linguaggio in basso e scegli quello giusto."]], {tags: "riconoscimento linguaggi catalogo formati estensioni"});
G("d-editor", "developer", "Editor, modifica e salvataggio", "Usare le funzioni principali dell'editor.", "Editor al centro.", [
  ["Suggerimenti mentre scrivi (Ctrl+Spazio), selezione multipla (Ctrl+D), modalità colonna, segnalibri, ripiegamento dei blocchi.", "#code"],
  ["Ctrl+F cerca nel file; Ctrl+Maiusc+F cerca in tutti i file.", "#code"],
  ["Salva con Ctrl+S: ogni salvataggio conserva la versione precedente (Pannello → Cronologia).", "#save"]
], "", "Modifichi e salvi in modo veloce e sicuro.", [["Modifiche esterne al file", "KlyvCode si accorge se un altro programma cambia il file e chiede cosa fare."]], {tags: "editor modifica salvataggio scorciatoie"});
G("d-format", "developer", "Formattazione e validazione", "Rendere il codice ordinato e controllarlo.", "Palette → «Modifica: formatta documento» e Universal Developer Hub.", [
  ["Alt+Maiusc+F formatta il file con il formatter reale del linguaggio (se installato).", "#pal"],
  ["Nel Hub trovi formattatori e validatori per JSON, XML, YAML, SQL, CSS, HTML e JavaScript.", "#hubbtn"]
], "", "Il codice è ordinato e sai se è valido.", [["Formatter non installato", "KlyvCode lo dice e indica come installarlo; nel Hub ci sono strumenti senza installazioni."]], {tags: "formattazione formattare validare validazione"});
G("d-convert", "developer", "Convertire codice tra linguaggi", "Trasformare un programma Python in un altro linguaggio.", "CodeFlow → «Converti codice…» (anche dalla palette).", [
  ["Apri il file Python da convertire.", "#tabs"],
  ["Apri la palette e cerca «Converti codice».", "#pal", null, "Destinazioni: JavaScript, TypeScript, pagina web, PHP, Java, Go, Rust, C, C# e Visual Basic. Il controllo usa il compilatore vero; «Verifica il comportamento» esegue i due programmi e li confronta."],
  ["Scegli il linguaggio di destinazione: il risultato è un file nuovo, l'originale non viene toccato. Ciò che non si può convertire viene segnalato con la riga.", null]
], "esempio.py  →  esempio.js / Programma.java / programma.cs …", "Hai il programma convertito e sai cosa è equivalente e cosa no.", [["Pensare che la conversione sia sempre perfetta", "La conversione dichiara i limiti: controlla i messaggi e usa la verifica del comportamento."]], {tags: "convertire conversione convertitore converti linguaggio come utilizzo un convertitore"});
G("dev-hub", "developer", "Universal Developer Hub", "Trovare e usare tutti gli strumenti per sviluppatori in un solo posto.", "Pulsante «Strumenti» in alto (Ctrl+Alt+U).", [
  ["Premi «Strumenti» in alto.", "#hubbtn"],
  ["Cerca uno strumento per nome o scegli una categoria; ★ lo aggiunge ai preferiti, «Recenti» e «Cronologia» ricordano cosa hai usato.", "#hubbtn", null, "Ogni strumento è un modulo con versione, permessi e una prova automatica; in «Moduli» puoi disattivarlo."],
  ["Molti strumenti hanno «Prendi dall'editor»: lavorano sulla selezione o sul file aperto e poi scegli se inserire il risultato o creare un file nuovo.", null]
], "Apri un JSON → Strumenti → JSON: formatta e valida → Prendi dall'editor → Formatta → Inserisci nell'editor", "Sai trovare uno strumento e usarlo sul file aperto.", [["Lo strumento modifica il file?", "No: il file cambia solo se premi «Inserisci nell'editor» (e Ctrl+Z annulla)."]], {action: ["Apri il Hub", () => hubOpen()], tags: "hub strumenti tools developer universale"});
G("d-data", "developer", "Strumenti JSON, XML e YAML", "Formattare, validare e convertire dati.", "Hub → categorie «Formattare e validare» e «Dati e conversioni».", [
  ["Apri il Hub e cerca «json», «xml» o «yaml».", "#hubbtn"],
  ["Ci sono: formattazione e validazione con riga dell'errore, JSON Schema, differenze tra JSON, JSONPath, YAML ↔ JSON, CSV/JSON → SQL.", null]
], "{\"nome\": \"Ada\", \"linguaggi\": [\"Python\", \"C\"]}", "I dati sono validi, ordinati o convertiti.", [["JSON con la virgola finale", "Lo strumento indica riga e colonna dell'errore."]], {tags: "json xml yaml strumenti dati"});
G("d-web", "developer", "HTML, CSS e JavaScript", "Provare e vedere pagine web.", "«▶ Esegui» su un file HTML e Hub → Playground.", [
  ["Esegui su un file .html apre l'anteprima integrata, che si aggiorna mentre scrivi.", "#run"],
  ["Nel Hub il «Playground HTML, CSS e JavaScript» prova al volo codice in un riquadro isolato, con la console.", "#hubbtn"]
], "", "Vedi la pagina funzionare.", [["Script che non parte", "Guarda la console del Playground o il pannello Problemi dell'anteprima."]], {tags: "html css javascript web pagina playground anteprima"});
G("d-api", "developer", "API e SQL", "Provare servizi web e lavorare con le query.", "Hub → «Client HTTP (API Studio)» e strumenti SQL.", [
  ["Il Client HTTP fa richieste REST, GraphQL e HTTP con parametri, intestazioni, autenticazione e corpo; ogni indirizzo chiede il permesso.", "#hubbtn", null, "Cronologia e raccolte non salvano mai le credenziali; si possono importare le operazioni da una specifica OpenAPI."],
  ["Gli strumenti SQL formattano, controllano la sintassi di base e creano INSERT da CSV o JSON.", "#hubbtn"]
], "GET https://api.github.com/repos/rust-lang/rust", "Vedi stato, intestazioni e corpo della risposta.", [["Richiesta bloccata", "Devi dare il permesso per quell'indirizzo."]], {tags: "api sql http rest graphql client"});
G("d-git", "developer", "Git e repository (CodeFlow)", "Gestire versioni e repository.", "Pannello in basso → scheda «CodeFlow».", [
  ["Apri CodeFlow nel pannello in basso.", "#tform", prepTool("git")],
  ["Da qui: stato, commit, rami, unioni, push, pull, clone, differenze, cronologia, conflitti, stash.", "#tform", prepTool("git"), "Le operazioni distruttive chiedono sempre conferma."]
], "", "Le tue modifiche sono registrate in Git.", [["Push rifiutato", "Prima fai pull per prendere le novità del remoto."]], {tags: "git codeflow repository commit branch versioni"});
G("d-deps", "developer", "Dipendenze del progetto", "Vedere, installare e aggiornare le librerie.", "Palette → «Progetto: dipendenze…».", [
  ["Apri la palette e cerca «dipendenze».", "#pal", null, "Legge Cargo.toml, package.json, requirements.txt, pyproject.toml, go.mod e .csproj; i comandi ufficiali partono nel terminale solo dopo conferma."],
  ["I file delle dipendenze non vengono mai modificati da soli.", null]
], "", "Sai quali librerie usa il progetto e come aggiornarle.", [["Installare senza internet", "Le installazioni richiedono la rete: KlyvCode lo dice prima."]], {action: ["Apri le dipendenze", () => depsDialog()], tags: "dipendenze librerie pacchetti npm pip cargo"});
G("d-term", "developer", "Terminale", "Eseguire comandi nella cartella del progetto.", "Palette → «Terminale: nuovo» (Ctrl+Alt+T).", [
  ["Apri un terminale con Ctrl+Alt+T: chiede conferma e parte nella cartella di lavoro.", "#pal"],
  ["Scrivi i comandi direttamente nel terminale: funzionano anche colori, frecce, Tab e programmi a schermo intero come vim, top o python.", "#term", () => { if ($("term").hidden) showTerm(true); }]
], "", "Esegui comandi senza uscire da KlyvCode.", [["Copia e incolla", "Ctrl+Maiusc+C copia il testo selezionato, Ctrl+V incolla; Ctrl+C ferma il comando in corso."]], {tags: "terminale console comandi shell"});
G("d-build", "developer", "Compilazione e distribuzione", "Compilare e preparare un programma da distribuire.", "Palette → «Esegui: compila» e «crea programma da distribuire».", [
  ["Ctrl+Maiusc+B compila in modalità Debug (C, C++, Rust, Go); «compila (Release)» per la versione ottimizzata.", "#pal"],
  ["«Esegui: crea programma da distribuire (Release)…» prepara il pacchetto; niente viene pubblicato senza autorizzazione.", "#pal"]
], "", "Hai il programma compilato.", [["Compilatore mancante", "Il Catalogo indica cosa installare."]], {tags: "compilazione compilare build release distribuzione"});
G("d-run", "developer", "Esecuzione e configurazioni", "Eseguire con argomenti, cartella e variabili.", "«▶ Esegui» e palette → «Esegui: configurazione…».", [
  ["F5 esegue il file aperto; Maiusc+F5 ferma.", "#run"],
  ["Argomenti, cartella e variabili d'ambiente si salvano per ogni file nel progetto.", "#pal"]
], "", "Il programma parte con la configurazione giusta.", [["Esecuzione che non termina", "Imposta un tempo massimo in Impostazioni → Esecuzione."]], {tags: "esecuzione eseguire configurazione argomenti"});
G("d-debug", "developer", "Debugger", "Fermare il programma e guardare le variabili.", "F9 (breakpoint), F6 (avvia), pannello «Debug».", [
  ["F9 mette un breakpoint sulla riga del cursore.", "#code"],
  ["F6 avvia il debug (Python, JavaScript, Java, C, C++, Rust, Go): passo dentro, passo sopra, esci, continua, variabili, stack, espressioni osservate.", "#rbody", prepRight("dbg"), "Per Python c'è anche il debugger visuale che va avanti e indietro nel tempo. Dove un debugger non esiste, KlyvCode non lo simula."]
], "", "Il programma si ferma sul breakpoint e vedi le variabili.", [["Breakpoint ignorato", "Il file va salvato e la riga deve contenere codice eseguibile."]], {tags: "debugger debug breakpoint variabili"});
G("d-tests", "developer", "Test", "Eseguire i test del progetto.", "Pannello laterale → «Test».", [
  ["Apri il Test Explorer: cerca ed esegue i test (pytest, cargo test, go test, npm test…).", "#rbody", prepRight("test")],
  ["I test falliti vanno nel pannello Problemi con la riga.", "#rtabs", prepRight("test")]
], "", "Sai quali test passano e quali no.", [["Nessun test trovato", "Controlla i nomi (es. test_*.py per pytest)."]], {tags: "test testing unit pytest"});
G("d-docs", "developer", "Documentazione", "Generare README e documentazione.", "Palette → «Documentazione: …».", [
  ["Ctrl+Alt+D documenta la funzione sotto il cursore.", "#code"],
  ["«Documentazione: genera la documentazione del progetto…» e «crea README.md» producono file Markdown/HTML.", "#pal"]
], "", "Hai la documentazione del codice.", [["README già esistente", "Non viene sovrascritto senza conferma."]], {tags: "documentazione readme docs"});
G("d-sec", "developer", "Sicurezza", "Trovare credenziali esposte e codice rischioso.", "Pannello in basso → «Sicurezza».", [
  ["Apri la scheda Sicurezza nel pannello in basso.", "#tform", prepTool("scan")],
  ["Avvia l'analisi: credenziali esposte, codice rischioso, dipendenze e configurazioni insicure, con gravità, posizione, spiegazione e correzione suggerita.", "#tform", prepTool("scan"), "Il codice non viene mai modificato da solo: le correzioni le fai tu."]
], "", "Vedi i problemi di sicurezza del progetto.", [["Falso allarme", "Leggi la spiegazione: puoi segnarlo come risolto."]], {tags: "sicurezza security scanner segreti vulnerabilità"});
G("d-ext", "developer", "Estensioni", "Installare, attivare e usare le estensioni in modo sicuro.", "Pannello laterale → «Estensioni» (anche Impostazioni → Estensioni).", [
  ["Apri il pannello laterale sulla scheda «Estensioni».", "#rtabs", prepRight("ext")],
  ["«Installa da una cartella…» copia un'estensione (cartella con manifest.toml e main.js) in KlyvCode; resta spenta. «Crea un'estensione di esempio» ne scrive una da provare nella cartella di lavoro.", "#rbody", prepRight("ext")],
  ["«Attiva…» mostra cosa potrà fare (leggere o sostituire la selezione, aggiungere comandi alla palette, mostrare messaggi): approvi solo quello.", "#rbody", prepRight("ext"), "Le estensioni girano in un riquadro isolato del browser: niente rete, niente file, niente impostazioni. Se il loro codice cambia, tornano spente finché non le riapprovi."],
  ["I comandi delle estensioni attive compaiono nella palette (Ctrl+Maiusc+P) come «Estensione …».", "#pal"]
], "Installa l'esempio, attivalo, seleziona del testo e lancia «Estensione Maiuscole (esempio): Selezione in MAIUSCOLO» dalla palette.", "Il testo selezionato diventa maiuscolo; il file resta da salvare.", [["Il comando non compare", "L'estensione deve essere attiva e avere il permesso «commands»."], ["Estensione spenta da sola", "Il suo codice è cambiato: controlla e riattivala."]], {tags: "estensioni plugin marketplace installa attiva"});
G("d-db", "developer", "Database Explorer", "Guardare e interrogare un database.", "Hub → «Database Explorer».", [
  ["Apri il Hub e scegli «Database Explorer».", "#hubbtn"],
  ["«+ Nuova connessione»: SQLite (un file .db) oppure PostgreSQL, MySQL, MariaDB o SQL Server (server, utente, database, password).", null, null, "La password resta in memoria per la sessione oppure, su Windows, salvata cifrata. Servono i programmi ufficiali: Python o sqlite3, psql, mysql, sqlcmd."],
  ["Clic su una tabella: colonne e prime righe. «Relazioni» mostra le chiavi esterne.", null],
  ["Scrivi una query e premi «Esegui la query» (Ctrl+Invio). Le query di lettura girano in sola lettura; le modifiche chiedono conferma. «Esporta CSV/JSON» crea un file nuovo.", null]
], "SELECT nome, COUNT(*) FROM ordini GROUP BY nome;", "Vedi i risultati in tabella.", [["Manca il programma", "Installa il client ufficiale del database (per SQLite basta Python)."], ["Password errata", "«Modifica» la connessione e reinserisci la password."]], {action: ["Apri Database Explorer", () => hubOpen("db")], tags: "database sql sqlite postgresql mysql mariadb sql server query tabelle"});
G("d-perf", "developer", "Prestazioni e copertura", "Misurare tempi, memoria e righe eseguite.", "Hub → «Performance Analyzer» e «Copertura del codice».", [
  ["Apri il file del programma e, nel Hub, «Performance Analyzer».", "#hubbtn"],
  ["«⏱ Misura i tempi» esegue il programma più volte: tempo reale, CPU e memoria massima letti dal sistema. Il profiler per funzione (Python, JavaScript) mostra dove va il tempo.", null],
  ["«Copertura del codice» conta le righe eseguite (Python, JavaScript, Go) e ti porta a quelle mai eseguite.", null]
], "", "Sai quanto è veloce il programma e quali parti non vengono mai provate.", [["Tempi molto diversi tra un'esecuzione e l'altra", "Chiudi altri programmi e aumenta il numero di esecuzioni."]], {action: ["Apri Performance Analyzer", () => hubOpen("perf")], tags: "prestazioni performance profiler tempo memoria cpu copertura coverage"});
G("d-detect", "developer", "KlyvCode Auto-Detect", "Capire subito com'è fatto un progetto.", "Hub → «KlyvCode Auto-Detect».", [
  ["Apri il Hub e scegli «KlyvCode Auto-Detect».", "#hubbtn"],
  ["Vedi linguaggi, framework, librerie, gestori di pacchetti, file principali, comandi, test, build e debugger. Non installa e non modifica niente.", null]
], "", "Conosci la struttura del progetto.", [["Progetto enorme", "L'analisi si ferma a 20 000 file e lo dice."]], {action: ["Apri Auto-Detect", () => hubOpen("detect")], tags: "auto-detect rileva progetto analisi framework"});

/* ---------------- AI (facoltativa) ---------------- */
G("a-setup", "ai", "Accendere l'AI e collegare un provider", "Usare un assistente AI, se lo desideri.", "Impostazioni → Intelligenza artificiale.", [
  ["Apri le Impostazioni.", "#setbtn"],
  ["Nella categoria «Intelligenza artificiale» accendi l'interruttore (è spento all'inizio).", "#setbtn", null, "Finché è spento, KlyvCode non invia niente a nessun servizio AI."],
  ["Attiva un provider (Claude, ChatGPT/Codex, Gemini, Mistral, DeepSeek, compatibile OpenAI o Ollama locale), inserisci la chiave e scegli il modello.", null, null, "La chiave si salva cifrata (Windows) o solo per la sessione, oppure si usa la variabile d'ambiente; «Scollega» la toglie."]
], "", "L'assistente AI è pronto; puoi spegnerlo quando vuoi.", [["Chiave non valida", "«Prova la connessione» mostra l'errore del servizio."], ["Ollama non risponde", "Avvia Ollama e scarica un modello (ollama pull …)."]], {action: ["Apri le impostazioni AI", () => settingsDialog("ai")], tags: "ai intelligenza artificiale provider chiave api accendere"});
G("a-assist", "ai", "Usare l'assistente AI", "Farsi spiegare, analizzare o generare codice.", "Palette → «AI (facoltativa): assistente…».", [
  ["Seleziona il codice nell'editor (o niente, per usare tutto il file).", "#code"],
  ["Apri l'assistente dalla palette, scegli cosa fare (spiega, trova errori, test, documentazione…) e controlla l'anteprima di cosa verrà inviato.", "#pal"],
  ["Premi «Invia». Puoi confrontare due provider affiancati. La risposta si copia, si inserisce o diventa un file: non viene mai eseguita da sola.", null]
], "", "Hai la risposta dell'AI accanto al tuo codice.", [["Risposta sbagliata", "L'AI può sbagliare: verifica sempre con Esegui e i test."]], {tags: "assistente ai spiegare codice generare test"});
G("a-agents", "ai", "Agenti: Claude Code, OpenAI Codex, Gemini CLI, Copilot CLI", "Usare un agente completo sul progetto.", "Impostazioni → Intelligenza artificiale → Agenti.", [
  ["Un agente è un programma a sé che lavora nella cartella del progetto (legge, modifica, esegue comandi). Si installa dal sito ufficiale.", null],
  ["Se è installato, KlyvCode lo apre in una finestra di terminale nella cartella di lavoro, dopo la tua conferma.", "#setbtn", null, "Prima di usarlo fai un commit o uno snapshot: così puoi tornare indietro."]
], "", "L'agente lavora sul progetto in una finestra separata.", [["Agente non trovato", "Installalo e riavvia KlyvCode."]], {tags: "agenti claude code codex copilot gemini cli"});

/* ===================== stato: progressi, preferiti, ripresa, livello ===================== */
const gState = () => { const s = SET(); return {done: s.guideDone || {}, fav: s.guideFav || [], resume: s.guideResume || {}, level: s.guideLevel || "normale", tips: s.guideTips !== false, seen: s.guideSeen || {}}; };
const gDone = (id) => !!gState().done[id];
function gMark(id, on) { const d = Object.assign({}, gState().done); if (on) d[id] = Date.now(); else delete d[id]; setSetting("guideDone", d); }
function gProgress(sec) { const ts = GUIDE.filter((t) => t.sec === sec), d = ts.filter((t) => gDone(t.id)).length; return {done: d, total: ts.length, pct: ts.length ? Math.round((d / ts.length) * 100) : 0}; }
function gResetSec(sec) { const d = Object.assign({}, gState().done); GUIDE.filter((t) => t.sec === sec).forEach((t) => delete d[t.id]); setSetting("guideDone", d); const r = Object.assign({}, gState().resume); delete r[sec]; setSetting("guideResume", r); }
const gSecOf = (m) => (m === "beginner" || m === "education" ? m : "developer");

/* ===================== ricerca con domande in italiano ===================== */
const G_STOP = new Set("come cosa che chi dove quando perché per con una uno un il lo la i gli le di da del della dei delle in su al alla ai agli e o ma se si mi ti ci vi è sono faccio fare posso devo voglio vorrei mio mia miei nel nella a klyvcode".split(" "));
function gNorm(s) { return s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9+#.]+/g, " ").trim(); }
function guideSearch(q) {
  const words = gNorm(q).split(" ").filter((w) => w.length > 1 && !G_STOP.has(w));
  if (!words.length) return [];
  const stem = (w) => w.slice(0, Math.max(4, Math.min(w.length, 5)));
  return GUIDE.map((t) => {
    const title = gNorm(t.title), tags = gNorm(t.tags || ""), body = gNorm(t.scopo + " " + t.dove + " " + t.steps.map((s) => s[0]).join(" "));
    let sc = 0; words.forEach((w) => { const s = stem(w); if (title.includes(s)) sc += 3; if (tags.includes(s)) sc += 2; if (body.includes(s)) sc += 1; });
    if (gNorm(t.tags || "").includes(gNorm(q))) sc += 6;
    return [t, sc];
  }).filter(([, s]) => s > 0).sort((a, b) => b[1] - a[1]).map(([t]) => t);
}

/* ===================== centro assistenza ===================== */
function guideOpen(topic) {
  let sec = "beginner", sel = null;
  if (topic && GUIDE_SECS.some(([s]) => s === topic)) sec = topic;
  else if (topic && GUIDE.find((t) => t.id === topic)) { sel = topic; sec = GUIDE.find((t) => t.id === topic).sec; }
  else sec = gSecOf(typeof modeNow === "function" ? modeNow() : "developer");
  const nav = el("div", {className: "hubnav"}), main = el("div", {className: "hubmain"}), q = el("input", {type: "text", placeholder: "Fai una domanda: «Come creo un file Python?»", spellcheck: false, "aria-label": "Cerca nella guida"});
  let query = "";
  function drawNav() {
    nav.textContent = ""; nav.appendChild(q);
    const st = gState();
    if (st.fav.length) { nav.appendChild(el("div", {className: "hc", onclick: () => { sel = null; query = ""; sec = "fav"; draw(); }}, [el("span", {textContent: "★ Preferiti"}), el("small", {textContent: String(st.fav.length)})])); }
    GUIDE_SECS.forEach(([s, label]) => {
      const p = gProgress(s);
      nav.appendChild(el("div", {className: "hc" + (sec === s && !sel ? " on" : ""), onclick: () => { sec = s; sel = null; query = ""; q.value = ""; draw(); }}, [el("span", {textContent: label}), el("small", {textContent: p.done + "/" + p.total})]));
      if (sec === s || (sel && GUIDE.find((t) => t.id === sel).sec === s)) GUIDE.filter((t) => t.sec === s).forEach((t) => nav.appendChild(el("div", {className: "ht" + (sel === t.id ? " on" : "") + (gDone(t.id) ? " done" : ""), onclick: () => { sel = t.id; sec = t.sec; query = ""; q.value = ""; draw(); }}, [el("span", {textContent: t.title})])));
    });
  }
  function overview() {
    const s = GUIDE_SECS.find(([x]) => x === sec), st = gState();
    if (sec === "fav") { main.appendChild(el("h4", {textContent: "Tutorial preferiti"})); st.fav.forEach((id) => { const t = GUIDE.find((x) => x.id === id); if (t) main.appendChild(tutCard(t)); }); return; }
    const p = gProgress(sec);
    main.append(el("h4", {textContent: s[1] + " Guide"}), el("div", {className: "note", textContent: s[2]}), el("div", {className: "lcg-prog"}, [el("i", {style: "width:" + p.pct + "%"})]), el("div", {className: "note", textContent: p.done + " tutorial completati su " + p.total + " (" + p.pct + "%)"}));
    const r = st.resume[sec];
    if (r && GUIDE.find((t) => t.id === r.id)) main.appendChild(el("div", {className: "row", style: "margin:8px 0"}, [el("button", {className: "btn sm primary", textContent: "Riprendi: «" + GUIDE.find((t) => t.id === r.id).title + "» dal passo " + (r.step + 1), onclick: () => { closeModal && closeModal(null); guideRun(r.id, r.step); }})]));
    if (sec === "education" && typeof eduUser === "function" && eduUser()) main.appendChild(el("div", {className: "note", textContent: "Sei collegato come " + (eduTeacher() ? "docente" : "studente") + ": i tutorial segnati «" + (eduTeacher() ? "docenti" : "studenti") + "» sono quelli per te.", style: "margin:6px 0"}));
    if (sec === "beginner" && p.done >= Math.ceil(p.total * 0.7) && modeNow() === "beginner") main.appendChild(el("div", {className: "lcg-step"}, [el("b", {textContent: "Ottimo lavoro!"}), el("div", {className: "note", textContent: "Hai completato gran parte del percorso Beginner. Quando vuoi puoi passare a Education (strumenti completi con spiegazioni) o a Developer."}), el("div", {className: "row", style: "gap:4px;margin-top:6px"}, [el("button", {className: "btn sm", textContent: "Passa a Education", onclick: () => { setSetting("mode", "education"); toast("Modalità Education."); closeModal && closeModal(null); }}), el("button", {className: "btn sm", textContent: "Passa a Developer", onclick: () => { setSetting("mode", "developer"); toast("Modalità Developer."); closeModal && closeModal(null); }})])]));
    GUIDE.filter((t) => t.sec === sec).forEach((t) => main.appendChild(tutCard(t)));
  }
  function tutCard(t) {
    return el("div", {className: "hubcard", style: "margin:6px 0", onclick: () => { sel = t.id; draw(); }}, [el("b", {textContent: (gDone(t.id) ? "✓ " : "") + t.title + (t.role && t.role !== "tutti" ? "  · per i " + t.role : "")}), el("small", {textContent: t.scopo})]);
  }
  function detail(t) {
    const st = gState(), lv = st.level;
    const fav = el("span", {className: "hubstar" + (st.fav.includes(t.id) ? " on" : ""), textContent: st.fav.includes(t.id) ? "★" : "☆", title: "Preferito", onclick: () => { const f = gState().fav; setSetting("guideFav", f.includes(t.id) ? f.filter((x) => x !== t.id) : f.concat(t.id)); draw(); }});
    main.append(el("div", {className: "hubhead"}, [el("h4", {textContent: t.title}), fav, el("span", {className: "hubmeta", textContent: GUIDE_SECS.find(([s]) => s === t.sec)[1] + (t.role ? " · " + t.role : "") + (gDone(t.id) ? " · completato" : "")})]));
    const sec2 = (k, v) => { if (v) main.appendChild(el("div", {className: "lcg-step"}, [el("h5", {textContent: k})].concat(Array.isArray(v) ? v : [el("div", {textContent: v})]))); };
    sec2("Scopo", t.scopo); sec2("Dove si trova", t.dove);
    sec2("Passaggi", [el("ol", {style: "margin:4px 0 0 18px;padding:0"}, t.steps.map((s) => el("li", {style: "margin:3px 0"}, [s[0]].concat(lv === "dettagliato" && s[3] ? [el("div", {className: "note", textContent: s[3]})] : []))))]);
    if (t.esempio) sec2("Esempio pratico", [el("pre", {className: "lcg-ex nt", textContent: t.esempio})]);
    sec2("Risultato atteso", t.atteso);
    if (t.errori && t.errori.length) sec2("Errori comuni e soluzioni", [el("table", {className: "kvt"}, t.errori.map(([e, s]) => el("tr", {}, [el("td", {textContent: e}), el("td", {textContent: s})])))]);
    if (lv !== "semplice" && t.terms && t.terms.length) sec2("Parole tecniche", [el("table", {className: "kvt"}, t.terms.map(([k, v]) => el("tr", {}, [el("td", {textContent: k}), el("td", {textContent: v})])))]);
    main.appendChild(el("div", {className: "row", style: "gap:4px;flex-wrap:wrap;margin-top:8px"}, [
      el("button", {className: "btn primary", textContent: "▶ Avvia il tutorial guidato", onclick: () => { closeModal && closeModal(null); guideRun(t.id, 0); }}),
      t.action ? el("button", {className: "btn", textContent: t.action[0], onclick: () => { closeModal && closeModal(null); setTimeout(t.action[1], 0); }}) : null,
      el("button", {className: "btn", textContent: gDone(t.id) ? "Segna come da rifare" : "Ho capito", onclick: () => { gMark(t.id, !gDone(t.id)); draw(); }})].filter(Boolean)));
  }
  function results() {
    const r = guideSearch(query);
    main.appendChild(el("h4", {textContent: r.length ? "Risultati per «" + query + "»" : "Nessun tutorial trovato per «" + query + "»"}));
    if (!r.length) main.appendChild(el("div", {className: "note", textContent: "Prova con parole diverse (es. «file», «eseguire», «errore», «esercizio», «progressi», «git»)."}));
    r.slice(0, 12).forEach((t) => main.appendChild(tutCard(t)));
  }
  function draw() { drawNav(); main.textContent = ""; if (query) results(); else if (sel) detail(GUIDE.find((t) => t.id === sel)); else overview(); }
  q.oninput = () => { query = q.value.trim(); main.textContent = ""; if (query) results(); else draw(); };
  q.onkeydown = (e) => { if (e.key === "Enter" && q.value.trim()) { const r = guideSearch(q.value); if (r.length) { sel = r[0].id; sec = r[0].sec; query = ""; q.value = ""; draw(); } } };
  draw();
  dialog("KlyvCode Guide – Il tuo assistente per imparare a utilizzare KlyvCode", [el("div", {className: "hub", id: "guideroot"}, [nav, main])], [{label: "Impostazioni della guida", value: "set"}, {label: "Chiudi", value: null}], {huge: true, noEnter: true}).then((v) => { if (v === "set") settingsDialog("guida"); });
  setTimeout(() => q.focus(), 0);
}

/* ===================== tutorial guidato sull'interfaccia vera ===================== */
const GRUN = {t: null, i: 0, hl: null};
function guideFind(sel) { if (!sel) return null; if (sel === "#tools" && typeof toolsShow === "function") toolsShow(true); /* il tour lo mostra: lo ha chiesto l'utente */ const e = document.querySelector(sel); if (!e) return null; const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 ? e : null; }
function guideStop(save) {
  if (GRUN.hl) GRUN.hl.classList.remove("lcg-hl"); GRUN.hl = null;
  const tip = $("lcgtip"); if (tip) tip.remove();
  document.removeEventListener("keydown", guideKey, true);
  if (save && GRUN.t) { const r = Object.assign({}, gState().resume); r[GRUN.t.sec] = {id: GRUN.t.id, step: GRUN.i}; setSetting("guideResume", r); }
  GRUN.t = null;
}
function guideKey(e) { if (e.key === "Escape" && GRUN.t && !closeModal) { e.preventDefault(); guideStop(true); toast("Tutorial interrotto: lo riprendi dalla guida («Riprendi»)."); } }
function guideRun(id, step) {
  const t = GUIDE.find((x) => x.id === id); if (!t) return;
  if (closeModal) closeModal(null);
  GRUN.t = t; GRUN.i = Math.max(0, Math.min(step || 0, t.steps.length - 1));
  document.addEventListener("keydown", guideKey, true);
  guideShow();
}
function guideShow(showEx) {
  const t = GRUN.t; if (!t) return;
  const s = t.steps[GRUN.i], lv = gState().level;
  if (GRUN.hl) GRUN.hl.classList.remove("lcg-hl"); GRUN.hl = null;
  try { if (s[2]) s[2](); } catch (e) { /* la preparazione è solo un aiuto */ }
  let tip = $("lcgtip"); if (!tip) { tip = el("div", {id: "lcgtip", role: "dialog", "aria-label": "Tutorial"}); document.body.appendChild(tip); }
  setTimeout(() => {
    if (GRUN.t !== t) return;
    const target = guideFind(s[1]);
    if (target) { target.classList.add("lcg-hl"); GRUN.hl = target; try { target.scrollIntoView({block: "nearest", inline: "nearest"}); } catch (e) { /* niente */ } }
    tip.textContent = "";
    tip.append(el("div", {className: "note", textContent: t.title + " · passo " + (GRUN.i + 1) + " di " + t.steps.length}), el("div", {style: "margin-top:4px", textContent: s[0]}));
    if (lv === "dettagliato" && s[3]) tip.appendChild(el("div", {className: "note", style: "margin-top:4px", textContent: s[3]}));
    if (s[1] && !target) tip.appendChild(el("div", {className: "note", style: "margin-top:4px;color:var(--warn,#fbbf24)", textContent: "L'elemento indicato non è visibile adesso (forse è nascosto nella modalità attuale o il pannello è chiuso): " + t.dove}));
    if (showEx && t.esempio) tip.appendChild(el("pre", {className: "lcg-ex nt", style: "margin-top:6px", textContent: t.esempio}));
    const last = GRUN.i === t.steps.length - 1;
    if (last) tip.appendChild(el("div", {className: "note", style: "margin-top:6px", textContent: "Risultato atteso: " + t.atteso}));
    const btn = (l, fn, cls) => el("button", {className: "btn sm" + (cls ? " " + cls : ""), textContent: l, onclick: fn});
    tip.appendChild(el("div", {className: "row", style: "gap:4px;flex-wrap:wrap"}, [
      btn("Indietro", () => { if (GRUN.i > 0) { GRUN.i--; guideShow(); } }), btn(last ? "Fine" : "Avanti", () => { if (last) { gMark(t.id, true); const r = Object.assign({}, gState().resume); delete r[t.sec]; setSetting("guideResume", r); guideStop(false); toast("Tutorial completato: «" + t.title + "»."); } else { GRUN.i++; guideShow(); } }, "primary"),
      btn("Ripeti", () => { GRUN.i = 0; guideShow(); }), t.esempio ? btn("Mostra esempio", () => guideShow(true)) : null,
      btn("Ho capito", () => { gMark(t.id, true); guideStop(false); toast("Segnato come completato: «" + t.title + "»."); }), btn("Termina tutorial", () => { guideStop(true); toast("Tutorial interrotto: lo riprendi dalla guida."); })].filter(Boolean)));
    /* posizione: accanto all'elemento evidenziato, altrimenti in basso a destra */
    const W = window.innerWidth, H = window.innerHeight, tw = Math.min(340, W - 20); tip.style.width = tw + "px";
    let x = W - tw - 16, y = H - tip.offsetHeight - 40;
    if (target) { const r = target.getBoundingClientRect(); x = Math.min(Math.max(10, r.left), W - tw - 10); y = r.bottom + 12; if (y + tip.offsetHeight > H - 10) y = Math.max(10, r.top - tip.offsetHeight - 12); if (r.height > H * 0.5) { y = Math.min(H - tip.offsetHeight - 20, r.top + 20); x = Math.min(W - tw - 20, r.right - tw - 20); } }
    tip.style.left = x + "px"; tip.style.top = y + "px";
  }, s[2] ? 250 : 0);
}

/* ===================== impostazioni della guida ===================== */
function guideSettingsPage(p) {
  const st = gState();
  const lvl = el("select", {}, [["semplice", "Semplice (solo i passaggi)"], ["normale", "Normale"], ["dettagliato", "Dettagliato (con approfondimenti)"]].map(([v, l]) => el("option", {value: v, textContent: l}))); lvl.value = st.level; lvl.onchange = () => setSetting("guideLevel", lvl.value);
  const tips = el("input", {type: "checkbox", checked: st.tips, onchange: () => setSetting("guideTips", tips.checked)});
  p.appendChild(scSec("KlyvCode Guide", [
    scRow("Centro assistenza", [scBtn("Apri la guida", scNear(() => guideOpen()), "primary"), scBtn("Guida della modalità attuale", scNear(() => guideOpen(gSecOf(modeNow()))), "sm")], "Tutorial passo passo per Beginner, Education, Developer e AI; funziona senza internet e senza AI"),
    scRow("Livello delle spiegazioni", lvl, "Semplice, normale o dettagliato"),
    scRow("Suggerimenti discreti", el("label", {className: "chk"}, [tips, " mostra ogni tanto un suggerimento sul tutorial adatto"]), "Una sola volta per argomento; si possono spegnere qui")]));
  const rows = GUIDE_SECS.map(([s, label]) => { const pr = gProgress(s); return scRow(label, [el("span", {className: "note", textContent: pr.done + "/" + pr.total + " (" + pr.pct + "%)  "}), scBtn("Apri", scNear(() => guideOpen(s)), "sm"), scBtn("Ricomincia il percorso", async () => { if (await confirmBox("Ricomincia", "Azzerare i progressi della sezione " + label + "?", "Ricomincia")) { gResetSec(s); settingsDialog("guida"); } }, "sm")], "Progressi separati per sezione"); });
  p.appendChild(scSec("Progressi", rows));
  const favs = gState().fav.map((id) => GUIDE.find((t) => t.id === id)).filter(Boolean);
  p.appendChild(scSec("Preferiti", favs.length ? favs.map((t) => scRow(t.title, [scBtn("Apri", scNear(() => guideOpen(t.id)), "sm")])) : [el("div", {className: "scnote", textContent: "Nessun tutorial preferito: nella guida clic sulla stella ☆."})]));
}

/* ===================== suggerimenti discreti (una volta per argomento) ===================== */
function guideTip(key, tutId, text) {
  const st = gState(); if (!st.tips || st.seen[key] || !GUIDE.find((t) => t.id === tutId)) return;
  setSetting("guideSeen", Object.assign({}, st.seen, {[key]: 1}));
  toast(text, "Apri il tutorial", () => guideOpen(tutId), 9000);
}
(function guideHooks() {
  if (typeof openTool === "function") { const o = openTool; openTool = function (id) { o(id); const m = {git: ["d-git", "Suggerimento: c'è un tutorial su CodeFlow e Git."], cat: ["d-langs", "Suggerimento: c'è un tutorial sul Catalogo dei linguaggi."], scan: ["d-sec", "Suggerimento: c'è un tutorial sulla Sicurezza."]}[id]; if (m) guideTip("tool-" + id, m[0], m[1]); }; }
  if (typeof showRight === "function") { const o = showRight; showRight = function (on, tab) { o(on, tab); const m = {lab: ["e-exercise", "Suggerimento: c'è un tutorial su come svolgere e verificare gli esercizi."], edu: ["e-access", "Suggerimento: c'è un tutorial per accedere a Education."], test: ["d-tests", "Suggerimento: c'è un tutorial sui test."], dbg: ["d-debug", "Suggerimento: c'è un tutorial sul debugger."]}[tab]; if (on && m && !GRUN.t) guideTip("right-" + tab, m[0], m[1]); }; }
})();

/* ===================== pulsanti di aiuto e palette ===================== */
function guidePaletteCmds() {
  return [["guidecenter", "KlyvCode Guide: centro assistenza e tutorial…", "", () => guideOpen()], ["guidemode", "KlyvCode Guide: guida della modalità attuale", "", () => guideOpen(gSecOf(modeNow()))],
    ["guidebeg", "KlyvCode Guide: Beginner Guide", "", () => guideOpen("beginner")], ["guideedu", "KlyvCode Guide: Education Guide", "", () => guideOpen("education")], ["guidedev", "KlyvCode Guide: Developer Guide", "", () => guideOpen("developer")]];
}
/* «?» accanto a un titolo di pannello: apre la guida sulla sezione giusta */
const helpQ = (topic, title) => el("span", {className: "helpq", role: "button", tabindex: 0, title: title || "Guida", textContent: "?", onclick: () => guideOpen(topic), onkeydown: (e) => { if (e.key === "Enter") guideOpen(topic); }});
(function () {
  const h = $("helpbtn"); if (h) h.onclick = () => guideOpen(gSecOf(typeof modeNow === "function" ? modeNow() : "developer"));
  const u = $("hubbtn"); if (u) u.onclick = () => hubOpen();
})();
