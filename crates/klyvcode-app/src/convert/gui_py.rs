//! Interfaccia grafica Python (tkinter, incluso in Python) per il programma originale.
//!
//! Un solo file, `<nome>_gui.py`, che carica il programma da `../originale/` senza
//! modificarlo: «Esegui il programma» lo esegue tutto con input() collegato ai campi
//! e print() collegato al riquadro dei risultati; i pulsanti delle funzioni chiamano le
//! funzioni vere (caricate senza eseguire la parte principale). tkinter viene caricato
//! solo per aprire la finestra: la logica si prova anche senza (`--prova`).

use super::gui::{self, Spec};
use super::ir::Ty;

/// testo Python (stesse regole di escape di JSON, valide anche in Python)
fn ps(s: &str) -> String {
    crate::server::json_str(s)
}

fn pb(b: bool) -> &'static str {
    if b {
        "True"
    } else {
        "False"
    }
}

fn plist(v: &[String]) -> String {
    format!("[{}]", v.iter().map(|x| ps(x)).collect::<Vec<_>>().join(", "))
}

const TEMPLATE: &str = r##"

class ValoreMancante(Exception):
    """Un campo dell'interfaccia non ha (più) il valore che il programma chiede."""


class Logica:
    """Collega il programma originale all'interfaccia (si usa anche senza finestra)."""

    def __init__(self, percorso=ORIGINALE):
        with open(percorso, encoding="utf-8") as f:
            self.sorgente = f.read()
        self.percorso = percorso
        self.codice = compile(self.sorgente, percorso, "exec")
        albero = ast.parse(self.sorgente, percorso)
        tieni = [n for n in albero.body if self._di_libreria(n)]
        self.codice_libreria = compile(ast.Module(body=tieni, type_ignores=[]), percorso, "exec")
        self.spazio = None

    @staticmethod
    def _di_libreria(n):
        """Definizioni, import e variabili con valori semplici: la parte che serve ai pulsanti."""
        if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef, ast.Import, ast.ImportFrom)):
            return True
        if isinstance(n, ast.Expr) and isinstance(n.value, ast.Constant) and isinstance(n.value.value, str):
            return True
        valore = None
        if isinstance(n, ast.Assign) and len(n.targets) == 1 and isinstance(n.targets[0], ast.Name):
            valore = n.value
        elif isinstance(n, ast.AnnAssign) and isinstance(n.target, ast.Name) and n.value is not None:
            valore = n.value
        if valore is None:
            return False
        calcolo = (ast.Call, ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)
        return not any(isinstance(x, calcolo) for x in ast.walk(valore))

    @staticmethod
    def _ingressi(valori, scrivi):
        """input() del programma: il valore arriva dal campo con la stessa domanda."""
        code = {}
        for c in CAMPI:
            v = valori.get(c["id"], "")
            if c["ripeti"]:
                righe = str(v).replace("\r\n", "\n").split("\n")
                while righe and righe[-1] == "":
                    righe.pop()
                code[c["id"]] = righe
            elif c["tipo"] == "checkbox":
                code[c["id"]] = [c["opzioni"][0] if v else c["opzioni"][1]]
            else:
                code[c["id"]] = [str(v)]

        def leggi(domanda=""):
            domanda = str(domanda)
            campo = next((c for c in CAMPI if c["domanda"] == domanda and domanda != ""), None)
            if campo is None:
                campo = next((c for c in CAMPI if not c["domanda"] and code[c["id"]]), None)
            if campo is None:
                campo = next((c for c in CAMPI if not c["domanda"]), None)
            if domanda:
                scrivi(domanda)
            if campo is None:
                raise ValoreMancante("il programma chiede «%s» ma nell'interfaccia non c'è un campo per questa domanda" % domanda)
            if not code[campo["id"]]:
                raise ValoreMancante("il programma chiede ancora un valore per «%s»: %s" % (
                    campo["etichetta"], "aggiungi un'altra riga nel campo" if campo["ripeti"] else "il campo è già stato usato"))
            v = code[campo["id"]].pop(0)
            scrivi(v + "\n")
            return v

        return leggi

    @staticmethod
    def _testo_errore(e):
        if isinstance(e, ValoreMancante):
            return "Manca un valore: %s" % e
        if isinstance(e, SystemExit):
            return "Il programma è terminato con il codice %s" % e.code
        return "%s: %s" % (type(e).__name__, e)

    def esegui_programma(self, valori):
        """Esegue tutto il programma. Restituisce (testo scritto, errore o None)."""
        buf = io.StringIO()
        spazio = {"__name__": "__main__", "__file__": self.percorso, "__builtins__": builtins,
                  "input": self._ingressi(valori, buf.write)}
        errore = None
        try:
            with contextlib.redirect_stdout(buf):
                exec(self.codice, spazio)
        except SystemExit as e:
            if e.code not in (None, 0):
                errore = str(e.code) if isinstance(e.code, str) else self._testo_errore(e)
        except Exception as e:  # l'errore del programma si mostra nella finestra
            errore = self._testo_errore(e)
        return buf.getvalue(), errore

    def chiama(self, nome, testi, valori=None):
        """Chiama la funzione `nome` con i testi dei controlli dei parametri.
        Restituisce (risultato o None, testo scritto, errore o None)."""
        buf = io.StringIO()
        leggi = self._ingressi(valori or {}, buf.write)
        f = next(x for x in FUNZIONI if x["nome"] == nome)
        try:
            argomenti = [converti(p, testi.get(p["nome"], "")) for p in f["parametri"]]
        except ValueError as e:
            return None, "", str(e)
        try:
            with contextlib.redirect_stdout(buf):
                if self.spazio is None:
                    self.spazio = {"__name__": "klyvcode_interfaccia", "__file__": self.percorso,
                                   "__builtins__": builtins, "input": leggi}
                    exec(self.codice_libreria, self.spazio)
                self.spazio["input"] = leggi
                r = self.spazio[nome](*argomenti)
        except SystemExit as e:
            return None, buf.getvalue(), self._testo_errore(e)
        except Exception as e:  # l'errore della funzione si mostra accanto al pulsante
            return None, buf.getvalue(), self._testo_errore(e)
        return ("Risultato: %s" % (r,) if f["restituisce"] else "Fatto."), buf.getvalue(), None


