//! Anteprima delle pagine HTML dentro LoneCode.
//!
//! La pagina viene servita dal server locale a `/preview/<id>/...` e mostrata
//! in un riquadro «sandbox»: gli script girano, ma in un'origine isolata che
//! non può leggere LoneCode né chiamare le sue azioni (che chiedono il token).
//! Si servono solo i file nella cartella della pagina (immagini, CSS, JS
//! accanto) e mai fuori; la pagina principale usa il testo dell'editor, anche
//! non salvato. Le risorse da internet sono bloccate (rete spenta per
//! impostazione predefinita).

use crate::actions::Params;
use crate::server::json_str;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

/// Regole per le risposte dell'anteprima: sandbox (origine isolata) e niente internet.
pub const CSP: &str = "sandbox allow-scripts allow-forms allow-modals; default-src 'self' data: blob: 'unsafe-inline' 'unsafe-eval'; connect-src 'self'; base-uri 'self'; form-action 'none'";
/// Come `CSP`, ma con le risorse da internet (CDN di Bootstrap, Tailwind, font) consentite:
/// solo se l'utente lo sceglie per questa anteprima. Gli script restano isolati (sandbox).
pub const CSP_NET: &str = "sandbox allow-scripts allow-forms allow-modals; default-src 'self' data: blob: 'unsafe-inline' 'unsafe-eval' https:; connect-src 'self' https:; base-uri 'self'; form-action 'none'";
/// Script aggiunto alle pagine HTML dell'anteprima: manda a LoneCode (postMessage) gli errori
/// JavaScript, le risorse non trovate e l'output di console, e la pagina in cui si trova.
pub const HOOK: &str = "<script>(function(){var P=window.parent;function s(k,m){try{P.postMessage({lcpv:1,k:k,m:String(m).slice(0,2000),u:location.pathname},\"*\")}catch(e){}}window.addEventListener(\"error\",function(e){var t=e.target;if(t&&t!==window&&(t.src||t.href)){s(\"err\",\"risorsa non trovata: \"+(t.src||t.href).split(\"/\").slice(-2).join(\"/\"));return}s(\"err\",(e.message||\"errore\")+(e.filename?\" (\"+e.filename.split(\"/\").pop()+\":\"+e.lineno+\")\":\"\"))},true);window.addEventListener(\"unhandledrejection\",function(e){s(\"err\",\"Promise rifiutata: \"+(e.reason&&e.reason.message||e.reason))});[\"log\",\"info\",\"warn\",\"error\"].forEach(function(k){var o=console[k];console[k]=function(){s(k,[].map.call(arguments,function(a){try{return typeof a===\"object\"?JSON.stringify(a):String(a)}catch(x){return String(a)}}).join(\" \"));return o.apply(console,arguments)}});s(\"load\",document.title||\"\")})();</script>";
const MAX_FILE: u64 = 32 * 1024 * 1024;

struct Prev {
    id: String,
    root: PathBuf,
    /// Pagina principale, relativa a `root` con «/».
    main: String,
    text: Option<String>,
    /// Cartella troppo ampia (personale o di sistema): si serve solo la pagina.
    only_main: bool,
    /// risorse da internet consentite (scelta dell'utente per questa anteprima)
    net: bool,
}

static PREV: Mutex<Option<Prev>> = Mutex::new(None);

