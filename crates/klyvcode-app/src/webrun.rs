//! Esegui per il web: riconosce file e progetti web e sceglie l'ambiente giusto.
//!
//! PRIMA (fino alla v.0.1.50) il pulsante Esegui passava ogni file a `runner::prepare`,
//! che conosce solo i programmi da riga di comando: .html, .css, .jsx, .vue, .svelte
//! finivano in «non so come eseguire», e un .js scritto per il browser veniva dato a Node.
//! ORA Esegui chiede prima `web_detect`: questo modulo guarda il file, il suo contenuto,
//! la cartella del progetto (`package.json`, `node_modules`, `index.html`, file di
//! configurazione) e decide fra:
//!   - `static`: pagina nell'anteprima integrata (HTML, SVG, XML, JSON, CSS con la sua
//!     pagina, JS da browser con la pagina che lo usa o con una pagina di prova);
//!   - `php`: server PHP locale (`php -S 127.0.0.1:porta`);
//!   - `npm`: progetto con package.json (React, Vue, Angular, Svelte, Vite, server Node):
//!     script `dev`/`start` con il server di sviluppo legato a 127.0.0.1;
//!   - `needs_project`, `orphan_css`: riconosciuto, ma serve qualcosa (detto con precisione);
//!   - `program`: non è web (Node, TypeScript da riga di comando, PHP da riga di comando…),
//!     quindi resta il percorso di sempre di `runner::prepare`.
//!
//! Lo stato (`status`) distingue: pronto, ambiente non installato, dipendenze mancanti,
//! errore del progetto. Niente viene installato o eseguito qui: solo lettura dei file.

use crate::actions::Params;
use crate::json::{self, Json};
use crate::server::json_str;
use std::fs;
use std::path::{Path, PathBuf};

const MAX_SCAN_FILES: usize = 400;
const MAX_READ: u64 = 2 * 1024 * 1024;

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Detect {
    /// static | php | npm | needs_project | orphan_css | program
    pub kind: &'static str,
    /// ok | no_tool | missing_deps | project_error
    pub status: &'static str,
    /// nome del linguaggio o della tecnologia riconosciuta
    pub lang: String,
    /// cartella servita (static/php) o del progetto (npm)
    pub root: PathBuf,
    /// pagina o file da aprire, relativo a `root` con «/»
    pub entry: String,
    /// testo di una pagina generata (pagina di prova per CSS o JS da browser), non scritta su disco
    pub page_text: Option<String>,
    pub frameworks: Vec<String>,
    /// script npm da eseguire (dev, start, serve)
    pub script: String,
    pub missing: Vec<String>,
    /// programma necessario (node, npm, php) e se c'è
    pub tool: String,
    pub tool_ok: bool,
    /// la pagina usa risorse da internet (CDN): nell'anteprima sono bloccate finché non le consenti
    pub external: bool,
    pub message: String,
    /// pagine HTML del progetto (per navigare)
    pub pages: Vec<String>,
}

