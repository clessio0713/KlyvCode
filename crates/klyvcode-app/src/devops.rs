//! KlyvCode DevOps (modulo facoltativo, si spegne dalle impostazioni).
//!
//! - **Configurazioni del progetto**: YAML (lettore proprio, sottoinsieme usato da Kubernetes,
//!   Compose e Argo CD), JSON, manifest Kubernetes, Docker Compose, Application di Argo CD:
//!   errori con il numero di riga e avvisi pratici. Con Docker installato anche
//!   `docker compose config` (solo lettura).
//! - **Cronologia** dei file di configurazione con Git: revisioni, confronto, ripristino solo dopo
//!   conferma e con uno snapshot della versione attuale.
//! - **Argo CD** esterno tramite le API REST ufficiali (`/api/v1/...`): applicazioni, stato di
//!   sincronizzazione e salute, differenze tra stato desiderato e reale (drift), sincronizzazione
//!   manuale (prima una prova a secco) e rollback, sempre dopo conferma. KlyvCode non installa
//!   Argo CD e non accende mai la sincronizzazione automatica. Il token resta cifrato con
//!   l'account di Windows (DPAPI) o solo in memoria per la sessione; non passa mai sulla riga di
//!   comando (va a curl dallo standard input).

use crate::actions::{Params, Reply};
use crate::json::{self, Json};
use crate::server::json_str;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

type Res = Result<Reply, String>;

// ===================================================================== YAML

/// Valore YAML con le righe delle chiavi (per i messaggi).
#[derive(Debug, Clone, PartialEq)]
pub enum Y {
    Null,
    Str(String),
    Seq(Vec<Y>),
    Map(Vec<(String, usize, Y)>),
}

impl Y {
    pub fn get(&self, k: &str) -> Option<&Y> {
        match self {
            Y::Map(m) => m.iter().find(|(x, _, _)| x == k).map(|(_, _, v)| v),
            _ => None,
        }
    }
    pub fn line_of(&self, k: &str) -> Option<usize> {
        match self {
            Y::Map(m) => m.iter().find(|(x, _, _)| x == k).map(|(_, l, _)| *l),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Y::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn path(&self, p: &[&str]) -> Option<&Y> {
        p.iter().try_fold(self, |y, k| y.get(k))
    }
}

struct Line {
    no: usize,
    ind: usize,
    text: String,
}

/// Toglie un commento «# ...» fuori dalle virgolette.
fn strip_comment(s: &str) -> &str {
    let (mut sq, mut dq) = (false, false);
    let b = s.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'\'' if !dq => sq = !sq,
            b'"' if !sq && (i == 0 || b[i - 1] != b'\\') => dq = !dq,
            b'#' if !sq && !dq && (i == 0 || b[i - 1] == b' ' || b[i - 1] == b'\t') => return &s[..i],
            _ => {}
        }
    }
    s
}

/// Documenti YAML separati da `---`; ogni documento con la sua riga di inizio.
pub fn parse_yaml(src: &str) -> Result<Vec<(usize, Y)>, String> {
    let mut docs = Vec::new();
    let mut cur: Vec<Line> = Vec::new();
    let mut start = 1;
    let mut raw: Vec<(usize, &str)> = Vec::new();
    for (i, l) in src.lines().enumerate() {
        raw.push((i + 1, l));
    }
    let mut k = 0;
    while k <= raw.len() {
        let end = k == raw.len();
        let (no, l) = if end { (0, "---") } else { raw[k] };
        let t = l.trim_end();
        if t == "---" || t.starts_with("--- ") || t == "..." {
            if cur.iter().any(|l| !l.text.is_empty()) {
                let mut i = 0;
                let y = block(&mut cur, &mut i, 0)?;
                if i < cur.len() {
                    return Err(format!("riga {}: struttura non valida (rientro?)", cur[i].no));
                }
                docs.push((start, y));
            }
            cur.clear();
            start = no + 1;
            k += 1;
            continue;
        }
        if t.trim_start().starts_with('%') && cur.is_empty() {
            k += 1;
            continue; // direttive (%YAML)
        }
        let ind = l.len() - l.trim_start_matches(' ').len();
        if l[ind..].starts_with('\t') {
            return Err(format!("riga {no}: tabulazione nel rientro (in YAML si usano solo spazi)"));
        }
        // blocco letterale/piegato: le righe si tengono intere (anche quelle che sembrano commenti)
        cur.push(Line { no, ind, text: strip_comment(&l[ind..]).trim_end().to_string() });
        let txt = cur.last().unwrap().text.clone();
        if is_block_ind(&txt) {
            let base = ind;
            k += 1;
            while k < raw.len() {
                let (n2, l2) = raw[k];
                let i2 = l2.len() - l2.trim_start_matches(' ').len();
                if !l2.trim().is_empty() && i2 <= base {
                    break;
                }
                cur.push(Line { no: n2, ind: base + 1, text: format!("\u{1}{}", l2) });
                k += 1;
            }
            continue;
        }
        k += 1;
    }
    Ok(docs)
}

/// La riga finisce con l'indicatore di un blocco di testo (`|`, `>`, `|-`, `>+`, `|2`…).
fn is_block_ind(t: &str) -> bool {
    let last = t.rsplit(' ').next().unwrap_or("");
    let ind = last.starts_with(['|', '>']) && last[1..].chars().all(|c| matches!(c, '-' | '+' | '0'..='9'));
    let before = t[..t.len() - last.len()].trim_end();
    ind && (before.is_empty() || before.ends_with(':') || before.ends_with('-') || before.split(' ').next_back().is_some_and(|w| w.starts_with(['&', '!'])))
}

fn skip_blank(ls: &[Line], i: &mut usize) {
    while *i < ls.len() && ls[*i].text.is_empty() {
        *i += 1;
    }
}

fn is_seq_item(t: &str) -> bool {
    t == "-" || t.starts_with("- ")
}

/// Posizione dei «:» che separano chiave e valore (fuori da virgolette e parentesi).
fn key_colon(t: &str) -> Option<usize> {
    if t.starts_with('[') || t.starts_with('{') {
        return None;
    }
    let (mut sq, mut dq, mut depth) = (false, false, 0i32);
    let b = t.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'\'' if !dq => sq = !sq,
            b'"' if !sq => dq = !dq,
            b'[' | b'{' if !sq && !dq => depth += 1,
            b']' | b'}' if !sq && !dq => depth -= 1,
            b':' if !sq && !dq && depth == 0 && (i + 1 == b.len() || b[i + 1] == b' ') => return Some(i),
            _ => {}
        }
    }
    None
}

fn block(ls: &mut Vec<Line>, i: &mut usize, min: usize) -> Result<Y, String> {
    skip_blank(ls, i);
    if *i >= ls.len() || ls[*i].ind < min {
        return Ok(Y::Null);
    }
    let ind = ls[*i].ind;
    if is_seq_item(&ls[*i].text) {
        seq(ls, i, ind)
    } else if key_colon(&ls[*i].text).is_some() {
        map(ls, i, ind)
    } else {
        // scalare su più righe
        let mut parts = Vec::new();
        while *i < ls.len() && (ls[*i].text.is_empty() || ls[*i].ind >= ind) {
            if !ls[*i].text.is_empty() {
                parts.push(ls[*i].text.trim().to_string());
            }
            *i += 1;
        }
        let no = ls[*i - 1].no;
        scalar(&parts.join(" "), no)
    }
}