def converti(p, v):
    """Testo di un controllo → valore del tipo del parametro (errore chiaro se non va)."""
    nome = "«%s»" % p["etichetta"]

    def uno(t, x):
        s = str(x).strip()
        if t == "int":
            if not re.fullmatch(r"[+-]?\d+", s):
                raise ValueError(nome + ": serve un numero intero (es. 42)")
            return int(s)
        if t == "float":
            if not re.fullmatch(r"[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?", s):
                raise ValueError(nome + ": serve un numero (es. 3.5)")
            return float(s)
        if t == "bool":
            if re.fullmatch(r"(?i)true|1|s[iì]|vero", s):
                return True
            if re.fullmatch(r"(?i)false|0|no|falso", s):
                return False
            raise ValueError(nome + ": scrivi True o False")
        return str(x)

    if p["tipo"] == "checkbox":
        return bool(v)
    if p["tipo"] == "list":
        return [uno(p["elem"], x) for x in str(v).replace("\r\n", "\n").split("\n") if x.strip() != ""]
    return uno(p["elem"], v)


def costruisci(tk, ttk, scrolledtext, logica):
    """Crea la finestra. Restituisce (finestra, controlli, pulsanti, risultati, uscita, errore)."""
    r = tk.Tk()
    r.title(TITOLO)
    r.geometry("%dx%d" % (LARGHEZZA, ALTEZZA))
    r.configure(bg=COLORI["sfondo"])
    st = ttk.Style(r)
    try:
        st.theme_use("clam")
    except tk.TclError:
        pass
    for w in ("TFrame", "TLabel", "TCheckbutton", "TRadiobutton", "TLabelframe", "TLabelframe.Label"):
        st.configure(w, background=COLORI["sfondo"], foreground=COLORI["testo"])
    st.configure("Primario.TButton", background=COLORI["accento"], foreground="#ffffff")
    st.map("Primario.TButton", background=[("active", COLORI["accento"])])
    st.configure("Errore.TLabel", foreground="#c62828")
    st.configure("Nota.TLabel", foreground=COLORI["testo"])

    # contenuto scorrevole (molti controlli non escono dalla finestra)
    tela = tk.Canvas(r, bg=COLORI["sfondo"], highlightthickness=0)
    barra = ttk.Scrollbar(r, orient="vertical", command=tela.yview)
    corpo = ttk.Frame(tela, padding=12)
    corpo.bind("<Configure>", lambda e: tela.configure(scrollregion=tela.bbox("all")))
    fin = tela.create_window((0, 0), window=corpo, anchor="nw")
    tela.bind("<Configure>", lambda e: tela.itemconfigure(fin, width=e.width))
    tela.configure(yscrollcommand=barra.set, yscrollincrement=24)
    tela.pack(side="left", fill="both", expand=True)
    barra.pack(side="right", fill="y")

    # rotella del mouse (Windows e macOS: <MouseWheel>; Linux: pulsanti 4 e 5)
    def rotella(e):
        if tela.yview() != (0.0, 1.0):
            tela.yview_scroll(-1 if e.delta > 0 else 1, "units")

    r.bind_all("<MouseWheel>", rotella)
    r.bind_all("<Button-4>", lambda e: tela.yview_scroll(-1, "units"))
    r.bind_all("<Button-5>", lambda e: tela.yview_scroll(1, "units"))
    ttk.Label(corpo, text=TITOLO, font=("TkDefaultFont", 14, "bold")).grid(row=0, column=0, columnspan=2, sticky="w", pady=(0, 8))
    colonne = 2 if DUE_COLONNE else 1
    for c in range(colonne):
        corpo.columnconfigure(c, weight=1, uniform="col")

    controlli, pulsanti, risultati = {}, {}, {}
    posto = [0]

    def scheda(titolo):
        i = posto[0]
        posto[0] += 1
        f = ttk.LabelFrame(corpo, text=titolo, padding=10)
        f.grid(row=1 + i // colonne, column=i % colonne, sticky="nsew", padx=4, pady=4)
        f.columnconfigure(0, weight=1)
        return f

    def controllo(padre, riga, etichetta, tipo, opzioni, iniziale, nota):
        if tipo != "checkbox":
            ttk.Label(padre, text=etichetta, font=("TkDefaultFont", 10, "bold")).grid(row=riga, column=0, sticky="w")
            riga += 1
        if tipo in ("textarea", "lines", "list"):
            w = tk.Text(padre, height=4, width=30, wrap="none")
            w.insert("1.0", iniziale)
            get, put = (lambda w=w: w.get("1.0", "end-1c")), (lambda v, w=w: (w.delete("1.0", "end"), w.insert("1.0", v)))
        elif tipo == "select":
            var = tk.StringVar(value=iniziale if iniziale in opzioni else (opzioni[0] if opzioni else ""))
            w = ttk.Combobox(padre, textvariable=var, values=opzioni, state="readonly")
            get, put = var.get, var.set
        elif tipo == "radio":
            var = tk.StringVar(value=iniziale if iniziale in opzioni else (opzioni[0] if opzioni else ""))
            w = ttk.Frame(padre)
            for o in opzioni:
                ttk.Radiobutton(w, text=o, value=o, variable=var).pack(side="left", padx=(0, 10))
            get, put = var.get, var.set
        elif tipo == "checkbox":
            var = tk.BooleanVar(value=iniziale not in ("", "False"))
            w = ttk.Checkbutton(padre, text=etichetta, variable=var)
            get, put = var.get, (lambda v, var=var: var.set(bool(v)))
        else:
            var = tk.StringVar(value=iniziale)
            w = ttk.Entry(padre, textvariable=var)
            get, put = var.get, var.set
        w.grid(row=riga, column=0, sticky="ew", pady=(0, 2))
        riga += 1
        if nota:
            ttk.Label(padre, text=nota, style="Nota.TLabel", wraplength=320).grid(row=riga, column=0, sticky="w")
            riga += 1
        return riga + 1, get, put

    def scrivi_uscita(testo, errore):
        uscita.configure(state="normal")
        uscita.delete("1.0", "end")
        uscita.insert("1.0", testo)
        if errore:
            uscita.insert("end", errore + "\n", "err")
        uscita.configure(state="disabled")
        uscita.see("end")
        lab_errore.configure(text=errore or "")

    def valori_campi():
        return {c["id"]: controlli[c["id"]][0]() for c in CAMPI if c["id"] in controlli}

    if MOSTRA_PROGRAMMA:
        f = scheda("Programma")
        riga = 0
        for c in CAMPI:
            tipo = "lines" if c["ripeti"] else c["tipo"]
            nota = c["nota"]
            riga, get, put = controllo(f, riga, c["etichetta"], tipo, c["opzioni"], "", nota)
            controlli[c["id"]] = (get, put)

        def esegui():
            testo, errore = logica.esegui_programma(valori_campi())
            scrivi_uscita(testo, errore)

        b = ttk.Button(f, text=TESTO_ESEGUI, style="Primario.TButton", command=esegui)
        b.grid(row=riga, column=0, sticky="w", pady=(6, 0))
        pulsanti["programma"] = b

    for fz in FUNZIONI:
        f = scheda(fz["etichetta"])
        riga = 0
        if fz["doc"]:
            ttk.Label(f, text=fz["doc"], style="Nota.TLabel", wraplength=320).grid(row=riga, column=0, sticky="w")
            riga += 2
        for p in fz["parametri"]:
            riga, get, put = controllo(f, riga, p["etichetta"], p["tipo"], p["opzioni"], p["iniziale"], p["nota"])
            controlli["%s.%s" % (fz["nome"], p["nome"])] = (get, put)
        lab = ttk.Label(f, text="", wraplength=320, font=("TkDefaultFont", 10, "bold"))

        def premi(fz=fz, lab=lab):
            testi = {p["nome"]: controlli["%s.%s" % (fz["nome"], p["nome"])][0]() for p in fz["parametri"]}
            ris, testo, errore = logica.chiama(fz["nome"], testi, valori_campi())
            if testo:
                scrivi_uscita(testo, None)
            lab.configure(text=errore or ris or "", style="Errore.TLabel" if errore else "TLabel")

        b = ttk.Button(f, text=fz["pulsante"], style="Primario.TButton", command=premi)
        b.grid(row=riga, column=0, sticky="w", pady=(6, 0))
        lab.grid(row=riga + 1, column=0, sticky="w", pady=(6, 0))
        pulsanti["f:" + fz["nome"]] = b
        risultati[fz["nome"]] = lab

    i = posto[0]
    ff = ttk.LabelFrame(corpo, text=TESTO_USCITA, padding=10)
    ff.grid(row=2 + i // colonne, column=0, columnspan=colonne, sticky="nsew", padx=4, pady=4)
    ff.columnconfigure(0, weight=1)
    uscita = scrolledtext.ScrolledText(ff, height=10, state="disabled", font=("TkFixedFont", 10))
    uscita.tag_configure("err", foreground="#c62828")
    uscita.grid(row=0, column=0, sticky="nsew")
    lab_errore = ttk.Label(ff, text="", style="Errore.TLabel", wraplength=600)
    lab_errore.grid(row=1, column=0, sticky="w", pady=(6, 0))
    return r, controlli, pulsanti, risultati, uscita, lab_errore


def avvia(prova=None):
    try:
        import tkinter as tk
        from tkinter import ttk, scrolledtext
    except ImportError:
        print("Per aprire la finestra serve tkinter, che di solito è incluso in Python.\n"
              "Su Windows reinstalla Python con l'opzione «tcl/tk and IDLE»; su Linux installa il pacchetto python3-tk.",
              file=sys.stderr)
        return 1
    logica = Logica()
    r, controlli, pulsanti, risultati, uscita, lab_errore = costruisci(tk, ttk, scrolledtext, logica)
    if prova is None:
        r.mainloop()
        return 0
    # prova della finestra vera: riempie i controlli, preme i pulsanti, legge i risultati
    esito = {}
    for chiave, valore in prova.get("controlli", {}).items():
        controlli[chiave][1](valore)
    for p in prova.get("premi", []):
        pulsanti[p].invoke()
        r.update()
        esito[p] = {
            "uscita": uscita.get("1.0", "end-1c"),
            "errore": lab_errore.cget("text"),
            "risultato": str(risultati[p[2:]].cget("text")) if p.startswith("f:") else None,
        }
    r.destroy()
    print(json.dumps(esito, ensure_ascii=False))
    return 0


def prova_logica(casi):
    """Prova i collegamenti senza finestra (usata da KlyvCode per la verifica)."""
    logica = Logica()
    esito = {}
    if "programma" in casi:
        testo, errore = logica.esegui_programma(casi["programma"])
        esito["programma"] = {"uscita": testo, "errore": errore}
    for c in casi.get("funzioni", []):
        ris, testo, errore = logica.chiama(c["nome"], c.get("argomenti", {}), c.get("campi", {}))
        esito.setdefault("funzioni", []).append({"nome": c["nome"], "risultato": ris, "uscita": testo, "errore": errore})
    print(json.dumps(esito, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    if len(sys.argv) == 3 and hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")  # il risultato della prova in UTF-8 anche su Windows
    if len(sys.argv) == 3 and sys.argv[1] in ("--prova", "--prova-finestra"):
        with open(sys.argv[2], encoding="utf-8") as f:
            casi = json.load(f)
        sys.exit(prova_logica(casi) if sys.argv[1] == "--prova" else avvia(casi))
    sys.exit(avvia())
"##;

/// Il file dell'interfaccia tkinter.
pub fn file(sp: &Spec, src_name: &str) -> String {
    let campi: Vec<String> = sp
        .fields
        .iter()
        .map(|f| {
            let nota = if f.repeat {
                "Il programma chiede questo valore più volte: scrivine uno per riga.".to_string()
            } else {
                match f.kind.as_str() {
                    "checkbox" => format!(
                        "Spuntata: «{}», non spuntata: «{}»",
                        f.options.first().cloned().unwrap_or_default(),
                        f.options.get(1).cloned().unwrap_or_default()
                    ),
                    "date" => "Formato: AAAA-MM-GG".into(),
                    "time" => "Formato: HH:MM".into(),
                    _ => String::new(),
                }
            };
            format!(
                "    {{\"id\": {}, \"etichetta\": {}, \"tipo\": {}, \"domanda\": {}, \"ripeti\": {}, \"opzioni\": {}, \"nota\": {}}},",
                ps(&f.id),
                ps(&f.label),
                ps(&f.kind),
                f.prompt.as_deref().map(ps).unwrap_or("None".into()),
                pb(f.repeat),
                plist(&f.options),
                ps(&nota)
            )
        })
        .collect();
    let funzioni: Vec<String> = sp
        .funcs
        .iter()
        .filter(|f| f.show)
        .map(|f| {
            let pars: Vec<String> = f
                .params
                .iter()
                .map(|p| {
                    let nota = if p.kind == "list" {
                        "Lista: un elemento per riga".to_string()
                    } else {
                        String::new()
                    };
                    format!(
                        "{{\"nome\": {}, \"etichetta\": {}, \"tipo\": {}, \"elem\": {}, \"opzioni\": {}, \"iniziale\": {}, \"nota\": {}}}",
                        ps(&p.name),
                        ps(&p.label),
                        ps(&p.kind),
                        ps(gui::elem_code(&p.ty)),
                        plist(&p.options),
                        ps(&p.default),
                        ps(&nota)
                    )
                })
                .collect();
            format!(
                "    {{\"nome\": {}, \"etichetta\": {}, \"pulsante\": {}, \"doc\": {}, \"restituisce\": {},\n     \"parametri\": [{}]}},",
                ps(&f.name),
                ps(&f.label),
                ps(&f.button),
                ps(&f.doc),
                pb(!matches!(f.ret, Ty::None)),
                pars.join(",\n                    ")
            )
        })
        .collect();
    format!(
        "#!/usr/bin/env python3\n\"\"\"Interfaccia grafica di «{src}», generata da KlyvCode.\n\nIl programma originale non viene modificato: questo file lo carica da\n../originale/{src}. «{run}» lo esegue tutto, prendendo i valori di\ninput() dai campi; i pulsanti delle funzioni chiamano le funzioni vere.\n\nAvvio: python {self_name} (serve Python 3 con tkinter, di solito incluso)\nProva dei collegamenti senza finestra: python {self_name} --prova casi.json\n\"\"\"\nimport ast\nimport builtins\nimport contextlib\nimport io\nimport json\nimport os\nimport re\nimport sys\n\nCARTELLA = os.path.dirname(os.path.abspath(__file__))\nORIGINALE = os.path.join(CARTELLA, \"..\", \"originale\", {src_s})\n\n# ---- aspetto (scelto nel progettista di KlyvCode) ----\nTITOLO = {title}\nLARGHEZZA, ALTEZZA = {w}, {h}\nCOLORI = {{\"sfondo\": {bg}, \"testo\": {fg}, \"accento\": {ac}}}\nDUE_COLONNE = {due}\nMOSTRA_PROGRAMMA = {mostra}\nTESTO_ESEGUI = {run_s}\nTESTO_USCITA = {out_s}\n\n# ---- collegamenti: un campo per ogni input() (si riconosce dalla domanda) ----\nCAMPI = [\n{campi}\n]\n\n# ---- funzioni del programma collegate ai pulsanti ----\nFUNZIONI = [\n{funzioni}\n]\n{TEMPLATE}",
        src = src_name.replace("\"\"\"", "'''"),
        self_name = gui_name(src_name),
        run = sp.run_label.replace("\"\"\"", "'''"),
        src_s = ps(src_name),
        title = ps(&sp.title),
        w = sp.width,
        h = sp.height,
        bg = ps(&sp.bg),
        fg = ps(&sp.fg),
        ac = ps(&sp.accent),
        due = pb(sp.layout == "due"),
        mostra = pb(sp.run_show),
        run_s = ps(&sp.run_label),
        out_s = ps(&sp.out_label),
        campi = campi.join("\n"),
        funzioni = funzioni.join("\n"),
    )
}

/// Nome del file dell'interfaccia: calcoli.py → calcoli_gui.py
pub fn gui_name(src_name: &str) -> String {
    let stem = std::path::Path::new(src_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("programma");
    format!("{stem}_gui.py")
}
