//! Interfaccia grafica web (HTML, CSS, JavaScript) per un programma Python convertito.
//!
//! File: `index.html` (i controlli, scritti in chiaro), `stile.css` (colori e
//! disposizione), `logica.js` (il programma convertito da `gen_js`, chiuso in due
//! funzioni: `programma` lo esegue tutto, `libreria` dà le sue funzioni ai pulsanti),
//! `interfaccia.js` (i collegamenti: campi → input(), parametri → funzioni, risultati
//! ed errori nella pagina). La pagina si apre con l'anteprima di Esegui o con doppio clic.

use super::gui::{self, Spec};
use super::infer::Info;
use super::ir::*;
use super::{gen_js, Options};
use crate::server::json_str;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// id HTML sicuro da un nome del programma
fn hid(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn indent(s: &str, n: usize) -> String {
    let p = " ".repeat(n);
    s.lines()
        .map(|l| if l.is_empty() { String::new() } else { format!("{p}{l}") })
        .collect::<Vec<_>>()
        .join("\n")
}

/// codice JavaScript del modulo, senza le parti di Node.js che nella pagina non ci sono
fn js_of(info: &Info, m: &Module) -> Result<String, String> {
    let opt = Options {
        adapt_names: false,
        keep_comments: true,
        ..Options::default()
    };
    let (js, diags, _, _) = gen_js::Gen::new(info, &opt).module(m);
    if let Some(d) = diags.iter().find(|d| d.error) {
        return Err(format!(
            "il programma non si converte in JavaScript (riga {}): {}",
            d.line, d.msg
        ));
    }
    let node_input = gen_js::helper_code("__input").0;
    let js = js.replace(
        node_input,
        "// input() di Python: il valore arriva dal campo dell'interfaccia\nfunction __input(prompt = \"\") {\n  return __io.input(String(prompt));\n}",
    );
    Ok(js.strip_prefix("\"use strict\";\n").unwrap_or(&js).to_string())
}

const SHIM: &str = "const console = { log: (...a) => __io.write(a.join(\" \") + \"\\n\"), error: (...a) => __io.write(a.join(\" \") + \"\\n\", \"err\") };\nconst process = { stdout: { write: (s) => { __io.write(String(s)); return true; } }, exit: (c) => { throw new Uscita(c === undefined || c === null ? 0 : c); } };\nconst module = {};\n";

/// logica.js: il programma convertito, da eseguire tutto o da usare funzione per funzione
pub fn logica(sp: &Spec, m: &Module, info: &Info, src_name: &str) -> Result<String, String> {
    let full = js_of(info, m)?;
    let lib_m = gui::library(m);
    let lib = js_of(info, &lib_m)?;
    let opt = Options::default();
    let mut g = gen_js::Gen::new(info, &opt);
    let exports: Vec<String> = sp
        .funcs
        .iter()
        .filter(|f| f.show)
        .map(|f| {
            let id = g.id(&f.name);
            format!("{}: typeof {id} === \"function\" ? {id} : undefined", json_str(&f.name))
        })
        .collect();
    let str_helpers: Vec<&str> = ["__fstr", "__repr", "__str"]
        .iter()
        .map(|h| gen_js::helper_code(h).0)
        .collect();
    Ok(format!(
        "\"use strict\";\n// Logica di «{src}», convertita in JavaScript da KlyvCode: la usa interfaccia.js.\n// programma(io) esegue tutto il programma; libreria(io) prepara le sue funzioni per i pulsanti.\nvar KlyvCodeLogica = (function () {{\n  // sys.exit / exit(): ferma il programma senza chiudere la pagina\n  class Uscita extends Error {{ constructor(c) {{ super(\"exit\"); this.code = c; }} }}\n\n  function programma(__io) {{\n{shim}  const require = {{ main: module }};\n{full}\n  }}\n\n  function libreria(__io) {{\n{shim}  const require = {{ main: null }};\n{lib}\n    return {{ {exp} }};\n  }}\n\n  // valore → testo come str() di Python\n{helpers}\n\n  return {{ programma, libreria, testo: __str, Uscita }};\n}})();\n",
        src = src_name.replace("*/", "* /"),
        shim = indent(SHIM, 4),
        full = indent(&full, 4),
        lib = indent(&lib, 4),
        exp = exports.join(", "),
        helpers = indent(&str_helpers.join("\n"), 2),
    ))
}

fn control(id: &str, name: &str, kind: &str, options: &[String], value: &str, hint: &str) -> String {
    let v = esc(value);
    match kind {
        "textarea" | "lines" | "list" => format!(
            "<textarea id=\"{id}\" rows=\"4\" spellcheck=\"false\"{}>{v}</textarea>",
            if hint.is_empty() { String::new() } else { format!(" placeholder=\"{}\"", esc(hint)) }
        ),
        "int" => format!("<input id=\"{id}\" type=\"number\" step=\"1\" inputmode=\"numeric\" value=\"{v}\">"),
        "float" => format!("<input id=\"{id}\" type=\"number\" step=\"any\" inputmode=\"decimal\" value=\"{v}\">"),
        "date" => format!("<input id=\"{id}\" type=\"date\" value=\"{v}\">"),
        "time" => format!("<input id=\"{id}\" type=\"time\" value=\"{v}\">"),
        "checkbox" => format!(
            "<input id=\"{id}\" type=\"checkbox\"{}>",
            if value.is_empty() || value == "False" { "" } else { " checked" }
        ),
        "select" => {
            let o: Vec<String> = options
                .iter()
                .map(|x| {
                    format!(
                        "<option{}>{}</option>",
                        if x == value { " selected" } else { "" },
                        esc(x)
                    )
                })
                .collect();
            format!("<select id=\"{id}\">{}</select>", o.join(""))
        }
        "radio" => {
            let o: Vec<String> = options
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let checked = if (value.is_empty() && i == 0) || x == value { " checked" } else { "" };
                    format!(
                        "<label class=\"lc-opz\"><input type=\"radio\" name=\"{name}\" value=\"{}\"{checked}> {}</label>",
                        esc(x),
                        esc(x)
                    )
                })
                .collect();
            format!("<span id=\"{id}\" class=\"lc-gruppo\" role=\"radiogroup\">{}</span>", o.join(""))
        }
        _ => format!("<input id=\"{id}\" type=\"text\" value=\"{v}\">"),
    }
}