fn enc(seg: &str) -> String {
    seg.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn dec(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

pub fn ctype(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "bmp" => "image/bmp",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "otf" => "font/otf",
        "wasm" => "application/wasm",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "txt" | "md" | "csv" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        _ => "application/octet-stream",
    }
}

fn open(p: &Params) -> Result<String, String> {
    let path = p
        .get("path")
        .filter(|v| !v.is_empty())
        .ok_or("manca il parametro 'path'")?;
    let file =
        std::fs::canonicalize(path).map_err(|e| format!("{path}: {e} (salva prima il file)"))?;
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    // Esegui per il web passa la cartella del progetto (`root`) e la pagina da aprire (`entry`),
    // che può essere una pagina di prova generata (testo in `text`, non scritta su disco)
    let given_root = p.get("root").filter(|v| !v.is_empty());
    if given_root.is_none() && !matches!(ext.as_str(), "html" | "htm" | "svg" | "md") {
        return Err(
            "l'anteprima funziona con le pagine HTML (.html, .htm) e le immagini .svg".into(),
        );
    }
    let root = match given_root {
        Some(r) => {
            let r = std::fs::canonicalize(r).map_err(|e| format!("{r}: {e}"))?;
            if !file.starts_with(&r) {
                return Err("il file non è dentro la cartella dell'anteprima".into());
            }
            r
        }
        None => file
            .parent()
            .ok_or("cartella della pagina non trovata")?
            .to_path_buf(),
    };
    let only_main = crate::guard::classify(&root) != crate::guard::Risk::Ok;
    let main = match p.get("entry").filter(|v| !v.is_empty()) {
        Some(e) => {
            let ep = Path::new(e.as_str());
            if e.contains('\\')
                || e.contains(':')
                || ep.components().any(|c| !matches!(c, Component::Normal(_)))
            {
                return Err("pagina dell'anteprima non valida".into());
            }
            e.clone()
        }
        None => file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("index.html")
            .to_string(),
    };
    let id = crate::server::random_token()[..32].to_string();
    let url = format!(
        "/preview/{id}/{}",
        main.split('/').map(enc).collect::<Vec<_>>().join("/")
    );
    *PREV.lock().map_err(|_| "stato interno non disponibile")? = Some(Prev {
        id,
        root,
        main,
        text: p.get("text").cloned(),
        only_main,
        net: p.get("net").is_some_and(|v| v == "1"),
    });
    let note = if only_main {
        "La pagina è nella cartella personale o in una cartella di sistema: per sicurezza si mostra solo la pagina, senza i file accanto (immagini, CSS). Mettila nella cartella di un progetto."
    } else {
        if p.get("net").is_some_and(|v| v == "1") {
            "Si vedono la pagina e i file della cartella. Risorse da internet consentite per questa anteprima."
        } else {
            "Si vedono la pagina e i file della cartella. Le risorse da internet (CDN, font online) sono bloccate."
        }
    };
    Ok(format!(
        r#"{{"url":{},"note":{}}}"#,
        json_str(&url),
        json_str(note)
    ))
}

pub fn api(name: &str, p: &Params) -> Option<Result<String, String>> {
    Some(match name {
        "preview_open" => open(p),
        "preview_update" => (|| {
            let mut g = PREV.lock().map_err(|_| "stato interno non disponibile")?;
            let pr = g.as_mut().ok_or("nessuna anteprima aperta")?;
            pr.text = p.get("text").cloned();
            Ok("{}".to_string())
        })(),
        "preview_close" => {
            if let Ok(mut g) = PREV.lock() {
                *g = None;
            }
            Ok("{}".into())
        }
        _ => return None,
    })
}

/// Risposta a `GET /preview/<id>/<percorso>`: (stato, tipo, contenuto).
pub fn get(rest: &str) -> (u16, &'static str, Vec<u8>) {
    let (s, t, b, _) = get_csp(rest);
    (s, t, b)
}

/// Pagine HTML con lo script che manda errori e console a LoneCode.
fn with_hook(ctype: &str, body: Vec<u8>) -> Vec<u8> {
    if !ctype.starts_with("text/html") {
        return body;
    }
    let text = String::from_utf8_lossy(&body).into_owned();
    let low = text.to_ascii_lowercase();
    let at = low
        .find("<head")
        .and_then(|i| low[i..].find('>').map(|j| i + j + 1))
        .unwrap_or(0);
    let mut out = String::with_capacity(text.len() + HOOK.len());
    out.push_str(&text[..at]);
    out.push_str(HOOK);
    out.push_str(&local_scripts_crossorigin(&text[at..]));
    out.into_bytes()
}

/// La pagina dell'anteprima ha un'origine isolata (sandbox): senza `crossorigin` il browser
/// nasconde gli errori dei suoi script («Script error.»). Si aggiunge solo agli script della
/// cartella (le risorse da internet restano come sono); il server risponde con
/// `Access-Control-Allow-Origin: null`, cioè solo alle pagine isolate.
fn local_scripts_crossorigin(html: &str) -> String {
    let low = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len() + 64);
    let mut last = 0;
    let mut i = 0;
    while let Some(k) = low[i..].find("<script") {
        let st = i + k;
        let Some(e) = low[st..].find('>').map(|e| st + e) else {
            break;
        };
        let tag = &low[st..e];
        let src = tag
            .split("src=")
            .nth(1)
            .map(|v| v.trim_start_matches(['"', '\'']).to_string())
            .unwrap_or_default();
        let external = src.starts_with("http:")
            || src.starts_with("https:")
            || src.starts_with("//")
            || src.starts_with("data:");
        if !src.is_empty() && !external && !tag.contains("crossorigin") {
            out.push_str(&html[last..st + 7]);
            out.push_str(" crossorigin");
            last = st + 7;
        }
        i = e;
    }
    out.push_str(&html[last..]);
    out
}

/// Come `get`, con le regole di sicurezza giuste per l'anteprima (internet sì o no).
pub fn get_csp(rest: &str) -> (u16, &'static str, Vec<u8>, &'static str) {
    let (s, t, b, net) = get_inner(rest);
    (s, t, b, if net { CSP_NET } else { CSP })
}

fn get_inner(rest: &str) -> (u16, &'static str, Vec<u8>, bool) {
    let (s, t, b, net) = get_raw(rest);
    (s, t, if s == 200 { with_hook(t, b) } else { b }, net)
}

