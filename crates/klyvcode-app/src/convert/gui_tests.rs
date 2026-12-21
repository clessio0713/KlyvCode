//! Prove vere delle interfacce generate: lo stesso programma, gli stessi valori nei
//! controlli e gli stessi pulsanti premuti nelle tre interfacce (pagina web, Python,
//! Java). Quello che compare nella finestra deve essere identico, e uguale a quello che
//! fa il programma originale.

use super::gui;
use super::gui_api;
use std::path::Path;
use std::process::Command;

const PROG: &str = "SCONTO = 10\n\ndef area(base: float, altezza: float) -> float:\n    \"\"\"Area del rettangolo.\"\"\"\n    return base * altezza\n\ndef media(voti: list[int]) -> float:\n    if not voti:\n        raise ValueError(\"nessun voto\")\n    return sum(voti) / len(voti)\n\ndef prezzo_finale(prezzo: float, tessera: bool) -> float:\n    print(\"calcolo...\")\n    if tessera:\n        return prezzo * (100 - SCONTO) / 100\n    return prezzo\n\ndef saluta(nome: str) -> str:\n    return \"Ciao \" + nome\n\nnome = input(\"Come ti chiami? \")\neta = int(input(\"Quanti anni hai: \"))\nrisp = input(\"Vuoi la media? (s/n) \")\nif risp == \"s\":\n    print(\"Media:\", media([6, 8]))\nelif risp == \"n\":\n    print(\"ok\")\nfor i in range(2):\n    v = float(input(\"Valore: \"))\n    print(area(v, 2.0))\nprint(\"Ciao\", nome, eta, \"città\")\n";

/// Un'azione: valori dei campi del programma, poi un pulsante.
struct Caso {
    campi: &'static [(&'static str, &'static str)],
    /// None = «Esegui il programma»; Some((funzione, argomenti))
    funzione: Option<(&'static str, &'static [(&'static str, &'static str)])>,
    /// testo atteso: uscita del programma (con l'errore in fondo) o testo accanto al pulsante
    atteso: &'static str,
}

const CASI: &[Caso] = &[
    Caso {
        campi: &[("c1", "Ada"), ("c2", "30"), ("c3", "s"), ("c4", "1.5\n2\n")],
        funzione: None,
        atteso: "Come ti chiami? Ada\nQuanti anni hai: 30\nVuoi la media? (s/n) s\nMedia: 7.0\nValore: 1.5\n3.0\nValore: 2\n4.0\nCiao Ada 30 città\n",
    },
    Caso {
        campi: &[("c1", "Bob"), ("c2", "x"), ("c3", "n"), ("c4", "1")],
        funzione: None,
        atteso: "Come ti chiami? Bob\nQuanti anni hai: x\nValueError: invalid literal for int() with base 10: 'x'\n",
    },
    Caso {
        campi: &[("c1", "Cleo"), ("c2", "7"), ("c3", "n"), ("c4", "5")],
        funzione: None,
        atteso: "Come ti chiami? Cleo\nQuanti anni hai: 7\nVuoi la media? (s/n) n\nok\nValore: 5\n10.0\nValore: Manca un valore: il programma chiede ancora un valore per «Valore»: aggiungi un'altra riga nel campo\n",
    },
    Caso {
        campi: &[],
        funzione: Some(("media", &[("voti", "6\n8\n9")])),
        atteso: "Risultato: 7.666666666666667",
    },
    Caso {
        campi: &[],
        funzione: Some(("media", &[("voti", "")])),
        atteso: "ValueError: nessun voto",
    },
    Caso {
        campi: &[],
        funzione: Some(("media", &[("voti", "6\nsei")])),
        atteso: "«Voti»: serve un numero intero (es. 42)",
    },
    Caso {
        campi: &[],
        funzione: Some(("area", &[("base", "2.5"), ("altezza", "4")])),
        atteso: "Risultato: 10.0",
    },
    Caso {
        campi: &[],
        funzione: Some(("prezzo_finale", &[("prezzo", "50"), ("tessera", "1")])),
        atteso: "Risultato: 45.0",
    },
    Caso {
        campi: &[],
        funzione: Some(("saluta", &[("nome", "Bob")])),
        atteso: "Risultato: Ciao Bob",
    },
];

fn tool(p: &str) -> bool {
    klyvcode_run::find_working(p).is_some()
}