fn row(id: &str, label: &str, ctl: &str, note: &str, kind: &str) -> String {
    let lab = if kind == "radio" {
        format!("<span class=\"lc-etichetta\" id=\"{id}-et\">{}</span>", esc(label))
    } else {
        format!("<label class=\"lc-etichetta\" for=\"{id}\">{}</label>", esc(label))
    };
    let ctl = if kind == "radio" {
        ctl.replacen("role=\"radiogroup\"", &format!("role=\"radiogroup\" aria-labelledby=\"{id}-et\""), 1)
    } else {
        ctl.to_string()
    };
    format!(
        "      <div class=\"lc-riga{}\">\n        {lab}\n        {ctl}{}\n      </div>\n",
        if kind == "checkbox" { " lc-casella" } else { "" },
        if note.is_empty() { String::new() } else { format!("\n        <small>{}</small>", esc(note)) }
    )
}

/// index.html (con `inline` CSS e script dentro la pagina: per l'anteprima)
pub fn page(sp: &Spec, css: &str, scripts: Option<(&str, &str)>) -> String {
    let mut body = String::new();
    if sp.run_show {
        body.push_str("    <section class=\"lc-scheda\" id=\"lc-programma\">\n      <h2>Programma</h2>\n");
        for f in &sp.fields {
            let id = format!("lc-{}", f.id);
            let kind = if f.repeat { "lines" } else { f.kind.as_str() };
            let note = if f.repeat {
                "Il programma chiede questo valore più volte: scrivine uno per riga.".to_string()
            } else {
                match f.kind.as_str() {
                    "checkbox" => format!("Spuntata: «{}», non spuntata: «{}»", f.options.first().cloned().unwrap_or_default(), f.options.get(1).cloned().unwrap_or_default()),
                    "date" => "Il valore arriva al programma nel formato AAAA-MM-GG.".into(),
                    "time" => "Il valore arriva al programma nel formato HH:MM.".into(),
                    _ => String::new(),
                }
            };
            body.push_str(&row(&id, &f.label, &control(&id, &id, kind, &f.options, "", if f.repeat { "un valore per riga" } else { "" }), &note, kind));
        }
        body.push_str(&format!(
            "      <button type=\"button\" class=\"lc-primario\" id=\"lc-esegui\">{}</button>\n    </section>\n",
            esc(&sp.run_label)
        ));
    }
    for f in sp.funcs.iter().filter(|f| f.show) {
        let fid = hid(&f.name);
        body.push_str(&format!(
            "    <section class=\"lc-scheda\" data-funzione=\"{}\">\n      <h2>{}</h2>\n",
            esc(&f.name),
            esc(&f.label)
        ));
        if !f.doc.is_empty() {
            body.push_str(&format!("      <p class=\"lc-doc\">{}</p>\n", esc(&f.doc)));
        }
        for p in &f.params {
            let id = format!("lc-f-{fid}-{}", hid(&p.name));
            let note = if p.kind == "list" {
                format!("Lista: {} per riga.", match gui::elem_code(&p.ty) { "int" => "un numero intero", "float" => "un numero", "bool" => "True o False", _ => "un testo" })
            } else {
                String::new()
            };
            body.push_str(&row(&id, &p.label, &control(&id, &id, &p.kind, &p.options, &p.default, ""), &note, &p.kind));
        }
        body.push_str(&format!(
            "      <button type=\"button\" class=\"lc-primario\" data-chiama=\"{}\">{}</button>\n      <div class=\"lc-risultato\" aria-live=\"polite\"></div>\n    </section>\n",
            esc(&f.name),
            esc(&f.button)
        ));
    }
    body.push_str(&format!(
        "    <section class=\"lc-scheda lc-uscita\">\n      <h2>{}</h2>\n      <pre id=\"lc-uscita\" aria-live=\"polite\"></pre>\n      <div id=\"lc-errore\" role=\"alert\"></div>\n    </section>\n",
        esc(&sp.out_label)
    ));
    let (style, js) = match scripts {
        Some((logica, interfaccia)) => (
            format!("<style>\n{css}</style>"),
            format!(
                "<script>\n{}</script>\n<script>\n{}</script>",
                logica.replace("</", "<\\/"),
                interfaccia.replace("</", "<\\/")
            ),
        ),
        None => (
            "<link rel=\"stylesheet\" href=\"stile.css\">".to_string(),
            "<script src=\"logica.js\"></script>\n<script src=\"interfaccia.js\"></script>".to_string(),
        ),
    };
    format!(
        "<!DOCTYPE html>\n<!-- Interfaccia generata da KlyvCode: i controlli sono qui, i collegamenti in interfaccia.js, il programma in logica.js -->\n<html lang=\"it\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{t}</title>\n{style}\n</head>\n<body>\n<main class=\"lc-app{lay}\">\n  <h1>{t}</h1>\n  <div class=\"lc-griglia\">\n{body}  </div>\n</main>\n{js}\n</body>\n</html>\n",
        t = esc(&sp.title),
        lay = if sp.layout == "due" { " lc-due" } else { "" },
    )
}