fn get_raw(rest: &str) -> (u16, &'static str, Vec<u8>, bool) {
    let not_found = (
        404,
        "text/plain; charset=utf-8",
        b"non trovato".to_vec(),
        false,
    );
    let rest = rest.split(['?', '#']).next().unwrap_or("");
    let Some((id, rel)) = rest.split_once('/') else {
        return not_found;
    };
    let g = match PREV.lock() {
        Ok(g) => g,
        Err(_) => return not_found,
    };
    let Some(pr) = g.as_ref().filter(|p| p.id.len() == id.len() && p.id == id) else {
        return (
            403,
            "text/plain; charset=utf-8",
            b"anteprima chiusa".to_vec(),
            false,
        );
    };
    let Some(rel) = dec(rel) else {
        return not_found;
    };
    // solo percorsi relativi semplici: niente «..», niente radici o unità
    let rp = Path::new(&rel);
    // niente file o cartelle nascoste (.git, .env, …): possono contenere segreti
    if rel.contains('\\')
        || rel.contains(':')
        || rp.components().any(|c| !matches!(c, Component::Normal(_)))
        || rp
            .components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
    {
        return (
            403,
            "text/plain; charset=utf-8",
            b"percorso non consentito".to_vec(),
            pr.net,
        );
    }
    let rel_slash = rel.trim_start_matches('/');
    if rel_slash == pr.main {
        if let Some(t) = &pr.text {
            return (200, ctype(rel_slash), t.as_bytes().to_vec(), pr.net);
        }
    } else if pr.only_main {
        return not_found;
    }
    let full = pr.root.join(rp);
    let Ok(canon) = std::fs::canonicalize(&full) else {
        return not_found;
    };
    if !canon.starts_with(&pr.root) || !canon.is_file() {
        return not_found;
    }
    match std::fs::metadata(&canon) {
        Ok(m) if m.len() <= MAX_FILE => {}
        _ => {
            return (
                413,
                "text/plain; charset=utf-8",
                b"file troppo grande per l'anteprima".to_vec(),
                pr.net,
            )
        }
    }
    match std::fs::read(&canon) {
        Ok(b) => (200, ctype(rel_slash), b, pr.net),
        Err(_) => not_found,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(kv: &[(&str, &str)]) -> Params {
        kv.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn serves_the_page_and_its_folder_but_nothing_outside() {
        let base = std::env::temp_dir().join(format!("lc-prev-{}", std::process::id()));
        let d = base.join("sito");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(d.join("img")).unwrap();
        std::fs::write(d.join("pagina è.html"), "<h1>salvata</h1>").unwrap();
        std::fs::write(d.join("img/a.png"), [137u8, 80, 78, 71]).unwrap();
        std::fs::write(base.join("segreto.txt"), "no").unwrap();
        let p = d.join("pagina è.html");
        assert!(api(
            "preview_open",
            &params(&[("path", d.join("img/a.png").to_str().unwrap())])
        )
        .unwrap()
        .is_err());
        let j = crate::json::parse(
            &api(
                "preview_open",
                &params(&[
                    ("path", p.to_str().unwrap()),
                    ("text", "<h1>non salvata</h1>"),
                ]),
            )
            .unwrap()
            .unwrap(),
        )
        .unwrap();
        let url = j.get("url").unwrap().as_str().unwrap().to_string();
        assert!(url.ends_with("/pagina%20%C3%A8.html"), "{url}");
        let rest = url.strip_prefix("/preview/").unwrap();
        let id = rest.split('/').next().unwrap().to_string();
        let (st, ct, body) = get(rest);
        assert_eq!((st, ct), (200, "text/html; charset=utf-8"));
        // la pagina è quella dell'editor; davanti c'è solo lo script che riporta gli errori a LoneCode
        assert!(
            body.ends_with(b"<h1>non salvata</h1>"),
            "si vede il testo dell'editor"
        );
        assert!(
            String::from_utf8_lossy(&body).starts_with("<script>(function(){var P=window.parent")
        );
        let (st, ct, _) = get(&format!("{id}/img/a.png?v=1"));
        assert_eq!((st, ct), (200, "image/png"));
        for bad in [
            "../segreto.txt",
            "img/../../segreto.txt",
            "%2E%2E/segreto.txt",
            "/etc/passwd",
            "C:%5CWindows%5Cwin.ini",
            "img%5C..%5C..%5Csegreto.txt",
        ] {
            assert_ne!(get(&format!("{id}/{bad}")).0, 200, "{bad}");
        }
        assert_eq!(get("sbagliato/pagina.html").0, 403);
        api("preview_update", &params(&[("text", "<p>nuovo</p>")]))
            .unwrap()
            .unwrap();
        assert!(get(rest).2.ends_with(b"<p>nuovo</p>"));
        api("preview_close", &params(&[])).unwrap().unwrap();
        assert_eq!(get(rest).0, 403);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn preview_responses_are_sandboxed_and_offline() {
        assert!(CSP.starts_with("sandbox allow-scripts"));
        assert!(!CSP.contains("allow-same-origin"));
        assert!(!CSP.contains("http"));
    }

    #[test]
    fn local_scripts_get_crossorigin_so_errors_are_readable() {
        let h = local_scripts_crossorigin("<SCRIPT src='a.js'></SCRIPT><script src=\"https://cdn.x/y.js\"></script><script>1</script><script type=module src=m.js crossorigin></script>");
        assert_eq!(h, "<SCRIPT crossorigin src='a.js'></SCRIPT><script src=\"https://cdn.x/y.js\"></script><script>1</script><script type=module src=m.js crossorigin></script>");
    }
}
