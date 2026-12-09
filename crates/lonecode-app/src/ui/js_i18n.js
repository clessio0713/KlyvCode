/* ===================== LoneCode: lingua dell'interfaccia =====================
   Il selettore «Language» traduce il testo visibile della cornice: barra in alto,
   pannello sinistro, schede dei pannelli, barra del terminale, piede. Il codice
   dell'editor, l'output dei programmi e il testo dei file non vengono toccati.
   La scelta resta salvata (localStorage "lcLang").                            */
(function () {
  const D = {
    en: {
      "Comandi": "Commands", "Pannello": "Panel", "\u25B6 Esegui": "\u25B6 Run", "Salva": "Save", "Esci": "Exit",
      "Tutti i comandi": "All commands", "Apri un file": "Open a file", "Esegui": "Run",
      "Vai": "Go", "+ Nuovo file": "+ New file", "+ Cartella": "+ Folder", "Rinomina": "Rename",
      "Pulisci codice": "Clear code", "Apri file\u2026": "Open file\u2026",
      "Cerca": "Search", "Sostituisci con": "Replace with", "Sostituisci": "Replace", "Sostituisci tutto": "Replace all",
      "Maiuscole": "Case sensitive", "Parola intera": "Whole word", "Invia": "Send",
      "Scrivi qui e premi Invio: il testo va al programma in esecuzione": "Type here and press Enter: the text goes to the running program",
      "Nessun file aperto.": "No file open.", "Cartella di lavoro": "Working folder",
      "Workspace (altre cartelle)": "Workspace (other folders)", "File aperti": "Open files", "Nessun file": "No file",
      "File recenti": "Recent files", "Cartelle recenti": "Recent folders", "connesso": "connected",
      "Sicurezza": "Security", "Confronta": "Compare", "Catalogo": "Catalog",
      "Funzioni": "Functions", "Cronologia": "History", "Problemi": "Problems", "Attivit\u00E0": "Activity",
      "Anteprima": "Preview", "Laboratorio": "Lab", "Flusso": "Flow", "Estensioni": "Extensions",
      "Pulisci output": "Clear output", "Nascondi": "Hide", "+ Terminale": "+ Terminal",
      "\u21BB Riesegui": "\u21BB Re-run", "Fine input (Ctrl+D)": "End input (Ctrl+D)",
      "Modifica a colonna \u2014 Esc per uscire": "Column edit \u2014 press Esc to exit",
      "Vista divisa:": "Split view:", "Scegli uno strumento e premi il pulsante.": "Pick a tool and press the button.",
      "Tutti i comandi (Ctrl+Maiusc+P)": "All commands (Ctrl+Shift+P)",
      "Pannello laterale: funzioni, cronologia, test, attivit\u00E0, debug": "Side panel: functions, history, tests, activity, debug",
      "Salva ed esegue il file aperto (F5)": "Save and run the open file (F5)",
      "Modalit\u00E0 di utilizzo: clic per cambiare": "Usage mode: click to change",
      "Versione installata": "Installed version",
      "Apre questa cartella come cartella di lavoro": "Open this folder as the working folder",
      "Crea un nuovo file scegliendo il linguaggio": "Create a new file and choose the language",
      "Crea una nuova cartella": "Create a new folder", "Cambia il nome del file aperto": "Rename the open file",
      "Svuota il contenuto dell'editor (si pu\u00F2 annullare)": "Clear the editor content (undoable)",
      "Scegli un file da aprire (Ctrl+O)": "Choose a file to open (Ctrl+O)",
      "Codifica con cui verr\u00E0 salvato il file": "Encoding used to save the file",
      "Fine riga con cui verr\u00E0 salvato il file": "Line ending used to save the file",
      "Ramo Git: apri CodeFlow": "Git branch: open CodeFlow"
    },
    es: {
      "Comandi": "Comandos", "Pannello": "Panel", "\u25B6 Esegui": "\u25B6 Ejecutar", "Salva": "Guardar", "Esci": "Salir",
      "Tutti i comandi": "Todos los comandos", "Apri un file": "Abrir un archivo", "Esegui": "Ejecutar",
      "Vai": "Ir", "+ Nuovo file": "+ Nuevo archivo", "+ Cartella": "+ Nueva carpeta", "Rinomina": "Renombrar",
      "Pulisci codice": "Limpiar c\u00F3digo", "Apri file\u2026": "Abrir archivo\u2026",
      "Cerca": "Buscar", "Sostituisci con": "Reemplazar con", "Sostituisci": "Reemplazar", "Sostituisci tutto": "Reemplazar todo",
      "Maiuscole": "Distinguir may\u00FAsculas", "Parola intera": "Palabra completa", "Invia": "Enviar",
      "Scrivi qui e premi Invio: il testo va al programma in esecuzione": "Escribe aqu\u00ED y pulsa Intro: el texto va al programa en ejecuci\u00F3n",
      "Nessun file aperto.": "Ning\u00FAn archivo abierto.", "Cartella di lavoro": "Carpeta de trabajo",
      "Workspace (altre cartelle)": "Espacio de trabajo (otras carpetas)", "File aperti": "Archivos abiertos", "Nessun file": "Ning\u00FAn archivo",
      "File recenti": "Archivos recientes", "Cartelle recenti": "Carpetas recientes", "connesso": "conectado",
      "Sicurezza": "Seguridad", "Confronta": "Comparar", "Catalogo": "Cat\u00E1logo",
      "Funzioni": "Funciones", "Cronologia": "Historial", "Problemi": "Problemas", "Attivit\u00E0": "Actividad",
      "Anteprima": "Vista previa", "Laboratorio": "Laboratorio", "Flusso": "Flujo", "Estensioni": "Extensiones",
      "Pulisci output": "Limpiar salida", "Nascondi": "Ocultar", "+ Terminale": "+ Terminal",
      "\u21BB Riesegui": "\u21BB Reejecutar", "Fine input (Ctrl+D)": "Fin de la entrada (Ctrl+D)",
      "Modifica a colonna \u2014 Esc per uscire": "Edici\u00F3n por columnas \u2014 pulsa Esc para salir",
      "Vista divisa:": "Vista dividida:", "Scegli uno strumento e premi il pulsante.": "Elige una herramienta y pulsa el bot\u00F3n.",
      "Tutti i comandi (Ctrl+Maiusc+P)": "Todos los comandos (Ctrl+May\u00FAs+P)",
      "Pannello laterale: funzioni, cronologia, test, attivit\u00E0, debug": "Panel lateral: funciones, historial, pruebas, actividad, depuraci\u00F3n",
      "Salva ed esegue il file aperto (F5)": "Guarda y ejecuta el archivo abierto (F5)",
      "Modalit\u00E0 di utilizzo: clic per cambiare": "Modo de uso: clic para cambiar",
      "Versione installata": "Versi\u00F3n instalada",
      "Apre questa cartella come cartella di lavoro": "Abre esta carpeta como carpeta de trabajo",
      "Crea un nuovo file scegliendo il linguaggio": "Crea un archivo nuevo eligiendo el lenguaje",
      "Crea una nuova cartella": "Crea una carpeta nueva", "Cambia il nome del file aperto": "Cambia el nombre del archivo abierto",
      "Svuota il contenuto dell'editor (si pu\u00F2 annullare)": "Vac\u00EDa el contenido del editor (se puede deshacer)",
      "Scegli un file da aprire (Ctrl+O)": "Elige un archivo para abrir (Ctrl+O)",
      "Codifica con cui verr\u00E0 salvato il file": "Codificaci\u00F3n con la que se guardar\u00E1 el archivo",
      "Fine riga con cui verr\u00E0 salvato il file": "Fin de l\u00EDnea con el que se guardar\u00E1 el archivo",
      "Ramo Git: apri CodeFlow": "Rama Git: abre CodeFlow"
    },
    fr: {
      "Comandi": "Commandes", "Pannello": "Panneau", "\u25B6 Esegui": "\u25B6 Ex\u00E9cuter", "Salva": "Enregistrer", "Esci": "Quitter",
      "Tutti i comandi": "Toutes les commandes", "Apri un file": "Ouvrir un fichier", "Esegui": "Ex\u00E9cuter",
      "Vai": "Aller", "+ Nuovo file": "+ Nouveau fichier", "+ Cartella": "+ Nouveau dossier", "Rinomina": "Renommer",
      "Pulisci codice": "Effacer le code", "Apri file\u2026": "Ouvrir un fichier\u2026",
      "Cerca": "Rechercher", "Sostituisci con": "Remplacer par", "Sostituisci": "Remplacer", "Sostituisci tutto": "Tout remplacer",
      "Maiuscole": "Respecter la casse", "Parola intera": "Mot entier", "Invia": "Envoyer",
      "Scrivi qui e premi Invio: il testo va al programma in esecuzione": "\u00C9crivez ici et appuyez sur Entr\u00E9e\u00A0: le texte va au programme en cours",
      "Nessun file aperto.": "Aucun fichier ouvert.", "Cartella di lavoro": "Dossier de travail",
      "Workspace (altre cartelle)": "Espace de travail (autres dossiers)", "File aperti": "Fichiers ouverts", "Nessun file": "Aucun fichier",
      "File recenti": "Fichiers r\u00E9cents", "Cartelle recenti": "Dossiers r\u00E9cents", "connesso": "connect\u00E9",
      "Sicurezza": "S\u00E9curit\u00E9", "Confronta": "Comparer", "Catalogo": "Catalogue",
      "Funzioni": "Fonctions", "Cronologia": "Historique", "Problemi": "Probl\u00E8mes", "Attivit\u00E0": "Activit\u00E9",
      "Anteprima": "Aper\u00E7u", "Laboratorio": "Laboratoire", "Flusso": "Flux", "Estensioni": "Extensions",
      "Pulisci output": "Effacer la sortie", "Nascondi": "Masquer", "+ Terminale": "+ Terminal",
      "\u21BB Riesegui": "\u21BB Relancer", "Fine input (Ctrl+D)": "Fin de l'entr\u00E9e (Ctrl+D)",
      "Modifica a colonna \u2014 Esc per uscire": "\u00C9dition en colonnes \u2014 \u00C9chap pour sortir",
      "Vista divisa:": "Vue divis\u00E9e\u00A0:", "Scegli uno strumento e premi il pulsante.": "Choisissez un outil puis appuyez sur le bouton.",
      "Tutti i comandi (Ctrl+Maiusc+P)": "Toutes les commandes (Ctrl+Maj+P)",
      "Pannello laterale: funzioni, cronologia, test, attivit\u00E0, debug": "Panneau lat\u00E9ral\u00A0: fonctions, historique, tests, activit\u00E9, d\u00E9bogage",
      "Salva ed esegue il file aperto (F5)": "Enregistre et ex\u00E9cute le fichier ouvert (F5)",
      "Modalit\u00E0 di utilizzo: clic per cambiare": "Mode d'utilisation\u00A0: clic pour changer",
      "Versione installata": "Version install\u00E9e",
      "Apre questa cartella come cartella di lavoro": "Ouvre ce dossier comme dossier de travail",
      "Crea un nuovo file scegliendo il linguaggio": "Cr\u00E9e un fichier en choisissant le langage",
      "Crea una nuova cartella": "Cr\u00E9e un nouveau dossier", "Cambia il nome del file aperto": "Renomme le fichier ouvert",
      "Svuota il contenuto dell'editor (si pu\u00F2 annullare)": "Vide le contenu de l'\u00E9diteur (annulable)",
      "Scegli un file da aprire (Ctrl+O)": "Choisit un fichier \u00E0 ouvrir (Ctrl+O)",
      "Codifica con cui verr\u00E0 salvato il file": "Encodage utilis\u00E9 pour enregistrer le fichier",
      "Fine riga con cui verr\u00E0 salvato il file": "Fin de ligne utilis\u00E9e pour enregistrer le fichier",
      "Ramo Git: apri CodeFlow": "Branche Git\u00A0: ouvre CodeFlow"
    }
  };
  const ROOTS = "header,#side,#find,#welcome,#tbar,#rtabs,#ttabs,footer,#tin,#splitbar,#hint,#colbadge";
  /* posizione nel piede: «file · riga N, colonna M» */
  const PAIRS = {
    en: [["\u00B7 riga ", "\u00B7 line "], [", colonna ", ", col "]],
    es: [["\u00B7 riga ", "\u00B7 l\u00EDnea "], [", colonna ", ", col "]],
    fr: [["\u00B7 riga ", "\u00B7 ligne "], [", colonna ", ", col "]]
  };
  const EL = (id) => document.getElementById(id);
  const invert = (d) => { const r = {}; for (const k in d) if (!(d[k] in r)) r[d[k]] = k; return r; };
  let cur = "it";
  try { const s = localStorage.getItem("lcLang"); if (s && D[s]) cur = s; } catch (e) { }

  function swap(map, pairs) {
    const roots = document.querySelectorAll(ROOTS);
    for (const root of roots) {
      const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, null);
      let n;
      while ((n = w.nextNode())) {
        const raw = n.nodeValue, t = raw.trim();
        if (!t) continue;
        if (Object.prototype.hasOwnProperty.call(map, t)) n.nodeValue = raw.replace(t, map[t]);
        if (pairs) for (const [a, b] of pairs) if (n.nodeValue.includes(a)) n.nodeValue = n.nodeValue.split(a).join(b);
      }
      for (const elm of root.querySelectorAll("[title],[placeholder]")) {
        for (const a of ["title", "placeholder"]) {
          const v = elm.getAttribute(a);
          if (v && Object.prototype.hasOwnProperty.call(map, v)) elm.setAttribute(a, map[v]);
        }
      }
    }
  }
  function pick(lang) {
    if (lang === cur) return;
    if (cur !== "it") swap(invert(D[cur]), (PAIRS[cur] || []).map(([a, b]) => [b, a]));   // torna all'italiano prima di cambiare
    cur = lang;
    if (lang !== "it") swap(D[lang], PAIRS[lang]);
    document.documentElement.lang = lang;
    const s = EL("lang");
    if (s) s.value = lang;
    try { localStorage.setItem("lcLang", lang); } catch (e) { }
  }
  /* il Centro Impostazioni (categoria Lingua) usa questa API; la scelta resta in localStorage */
  window.LC_LANG = { get: () => cur, set: (l) => { if (l === "it" || D[l]) pick(l); }, available: () => ["it"].concat(Object.keys(D)) };
  const sel = EL("lang");
  if (sel) {
    sel.value = cur;
    sel.addEventListener("change", () => pick(sel.value));
  }
  if (cur !== "it") { swap(D[cur], PAIRS[cur]); document.documentElement.lang = cur; }
  /* pannelli e terminale vengono ridisegnati spesso: traduci i nodi nuovi */
  let timer = 0;
  new MutationObserver((recs) => {
    if (cur === "it") return;
    for (const r of recs) {
      const n = r.target.nodeType === 1 ? r.target : r.target.parentElement;
      if (!n || !n.closest) continue;
      if (n.closest(ROOTS)) { clearTimeout(timer); timer = setTimeout(() => swap(D[cur], PAIRS[cur]), 40); return; }
    }
  }).observe(document.body, { childList: true, characterData: true, subtree: true });
})();