/// stile.css: colori, dimensioni e disposizione scelti nel progettista
pub fn css(sp: &Spec) -> String {
    format!(
        ":root {{\n  --sfondo: {bg};\n  --testo: {fg};\n  --accento: {ac};\n  --larghezza: {w}px;\n  --altezza: {h}px;\n}}\n* {{ box-sizing: border-box; }}\nbody {{ margin: 0; background: var(--sfondo); color: var(--testo); font: 15px/1.45 system-ui, \"Segoe UI\", sans-serif; }}\n.lc-app {{ max-width: var(--larghezza); min-height: var(--altezza); margin: 0 auto; padding: 20px 16px; }}\nh1 {{ font-size: 22px; margin: 0 0 14px; }}\nh2 {{ font-size: 16px; margin: 0 0 10px; }}\n.lc-griglia {{ display: grid; gap: 14px; }}\n.lc-due .lc-griglia {{ grid-template-columns: repeat(2, minmax(0, 1fr)); }}\n.lc-due .lc-uscita {{ grid-column: 1 / -1; }}\n@media (max-width: 640px) {{ .lc-due .lc-griglia {{ grid-template-columns: 1fr; }} }}\n.lc-scheda {{ border: 1px solid color-mix(in srgb, var(--testo) 18%, transparent); border-radius: 10px; padding: 14px; background: color-mix(in srgb, var(--sfondo) 92%, var(--testo)); }}\n.lc-riga {{ display: flex; flex-direction: column; gap: 4px; margin-bottom: 10px; }}\n.lc-riga.lc-casella {{ flex-direction: row; align-items: center; gap: 8px; flex-wrap: wrap; }}\n.lc-riga small, .lc-doc {{ opacity: .75; font-size: 13px; margin: 0 0 8px; }}\n.lc-etichetta {{ font-weight: 600; }}\ninput[type=text], input[type=number], input[type=date], input[type=time], select, textarea {{ font: inherit; color: inherit; background: var(--sfondo); border: 1px solid color-mix(in srgb, var(--testo) 30%, transparent); border-radius: 6px; padding: 6px 8px; width: 100%; }}\ntextarea {{ font-family: ui-monospace, Consolas, monospace; resize: vertical; }}\n.lc-gruppo {{ display: flex; flex-wrap: wrap; gap: 4px 14px; }}\n.lc-opz {{ display: inline-flex; gap: 6px; align-items: center; }}\n:focus-visible {{ outline: 2px solid var(--accento); outline-offset: 2px; }}\n.lc-primario {{ font: inherit; font-weight: 600; background: var(--accento); color: #fff; border: 0; border-radius: 6px; padding: 8px 16px; cursor: pointer; }}\n.lc-primario:hover {{ filter: brightness(1.08); }}\n.lc-risultato {{ margin-top: 10px; font-weight: 600; white-space: pre-wrap; }}\n.lc-risultato.lc-errore, #lc-errore {{ color: #c62828; white-space: pre-wrap; }}\n#lc-uscita {{ margin: 0; min-height: 90px; max-height: 50vh; overflow: auto; white-space: pre-wrap; font: 14px/1.45 ui-monospace, Consolas, monospace; background: var(--sfondo); border-radius: 6px; padding: 10px; }}\n#lc-uscita .lc-in {{ color: var(--accento); }}\n#lc-uscita .lc-err {{ color: #c62828; }}\n#lc-errore:empty {{ display: none; }}\n#lc-errore {{ margin-top: 8px; font-weight: 600; }}\n",
        bg = sp.bg,
        fg = sp.fg,
        ac = sp.accent,
        w = sp.width,
        h = sp.height
    )
}

