//! Catalogo API (modulo facoltativo del Hub).
//!
//! L'elenco viene da public-apis (MIT, `apicat/LICENSE-public-apis.txt`): una copia è inclusa,
//! così il catalogo funziona anche senza rete; `apicat_update` scarica di nuovo l'elenco da una
//! sorgente configurabile, solo con `confirm=1`, e lo tiene in cache nella cartella delle
//! impostazioni. Ogni servizio elencato ha le proprie condizioni: la licenza dell'elenco non vale
//! per le API. Prezzi e limiti non sono nell'elenco e quindi non vengono mostrati come noti.
//!
//! Chiavi API: su Windows si salvano cifrate con DPAPI (`apikeys/NOME.bin`); altrove restano solo
//! in memoria per la sessione. Non tornano mai all'interfaccia: nelle richieste si scrive
//! `{{chiave:NOME}}` e `fill_keys` la sostituisce subito prima di passarla a curl (dallo standard
//! input, mai sulla riga di comando), così non finisce né nel codice né nella cronologia.

use crate::actions::{Params, Reply};
use crate::server::json_str;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

type Res = Result<Reply, String>;

const BUNDLED: &str = include_str!("apicat/public-apis-README.md");
const BUNDLED_SRC: &str = include_str!("apicat/SORGENTE.txt");
pub const DEFAULT_SOURCE: &str = "https://raw.githubusercontent.com/public-apis/public-apis/master/README.md";
const CACHE: &str = "apicat-cache.md";
static SESSION_KEYS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// Una riga dell'elenco: nome, indirizzo, descrizione, autenticazione, HTTPS, CORS, categoria.
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub url: String,
    pub desc: String,
    pub auth: String,
    pub https: String,
    pub cors: String,
    pub category: String,
}

fn clean(s: &str) -> String {
    s.replace("\\|", "|").replace('`', "").replace(['\t', '\r', '\n'], " ").trim().to_string()
}