fn read_small(p: &Path) -> String {
    match fs::metadata(p) {
        Ok(m) if m.len() <= MAX_READ => fs::read(p)
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn rel(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// La cartella da servire: la cartella di lavoro se contiene il file (e non è una cartella
/// personale o di sistema), altrimenti la cartella del file.
fn serve_root(file: &Path, work: Option<&Path>) -> PathBuf {
    let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
    if let Some(w) = work {
        if file.starts_with(w) && crate::guard::classify(w) == crate::guard::Risk::Ok {
            return w.to_path_buf();
        }
    }
    dir
}

/// La cartella con `package.json` più vicina, salendo dal file (al massimo fino alla cartella di lavoro).
pub fn package_root(file: &Path, work: Option<&Path>) -> Option<PathBuf> {
    let mut d = file.parent();
    for _ in 0..10 {
        let dir = d?;
        if dir.join("package.json").is_file() {
            return Some(dir.to_path_buf());
        }
        if work.is_some_and(|w| dir == w) {
            return None;
        }
        d = dir.parent();
    }
    None
}

/// File di una cartella (ricorsivo, cartelle generate e nascoste escluse) con le estensioni date.
fn files_with(root: &Path, exts: &[&str]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0)];
    while let Some((d, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else { continue };
        let mut es: Vec<_> = rd.flatten().collect();
        es.sort_by_key(|e| e.file_name());
        for e in es {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let p = e.path();
            if p.is_dir() {
                if depth < 6
                    && !crate::api2::LIST_SKIP.contains(&name.as_str())
                    && name != "dist"
                    && name != "out"
                {
                    stack.push((p, depth + 1));
                }
            } else if exts
                .iter()
                .any(|x| name.to_ascii_lowercase().ends_with(&format!(".{x}")))
            {
                out.push(p);
                if out.len() >= MAX_SCAN_FILES {
                    return out;
                }
            }
        }
    }
    out.sort();
    out
}

/// Valori degli attributi `href=` e `src=` di una pagina.
pub fn refs(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let low = html.to_ascii_lowercase();
    for attr in ["href=", "src="] {
        let mut from = 0;
        while let Some(i) = low[from..].find(attr) {
            let s = from + i + attr.len();
            from = s;
            let rest = &html[s..];
            let (q, body) = match rest.chars().next() {
                Some(c @ ('"' | '\'')) => (c, &rest[1..]),
                _ => (' ', rest),
            };
            let end = body
                .find(|c: char| c == q || (q == ' ' && (c == '>' || c.is_whitespace())))
                .unwrap_or(body.len());
            let v = body[..end].trim();
            if !v.is_empty() {
                out.push(v.to_string());
            }
        }
    }
    out
}

fn is_external(u: &str) -> bool {
    let l = u.to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://") || l.starts_with("//")
}

/// La pagina usa il file? (riferimento relativo alla cartella della pagina o alla radice)
fn page_uses(page: &Path, root: &Path, target: &Path) -> bool {
    let html = read_small(page);
    let dir = page.parent().unwrap_or(root);
    refs(&html).iter().filter(|r| !is_external(r)).any(|r| {
        let clean = r.split(['?', '#']).next().unwrap_or("");
        let p = if let Some(abs) = clean.strip_prefix('/') {
            root.join(abs)
        } else {
            dir.join(clean)
        };
        normalize(&p) == normalize(target)
    })
}

fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Librerie riconosciute nelle pagine (solo per informare) e uso di risorse da internet.
fn page_libs(html: &str) -> (Vec<String>, bool) {
    let mut libs = Vec::new();
    let low = html.to_ascii_lowercase();
    let ext = refs(html).iter().any(|r| is_external(r));
    if low.contains("bootstrap") {
        libs.push("Bootstrap".to_string());
    }
    if low.contains("tailwind") {
        libs.push("Tailwind CSS".to_string());
    }
    (libs, ext)
}

const BROWSER_HINTS: &[&str] = &[
    "document.",
    "window.",
    "alert(",
    "addEventListener(",
    "localStorage",
    "innerHTML",
    "querySelector",
    "getElementById",
    "navigator.",
];
const NODE_HINTS: &[&str] = &[
    "require(",
    "process.",
    "from 'fs'",
    "from \"fs\"",
    "from 'node:",
    "from \"node:",
    "__dirname",
    "module.exports",
];

pub fn is_browser_js(text: &str) -> bool {
    BROWSER_HINTS.iter().any(|h| text.contains(h)) && !NODE_HINTS.iter().any(|h| text.contains(h))
}

/// PHP per il web: testo HTML fuori dai tag PHP o uso delle variabili della richiesta.
pub fn is_web_php(text: &str) -> bool {
    if [
        "$_GET",
        "$_POST",
        "$_SERVER",
        "$_REQUEST",
        "$_SESSION",
        "$_COOKIE",
        "header(",
    ]
    .iter()
    .any(|h| text.contains(h))
    {
        return true;
    }
    let mut outside = String::new();
    let mut rest = text;
    loop {
        match rest.find("<?") {
            Some(i) => {
                outside.push_str(&rest[..i]);
                match rest[i..].find("?>") {
                    Some(j) => rest = &rest[i + j + 2..],
                    None => break,
                }
            }
            None => {
                outside.push_str(rest);
                break;
            }
        }
    }
    outside.trim().contains('<')
}

fn tool(name: &str) -> bool {
    klyvcode_run::find_working(name).is_some()
        || (cfg!(windows) && klyvcode_run::find_working(&format!("{name}.cmd")).is_some())
}

/// Dipendenze, script e framework di un progetto con package.json.
fn npm_project(root: &Path, d: &mut Detect) {
    let text = read_small(&root.join("package.json"));
    let Ok(pj) = json::parse(&text) else {
        d.status = "project_error";
        d.message = format!("{}: package.json non è JSON valido, quindi non so come avviare il progetto. Correggilo (virgole, parentesi, virgolette).", root.display());
        return;
    };
    let deps: Vec<String> = ["dependencies", "devDependencies"]
        .iter()
        .filter_map(|k| pj.get(k))
        .filter_map(|o| match o {
            Json::Obj(m) => Some(m.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>()),
            _ => None,
        })
        .flatten()
        .collect();
    let has = |n: &str| deps.iter().any(|x| x == n);
    for (dep, name) in [
        ("@angular/core", "Angular"),
        ("next", "Next.js"),
        ("nuxt", "Nuxt"),
        ("react", "React"),
        ("vue", "Vue"),
        ("@sveltejs/kit", "SvelteKit"),
        ("svelte", "Svelte"),
        ("vite", "Vite"),
        ("react-scripts", "Create React App"),
        ("@vue/cli-service", "Vue CLI"),
        ("webpack", "webpack"),
        ("express", "Express (server Node.js)"),
        ("fastify", "Fastify (server Node.js)"),
        ("koa", "Koa (server Node.js)"),
        ("typescript", "TypeScript"),
        ("bootstrap", "Bootstrap"),
        ("tailwindcss", "Tailwind CSS"),
    ] {
        if has(dep) {
            d.frameworks.push(name.to_string());
        }
    }
    for f in [
        "vite.config.js",
        "vite.config.ts",
        "vite.config.mjs",
        "webpack.config.js",
        "angular.json",
        "svelte.config.js",
        "vue.config.js",
        "next.config.js",
        "tsconfig.json",
    ] {
        if root.join(f).is_file() && !d.frameworks.iter().any(|x| x.starts_with(&f[..3])) {
            d.frameworks.push(format!("config: {f}"));
        }
    }
    let scripts: Vec<String> = match pj.get("scripts") {
        Some(Json::Obj(m)) => m.iter().map(|(k, _)| k.clone()).collect(),
        _ => Vec::new(),
    };
    d.script = ["dev", "start", "serve", "preview"]
        .iter()
        .find(|s| scripts.iter().any(|x| x == *s))
        .map(|s| s.to_string())
        .unwrap_or_default();
    d.tool = "npm".into();
    d.tool_ok = tool("npm");
    if d.script.is_empty() {
        d.status = "project_error";
        d.message = format!(
            "Il progetto ({}) ha package.json ma nessuno script «dev», «start» o «serve»: non so quale comando avvia il server. Script presenti: {}.",
            root.display(),
            if scripts.is_empty() { "nessuno".to_string() } else { scripts.join(", ") }
        );
        return;
    }
    let nm = root.join("node_modules");
    d.missing = deps
        .iter()
        .filter(|x| !nm.join(x.as_str()).join("package.json").is_file())
        .take(12)
        .cloned()
        .collect();
    if !d.tool_ok {
        d.status = "no_tool";
        d.message = "Ambiente non installato: serve Node.js (con npm) per avviare questo progetto. Installalo da «Compilatori e interpreti».".into();
    } else if !d.missing.is_empty() {
        d.status = "missing_deps";
        d.message = format!(
            "Dipendenze mancanti ({}{}): la cartella node_modules non le contiene. Serve «npm install» nella cartella del progetto (scarica i pacchetti da internet).",
            d.missing.join(", "),
            if deps.len() > d.missing.len() || d.missing.len() == 12 { "…" } else { "" }
        );
    } else {
        d.status = "ok";
        d.message = format!("Progetto {} avviato con «npm run {}»: il server di sviluppo ascolta solo su questo PC (127.0.0.1).", if d.frameworks.is_empty() { "Node.js".to_string() } else { d.frameworks.join(", ") }, d.script);
    }
}

fn frontend(d: &Detect) -> bool {
    d.frameworks.iter().any(|f| {
        [
            "Angular",
            "Next.js",
            "Nuxt",
            "React",
            "Vue",
            "SvelteKit",
            "Svelte",
            "Vite",
            "Create React App",
            "Vue CLI",
            "webpack",
        ]
        .contains(&f.as_str())
    })
}

/// Il riconoscimento vero e proprio.
pub fn detect(file: &Path, work: Option<&Path>) -> Detect {
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut d = Detect {
        kind: "program",
        status: "ok",
        ..Default::default()
    };
    let pkg = package_root(file, work);
    let text = read_small(file);
    let static_page = |d: &mut Detect, root: PathBuf, entry: String, lang: &str| {
        d.kind = "static";
        d.lang = lang.to_string();
        d.pages = files_with(&root, &["html", "htm"])
            .iter()
            .map(|p| rel(&root, p))
            .collect();
        d.root = root;
        d.entry = entry;
    };
    // un progetto con framework: le sue pagine e i suoi sorgenti si avviano con il server di sviluppo
    if let Some(root) = &pkg {
        let mut probe = Detect {
            root: root.clone(),
            ..Default::default()
        };
        let pj_ok = json::parse(&read_small(&root.join("package.json"))).is_ok();
        if pj_ok {
            npm_project(root, &mut probe);
        }
        // server Node.js: framework noto (Express, Fastify, Koa) oppure un file che apre una porta (.listen) e che
        // lo script di avvio del progetto lancia (per esempio "start": "node server.js")
        let fname = file.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let launched = match json::parse(&read_small(&root.join("package.json")))
            .ok()
            .and_then(|pj| pj.get("scripts").cloned())
        {
            Some(Json::Obj(m)) => m.iter().any(|(k, v)| {
                k == &probe.script
                    && v.as_str()
                        .is_some_and(|c| !fname.is_empty() && c.contains(fname))
            }),
            _ => false,
        };
        // un semplice script del progetto (senza porta e non lanciato dallo script di avvio) resta un programma Node.js
        let server_node = (probe
            .frameworks
            .iter()
            .any(|f| f.contains("server Node.js"))
            && (launched || text.contains(".listen(")))
            || (launched && text.contains(".listen("));
        let web_src = matches!(
            ext.as_str(),
            "jsx"
                | "tsx"
                | "vue"
                | "svelte"
                | "html"
                | "htm"
                | "css"
                | "scss"
                | "ts"
                | "js"
                | "mjs"
        );
        if !pj_ok
            || (web_src
                && (frontend(&probe)
                    || (server_node && matches!(ext.as_str(), "js" | "mjs" | "ts"))))
        {
            if !pj_ok {
                npm_project(root, &mut probe);
            }
            probe.kind = "npm";
            probe.lang = if probe.frameworks.is_empty() {
                "Node.js".into()
            } else {
                probe
                    .frameworks
                    .iter()
                    .filter(|f| !f.starts_with("config:"))
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" + ")
            };
            probe.pages = files_with(root, &["html", "htm"])
                .iter()
                .map(|p| rel(root, p))
                .collect();
            return probe;
        }
    }
    match ext.as_str() {
        "html" | "htm" | "xhtml" => {
            let root = serve_root(file, work);
            let entry = rel(&root, file);
            static_page(&mut d, root, entry, "HTML");
            let (libs, ext_res) = page_libs(&text);
            d.frameworks = libs;
            d.external = ext_res;
            d.message = "Pagina HTML nell'anteprima integrata, con i file collegati (CSS, JavaScript, immagini) e le altre pagine della cartella.".into();
        }
        "svg" | "xml" | "json" => {
            let root = serve_root(file, work);
            let entry = rel(&root, file);
            static_page(&mut d, root, entry, &ext.to_ascii_uppercase());
            d.message = format!(
                "File {} mostrato nell'anteprima integrata (non è un programma da eseguire).",
                ext.to_ascii_uppercase()
            );
        }
        "css" => {
            let root = serve_root(file, work);
            let pages = files_with(&root, &["html", "htm"]);
            if let Some(page) = pages.iter().find(|p| page_uses(p, &root, file)) {
                let entry = rel(&root, page);
                static_page(&mut d, root, entry, "CSS");
                d.message = format!("Il CSS è un foglio di stile, non un programma: lo applico alla pagina che lo usa, «{}».", d.entry);
            } else {
                d.kind = "orphan_css";
                d.lang = "CSS".into();
                d.root = root.clone();
                d.pages = pages.iter().map(|p| rel(&root, p)).collect();
                let name = file
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("stile.css");
                d.message = format!(
                    "Il CSS è un foglio di stile, non un programma, e nessuna pagina HTML della cartella lo usa. Per collegarlo aggiungi nella pagina, dentro <head>:  <link rel=\"stylesheet\" href=\"{name}\">  Intanto posso mostrarlo su una pagina di prova (non viene salvata)."
                );
                let dir_rel = rel(&root, file.parent().unwrap_or(&root));
                d.entry = if dir_rel.is_empty() {
                    "__klyvcode_prova.html".into()
                } else {
                    format!("{dir_rel}/__klyvcode_prova.html")
                };
                d.page_text = Some(css_test_page(name));
            }
        }
        "js" | "mjs" if is_browser_js(&text) => {
            let root = serve_root(file, work);
            let pages = files_with(&root, &["html", "htm"]);
            if let Some(page) = pages.iter().find(|p| page_uses(p, &root, file)) {
                let entry = rel(&root, page);
                static_page(&mut d, root, entry, "JavaScript (browser)");
                d.message = format!("JavaScript per il browser (usa document/window): lo apro con la pagina che lo carica, «{}». Gli errori compaiono sotto l'anteprima.", d.entry);
            } else {
                let name = file
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("script.js");
                let dir_rel = rel(&root, file.parent().unwrap_or(&root));
                let entry = if dir_rel.is_empty() {
                    "__klyvcode_prova.html".into()
                } else {
                    format!("{dir_rel}/__klyvcode_prova.html")
                };
                static_page(&mut d, root, entry, "JavaScript (browser)");
                d.page_text = Some(js_test_page(name, ext == "mjs"));
                d.message = "JavaScript per il browser (usa document/window), ma nessuna pagina HTML lo carica: lo eseguo in una pagina di prova (non viene salvata). L'output di console.log e gli errori compaiono sotto l'anteprima.".into();
            }
        }
        "php" => {
            d.tool = "php".into();
            d.tool_ok = klyvcode_run::find_binary("php").is_some();
            if !is_web_php(&text) {
                d.kind = "program";
                d.lang = "PHP (riga di comando)".into();
                return d;
            }
            let root = serve_root(file, work);
            d.kind = "php";
            d.lang = "PHP (pagina web)".into();
            d.entry = rel(&root, file);
            d.pages = files_with(&root, &["php", "html", "htm"])
                .iter()
                .map(|p| rel(&root, p))
                .collect();
            d.root = root;
            if d.tool_ok {
                d.message = "Pagina PHP: avvio il server PHP locale (php -S) solo su 127.0.0.1 e la apro nell'anteprima.".into();
            } else {
                d.status = "no_tool";
                d.message = "Ambiente non installato: per le pagine PHP serve l'interprete PHP (php). Installalo da «Compilatori e interpreti»; il PHP non si esegue nel browser.".into();
            }
        }
        "jsx" | "tsx" | "vue" | "svelte" => {
            d.kind = "needs_project";
            d.lang = match ext.as_str() {
                "vue" => "Vue (componente)",
                "svelte" => "Svelte (componente)",
                _ => "React (JSX/TSX)",
            }
            .into();
            d.root = file.parent().unwrap_or(Path::new(".")).to_path_buf();
            d.message = format!(
                "Linguaggio riconosciuto: {}. Un componente non si esegue da solo: serve un progetto con package.json (per esempio creato con Vite: «npm create vite@latest»), con dentro questo file. Non ho trovato un package.json nelle cartelle sopra il file.",
                d.lang
            );
        }
        _ => {}
    }
    d
}

pub fn css_test_page(css: &str) -> String {
    format!(
        "<!doctype html><html lang=\"it\"><head><meta charset=\"utf-8\"><title>Prova di {css}</title><link rel=\"stylesheet\" href=\"{css}\"></head><body>\n<header><h1>Titolo (h1)</h1><nav><a href=\"#\">Collegamento</a> · <a href=\"#\">Altro</a></nav></header>\n<main><h2>Sottotitolo (h2)</h2><p>Un paragrafo di testo con <strong>grassetto</strong>, <em>corsivo</em> e <code>codice</code>.</p>\n<ul><li>Elemento di un elenco</li><li>Secondo elemento</li></ul>\n<form><label>Campo <input placeholder=\"testo\"></label> <button type=\"button\">Pulsante</button></form>\n<table><tr><th>Colonna</th><th>Valore</th></tr><tr><td>uno</td><td>1</td></tr></table>\n<div class=\"box\">div.box</div></main><footer>Pagina di prova generata da KlyvCode (non salvata)</footer></body></html>\n"
    )
}

pub fn js_test_page(js: &str, module: bool) -> String {
    format!(
        "<!doctype html><html lang=\"it\"><head><meta charset=\"utf-8\"><title>Prova di {js}</title></head><body>\n<div id=\"app\"></div>\n<script{} src=\"{js}\"></script></body></html>\n",
        if module { " type=\"module\"" } else { "" }
    )
}

pub fn to_json(d: &Detect) -> String {
    let arr = |v: &[String]| v.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(",");
    format!(
        r#"{{"kind":{},"status":{},"lang":{},"root":{},"entry":{},"page_text":{},"frameworks":[{}],"script":{},"missing":[{}],"tool":{},"tool_ok":{},"external":{},"message":{},"pages":[{}]}}"#,
        json_str(d.kind),
        json_str(d.status),
        json_str(&d.lang),
        json_str(&d.root.to_string_lossy()),
        json_str(&d.entry),
        d.page_text
            .as_deref()
            .map(json_str)
            .unwrap_or_else(|| "null".into()),
        arr(&d.frameworks),
        json_str(&d.script),
        arr(&d.missing),
        json_str(&d.tool),
        d.tool_ok,
        d.external,
        json_str(&d.message),
        arr(&d.pages[..d.pages.len().min(300)])
    )
}

/// Una porta libera su 127.0.0.1.
pub fn free_port() -> Result<u16, String> {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .map_err(|e| format!("nessuna porta libera su 127.0.0.1: {e}"))
}

/// Solo indirizzi di questo PC: l'anteprima non apre pagine di internet.
pub fn local_url(u: &str) -> bool {
    let Some(rest) = u.strip_prefix("http://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let name = host.rsplit_once(':').map_or(host, |x| x.0);
    let port_ok = host
        .rsplit_once(':')
        .is_none_or(|x| x.1.parse::<u16>().is_ok());
    matches!(name, "127.0.0.1" | "localhost" | "[::1]")
        && port_ok
        && !u.contains(['"', '\'', '<', '>', ' ', '\n'])
}

pub fn api(name: &str, p: &Params) -> Option<Result<String, String>> {
    Some(match name {
        "web_detect" => (|| {
            let path = p
                .get("path")
                .filter(|v| !v.is_empty())
                .ok_or("manca il file")?;
            let file =
                fs::canonicalize(path).map_err(|e| format!("{path}: {e} (salva prima il file)"))?;
            let work = p
                .get("cwd")
                .filter(|v| !v.is_empty())
                .and_then(|w| fs::canonicalize(w).ok());
            Ok(to_json(&detect(&file, work.as_deref())))
        })(),
        "web_open_external" => (|| {
            let url = p.get("url").map(String::as_str).unwrap_or("");
            if !local_url(url) {
                return Err("si aprono nel browser esterno solo gli indirizzi di questo PC (127.0.0.1 o localhost)".into());
            }
            let (prog, args): (&str, Vec<&str>) = if cfg!(windows) {
                ("explorer.exe", vec![url])
            } else if cfg!(target_os = "macos") {
                ("open", vec![url])
            } else {
                ("xdg-open", vec![url])
            };
            std::process::Command::new(prog)
                .args(args)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .map(|_| "{}".to_string())
                .map_err(|e| format!("non riesco ad aprire il browser: {e}"))
        })(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lc_web_{}_{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::canonicalize(&d).unwrap()
    }
    fn w(p: &Path, s: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }

    #[test]
    fn html_css_js_svg_are_recognised_as_static_pages() {
        let d = tmp("static");
        w(&d.join("index.html"), "<html><head><link rel=\"stylesheet\" href=\"css/stile.css\"><script src='js/app.js'></script></head><body><a href=\"chi.html\">chi</a></body></html>");
        w(&d.join("chi.html"), "<html><body>Chi siamo</body></html>");
        w(&d.join("css/stile.css"), "body{color:red}");
        w(&d.join("css/solo.css"), "p{color:blue}");
        w(
            &d.join("js/app.js"),
            "document.getElementById('x').textContent='ok';",
        );
        w(
            &d.join("js/libero.js"),
            "window.addEventListener('load',()=>console.log('ciao'));",
        );
        w(
            &d.join("tool.js"),
            "const fs = require('fs'); console.log(fs.readdirSync('.'));",
        );
        w(
            &d.join("logo.svg"),
            "<svg xmlns='http://www.w3.org/2000/svg'/>",
        );
        let r = detect(&d.join("index.html"), Some(&d));
        assert_eq!(
            (r.kind, r.entry.as_str(), r.status),
            ("static", "index.html", "ok")
        );
        assert_eq!(r.pages, vec!["chi.html", "index.html"]);
        let r = detect(&d.join("css/stile.css"), Some(&d));
        assert_eq!(
            (r.kind, r.entry.as_str()),
            ("static", "index.html"),
            "il CSS si apre con la pagina che lo usa"
        );
        let r = detect(&d.join("css/solo.css"), Some(&d));
        assert_eq!(r.kind, "orphan_css");
        assert!(r
            .message
            .contains("<link rel=\"stylesheet\" href=\"solo.css\">"));
        assert_eq!(r.entry, "css/__klyvcode_prova.html");
        assert!(r.page_text.unwrap().contains("href=\"solo.css\""));
        let r = detect(&d.join("js/app.js"), Some(&d));
        assert_eq!(
            (r.kind, r.entry.as_str(), r.lang.as_str()),
            ("static", "index.html", "JavaScript (browser)")
        );
        let r = detect(&d.join("js/libero.js"), Some(&d));
        assert_eq!(
            (r.kind, r.entry.as_str()),
            ("static", "js/__klyvcode_prova.html")
        );
        let r = detect(&d.join("tool.js"), Some(&d));
        assert_eq!(r.kind, "program", "JavaScript per Node.js resta a Node");
        let r = detect(&d.join("logo.svg"), Some(&d));
        assert_eq!((r.kind, r.lang.as_str()), ("static", "SVG"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn npm_projects_frameworks_scripts_and_missing_dependencies() {
        let d = tmp("npm");
        w(
            &d.join("react/package.json"),
            r#"{"name":"x","scripts":{"dev":"vite","build":"vite build"},"dependencies":{"react":"18","react-dom":"18"},"devDependencies":{"vite":"5"}}"#,
        );
        w(
            &d.join("react/src/App.jsx"),
            "export default function App(){return <h1>Ciao</h1>}",
        );
        w(&d.join("react/index.html"), "<div id=root></div>");
        let r = detect(&d.join("react/src/App.jsx"), Some(&d));
        assert_eq!(
            (r.kind, r.status, r.script.as_str()),
            (
                "npm",
                if r.tool_ok { "missing_deps" } else { "no_tool" },
                "dev"
            )
        );
        assert!(
            r.frameworks.contains(&"React".to_string())
                && r.frameworks.contains(&"Vite".to_string())
        );
        assert_eq!(r.missing, vec!["react", "react-dom", "vite"]);
        // con node_modules completo il progetto è pronto
        for m in ["react", "react-dom", "vite"] {
            w(
                &d.join(format!("react/node_modules/{m}/package.json")),
                "{}",
            );
        }
        let r = detect(&d.join("react/index.html"), Some(&d));
        assert_eq!(r.kind, "npm");
        if r.tool_ok {
            assert_eq!(r.status, "ok", "{}", r.message);
        }
        // Angular usa «start»
        w(
            &d.join("ng/package.json"),
            r#"{"scripts":{"ng":"ng","start":"ng serve"},"dependencies":{"@angular/core":"17"}}"#,
        );
        w(&d.join("ng/src/main.ts"), "bootstrapApplication(App)");
        let r = detect(&d.join("ng/src/main.ts"), Some(&d));
        assert_eq!((r.kind, r.script.as_str()), ("npm", "start"));
        assert!(r.lang.contains("Angular"));
        // senza script per avviare: errore del progetto, detto con precisione
        w(
            &d.join("lib/package.json"),
            r#"{"scripts":{"test":"jest"},"dependencies":{"vue":"3"}}"#,
        );
        w(&d.join("lib/App.vue"), "<template><p>x</p></template>");
        let r = detect(&d.join("lib/App.vue"), Some(&d));
        assert_eq!((r.kind, r.status), ("npm", "project_error"));
        assert!(r.message.contains("Script presenti: test"));
        // package.json rotto
        w(&d.join("rotto/package.json"), "{ \"scripts\": ");
        w(&d.join("rotto/App.svelte"), "<h1>x</h1>");
        let r = detect(&d.join("rotto/App.svelte"), Some(&d));
        assert_eq!(r.status, "project_error");
        // un server Express: Node.js con npm start
        w(
            &d.join("api/package.json"),
            r#"{"scripts":{"start":"node server.js"},"dependencies":{"express":"4"}}"#,
        );
        w(
            &d.join("api/server.js"),
            "const express=require('express');",
        );
        let r = detect(&d.join("api/server.js"), Some(&d));
        assert_eq!((r.kind, r.script.as_str()), ("npm", "start"));
        // uno script qualsiasi dello stesso progetto (niente porta, non lanciato da npm start) resta un programma
        w(&d.join("api/conta.js"), "console.log(1+1);");
        assert_eq!(detect(&d.join("api/conta.js"), Some(&d)).kind, "program");
        // un componente senza progetto
        w(
            &d.join("solo/Bottone.tsx"),
            "export const B=()=> <button/>;",
        );
        let r = detect(&d.join("solo/Bottone.tsx"), Some(&d.join("solo")));
        assert_eq!(r.kind, "needs_project");
        assert!(r.message.contains("Linguaggio riconosciuto: React"));
        // TypeScript senza framework: resta il percorso di sempre (tsc / ts-node)
        w(
            &d.join("cli/conta.ts"),
            "const n: number = 3; console.log(n);",
        );
        assert_eq!(
            detect(&d.join("cli/conta.ts"), Some(&d.join("cli"))).kind,
            "program"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn php_web_or_command_line_and_external_resources() {
        assert!(is_web_php("<html><body><?php echo 1; ?></body></html>"));
        assert!(is_web_php("<?php echo $_GET['n'];"));
        assert!(!is_web_php("<?php\n$n = 3;\necho $n * 2, \"\\n\";\n"));
        let d = tmp("php");
        w(
            &d.join("index.php"),
            "<!doctype html><h1><?= 'Ciao' ?></h1>",
        );
        w(&d.join("conto.php"), "<?php echo 2+2;");
        let r = detect(&d.join("index.php"), Some(&d));
        assert_eq!(
            (r.kind, r.entry.as_str(), r.tool.as_str()),
            ("php", "index.php", "php")
        );
        assert_eq!(detect(&d.join("conto.php"), Some(&d)).kind, "program");
        w(&d.join("boot.html"), "<link href=\"https://cdn.jsdelivr.net/npm/bootstrap@5/dist/css/bootstrap.min.css\" rel=stylesheet><div class=container></div>");
        let r = detect(&d.join("boot.html"), Some(&d));
        assert!(r.external && r.frameworks == vec!["Bootstrap"]);
        assert!(local_url("http://127.0.0.1:5173/") && local_url("http://localhost:3000/a?b=1"));
        assert!(
            !local_url("https://example.com")
                && !local_url("http://192.168.1.2:80/")
                && !local_url("http://127.0.0.1:80/\" onload")
        );
        let _ = fs::remove_dir_all(&d);
    }
}