const RUNTIME: &str = r#"
function $(id) { return document.getElementById(id); }
const uscita = $("lc-uscita"), errore = $("lc-errore");

function scrivi(testo, classe) {
  const s = document.createElement("span");
  if (classe) s.className = classe;
  s.textContent = testo;
  uscita.appendChild(s);
  uscita.scrollTop = uscita.scrollHeight;
}

class ErroreCampo extends Error {}

function valoreDi(id, tipo) {
  const el = $(id);
  if (tipo === "radio") { const c = el.querySelector("input:checked"); return c ? c.value : ""; }
  if (tipo === "checkbox") return el.checked;
  return el.value;
}

// valori dei campi del programma: per ogni campo la coda dei valori da dare a input()
function codeDeiCampi() {
  const code = {};
  for (const c of COLLEGAMENTI.campi) {
    const v = valoreDi("lc-" + c.id, c.tipo);
    if (c.ripeti) {
      const righe = String(v).split(/\r?\n/);
      while (righe.length && righe[righe.length - 1] === "") righe.pop();
      code[c.id] = righe;
    } else if (c.tipo === "checkbox") code[c.id] = [v ? c.opzioni[0] : c.opzioni[1]];
    else code[c.id] = [String(v)];
  }
  return code;
}

// input() del programma: prende il valore dal campo con la stessa domanda
function ingressi() {
  const code = codeDeiCampi();
  return function (domanda) {
    let c = COLLEGAMENTI.campi.find((x) => x.domanda === domanda && x.domanda !== "");
    if (!c) c = COLLEGAMENTI.campi.find((x) => (x.domanda === null || x.domanda === "") && code[x.id].length);
    if (!c) c = COLLEGAMENTI.campi.find((x) => x.domanda === null || x.domanda === "");
    if (domanda) scrivi(domanda);
    if (!c) throw new ErroreCampo("il programma chiede «" + domanda + "» ma nell'interfaccia non c'è un campo per questa domanda");
    if (!code[c.id].length) throw new ErroreCampo("il programma chiede ancora un valore per «" + c.etichetta + "»: " + (c.ripeti ? "aggiungi un'altra riga nel campo" : "il campo è già stato usato"));
    const v = code[c.id].shift();
    scrivi(v + "\n", "lc-in");
    return v;
  };
}