fn block_scalar(ls: &[Line], i: &mut usize, folded: bool) -> Y {
    let mut lines: Vec<&str> = Vec::new();
    while *i < ls.len() && ls[*i].text.starts_with('\u{1}') {
        lines.push(&ls[*i].text[1..]);
        *i += 1;
    }
    let pad = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start().len())
        .min()
        .unwrap_or(0);
    let body: Vec<&str> = lines.iter().map(|l| if l.len() >= pad { &l[pad..] } else { "" }).collect();
    Y::Str(if folded { body.join(" ") } else { body.join("\n") })
}

fn map(ls: &mut Vec<Line>, i: &mut usize, ind: usize) -> Result<Y, String> {
    let mut out: Vec<(String, usize, Y)> = Vec::new();
    loop {
        skip_blank(ls, i);
        if *i >= ls.len() || ls[*i].ind < ind {
            break;
        }
        let (no, t) = (ls[*i].no, ls[*i].text.clone());
        if ls[*i].ind > ind {
            return Err(format!("riga {no}: rientro inatteso"));
        }
        if is_seq_item(&t) {
            break;
        }
        let c = key_colon(&t).ok_or_else(|| format!("riga {no}: manca «chiave: valore»"))?;
        let key = unquote(t[..c].trim());
        if key.is_empty() {
            return Err(format!("riga {no}: chiave vuota"));
        }
        if out.iter().any(|(k, _, _)| *k == key) {
            return Err(format!("riga {no}: chiave «{key}» ripetuta"));
        }
        let rest = strip_props(t[c + 1..].trim());
        *i += 1;
        let v = if rest.is_empty() {
            skip_blank(ls, i);
            if *i < ls.len() && ls[*i].ind > ind {
                block(ls, i, ind + 1)?
            } else if *i < ls.len() && ls[*i].ind == ind && is_seq_item(&ls[*i].text) {
                seq(ls, i, ind)? // «chiave:» seguita da «- ...» allo stesso rientro
            } else {
                Y::Null
            }
        } else if rest.starts_with('|') || rest.starts_with('>') {
            block_scalar(ls, i, rest.starts_with('>'))
        } else {
            inline(rest, ls, i, no, ind)?
        };
        out.push((key, no, v));
    }
    Ok(Y::Map(out))
}

fn seq(ls: &mut Vec<Line>, i: &mut usize, ind: usize) -> Result<Y, String> {
    let mut out = Vec::new();
    loop {
        skip_blank(ls, i);
        if *i >= ls.len() || ls[*i].ind != ind || !is_seq_item(&ls[*i].text) {
            if *i < ls.len() && ls[*i].ind > ind && !ls[*i].text.is_empty() {
                return Err(format!("riga {}: rientro inatteso", ls[*i].no));
            }
            break;
        }
        let (no, t) = (ls[*i].no, ls[*i].text.clone());
        let rest = strip_props(t[1..].trim_start());
        if rest.starts_with(['|', '>']) {
            *i += 1;
            out.push(block_scalar(ls, i, rest.starts_with('>')));
        } else if rest.is_empty() {
            *i += 1;
            out.push(block(ls, i, ind + 1)?);
        } else {
            // «- chiave: v» o «- - x»: il contenuto diventa una riga con il suo rientro
            let off = t.len() - rest.len();
            if key_colon(rest).is_some() || is_seq_item(rest) {
                ls[*i] = Line { no, ind: ind + off, text: rest.to_string() };
                out.push(block(ls, i, ind + 1)?);
            } else {
                *i += 1;
                out.push(inline(rest, ls, i, no, ind)?);
            }
        }
    }
    Ok(Y::Seq(out))
}

/// Toglie ancore (&a) e tag (!!str) davanti a un valore.
fn strip_props(mut s: &str) -> &str {
    loop {
        if (s.starts_with('&') || s.starts_with('!')) && !s.starts_with("!=") {
            s = s.find(' ').map_or("", |p| s[p..].trim_start());
        } else {
            return s;
        }
    }
}

fn unquote(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        let inner = &s[1..s.len() - 1];
        let mut o = String::new();
        let mut it = inner.chars();
        while let Some(c) = it.next() {
            if c == '\\' {
                match it.next() {
                    Some('n') => o.push('\n'),
                    Some('t') => o.push('\t'),
                    Some(x) => o.push(x),
                    None => {}
                }
            } else {
                o.push(c);
            }
        }
        o
    } else if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        s[1..s.len() - 1].replace("''", "'")
    } else {
        s.to_string()
    }
}

fn scalar(s: &str, no: usize) -> Result<Y, String> {
    let s = s.trim();
    if (s.starts_with('"') && !s.ends_with('"')) || (s.starts_with('\'') && !s.ends_with('\'')) || s.len() == 1 && (s == "\"" || s == "'") {
        return Err(format!("riga {no}: virgolette non chiuse"));
    }
    Ok(match s {
        "" | "~" | "null" | "Null" | "NULL" => Y::Null,
        _ => Y::Str(unquote(s)),
    })
}

/// Valore sulla stessa riga: scalare o flusso `[...]` / `{...}` (anche su più righe).
/// Le righe seguenti più rientrate di `ind` continuano lo scalare (testo su più righe).
fn inline(rest: &str, ls: &[Line], i: &mut usize, no: usize, ind: usize) -> Result<Y, String> {
    if rest.starts_with('[') || rest.starts_with('{') {
        let mut s = rest.to_string();
        while depth(&s) > 0 && *i < ls.len() {
            s.push(' ');
            s.push_str(ls[*i].text.trim());
            *i += 1;
        }
        let mut p = 0;
        let v = flow(s.as_bytes(), &mut p, no)?;
        if s[p..].trim().is_empty() {
            Ok(v)
        } else {
            Err(format!("riga {no}: testo dopo la parentesi chiusa"))
        }
    } else {
        let mut s = rest.to_string();
        while *i < ls.len() && (ls[*i].text.is_empty() || ls[*i].ind > ind) && !ls[*i].text.starts_with('\u{1}') {
            let mut j = *i;
            while j < ls.len() && ls[j].text.is_empty() {
                j += 1;
            }
            if j >= ls.len() || ls[j].ind <= ind {
                break;
            }
            if key_colon(&ls[j].text).is_some() {
                return Err(format!("riga {}: rientro inatteso", ls[j].no));
            }
            s.push(' ');
            s.push_str(ls[j].text.trim());
            *i = j + 1;
        }
        scalar(&s, no)
    }
}

fn depth(s: &str) -> i32 {
    let (mut d, mut q) = (0, None);
    for c in s.chars() {
        match (q, c) {
            (None, '"' | '\'') => q = Some(c),
            (Some(x), y) if x == y => q = None,
            (None, '[' | '{') => d += 1,
            (None, ']' | '}') => d -= 1,
            _ => {}
        }
    }
    d
}