fn build(kind: &str, dir: &Path) -> String {
    let (sp, m, info) = gui::analyze(PROG, "Calcoli").unwrap();
    // il progettista: la risposta s/n come elenco a discesa, le funzioni con il loro pulsante
    let mut sp = sp;
    gui::apply_user(&mut sp, r#"{"fields":[{"id":"c3","kind":"select","options":["s","n"]}]}"#).unwrap();
    assert!(sp.funcs.iter().all(|f| f.show), "{:?}", sp.funcs);
    let (files, main) = gui_api::build_files(&sp, &m, &info, PROG, "calcoli.py", kind).unwrap();
    for (rel, c) in &files {
        let f = dir.join(rel);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, c).unwrap();
    }
    let c = gui_api::check(dir, kind, &main);
    assert!(c.ok || !c.done, "controllo di {kind} non superato: {}\n{}", c.tool, c.output);
    main
}

fn json_esc(s: &str) -> String {
    crate::server::json_str(s)
}

/// Il programma originale con Python: l'uscita (con i valori scritti dopo le domande)
/// deve essere quella attesa dal primo caso.
#[test]
fn original_program_matches_the_expected_window_text() {
    if !tool("python3") {
        return;
    }
    let d = super::verify::work_dir().unwrap();
    std::fs::write(d.join("p.py"), PROG).unwrap();
    let o = Command::new("python3")
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .arg("p.py")
        .current_dir(&d)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .and_then(|mut c| {
            use std::io::Write;
            c.stdin.take().unwrap().write_all(b"Ada\n30\ns\n1.5\n2\n")?;
            c.wait_with_output()
        })
        .unwrap();
    let got = String::from_utf8_lossy(&o.stdout).replace("\r\n", "\n");
    // nella finestra ogni valore compare anche dopo la sua domanda (come scritto alla tastiera)
    assert_eq!(got, "Come ti chiami? Quanti anni hai: Vuoi la media? (s/n) Media: 7.0\nValore: 3.0\nValore: 4.0\nCiao Ada 30 città\n");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn python_tkinter_interface_wiring() {
    if !tool("python3") {
        eprintln!("python3 non c'è: prova saltata");
        return;
    }
    let d = super::verify::work_dir().unwrap();
    let main = build("py", &d);
    let gdir = d.join("interfaccia");
    for (i, c) in CASI.iter().enumerate() {
        let campi: Vec<String> = c.campi.iter().map(|(k, v)| format!("{}:{}", json_esc(k), json_esc(v))).collect();
        let casi = match c.funzione {
            None => format!(r#"{{"programma":{{{}}}}}"#, campi.join(",")),
            Some((f, args)) => {
                let a: Vec<String> = args
                    .iter()
                    .map(|(k, v)| {
                        let val = if *k == "tessera" { if *v == "1" { "true".to_string() } else { "false".into() } } else { json_esc(v) };
                        format!("{}:{val}", json_esc(k))
                    })
                    .collect();
                format!(r#"{{"funzioni":[{{"nome":{},"argomenti":{{{}}},"campi":{{{}}}}}]}}"#, json_esc(f), a.join(","), campi.join(","))
            }
        };
        std::fs::write(gdir.join("casi.json"), casi).unwrap();
        let o = Command::new("python3")
            .args([Path::new(&main).file_name().unwrap().to_str().unwrap(), "--prova", "casi.json"])
            .current_dir(&gdir)
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let j = crate::json::parse(String::from_utf8_lossy(&o.stdout).trim()).unwrap();
        let got = match c.funzione {
            None => {
                let p = j.get("programma").unwrap();
                let mut t = p.get("uscita").unwrap().as_str().unwrap().to_string();
                if let Some(e) = p.get("errore").and_then(|e| e.as_str()) {
                    t.push_str(e);
                    t.push('\n');
                }
                t
            }
            Some(_) => {
                let f = j.get("funzioni").unwrap().idx(0).unwrap();
                f.get("errore").and_then(|e| e.as_str()).or(f.get("risultato").and_then(|e| e.as_str())).unwrap().to_string()
            }
        };
        assert_eq!(got, c.atteso, "caso {i} (Python)");
        if c.funzione.map(|f| f.0) == Some("prezzo_finale") {
            let f = j.get("funzioni").unwrap().idx(0).unwrap();
            assert_eq!(f.get("uscita").unwrap().as_str(), Some("calcolo...\n"));
        }
    }
    // il programma originale non è stato toccato e sta in originale/
    assert_eq!(std::fs::read_to_string(d.join("originale/calcoli.py")).unwrap(), PROG);
    let _ = std::fs::remove_dir_all(&d);
}

/// Mini DOM per provare index.html + logica.js + interfaccia.js con Node.js (la prova
/// nel browser vero è nella verifica con Playwright).
const DOM: &str = r#"
const vm = require("vm"), fs = require("fs");
const dir = process.argv[2], azioni = JSON.parse(fs.readFileSync(process.argv[3], "utf8"));
const html = fs.readFileSync(dir + "/index.html", "utf8");
const un = (s) => s.replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&amp;/g, "&");
const els = {};
function testo(el) { return el.kids.map((k) => k.textContent).join(""); }
function nuovo(id) {
  const el = { id, value: "", checked: false, className: "", kids: [], handlers: {}, scrollTop: 0, scrollHeight: 0,
    addEventListener(t, f) { this.handlers[t] = f; },
    appendChild(k) { this.kids.push(k); },
    querySelector(q) { return this.q ? this.q(q) : null; } };
  Object.defineProperty(el, "textContent", { get() { return el.kids.length ? testo(el) : (el._t || ""); }, set(v) { el.kids = []; el._t = String(v); } });
  return el;
}
for (const m of html.matchAll(/<(input|textarea|select|pre|div|span|button)\s+[^>]*?id="([^"]+)"([^>]*)>/g)) {
  const el = nuovo(m[2]); els[m[2]] = el;
  const v = /value="([^"]*)"/.exec(m[3]); if (v) el.value = un(v[1]);
  if (/ checked/.test(m[3])) el.checked = true;
  if (m[1] === "select") { const rest = html.slice(m.index); const o = /<option[^>]*>([^<]*)<\/option>/.exec(rest); el.value = o ? un(o[1]) : ""; }
  if (m[1] === "textarea") { const rest = html.slice(m.index + m[0].length); el.value = un(rest.slice(0, rest.indexOf("</textarea>"))); }
  if (m[1] === "span" && /lc-gruppo/.test(m[3])) {
    const rest = html.slice(m.index, html.indexOf("</span>", m.index));
    el.radios = [...rest.matchAll(/value="([^"]*)"( checked)?/g)].map((r) => ({ value: un(r[1]), checked: !!r[2] }));
    el.q = (q) => el.radios.find((r) => r.checked) || null;
  }
}
const schede = {};
for (const m of html.matchAll(/data-funzione="([^"]+)"/g)) {
  const nome = un(m[1]), ris = nuovo(), bot = nuovo();
  schede[nome] = { querySelector: (q) => (q === ".lc-risultato" ? ris : q === "[data-chiama]" ? bot : null), ris, bot };
}
const esegui = nuovo(); if (els["lc-esegui"]) els["lc-esegui"] = Object.assign(els["lc-esegui"], {});
const document = {
  getElementById: (id) => els[id] || null,
  querySelector: (q) => { const m = /data-funzione="(.+)"\]$/.exec(q); return m ? schede[m[1]] || null : null; },
  createElement: () => nuovo(),
};
const ctx = { document, CSS: { escape: (s) => s }, console: { log: () => {} } };
vm.createContext(ctx);
for (const f of ["logica.js", "interfaccia.js"]) vm.runInContext(fs.readFileSync(dir + "/" + f, "utf8"), ctx, { filename: f });
const esito = [];
for (const a of azioni) {
  for (const [k, v] of Object.entries(a.metti)) {
    const el = els[k];
    if (el.radios) el.radios.forEach((r) => (r.checked = r.value === v));
    else if (typeof v === "boolean") el.checked = v;
    else el.value = v;
  }
  if (a.premi === "programma") { els["lc-esegui"].handlers.click(); esito.push(els["lc-uscita"].textContent); }
  else { const s = schede[a.premi]; s.bot.handlers.click(); esito.push({ ris: s.ris.textContent, uscita: els["lc-uscita"].textContent }); }
}
console.log(JSON.stringify(esito));
"#;