/// Divide una riga di tabella Markdown sui `|` non preceduti da `\`.
fn cells(line: &str) -> Vec<String> {
    let (mut out, mut cur, mut esc) = (Vec::new(), String::new(), false);
    for c in line.trim().trim_start_matches('|').chars() {
        if c == '|' && !esc {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
        esc = c == '\\';
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// Legge il README di public-apis: sezioni `### Categoria` con tabelle
/// `| API | Description | Auth | HTTPS | CORS |`. Le altre tabelle (sponsor) vengono ignorate.
pub fn parse(md: &str) -> Vec<Entry> {
    let (mut out, mut cat, mut in_table) = (Vec::new(), String::new(), false);
    for line in md.lines() {
        if let Some(h) = line.strip_prefix("### ") {
            cat = h.trim().to_string();
            in_table = false;
        } else if line.trim_start_matches('|').trim_start().starts_with("API | Description | Auth | HTTPS | CORS") {
            // nel README l'intestazione compare sia con sia senza la «|» iniziale
            in_table = !cat.is_empty();
        } else if !line.starts_with('|') {
            if !line.trim().is_empty() {
                in_table = false;
            }
        } else if in_table && line.starts_with("| [") {
            let c = cells(line);
            if c.len() < 5 {
                continue;
            }
            let first = c[0].trim();
            let (Some(a), Some(b)) = (first.find("]("), first.rfind(')')) else { continue };
            if b <= a + 2 {
                continue;
            }
            let (name, url) = (clean(&first[1..a]), first[a + 2..b].trim().to_string());
            if name.is_empty() || !(url.starts_with("https://") || url.starts_with("http://")) {
                continue;
            }
            out.push(Entry { name, url, desc: clean(&c[1]), auth: clean(&c[2]), https: clean(&c[3]), cors: clean(&c[4]), category: cat.clone() });
        }
    }
    out
}

fn cfg_dir() -> Result<PathBuf, String> {
    crate::store::dir().ok_or_else(|| "nessuna cartella delle impostazioni disponibile".to_string())
}

fn tsv(list: &[Entry]) -> String {
    let mut s = String::with_capacity(list.len() * 120);
    for e in list {
        for (i, f) in [&e.name, &e.url, &e.desc, &e.auth, &e.https, &e.cors, &e.category].iter().enumerate() {
            if i > 0 {
                s.push('\t');
            }
            s.push_str(f);
        }
        s.push('\n');
    }
    s
}

fn list() -> Result<String, String> {
    let cache = cfg_dir().ok().map(|d| d.join(CACHE)).filter(|p| p.is_file());
    let (md, source, when) = match cache.as_ref().and_then(|p| std::fs::read_to_string(p).ok().map(|t| (t, p))) {
        Some((t, p)) => {
            let meta = std::fs::read_to_string(p.with_extension("txt")).unwrap_or_default();
            let mut it = meta.lines();
            (t, it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string())
        }
        None => {
            let mut it = BUNDLED_SRC.split_whitespace();
            let commit = it.next().unwrap_or("");
            (BUNDLED.to_string(), format!("copia inclusa in KlyvCode (public-apis, commit {})", &commit[..commit.len().min(12)]), it.next().unwrap_or("").to_string())
        }
    };
    let entries = parse(&md);
    Ok(format!(r#"{{"source":{},"date":{},"cached":{},"count":{},"tsv":{}}}"#, json_str(&source), json_str(&when), cache.is_some(), entries.len(), json_str(&tsv(&entries))))
}

fn update(url: &str, today: &str) -> Result<String, String> {
    let r = crate::devtools::http_request("GET", url, "", "", true, 60)?;
    if r.status != 200 || r.binary || r.truncated {
        return Err(format!("la sorgente ha risposto HTTP {}: catalogo non aggiornato", r.status));
    }
    let n = parse(&r.body).len();
    // una sorgente sbagliata non deve svuotare il catalogo: sotto 100 voci la cache resta com'era
    if n < 100 {
        return Err(format!("la sorgente contiene solo {n} API riconoscibili (serve il README di public-apis o lo stesso formato): catalogo non aggiornato"));
    }
    let d = cfg_dir()?;
    // la data la passa l'interfaccia (AAAA-MM-GG); se non ha quella forma non si scrive
    let today = if today.len() == 10 && today.chars().all(|c| c.is_ascii_digit() || c == '-') { today } else { "" };
    crate::store::write_atomic(&d.join(CACHE), r.body.as_bytes())?;
    crate::store::write_atomic(&d.join("apicat-cache.txt"), format!("{url}\n{today}\n").as_bytes())?;
    Ok(format!(r#"{{"count":{n},"date":{}}}"#, json_str(today)))
}

fn valid_name(n: &str) -> Result<&str, String> {
    if !n.is_empty() && n.len() <= 40 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        Ok(n)
    } else {
        Err("nome della chiave non valido: solo lettere, numeri, _ e -, al massimo 40".into())
    }
}

fn key_file(n: &str) -> Result<PathBuf, String> {
    Ok(cfg_dir()?.join("apikeys").join(format!("{n}.bin")))
}

fn key_get(n: &str) -> Result<String, String> {
    if let Some(k) = SESSION_KEYS.lock().unwrap().as_ref().and_then(|m| m.get(n)) {
        return Ok(k.clone());
    }
    let b = std::fs::read(key_file(n)?).map_err(|_| format!("nessuna chiave salvata con il nome {n}: aggiungila in Catalogo API → Chiavi"))?;
    let k = crate::edu::net::protect::open(&b)?;
    String::from_utf8(k).map_err(|_| "chiave non leggibile".into())
}

/// Sostituisce `{{chiave:NOME}}` con la chiave salvata. Chiave mancante: errore, la richiesta non parte.
pub fn fill_keys(text: &str) -> Result<String, String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("{{chiave:") {
        let Some(j) = rest[i..].find("}}") else { break };
        out.push_str(&rest[..i]);
        let key = key_get(valid_name(rest[i + 9..i + j].trim())?)?;
        if key.contains(['\r', '\n']) {
            return Err("la chiave contiene un a capo: non può andare in un'intestazione".into());
        }
        out.push_str(&key);
        rest = &rest[i + j + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

fn key_names() -> Vec<(String, bool)> {
    let mut v: Vec<(String, bool)> = SESSION_KEYS.lock().unwrap().as_ref().map(|m| m.keys().map(|k| (k.clone(), false)).collect()).unwrap_or_default();
    if let Ok(rd) = key_file("x").map(|p| p.parent().unwrap().to_path_buf()).and_then(|d| std::fs::read_dir(d).map_err(|e| e.to_string())) {
        for e in rd.flatten() {
            let p = e.path();
            if let (Some("bin"), Some(n)) = (p.extension().and_then(|x| x.to_str()), p.file_stem().and_then(|x| x.to_str())) {
                if !v.iter().any(|(k, _)| k == n) {
                    v.push((n.to_string(), true));
                }
            }
        }
    }
    v.sort();
    v
}

pub fn api(name: &str, p: &Params) -> Option<Res> {
    let arg = |k: &str| p.get(k).map(String::as_str).unwrap_or("");
    let ok = |t: String| Ok(Reply { text: t });
    Some(match name {
        "apicat_list" => list().and_then(ok),
        "apicat_update" => {
            if arg("confirm") != "1" {
                return Some(Err("serve il permesso dell'utente per scaricare il catalogo".into()));
            }
            let url = arg("url").trim();
            update(if url.is_empty() { DEFAULT_SOURCE } else { url }, arg("today")).and_then(ok)
        }
        "apicat_reset" => (|| {
            let d = cfg_dir()?;
            let _ = std::fs::remove_file(d.join(CACHE));
            let _ = std::fs::remove_file(d.join("apicat-cache.txt"));
            ok("{}".into())
        })(),
        "apikey_list" => {
            let v: Vec<String> = key_names().iter().map(|(n, saved)| format!(r#"{{"name":{},"saved":{saved}}}"#, json_str(n))).collect();
            ok(format!(r#"{{"keys":[{}],"can_save":{}}}"#, v.join(","), cfg!(windows)))
        }
        "apikey_set" => (|| {
            let n = valid_name(arg("name").trim())?.to_string();
            let k = arg("key").trim();
            if k.is_empty() || k.contains(['\r', '\n']) {
                return Err("chiave vuota o con un a capo".into());
            }
            if cfg!(windows) && arg("save") == "1" {
                let f = key_file(&n)?;
                std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
                crate::store::write_atomic(&f, &crate::edu::net::protect::seal(k.as_bytes())?)?;
                if let Some(m) = SESSION_KEYS.lock().unwrap().as_mut() {
                    m.remove(&n);
                }
                ok(r#"{"saved":true}"#.into())
            } else {
                SESSION_KEYS.lock().unwrap().get_or_insert_with(HashMap::new).insert(n, k.to_string());
                ok(r#"{"saved":false}"#.into())
            }
        })(),
        "apikey_del" => (|| {
            let n = valid_name(arg("name").trim())?;
            if let Some(m) = SESSION_KEYS.lock().unwrap().as_mut() {
                m.remove(n);
            }
            let _ = std::fs::remove_file(key_file(n)?);
            ok("{}".into())
        })(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
### APILayer APIs
| API | Description | Call this API |
|:---|:---|:---|
| [IPstack](https://ipstack.com/?utm=x) | Locate | [x](y)|

### Animals
API | Description | Auth | HTTPS | CORS |
|:---|:---|:---|:---|:---|
| [Cat Facts](https://alexwohlbruck.github.io/cat-facts/) | Daily cat facts | No | Yes | No |
| [Dog \\| Pics](https://dog.ceo/dog-api/) | Based on the Stanford \\| Dogs | `apiKey` | Yes | Unknown |
| [Broken](javascript:alert(1)) | no | No | Yes | No |

**[⬆ Back to Index](#index)**
| [Fuori](https://x.y/) | fuori da una tabella | No | Yes | No |
";

    #[test]
    fn parses_public_apis_tables_and_skips_sponsors_and_bad_links() {
        let v = parse(SAMPLE);
        assert_eq!(v.len(), 2, "{v:?}");
        assert_eq!(v[0], Entry { name: "Cat Facts".into(), url: "https://alexwohlbruck.github.io/cat-facts/".into(), desc: "Daily cat facts".into(), auth: "No".into(), https: "Yes".into(), cors: "No".into(), category: "Animals".into() });
        assert_eq!((v[1].name.as_str(), v[1].desc.as_str(), v[1].auth.as_str(), v[1].cors.as_str()), ("Dog | Pics", "Based on the Stanford | Dogs", "apiKey", "Unknown"));
    }

    #[test]
    fn bundled_copy_is_a_real_catalog() {
        let v = parse(BUNDLED);
        assert!(v.len() > 1000, "solo {} voci", v.len());
        assert!(v.iter().all(|e| !e.name.is_empty() && e.url.starts_with("http") && !e.category.is_empty()));
        assert!(!v.iter().any(|e| e.category == "APILayer APIs"));
        assert!(v.iter().any(|e| e.category == "Weather"));
    }

    #[test]
    fn keys_fill_requests_and_missing_keys_stop_them() {
        SESSION_KEYS.lock().unwrap().get_or_insert_with(HashMap::new).insert("prova_kc".into(), "s3greto".into());
        assert_eq!(fill_keys("X-Api-Key: {{chiave:prova_kc}}").unwrap(), "X-Api-Key: s3greto");
        assert_eq!(fill_keys("Accept: */*").unwrap(), "Accept: */*");
        assert!(fill_keys("X: {{chiave:non_esiste_kc}}").is_err());
        assert!(fill_keys("X: {{chiave:../x}}").is_err());
        let names = key_names();
        assert!(names.iter().any(|(n, saved)| n == "prova_kc" && !saved));
    }

    #[test]
    fn update_needs_permission() {
        let r = api("apicat_update", &Params::new()).unwrap();
        assert!(r.is_err());
    }
}