fn flow(b: &[u8], p: &mut usize, no: usize) -> Result<Y, String> {
    let ws = |p: &mut usize| {
        while *p < b.len() && b[*p] == b' ' {
            *p += 1;
        }
    };
    ws(p);
    let err = |m: &str| format!("riga {no}: {m}");
    match b.get(*p) {
        Some(b'[') => {
            *p += 1;
            let mut v = Vec::new();
            loop {
                ws(p);
                match b.get(*p) {
                    Some(b']') => {
                        *p += 1;
                        return Ok(Y::Seq(v));
                    }
                    None => return Err(err("parentesi [ non chiusa")),
                    _ => {}
                }
                let item = flow(b, p, no)?;
                ws(p);
                // «[a, chiave: valore]»: coppia singola dentro una lista
                let item = match (b.get(*p), &item) {
                    (Some(b':'), Y::Str(k)) => {
                        *p += 1;
                        Y::Map(vec![(k.clone(), no, flow(b, p, no)?)])
                    }
                    _ => item,
                };
                v.push(item);
                ws(p);
                match b.get(*p) {
                    Some(b',') => *p += 1,
                    Some(b']') => {}
                    None => return Err(err("parentesi [ non chiusa")),
                    _ => return Err(err("manca una virgola in [...]")),
                }
            }
        }
        Some(b'{') => {
            *p += 1;
            let mut m: Vec<(String, usize, Y)> = Vec::new();
            loop {
                ws(p);
                match b.get(*p) {
                    Some(b'}') => {
                        *p += 1;
                        return Ok(Y::Map(m));
                    }
                    None => return Err(err("parentesi { non chiusa")),
                    _ => {}
                }
                let k = match flow(b, p, no)? {
                    Y::Str(s) => s,
                    _ => return Err(err("chiave non valida in {...}")),
                };
                ws(p);
                let v = if b.get(*p) == Some(&b':') {
                    *p += 1;
                    flow(b, p, no)?
                } else {
                    Y::Null
                };
                if m.iter().any(|(x, _, _)| *x == k) {
                    return Err(err(&format!("chiave «{k}» ripetuta")));
                }
                m.push((k, no, v));
                ws(p);
                match b.get(*p) {
                    Some(b',') => *p += 1,
                    Some(b'}') => {}
                    None => return Err(err("parentesi { non chiusa")),
                    _ => return Err(err("manca una virgola in {...}")),
                }
            }
        }
        Some(q @ (b'"' | b'\'')) => {
            let q = *q;
            let s = *p;
            *p += 1;
            while *p < b.len() && !(b[*p] == q && (q == b'\'' || b[*p - 1] != b'\\')) {
                *p += 1;
            }
            if *p >= b.len() {
                return Err(err("virgolette non chiuse"));
            }
            *p += 1;
            Ok(Y::Str(unquote(std::str::from_utf8(&b[s..*p]).unwrap_or(""))))
        }
        _ => {
            let s = *p;
            while *p < b.len() && !matches!(b[*p], b',' | b']' | b'}') && !(b[*p] == b':' && b.get(*p + 1).is_none_or(|c| *c == b' ' || *c == b',')) {
                *p += 1;
            }
            scalar(std::str::from_utf8(&b[s..*p]).unwrap_or(""), no)
        }
    }
}

// ================================================================ controlli

#[derive(Debug, Clone, PartialEq)]
pub struct Diag {
    pub level: &'static str, // "errore" | "avviso" | "info"
    pub line: usize,
    pub msg: String,
}

fn d(level: &'static str, line: usize, msg: impl Into<String>) -> Diag {
    Diag { level, line, msg: msg.into() }
}

const WORKLOADS: &[&str] = &["Deployment", "StatefulSet", "DaemonSet", "Job", "ReplicaSet"];

fn check_k8s(doc: &Y, start: usize, out: &mut Vec<Diag>) -> String {
    let kind = doc.get("kind").and_then(Y::str).unwrap_or("").to_string();
    let at = |k: &str| doc.line_of(k).unwrap_or(start);
    if doc.get("apiVersion").and_then(Y::str).is_none() {
        out.push(d("errore", start, format!("{kind}: manca «apiVersion»")));
    }
    if kind.is_empty() {
        out.push(d("errore", start, "manca «kind»"));
        return kind;
    }
    if !kind.ends_with("List") && doc.path(&["metadata", "name"]).and_then(Y::str).is_none() {
        out.push(d("errore", at("metadata"), format!("{kind}: manca «metadata.name»")));
    }
    if WORKLOADS.contains(&kind.as_str()) {
        let tpl = doc.path(&["spec", "template"]);
        let containers = tpl.and_then(|t| t.path(&["spec", "containers"]));
        match containers {
            Some(Y::Seq(cs)) if !cs.is_empty() => {
                for c in cs {
                    let name = c.get("name").and_then(Y::str).unwrap_or("?");
                    let line = c.line_of("name").or(c.line_of("image")).unwrap_or(start);
                    match c.get("image").and_then(Y::str) {
                        None => out.push(d("errore", line, format!("contenitore «{name}»: manca «image»"))),
                        Some(img) => {
                            let tag = img.rsplit('/').next().unwrap_or(img);
                            if !tag.contains(':') && !img.contains('@') || tag.ends_with(":latest") {
                                out.push(d("avviso", c.line_of("image").unwrap_or(line), format!("contenitore «{name}»: immagine «{img}» senza versione fissa (latest): i rilasci non sono riproducibili")));
                            }
                        }
                    }
                    if c.path(&["resources", "limits"]).is_none() {
                        out.push(d("avviso", line, format!("contenitore «{name}»: nessun limite di risorse (resources.limits)")));
                    }
                }
            }
            _ => out.push(d("errore", at("spec"), format!("{kind}: manca «spec.template.spec.containers»"))),
        }
        if kind != "Job" {
            let sel = doc.path(&["spec", "selector", "matchLabels"]);
            let labels = tpl.and_then(|t| t.path(&["metadata", "labels"]));
            match (sel, labels) {
                (Some(Y::Map(s)), Some(l)) => {
                    for (k, line, v) in s {
                        if l.get(k) != Some(v) {
                            out.push(d("errore", *line, format!("il selettore «{k}» non corrisponde alle etichette del modello: i pod non verrebbero gestiti")));
                        }
                    }
                }
                (None, _) => out.push(d("errore", at("spec"), format!("{kind}: manca «spec.selector.matchLabels»"))),
                _ => out.push(d("errore", at("spec"), format!("{kind}: il modello non ha etichette (spec.template.metadata.labels)"))),
            }
        }
    }
    if kind == "Service" && !matches!(doc.path(&["spec", "ports"]), Some(Y::Seq(p)) if !p.is_empty()) && doc.path(&["spec", "type"]).and_then(Y::str) != Some("ExternalName") {
        out.push(d("errore", at("spec"), "Service: manca «spec.ports»"));
    }
    if kind == "Application" && doc.get("apiVersion").and_then(Y::str).is_some_and(|v| v.starts_with("argoproj.io/")) {
        let spec = doc.get("spec");
        let has_src = spec.and_then(|s| s.path(&["source", "repoURL"]).or(s.get("sources")));
        if has_src.is_none() {
            out.push(d("errore", at("spec"), "Application di Argo CD: manca «spec.source.repoURL»"));
        }
        if spec.and_then(|s| s.get("destination")).is_none() {
            out.push(d("errore", at("spec"), "Application di Argo CD: manca «spec.destination»"));
        }
        if spec.and_then(|s| s.path(&["syncPolicy", "automated"])).is_some() {
            out.push(d("info", at("spec"), "Application con sincronizzazione automatica (syncPolicy.automated): Argo CD applica da solo ogni modifica"));
        }
    }
    kind
}