function testoErrore(e) {
  if (e instanceof ErroreCampo) return "Manca un valore: " + e.message;
  const tipo = e && e.pyType ? e.pyType : e && e.name ? e.name : "Errore";
  return tipo + ": " + (e && e.message !== undefined ? e.message : String(e));
}

function mostraErrore(t) { errore.textContent = t; scrivi(t + "\n", "lc-err"); }

function eseguiProgramma() {
  uscita.textContent = ""; errore.textContent = "";
  const io = { input: ingressi(), write: scrivi };
  try { KlyvCodeLogica.programma(io); }
  catch (e) {
    if (e instanceof KlyvCodeLogica.Uscita) { if (e.code !== 0) mostraErrore("Il programma è terminato con il codice " + e.code); }
    else mostraErrore(testoErrore(e));
  }
}

// conversione del testo di un controllo nel tipo del parametro
function converti(p, v) {
  const nome = "«" + p.etichetta + "»";
  const uno = (t, x) => {
    const s = String(x).trim();
    if (t === "int") { if (!/^[+-]?\d+$/.test(s)) throw new ErroreCampo(nome + ": serve un numero intero (es. 42)"); return Number(s); }
    if (t === "float") { if (!/^[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?$/.test(s)) throw new ErroreCampo(nome + ": serve un numero (es. 3.5)"); return Number(s); }
    if (t === "bool") { if (/^(true|1|s[iì]|vero)$/i.test(s)) return true; if (/^(false|0|no|falso)$/i.test(s)) return false; throw new ErroreCampo(nome + ": scrivi True o False"); }
    return String(x);
  };
  if (p.tipo === "checkbox") return Boolean(v);
  if (p.tipo === "list") { const r = String(v).split(/\r?\n/).filter((x) => x.trim() !== ""); return r.map((x) => uno(p.elem, x)); }
  return uno(p.elem, v);
}

let libreria = null, ioLibreria = null;
function chiama(f, scheda) {
  const out = scheda.querySelector(".lc-risultato");
  out.className = "lc-risultato"; out.textContent = ""; errore.textContent = "";
  let argomenti;
  try { argomenti = f.parametri.map((p) => converti(p, valoreDi(p.id, p.tipo))); }
  catch (e) { out.className = "lc-risultato lc-errore"; out.textContent = e.message; return; }
  try {
    const io = { input: ingressi(), write: scrivi };
    if (!libreria) { ioLibreria = { input: (d) => io.input(d), write: scrivi }; libreria = KlyvCodeLogica.libreria({ input: (d) => ioLibreria.input(d), write: (t, c) => ioLibreria.write(t, c) }); }
    ioLibreria.input = io.input;
    const fn = libreria[f.nome];
    if (typeof fn !== "function") throw new Error("la funzione «" + f.nome + "» non si trova nel programma");
    const r = fn(...argomenti);
    out.textContent = f.restituisce ? "Risultato: " + KlyvCodeLogica.testo(r, f.tipoRisultato) : "Fatto.";
  } catch (e) {
    const t = e instanceof KlyvCodeLogica.Uscita ? "Il programma è terminato con il codice " + e.code : testoErrore(e);
    out.className = "lc-risultato lc-errore"; out.textContent = t;
  }
}

const bottone = $("lc-esegui");
if (bottone) bottone.addEventListener("click", eseguiProgramma);
for (const f of COLLEGAMENTI.funzioni) {
  const scheda = document.querySelector('[data-funzione="' + CSS.escape(f.nome) + '"]');
  if (scheda) scheda.querySelector("[data-chiama]").addEventListener("click", () => chiama(f, scheda));
}
"#;

/// interfaccia.js: i collegamenti tra i controlli e il programma
pub fn interfaccia(sp: &Spec) -> String {
    let campi: Vec<String> = sp
        .fields
        .iter()
        .map(|f| {
            format!(
                "    {{ id: {}, etichetta: {}, tipo: {}, domanda: {}, ripeti: {}, opzioni: [{}] }}",
                json_str(&f.id),
                json_str(&f.label),
                json_str(if f.repeat { "lines" } else { &f.kind }),
                f.prompt.as_deref().map(json_str).unwrap_or("null".into()),
                f.repeat,
                f.options.iter().map(|o| json_str(o)).collect::<Vec<_>>().join(", ")
            )
        })
        .collect();
    let funzioni: Vec<String> = sp
        .funcs
        .iter()
        .filter(|f| f.show)
        .map(|f| {
            let fid = hid(&f.name);
            let ps: Vec<String> = f
                .params
                .iter()
                .map(|p| {
                    format!(
                        "{{ id: {}, nome: {}, etichetta: {}, tipo: {}, elem: {} }}",
                        json_str(&format!("lc-f-{fid}-{}", hid(&p.name))),
                        json_str(&p.name),
                        json_str(&p.label),
                        json_str(&p.kind),
                        json_str(gui::elem_code(&p.ty))
                    )
                })
                .collect();
            format!(
                "    {{ nome: {}, parametri: [{}], restituisce: {}, tipoRisultato: {} }}",
                json_str(&f.name),
                ps.join(", "),
                !matches!(f.ret, Ty::None),
                json_str(&gen_js::tdesc(&f.ret))
            )
        })
        .collect();
    format!(
        "\"use strict\";\n// Collegamenti dell'interfaccia generati da KlyvCode.\n// campi: un campo per ogni input() del programma (si riconosce dalla domanda);\n// funzioni: i pulsanti, con i parametri e il tipo del risultato.\nconst COLLEGAMENTI = {{\n  campi: [\n{}\n  ],\n  funzioni: [\n{}\n  ]\n}};\n{RUNTIME}",
        campi.join(",\n"),
        funzioni.join(",\n")
    )
}

/// Tutti i file dell'interfaccia web: (nome, contenuto)
pub fn files(sp: &Spec, m: &Module, info: &Info, src_name: &str) -> Result<Vec<(String, String)>, String> {
    let c = css(sp);
    Ok(vec![
        ("index.html".into(), page(sp, &c, None)),
        ("stile.css".into(), c),
        ("logica.js".into(), logica(sp, m, info, src_name)?),
        ("interfaccia.js".into(), interfaccia(sp)),
    ])
}

/// Pagina unica (stile e script dentro) per l'anteprima del progettista.
pub fn preview(sp: &Spec, m: &Module, info: &Info, src_name: &str) -> Result<String, String> {
    let l = logica(sp, m, info, src_name)?;
    let i = interfaccia(sp);
    Ok(page(sp, &css(sp), Some((&l, &i))))
}