#[test]
fn web_interface_wiring() {
    if !tool("node") {
        eprintln!("node non c'è: prova saltata");
        return;
    }
    let d = super::verify::work_dir().unwrap();
    build("web", &d);
    let mut azioni = Vec::new();
    for c in CASI {
        let mut metti: Vec<String> = c.campi.iter().map(|(k, v)| format!("{}:{}", json_esc(&format!("lc-{k}")), json_esc(v))).collect();
        let premi = match c.funzione {
            None => "programma".to_string(),
            Some((f, args)) => {
                for (k, v) in args.iter() {
                    let id = format!("lc-f-{f}-{k}");
                    if *k == "tessera" {
                        metti.push(format!("{}:{}", json_esc(&id), *v == "1"));
                    } else {
                        metti.push(format!("{}:{}", json_esc(&id), json_esc(v)));
                    }
                }
                f.to_string()
            }
        };
        azioni.push(format!(r#"{{"metti":{{{}}},"premi":{}}}"#, metti.join(","), json_esc(&premi)));
    }
    std::fs::write(d.join("azioni.json"), format!("[{}]", azioni.join(","))).unwrap();
    std::fs::write(d.join("dom.js"), DOM).unwrap();
    let o = Command::new("node")
        .args(["dom.js", "interfaccia", "azioni.json"])
        .current_dir(&d)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let j = crate::json::parse(String::from_utf8_lossy(&o.stdout).trim()).unwrap();
    for (i, c) in CASI.iter().enumerate() {
        let x = j.idx(i).unwrap();
        let got = match c.funzione {
            None => x.as_str().unwrap().to_string(),
            Some(_) => x.get("ris").unwrap().as_str().unwrap().to_string(),
        };
        assert_eq!(got, c.atteso, "caso {i} (pagina web)");
        if c.funzione.map(|f| f.0) == Some("prezzo_finale") {
            assert!(x.get("uscita").unwrap().as_str().unwrap().ends_with("calcolo...\n"));
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn java_swing_interface_wiring() {
    if !tool("javac") || !tool("xvfb-run") {
        eprintln!("javac o xvfb-run non ci sono: prova saltata");
        return;
    }
    let d = super::verify::work_dir().unwrap();
    let main = build("java", &d);
    let gdir = d.join("interfaccia");
    let mut righe = Vec::new();
    let mut premuti = Vec::new();
    for c in CASI {
        for (k, v) in c.campi {
            righe.push(format!("metti\t{k}\t{}", v.replace('\n', "\\n")));
        }
        match c.funzione {
            None => {
                righe.push("premi\tprogramma".into());
                premuti.push("programma".to_string());
            }
            Some((f, args)) => {
                for (k, v) in args.iter() {
                    righe.push(format!("metti\t{f}.{k}\t{}", v.replace('\n', "\\n")));
                }
                righe.push(format!("premi\tf:{f}"));
                premuti.push(format!("f:{f}"));
            }
        }
        // ogni pulsante una volta sola nel risultato JSON: si prova un caso alla volta
    }
    let file = Path::new(&main).file_name().unwrap().to_str().unwrap().to_string();
    // compilato una volta, poi un'esecuzione per caso (la prova stampa l'ultimo stato di ogni pulsante)
    let classes = d.join("classi");
    std::fs::create_dir_all(&classes).unwrap();
    let o = Command::new("javac")
        .args(["-encoding", "UTF-8", "-d", classes.to_str().unwrap(), &file])
        .current_dir(&gdir)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let class = file.trim_end_matches(".java");
    let mut start = 0;
    for (i, c) in CASI.iter().enumerate() {
        // righe di questo caso
        let n = c.campi.len() + c.funzione.map(|f| f.1.len()).unwrap_or(0) + 1;
        let mine = righe[start..start + n].join("\n");
        start += n;
        std::fs::write(gdir.join("casi.txt"), &mine).unwrap();
        let o = Command::new("xvfb-run")
            .args(["-a", "java", "-Dfile.encoding=UTF-8", "-cp", classes.to_str().unwrap(), class, "--prova", "casi.txt"])
            .current_dir(&gdir)
            .output()
            .unwrap();
        assert!(o.status.success(), "caso {i}: {}", String::from_utf8_lossy(&o.stderr));
        let out = String::from_utf8_lossy(&o.stdout).to_string();
        let last = out.lines().rfind(|l| l.starts_with('{')).unwrap_or_else(|| panic!("caso {i}: {out}"));
        let j = crate::json::parse(last).unwrap();
        let x = j.get(&premuti[i]).unwrap();
        let got = match c.funzione {
            None => x.get("uscita").unwrap().as_str().unwrap().to_string(),
            Some(_) => x.get("risultato").unwrap().as_str().unwrap().to_string(),
        };
        assert_eq!(got, c.atteso, "caso {i} (Java Swing)");
        if c.funzione.map(|f| f.0) == Some("prezzo_finale") {
            assert_eq!(x.get("uscita").unwrap().as_str(), Some("calcolo...\n"));
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// Scrive le tre interfacce in $KLYVCODE_GUI_OUT (per guardarle a mano).
#[test]
#[ignore]
fn dump_interfaces() {
    let Ok(out) = std::env::var("KLYVCODE_GUI_OUT") else { return };
    for k in ["web", "py", "java", "cs", "vb"] {
        let d = Path::new(&out).join(k);
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        build(k, &d);
    }
}

/// Windows Forms (C# e Visual Basic): i file si creano con tutti i controlli e i collegamenti;
/// con l'SDK .NET si compilano anche (la finestra si apre solo su Windows).
#[test]
fn dotnet_winforms_interfaces_are_generated() {
    for k in ["cs", "vb"] {
        let d = std::env::temp_dir().join(format!("lc_gui_{k}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let main = build(k, &d);
        let text = std::fs::read_to_string(d.join(&main)).unwrap();
        if let Ok(out) = std::env::var("LC_SHOW_GUI") {
            std::fs::write(format!("{out}/{}", Path::new(&main).file_name().unwrap().to_string_lossy()), &text).ok();
        }
        // i controlli e i collegamenti ci sono tutti
        for needle in ["Come ti chiami? ", "Quanti anni hai: ", "Valore: ", "Libreria.media(", "Libreria.area(", "Libreria.prezzo_finale(", "Libreria.saluta(", "Programma.Run()", "Finestra", "System.Windows.Forms"] {
            assert!(text.contains(needle), "{k}: manca «{needle}»");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// «Crea interfaccia grafica» in C# e VB scrive anche il progetto per Visual Studio (F5 parte solo da un progetto).
#[test]
fn dotnet_gui_folder_has_a_visual_studio_project() {
    let base = std::env::temp_dir().join(format!("lc_gui_vs_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let py = base.join("calcoli.py");
    std::fs::write(&py, PROG).unwrap();
    for (kind, ext) in [("vb", "vb"), ("cs", "cs")] {
        let mut p = crate::actions::Params::new();
        p.insert("kind".into(), kind.into());
        p.insert("path".into(), py.to_string_lossy().into());
        p.insert("text".into(), PROG.into());
        let r = gui_api::api_build(&p).unwrap().text;
        let j = crate::json::parse(&r).unwrap();
        let main = j.get("main").and_then(crate::json::Json::as_str).unwrap().to_string();
        let proj = std::path::PathBuf::from(format!("{main}proj"));
        let t = std::fs::read_to_string(&proj).unwrap_or_else(|e| panic!("{}: {e}", proj.display()));
        assert!(t.contains("<UseWindowsForms>true</UseWindowsForms>") && t.contains("<OutputType>WinExe</OutputType>"), "{t}");
        let file = std::path::Path::new(&main).file_name().unwrap().to_string_lossy().to_string();
        assert!(t.contains(&format!("<Compile Include=\"{file}\" />")), "{t}");
        assert!(r.contains(&format!("Gui.{ext}proj")), "{r}");
    }
    // Java: pom.xml accanto alla finestra (un file solo, Swing incluso nel JDK)
    let mut p = crate::actions::Params::new();
    p.insert("kind".into(), "java".into());
    p.insert("path".into(), py.to_string_lossy().into());
    p.insert("text".into(), PROG.into());
    let r = gui_api::api_build(&p).unwrap().text;
    let j = crate::json::parse(&r).unwrap();
    let main = std::path::PathBuf::from(j.get("main").and_then(crate::json::Json::as_str).unwrap());
    let pom = std::fs::read_to_string(main.with_file_name("pom.xml")).unwrap();
    assert!(pom.contains(&format!("<include>{}</include>", main.file_name().unwrap().to_string_lossy())), "{pom}");
    assert!(r.contains("interfaccia/pom.xml"), "{r}");
    // un programma senza funzioni (cerca il numero): in VB un array vuoto va scritto «{}», non «{ riga vuota }»
    let py = base.join("cerca.py");
    let src = "n = int(input(\"Il tuo numero: \"))\nprint(\"grande\" if n > 42 else \"piccolo\")\n";
    std::fs::write(&py, src).unwrap();
    let mut p = crate::actions::Params::new();
    p.insert("kind".into(), "vb".into());
    p.insert("path".into(), py.to_string_lossy().into());
    p.insert("text".into(), src.into());
    let j = crate::json::parse(&gui_api::api_build(&p).unwrap().text).unwrap();
    let vb = std::fs::read_to_string(j.get("main").and_then(crate::json::Json::as_str).unwrap()).unwrap();
    assert!(vb.contains("Shared ReadOnly FUNZIONI As Funzione() = {}\n"), "{vb}");
    assert!(!vb.contains("{\n\n"), "{vb}");
    let _ = std::fs::remove_dir_all(&base);
}