fn check_compose(doc: &Y, out: &mut Vec<Diag>) {
    let Some(Y::Map(services)) = doc.get("services") else {
        out.push(d("errore", doc.line_of("services").unwrap_or(1), "Compose: «services» deve contenere almeno un servizio"));
        return;
    };
    let names: Vec<&str> = services.iter().map(|(k, _, _)| k.as_str()).collect();
    for (name, line, s) in services {
        if s.get("image").is_none() && s.get("build").is_none() {
            out.push(d("errore", *line, format!("servizio «{name}»: serve «image» oppure «build»")));
        }
        if let Some(img) = s.get("image").and_then(Y::str) {
            if !img.rsplit('/').next().unwrap_or(img).contains(':') || img.ends_with(":latest") {
                out.push(d("avviso", s.line_of("image").unwrap_or(*line), format!("servizio «{name}»: immagine «{img}» senza versione fissa")));
            }
        }
        if let Some(Y::Seq(ports)) = s.get("ports") {
            for p in ports {
                if let Y::Str(p) = p {
                    let ok = p.split(['/']).next().unwrap_or("").split(':').all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit() || c == '.' || c == '-'));
                    if !ok {
                        out.push(d("errore", s.line_of("ports").unwrap_or(*line), format!("servizio «{name}»: porta «{p}» non valida (es. \"8080:80\")")));
                    }
                }
            }
        }
        let deps: Vec<&str> = match s.get("depends_on") {
            Some(Y::Seq(v)) => v.iter().filter_map(Y::str).collect(),
            Some(Y::Map(m)) => m.iter().map(|(k, _, _)| k.as_str()).collect(),
            _ => Vec::new(),
        };
        for dep in deps {
            if !names.contains(&dep) {
                out.push(d("errore", s.line_of("depends_on").unwrap_or(*line), format!("servizio «{name}»: dipende da «{dep}», che non esiste")));
            }
        }
    }
}

/// Controlla un file di configurazione: (tipo riconosciuto, diagnostica).
pub fn check_text(name: &str, text: &str) -> (String, Vec<Diag>) {
    let lower = name.to_ascii_lowercase();
    let mut out = Vec::new();
    if lower.ends_with(".json") {
        return match json::parse(text) {
            Ok(_) => ("JSON".into(), out),
            Err(e) => ("JSON".into(), vec![d("errore", 0, format!("JSON non valido: {e}"))]),
        };
    }
    let docs = match parse_yaml(text) {
        Ok(v) => v,
        Err(e) => {
            let line = e.strip_prefix("riga ").and_then(|r| r.split(':').next()).and_then(|n| n.parse().ok()).unwrap_or(0);
            return ("YAML".into(), vec![d("errore", line, e)]);
        }
    };
    let is_compose = lower.contains("compose") || docs.iter().any(|(_, y)| y.get("services").is_some() && y.get("kind").is_none());
    let mut kinds = Vec::new();
    for (start, doc) in &docs {
        if is_compose {
            check_compose(doc, &mut out);
        } else if doc.get("kind").is_some() || doc.get("apiVersion").is_some() {
            kinds.push(check_k8s(doc, *start, &mut out));
        }
    }
    let kind = if is_compose {
        "Docker Compose".to_string()
    } else if !kinds.is_empty() {
        kinds.dedup();
        format!("Kubernetes ({})", kinds.join(", "))
    } else {
        "YAML".to_string()
    };
    (kind, out)
}

fn diags_json(v: &[Diag]) -> String {
    let items: Vec<String> = v
        .iter()
        .map(|x| format!(r#"{{"level":"{}","line":{},"msg":{}}}"#, x.level, x.line, json_str(&x.msg)))
        .collect();
    format!("[{}]", items.join(","))
}

const SKIP_DIRS: &[&str] = &[".git", "node_modules", "target", ".klyvcode", ".klyvcode-snapshots", "venv", ".venv", "dist", "build", "__pycache__"];

fn scan(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 8 || out.len() >= 400 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        if p.is_dir() {
            if !SKIP_DIRS.contains(&n.as_str()) {
                scan(&p, out, depth + 1);
            }
        } else if (n.ends_with(".yaml") || n.ends_with(".yml") || (n.ends_with(".json") && !n.ends_with("-lock.json") && n != "package-lock.json"))
            && e.metadata().map(|m| m.len() < 2 << 20).unwrap_or(false)
        {
            out.push(p);
        }
    }
}

fn compose_deep(path: &Path) -> Option<Diag> {
    let docker = klyvcode_run::find_working("docker")?;
    let o = Command::new(docker)
        .args(["compose", "-f"])
        .arg(path)
        .args(["config", "-q"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if o.status.success() {
        return Some(d("info", 0, "docker compose config: nessun errore"));
    }
    let err = String::from_utf8_lossy(&o.stderr);
    if err.contains("is not a docker command") || err.contains("unknown command") {
        return None; // Docker senza il plugin Compose
    }
    Some(d("errore", 0, format!("docker compose config: {}", err.trim())))
}

// =============================================================== cronologia

fn repo_of(path: &Path) -> Result<(klyvcode_git::Repo, String), String> {
    let dir = path.parent().ok_or("percorso non valido")?;
    let repo = klyvcode_git::Repo::open(dir);
    let top = PathBuf::from(repo.toplevel().map_err(|e| format!("non è in una repository Git: {e}"))?);
    let canon = path.canonicalize().map_err(|e| e.to_string())?;
    let rel = canon
        .strip_prefix(top.canonicalize().map_err(|e| e.to_string())?)
        .map_err(|_| "il file non è dentro la repository")?
        .to_string_lossy()
        .replace('\\', "/");
    Ok((klyvcode_git::Repo::open(&top), rel))
}

fn diff_json(old: &str, new: &str) -> String {
    let rows: Vec<String> = klyvcode_diff::diff_lines(old, new)
        .iter()
        .map(|op| match op {
            klyvcode_diff::Op::Equal(l) => format!("[\" \",{}]", json_str(l)),
            klyvcode_diff::Op::Delete(l) => format!("[\"-\",{}]", json_str(l)),
            klyvcode_diff::Op::Insert(l) => format!("[\"+\",{}]", json_str(l)),
        })
        .collect();
    format!("[{}]", rows.join(","))
}

// ================================================================== Argo CD

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conn {
    pub server: String,
    pub insecure: bool,
}

static SESSION_TOKEN: Mutex<Option<String>> = Mutex::new(None);

fn cfg_dir() -> Result<PathBuf, String> {
    let d = crate::store::dir().ok_or("cartella delle impostazioni non trovata")?;
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    Ok(d)
}

fn load_conn() -> Conn {
    let Some(t) = cfg_dir().ok().and_then(|d| std::fs::read_to_string(d.join("devops-argo.json")).ok()) else {
        return Conn::default();
    };
    let j = json::parse(&t).unwrap_or(Json::Null);
    Conn {
        server: j.get("server").and_then(Json::as_str).unwrap_or("").to_string(),
        insecure: j.get("insecure").and_then(Json::as_bool).unwrap_or(false),
    }
}

/// Indirizzo del server: solo https, niente credenziali o percorsi strani nell'indirizzo.
pub fn valid_server(s: &str) -> Result<String, String> {
    let s = s.trim().trim_end_matches('/');
    let rest = s.strip_prefix("https://").ok_or("l'indirizzo di Argo CD deve iniziare con https://")?;
    if rest.is_empty() || rest.contains('@') || rest.contains(char::is_whitespace) || rest.contains(['?', '#']) {
        return Err("indirizzo di Argo CD non valido".into());
    }
    Ok(s.to_string())
}

fn token() -> Result<String, String> {
    if let Some(t) = SESSION_TOKEN.lock().unwrap().clone() {
        return Ok(t);
    }
    let b = std::fs::read(cfg_dir()?.join("devops-argo-token.bin")).map_err(|_| "nessun token di Argo CD: inseriscilo nella connessione")?;
    let t = crate::edu::net::protect::open(&b).map_err(|e| format!("token non leggibile: {e}"))?;
    String::from_utf8(t).map_err(|_| "token non valido".into())
}

/// Nome di applicazione accettato da Argo CD (anche «progetto/nome» non serve qui).
fn valid_app(n: &str) -> Result<&str, String> {
    if !n.is_empty() && n.len() <= 253 && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_')) {
        Ok(n)
    } else {
        Err(format!("nome di applicazione non valido: «{n}»"))
    }
}

/// Trasporto verso Argo CD (sostituibile nei test).
pub trait Http {
    fn call(&self, method: &str, url: &str, token: &str, body: Option<&str>, insecure: bool) -> Result<String, String>;
}

pub struct Curl;

impl Http for Curl {
    fn call(&self, method: &str, url: &str, token: &str, body: Option<&str>, insecure: bool) -> Result<String, String> {
        let mut c = Command::new("curl");
        c.args(["--silent", "--show-error", "--proto", "=https", "--max-time", "60", "-X", method, "-H", "@-", "-H", "Accept: application/json", "-w", "\n%{http_code}"]);
        if insecure {
            c.arg("--insecure");
        }
        if let Some(b) = body {
            c.args(["-H", "Content-Type: application/json", "--data-raw", b]);
        }
        c.arg("--url").arg(url).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        let mut ch = c.spawn().map_err(|e| format!("curl non disponibile: {e}"))?;
        // il token va a curl dallo standard input, mai sulla riga di comando
        ch.stdin.take().unwrap().write_all(format!("Authorization: Bearer {token}\n").as_bytes()).map_err(|e| e.to_string())?;
        let o = ch.wait_with_output().map_err(|e| e.to_string())?;
        if !o.status.success() {
            return Err(format!("Argo CD non raggiungibile: {}", String::from_utf8_lossy(&o.stderr).trim()));
        }
        let text = String::from_utf8_lossy(&o.stdout).into_owned();
        let (body, code) = text.rsplit_once('\n').unwrap_or((&text, "0"));
        match code.trim() {
            c if c.starts_with('2') => Ok(body.to_string()),
            "401" | "403" => Err("Argo CD rifiuta il token (scaduto o senza permessi)".into()),
            "404" => Err("Argo CD: risorsa non trovata".into()),
            c => {
                let msg = json::parse(body).ok().and_then(|j| j.get("message").and_then(Json::as_str).map(str::to_string)).unwrap_or_default();
                Err(format!("Argo CD ha risposto {c}{}", if msg.is_empty() { String::new() } else { format!(": {msg}") }))
            }
        }
    }
}

fn s(j: &Json, path: &[&str]) -> String {
    path.iter().try_fold(j, |j, k| j.get(k)).and_then(Json::as_str).unwrap_or("").to_string()
}

/// JSON rientrato, una chiave per riga (per confrontare gli stati riga per riga).
fn pretty(j: &Json, ind: usize) -> String {
    let pad = "  ".repeat(ind + 1);
    let end = "  ".repeat(ind);
    match j {
        Json::Arr(a) if !a.is_empty() => format!("[\n{}\n{end}]", a.iter().map(|v| format!("{pad}{}", pretty(v, ind + 1))).collect::<Vec<_>>().join(",\n")),
        Json::Obj(o) if !o.is_empty() => format!("{{\n{}\n{end}}}", o.iter().map(|(k, v)| format!("{pad}{}: {}", json_str(k), pretty(v, ind + 1))).collect::<Vec<_>>().join(",\n")),
        other => other.dump(),
    }
}

/// Elenco delle applicazioni: nome, progetto, stato di sincronizzazione e salute, sorgente.
pub fn apps_json(body: &str) -> Result<String, String> {
    let j = json::parse(body).map_err(|_| "risposta di Argo CD non valida")?;
    let items = j.get("items").and_then(Json::as_array).unwrap_or(&[]);
    let rows: Vec<String> = items
        .iter()
        .map(|a| {
            let auto = a.get("spec").and_then(|s| s.get("syncPolicy")).and_then(|p| p.get("automated")).is_some();
            format!(
                r#"{{"name":{},"project":{},"sync":{},"health":{},"repo":{},"path":{},"revision":{},"dest":{},"auto":{auto},"message":{}}}"#,
                json_str(&s(a, &["metadata", "name"])),
                json_str(&s(a, &["spec", "project"])),
                json_str(&s(a, &["status", "sync", "status"])),
                json_str(&s(a, &["status", "health", "status"])),
                json_str(&s(a, &["spec", "source", "repoURL"])),
                json_str(&s(a, &["spec", "source", "path"])),
                json_str(&s(a, &["status", "sync", "revision"])),
                json_str(&format!("{}/{}", s(a, &["spec", "destination", "server"]), s(a, &["spec", "destination", "namespace"]))),
                json_str(&s(a, &["status", "operationState", "message"]))
            )
        })
        .collect();
    Ok(format!("[{}]", rows.join(",")))
}

/// Differenze tra stato desiderato (Git) e stato reale (cluster) per risorsa.
pub fn drift_json(body: &str) -> Result<String, String> {
    let j = json::parse(body).map_err(|_| "risposta di Argo CD non valida")?;
    let items = j.get("items").and_then(Json::as_array).unwrap_or(&[]);
    let pretty = |raw: &str| match json::parse(raw) {
        Ok(v) => pretty(&v, 0),
        Err(_) => raw.to_string(),
    };
    let rows: Vec<String> = items
        .iter()
        .filter_map(|r| {
            let (target, live) = (pretty(&s(r, &["targetState"])), pretty(&s(r, &["liveState"])));
            let (target, live) = (if target == "null" { String::new() } else { target }, if live == "null" { String::new() } else { live });
            if target == live {
                return None; // nessuna differenza
            }
            let state = if live.is_empty() { "manca nel cluster" } else if target.is_empty() { "solo nel cluster" } else { "diverso" };
            Some(format!(
                r#"{{"kind":{},"name":{},"namespace":{},"state":"{state}","diff":{}}}"#,
                json_str(&s(r, &["kind"])),
                json_str(&s(r, &["name"])),
                json_str(&s(r, &["namespace"])),
                diff_json(&live, &target)
            ))
        })
        .collect();
    Ok(format!("[{}]", rows.join(",")))
}

/// Cronologia delle sincronizzazioni (per il rollback).
pub fn history_json(body: &str) -> Result<String, String> {
    let j = json::parse(body).map_err(|_| "risposta di Argo CD non valida")?;
    let hist = j.get("status").and_then(|s| s.get("history")).and_then(Json::as_array).unwrap_or(&[]);
    let rows: Vec<String> = hist
        .iter()
        .rev()
        .map(|h| {
            format!(
                r#"{{"id":{},"revision":{},"deployedAt":{},"source":{}}}"#,
                h.get("id").and_then(Json::as_f64).unwrap_or(0.0) as i64,
                json_str(&s(h, &["revision"])),
                json_str(&s(h, &["deployedAt"])),
                json_str(&s(h, &["source", "repoURL"]))
            )
        })
        .collect();
    let conds: Vec<String> = j
        .get("status")
        .and_then(|s| s.get("conditions"))
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .map(|c| format!("{}: {}", s(c, &["type"]), s(c, &["message"])))
        .map(|t| json_str(&t))
        .collect();
    Ok(format!(r#"{{"history":[{}],"conditions":[{}]}}"#, rows.join(","), conds.join(",")))
}

fn log_activity(what: &str, app: &str, outcome: &str) {
    if let Ok(d) = cfg_dir() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("devops-attivita.log")) {
            let clean = |t: &str| t.replace(['\t', '\n', '\r'], " ");
            let _ = writeln!(f, "{}\t{}\t{}\t{}", crate::store::now_ms(), clean(what), clean(app), clean(outcome));
        }
    }
}

fn activity_json() -> String {
    let text = cfg_dir().ok().and_then(|d| std::fs::read_to_string(d.join("devops-attivita.log")).ok()).unwrap_or_default();
    let rows: Vec<String> = text
        .lines()
        .rev()
        .take(100)
        .filter_map(|l| {
            let p: Vec<&str> = l.splitn(4, '\t').collect();
            (p.len() == 4).then(|| format!(r#"{{"ms":{},"what":{},"app":{},"outcome":{}}}"#, p[0].parse::<u128>().unwrap_or(0), json_str(p[1]), json_str(p[2]), json_str(p[3])))
        })
        .collect();
    format!("[{}]", rows.join(","))
}

/// Le chiamate ad Argo CD, con un trasporto sostituibile.
pub fn argo(name: &str, p: &Params, http: &dyn Http, conn: &Conn, tok: &str) -> Result<String, String> {
    let arg = |k: &str| p.get(k).map(String::as_str).unwrap_or("");
    let base = valid_server(&conn.server)?;
    let call = |m: &str, path: &str, body: Option<&str>| http.call(m, &format!("{base}/api/v1/{path}"), tok, body, conn.insecure);
    match name {
        "devops_argo_apps" => apps_json(&call("GET", "applications", None)?),
        "devops_argo_drift" => drift_json(&call("GET", &format!("applications/{}/managed-resources", valid_app(arg("app"))?), None)?),
        "devops_argo_history" => history_json(&call("GET", &format!("applications/{}", valid_app(arg("app"))?), None)?),
        "devops_argo_sync" => {
            let app = valid_app(arg("app"))?;
            let dry = arg("dry") == "1";
            if !dry && arg("confirm") != "1" {
                return Err("serve la tua conferma: la sincronizzazione applica le modifiche al cluster".into());
            }
            // prune sempre spento: KlyvCode non cancella risorse dal cluster
            let body = format!(r#"{{"dryRun":{dry},"prune":false}}"#);
            let r = call("POST", &format!("applications/{app}/sync"), Some(&body));
            if !dry {
                log_activity("sincronizzazione", app, if r.is_ok() { "avviata" } else { "non riuscita" });
            }
            r.map(|_| format!(r#"{{"ok":true,"dry":{dry}}}"#))
        }
        "devops_argo_rollback" => {
            let app = valid_app(arg("app"))?;
            let id: i64 = arg("id").parse().map_err(|_| "revisione non valida")?;
            if arg("confirm") != "1" {
                return Err("serve la tua conferma: il rollback riporta il cluster a una versione precedente".into());
            }
            let r = call("POST", &format!("applications/{app}/rollback"), Some(&format!(r#"{{"id":{id},"prune":false}}"#)));
            log_activity(&format!("rollback alla revisione {id}"), app, if r.is_ok() { "avviato" } else { "non riuscito" });
            r.map(|_| r#"{"ok":true}"#.to_string())
        }
        _ => Err(format!("comando sconosciuto: {name}")),
    }
}

// ====================================================================== API

pub fn api(name: &str, p: &Params) -> Option<Res> {
    if !name.starts_with("devops_") {
        return None;
    }
    let arg = |k: &str| p.get(k).map(String::as_str).unwrap_or("");
    let r: Result<String, String> = (|| match name {
        "devops_scan" => {
            let dir = Path::new(arg("dir"));
            if !dir.is_dir() {
                return Err(format!("{}: cartella non trovata", dir.display()));
            }
            let mut files = Vec::new();
            scan(dir, &mut files, 0);
            let rows: Vec<String> = files
                .iter()
                .filter_map(|f| {
                    let text = std::fs::read_to_string(f).ok()?;
                    let name = f.file_name()?.to_string_lossy().into_owned();
                    let (kind, diags) = check_text(&name, &text);
                    Some(format!(
                        r#"{{"path":{},"kind":{},"diags":{}}}"#,
                        json_str(&f.to_string_lossy()),
                        json_str(&kind),
                        diags_json(&diags)
                    ))
                })
                .collect();
            Ok(format!("[{}]", rows.join(",")))
        }
        "devops_check" => {
            let path = Path::new(arg("path"));
            let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let (kind, mut diags) = check_text(&name, &text);
            if kind == "Docker Compose" && arg("deep") == "1" {
                diags.extend(compose_deep(path));
            }
            Ok(format!(r#"{{"kind":{},"diags":{}}}"#, json_str(&kind), diags_json(&diags)))
        }
        "devops_history" => {
            let (repo, rel) = repo_of(Path::new(arg("path")))?;
            let log = repo.log_path(&rel, 50).map_err(|e| e.to_string())?;
            let rows: Vec<String> = log
                .iter()
                .map(|(h, t, m)| format!(r#"{{"rev":{},"time":{t},"msg":{}}}"#, json_str(h), json_str(m)))
                .collect();
            Ok(format!("[{}]", rows.join(",")))
        }
        "devops_compare" => {
            let path = Path::new(arg("path"));
            let (repo, rel) = repo_of(path)?;
            let old = repo.show(arg("rev"), &rel).map_err(|e| e.to_string())?;
            let cur = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
            Ok(diff_json(&old, &cur))
        }
        "devops_restore" => {
            let path = Path::new(arg("path"));
            if arg("confirm") != "1" {
                return Err("serve la tua conferma: il file torna alla versione scelta".into());
            }
            let (repo, rel) = repo_of(path)?;
            let old = repo.show(arg("rev"), &rel).map_err(|e| e.to_string())?;
            // verifica prima del ripristino: la versione scelta deve essere valida
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let (_, diags) = check_text(&name, &old);
            if diags.iter().any(|x| x.level == "errore") && arg("force") != "1" {
                return Err(format!("la versione scelta ha errori ({}): ripristino annullato", diags.iter().find(|x| x.level == "errore").map(|x| x.msg.as_str()).unwrap_or("")));
            }
            // copia della versione attuale accanto al file, poi la scrittura
            let backup = path.with_extension(format!("{}.prima-del-ripristino", path.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default()));
            std::fs::copy(path, &backup).map_err(|e| format!("copia di sicurezza non riuscita: {e}"))?;
            std::fs::write(path, old).map_err(|e| e.to_string())?;
            log_activity("ripristino", &rel, &format!("revisione {}", arg("rev")));
            Ok(format!(r#"{{"backup":{}}}"#, json_str(&backup.to_string_lossy())))
        }
        "devops_activity" => Ok(activity_json()),
        "devops_argo_get" => {
            let c = load_conn();
            let has = SESSION_TOKEN.lock().unwrap().is_some() || cfg_dir().map(|d| d.join("devops-argo-token.bin").is_file()).unwrap_or(false);
            Ok(format!(r#"{{"server":{},"insecure":{},"token":{has},"can_save":{}}}"#, json_str(&c.server), c.insecure, cfg!(windows)))
        }
        "devops_argo_set" => {
            let server = valid_server(arg("server"))?;
            let insecure = arg("insecure") == "1";
            let d = cfg_dir()?;
            std::fs::write(d.join("devops-argo.json"), format!(r#"{{"server":{},"insecure":{insecure}}}"#, json_str(&server))).map_err(|e| e.to_string())?;
            let tok = arg("token").trim();
            if !tok.is_empty() {
                if tok.contains(char::is_whitespace) || tok.len() > 8192 {
                    return Err("token non valido".into());
                }
                if arg("save") == "1" {
                    let sealed = crate::edu::net::protect::seal(tok.as_bytes()).map_err(|_| "salvare il token cifrato è possibile solo su Windows (DPAPI): qui resta solo per questa sessione")?;
                    std::fs::write(d.join("devops-argo-token.bin"), sealed).map_err(|e| e.to_string())?;
                    *SESSION_TOKEN.lock().unwrap() = None;
                } else {
                    *SESSION_TOKEN.lock().unwrap() = Some(tok.to_string());
                }
            }
            log_activity("connessione", &server, "salvata");
            Ok(r#"{"ok":true}"#.into())
        }
        "devops_argo_forget" => {
            *SESSION_TOKEN.lock().unwrap() = None;
            let _ = std::fs::remove_file(cfg_dir()?.join("devops-argo-token.bin"));
            log_activity("connessione", "token", "dimenticato");
            Ok(r#"{"ok":true}"#.into())
        }
        n if n.starts_with("devops_argo_") => argo(n, p, &Curl, &load_conn(), &token()?),
        _ => Err(format!("comando sconosciuto: {name}")),
    })();
    Some(r.map(|text| Reply { text }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn yaml_reads_the_kubernetes_and_compose_subset() {
        let src = "# commento\napiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: web # nome\n  labels: {app: web, tier: \"front\"}\nspec:\n  replicas: 2\n  selector:\n    matchLabels:\n      app: web\n  template:\n    metadata:\n      labels:\n        app: web\n    spec:\n      containers:\n      - name: web\n        image: nginx:1.27\n        args: [\"-g\", 'daemon off;']\n        command:\n          - sh\n        env:\n        - name: A\n          value: |\n            riga 1\n            riga 2\n---\nkind: Service\n";
        let docs = parse_yaml(src).unwrap();
        assert_eq!(docs.len(), 2);
        let d = &docs[0].1;
        assert_eq!(d.path(&["metadata", "name"]).and_then(Y::str), Some("web"));
        assert_eq!(d.path(&["metadata", "labels", "tier"]).and_then(Y::str), Some("front"));
        assert_eq!(d.line_of("spec"), Some(7));
        let c = match d.path(&["spec", "template", "spec", "containers"]) {
            Some(Y::Seq(v)) => &v[0],
            other => panic!("{other:?}"),
        };
        assert_eq!(c.get("image").and_then(Y::str), Some("nginx:1.27"));
        assert_eq!(c.get("args"), Some(&Y::Seq(vec![Y::Str("-g".into()), Y::Str("daemon off;".into())])));
        assert_eq!(c.get("command"), Some(&Y::Seq(vec![Y::Str("sh".into())])));
        let env = match c.get("env") {
            Some(Y::Seq(v)) => &v[0],
            _ => panic!(),
        };
        assert_eq!(env.get("value").and_then(Y::str), Some("riga 1\nriga 2"));
        assert_eq!(docs[1].0, 29);
        // errori con la riga
        assert!(parse_yaml("a: 1\na: 2\n").unwrap_err().contains("riga 2"));
        assert!(parse_yaml("a:\n\tb: 1\n").unwrap_err().contains("tabulazione"));
        assert!(parse_yaml("a: [1, 2\n").unwrap_err().contains("non chiusa"));
        assert!(parse_yaml("a: 1\n   b: 2\n").unwrap_err().contains("riga 2"));
        assert!(parse_yaml("a: \"aperte\n").unwrap_err().contains("virgolette"));
        assert_eq!(parse_yaml("url: http://x:80/a # c\n").unwrap()[0].1.get("url").and_then(Y::str), Some("http://x:80/a"));
    }

    #[test]
    fn kubernetes_compose_and_argo_checks_find_real_mistakes() {
        let bad = "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: api\nspec:\n  selector:\n    matchLabels:\n      app: api\n  template:\n    metadata:\n      labels:\n        app: apii\n    spec:\n      containers:\n      - name: api\n        image: myrepo/api\n";
        let (kind, ds) = check_text("deploy.yaml", bad);
        assert_eq!(kind, "Kubernetes (Deployment)");
        assert!(ds.iter().any(|x| x.level == "errore" && x.line == 8 && x.msg.contains("selettore")), "{ds:?}");
        assert!(ds.iter().any(|x| x.level == "avviso" && x.line == 16 && x.msg.contains("versione fissa")), "{ds:?}");
        assert!(ds.iter().any(|x| x.msg.contains("limite di risorse")));
        let good = "apiVersion: v1\nkind: Service\nmetadata:\n  name: s\nspec:\n  ports:\n  - port: 80\n";
        assert!(check_text("s.yml", good).1.is_empty());
        assert!(check_text("x.yml", "kind: Pod\n").1.iter().any(|x| x.msg.contains("apiVersion")));
        let compose = "services:\n  web:\n    image: nginx\n    ports:\n      - \"8080:80\"\n      - \"80x\"\n    depends_on: [db, cache]\n  db:\n    build: .\n  vuoto: {}\n";
        let (kind, ds) = check_text("docker-compose.yml", compose);
        assert_eq!(kind, "Docker Compose");
        assert!(ds.iter().any(|x| x.msg.contains("«80x»")));
        assert!(ds.iter().any(|x| x.msg.contains("«cache»")));
        assert!(ds.iter().any(|x| x.msg.contains("«vuoto»") && x.msg.contains("image")));
        assert!(!ds.iter().any(|x| x.msg.contains("«db»")));
        let app = "apiVersion: argoproj.io/v1alpha1\nkind: Application\nmetadata:\n  name: guestbook\nspec:\n  source:\n    repoURL: https://github.com/argoproj/argocd-example-apps\n  syncPolicy:\n    automated: {}\n";
        let ds = check_text("app.yaml", app).1;
        assert!(ds.iter().any(|x| x.msg.contains("destination")));
        assert!(ds.iter().any(|x| x.level == "info" && x.msg.contains("automatica")));
        assert_eq!(check_text("a.json", "{\"a\": [1,]}").1[0].level, "errore");
        assert!(check_text("a.json", "{\"a\": [1]}").1.is_empty());
    }

    #[test]
    fn config_history_compare_and_restore_use_git_and_keep_a_backup() {
        if klyvcode_run::find_working("git").is_none() {
            return;
        }
        let d = std::env::temp_dir().join(format!("kc_devops_git_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let g = |a: &[&str]| assert!(Command::new("git").args(a).current_dir(&d).output().unwrap().status.success());
        g(&["init", "-q"]);
        g(&["config", "user.email", "t@t"]);
        g(&["config", "user.name", "t"]);
        let f = d.join("compose.yml");
        std::fs::write(&f, "services:\n  web:\n    image: nginx:1.25\n").unwrap();
        g(&["add", "."]);
        g(&["commit", "-qm", "prima"]);
        std::fs::write(&f, "services:\n  web:\n    image: nginx:1.27\n").unwrap();
        g(&["commit", "-qam", "seconda"]);
        std::fs::write(&f, "services: [rotto\n").unwrap();
        let call = |n: &str, kv: &[(&str, &str)]| {
            let p: Params = kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            api(n, &p).unwrap()
        };
        let fp = f.to_str().unwrap();
        let h = json::parse(&call("devops_history", &[("path", fp)]).unwrap().text).unwrap();
        let revs = h.as_array().unwrap();
        assert_eq!(revs.len(), 2);
        let first = revs[1].get("rev").and_then(Json::as_str).unwrap().to_string();
        let diff = call("devops_compare", &[("path", fp), ("rev", &first)]).unwrap().text;
        assert!(diff.contains(r#"["-","    image: nginx:1.25"]"#) && diff.contains(r#"["+","services: [rotto"]"#), "{diff}");
        assert!(call("devops_restore", &[("path", fp), ("rev", &first)]).is_err(), "senza conferma no");
        call("devops_restore", &[("path", fp), ("rev", &first), ("confirm", "1")]).unwrap();
        assert!(std::fs::read_to_string(&f).unwrap().contains("nginx:1.25"));
        assert_eq!(std::fs::read_to_string(d.join("compose.yml.prima-del-ripristino")).unwrap(), "services: [rotto\n");
        let scan = call("devops_scan", &[("dir", d.to_str().unwrap())]).unwrap().text;
        assert!(scan.contains("Docker Compose") && !scan.contains(".git"), "{scan}");
        let _ = std::fs::remove_dir_all(&d);
    }

    struct Fake {
        calls: RefCell<Vec<(String, String, Option<String>)>>,
        reply: String,
    }
    impl Http for Fake {
        fn call(&self, m: &str, url: &str, tok: &str, body: Option<&str>, _: bool) -> Result<String, String> {
            assert_eq!(tok, "segreto");
            self.calls.borrow_mut().push((m.into(), url.into(), body.map(str::to_string)));
            Ok(self.reply.clone())
        }
    }

    #[test]
    fn argo_cd_calls_use_the_official_api_and_never_act_without_confirmation() {
        let conn = Conn { server: "https://argocd.esempio.it/".into(), insecure: false };
        let p = |kv: &[(&str, &str)]| -> Params { kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
        let apps = r#"{"items":[{"metadata":{"name":"guestbook"},"spec":{"project":"default","source":{"repoURL":"https://github.com/argoproj/argocd-example-apps","path":"guestbook"},"destination":{"server":"https://kubernetes.default.svc","namespace":"default"},"syncPolicy":{"automated":{}}},"status":{"sync":{"status":"OutOfSync","revision":"abc"},"health":{"status":"Healthy"}}}]}"#;
        let f = Fake { calls: RefCell::new(vec![]), reply: apps.into() };
        let out = json::parse(&argo("devops_argo_apps", &p(&[]), &f, &conn, "segreto").unwrap()).unwrap();
        let a = &out.as_array().unwrap()[0];
        assert_eq!(a.get("sync").and_then(Json::as_str), Some("OutOfSync"));
        assert_eq!(a.get("auto").and_then(Json::as_bool), Some(true));
        assert_eq!(f.calls.borrow()[0].1, "https://argocd.esempio.it/api/v1/applications");
        // sincronizzazione: senza conferma niente chiamata; la prova a secco non serve conferma
        assert!(argo("devops_argo_sync", &p(&[("app", "guestbook")]), &f, &conn, "segreto").is_err());
        assert_eq!(f.calls.borrow().len(), 1);
        argo("devops_argo_sync", &p(&[("app", "guestbook"), ("dry", "1")]), &f, &conn, "segreto").unwrap();
        let last = f.calls.borrow().last().cloned().unwrap();
        assert_eq!((last.0.as_str(), last.2.as_deref()), ("POST", Some(r#"{"dryRun":true,"prune":false}"#)));
        assert!(last.1.ends_with("/api/v1/applications/guestbook/sync"));
        assert!(argo("devops_argo_drift", &p(&[("app", "../x")]), &f, &conn, "segreto").is_err());
        assert!(argo("devops_argo_rollback", &p(&[("app", "guestbook"), ("id", "3")]), &f, &conn, "segreto").is_err());
        // differenze: solo le risorse che non coincidono
        let mr = r#"{"items":[{"kind":"Deployment","name":"web","namespace":"default","targetState":"{\"spec\":{\"replicas\":3}}","liveState":"{\"spec\":{\"replicas\":1}}"},{"kind":"Service","name":"web","targetState":"{\"a\":1}","liveState":"{\"a\":1}"},{"kind":"ConfigMap","name":"nuova","targetState":"{\"a\":1}","liveState":"null"}]}"#;
        let dr = json::parse(&drift_json(mr).unwrap()).unwrap();
        let dr = dr.as_array().unwrap();
        assert_eq!(dr.len(), 2);
        assert_eq!(dr[0].get("state").and_then(Json::as_str), Some("diverso"));
        assert_eq!(dr[1].get("state").and_then(Json::as_str), Some("manca nel cluster"));
        let h = r#"{"status":{"history":[{"id":1,"revision":"a1","deployedAt":"2026-12-01T10:00:00Z"},{"id":2,"revision":"b2","deployedAt":"2026-12-02T10:00:00Z"}],"conditions":[{"type":"SyncError","message":"x"}]}}"#;
        let hj = json::parse(&history_json(h).unwrap()).unwrap();
        assert_eq!(hj.get("history").unwrap().as_array().unwrap()[0].get("id").and_then(Json::as_f64), Some(2.0));
        assert!(valid_server("http://argocd").is_err() && valid_server("https://u:p@x").is_err() && valid_server("https://x.it/").is_ok());
    }
}

