//! Estensioni: installazione da una cartella, aggiornamento, disinstallazione,
//! attivazione con approvazione dei permessi e consegna del codice al motore isolato.
//!
//! Il codice di un'estensione (JavaScript, campo `main` del manifesto) non gira mai nel
//! programma né nella pagina principale: l'interfaccia lo esegue in un riquadro isolato
//! (sandbox del browser, origine opaca, nessuna rete) che può solo chiedere, per messaggi,
//! le funzioni approvate in `api`. L'approvazione vale per quel codice preciso: se il file
//! cambia (aggiornamento), l'estensione torna spenta finché non la approvi di nuovo.
//!
//! Non esiste un catalogo online: un «marketplace» finto non viene mostrato.

use crate::actions::{Params, Reply};
use crate::json::{self, Json};
use crate::server::json_str;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

type Res = Result<Reply, String>;

fn cfg_dir() -> Result<PathBuf, String> {
    crate::store::dir().ok_or_else(|| "nessuna cartella delle impostazioni disponibile".into())
}

pub fn ext_dir(cfg: &Path) -> PathBuf {
    cfg.join("extensions")
}

/// Impronta del codice e del manifesto: l'approvazione vale solo per questi byte.
pub fn fingerprint(folder: &Path) -> Option<String> {
    let man = std::fs::read(folder.join("manifest.toml")).ok()?;
    let m = lonecode_plugins::parse_manifest(&String::from_utf8_lossy(&man)).ok()?;
    let mut data = man.clone();
    if let Some(main) = &m.main {
        data.extend(std::fs::read(folder.join(main)).ok()?);
    }
    Some(lonecode_audit::sha256(&data).iter().map(|b| format!("{b:02x}")).collect())
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Approved {
    pub on: bool,
    pub hash: String,
    pub api: Vec<String>,
}

pub fn load_state(cfg: &Path) -> BTreeMap<String, Approved> {
    let mut m = BTreeMap::new();
    let Some(j) = std::fs::read_to_string(cfg.join("ext-stato.json")).ok().and_then(|t| json::parse(&t).ok()) else { return m };
    if let Json::Obj(o) = j {
        for (k, v) in o {
            m.insert(
                k,
                Approved {
                    on: v.get("on").and_then(Json::as_bool).unwrap_or(false),
                    hash: v.get("hash").and_then(Json::as_str).unwrap_or("").to_string(),
                    api: v.get("api").and_then(Json::as_array).unwrap_or(&[]).iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                },
            );
        }
    }
    m
}

fn save_state(cfg: &Path, m: &BTreeMap<String, Approved>) -> Result<(), String> {
    let body = format!(
        "{{{}}}",
        m.iter()
            .map(|(k, a)| format!(r#"{}:{{"on":{},"hash":{},"api":[{}]}}"#, json_str(k), a.on, json_str(&a.hash), a.api.iter().map(|x| json_str(x)).collect::<Vec<_>>().join(",")))
            .collect::<Vec<_>>()
            .join(",")
    );
    crate::store::write_atomic(&cfg.join("ext-stato.json"), body.as_bytes())
}

struct Found {
    folder: PathBuf,
    m: Result<lonecode_plugins::Manifest, String>,
}

fn scan(cfg: &Path) -> Vec<Found> {
    let mut v: Vec<Found> = std::fs::read_dir(ext_dir(cfg))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| {
            let folder = e.path();
            let text = std::fs::read_to_string(folder.join("manifest.toml")).map_err(|_| "manca manifest.toml".to_string());
            let m = text.and_then(|t| lonecode_plugins::parse_manifest(&t).map_err(|e| format!("{e:?}")));
            Found { folder, m }
        })
        .collect();
    v.sort_by(|a, b| a.folder.cmp(&b.folder));
    v
}

/// Lo stato effettivo: attiva solo se approvata per questo codice esatto.
fn effective(st: &BTreeMap<String, Approved>, id: &str, hash: Option<&str>) -> (bool, bool) {
    match (st.get(id), hash) {
        (Some(a), Some(h)) if a.hash == h => (a.on, false),
        (Some(a), _) => (false, a.on || !a.hash.is_empty()),
        _ => (false, false),
    }
}

pub fn list_json(cfg: &Path) -> String {
    let st = load_state(cfg);
    let items: Vec<String> = scan(cfg)
        .iter()
        .map(|f| {
            let folder = f.folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match &f.m {
                Ok(m) => {
                    let h = fingerprint(&f.folder);
                    let (on, changed) = effective(&st, &m.id, h.as_deref());
                    let has_main = m.main.as_ref().is_some_and(|x| f.folder.join(x).is_file());
                    let unsupported: Vec<String> = m.permissions.iter().map(|p| format!("{p:?}")).collect();
                    format!(
                        r#"{{"folder":{},"valid":true,"id":{},"name":{},"version":{},"description":{},"main":{},"runnable":{has_main},"api":[{}],"unsupported":[{}],"on":{on},"changed":{changed}}}"#,
                        json_str(&folder),
                        json_str(&m.id),
                        json_str(&m.name),
                        json_str(&m.version),
                        json_str(&m.description),
                        m.main.as_deref().map_or("null".into(), json_str),
                        m.api.iter().map(|x| json_str(x)).collect::<Vec<_>>().join(","),
                        unsupported.iter().map(|x| json_str(x)).collect::<Vec<_>>().join(",")
                    )
                }
                Err(e) => format!(r#"{{"folder":{},"valid":false,"error":{}}}"#, json_str(&folder), json_str(e)),
            }
        })
        .collect();
    let apis: Vec<String> = lonecode_plugins::API.iter().map(|(k, d)| format!(r#"[{},{}]"#, json_str(k), json_str(d))).collect();
    format!(r#"{{"dir":{},"items":[{}],"apis":[{}]}}"#, json_str(&ext_dir(cfg).display().to_string()), items.join(","), apis.join(","))
}

fn copy_dir(from: &Path, to: &Path, depth: usize) -> Result<u64, String> {
    if depth > 8 {
        return Err("troppe cartelle annidate".into());
    }
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut total = 0u64;
    for e in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?.flatten() {
        let p = e.path();
        let ft = e.file_type().map_err(|e| e.to_string())?;
        if ft.is_symlink() {
            continue; // niente collegamenti: si copia solo il contenuto vero della cartella
        }
        let dest = to.join(e.file_name());
        if ft.is_dir() {
            total += copy_dir(&p, &dest, depth + 1)?;
        } else {
            total += std::fs::copy(&p, &dest).map_err(|e| format!("{}: {e}", p.display()))?;
        }
        if total > 20 * 1024 * 1024 {
            return Err("estensione troppo grande (oltre 20 MB)".into());
        }
    }
    Ok(total)
}

/// Installa (o aggiorna, con `update`) un'estensione dalla cartella `src`. Resta spenta.
pub fn install(cfg: &Path, src: &Path, update: bool) -> Result<String, String> {
    let man = std::fs::read_to_string(src.join("manifest.toml")).map_err(|_| format!("{}: manca manifest.toml", src.display()))?;
    let m = lonecode_plugins::parse_manifest(&man).map_err(|e| format!("manifesto non valido: {e:?}"))?;
    if let Some(main) = &m.main {
        if !src.join(main).is_file() {
            return Err(format!("manca il file {main} indicato nel manifesto"));
        }
    }
    let dest = ext_dir(cfg).join(&m.id);
    if std::fs::canonicalize(src).ok() == std::fs::canonicalize(&dest).ok() && dest.exists() {
        return Err("è già la cartella installata".into());
    }
    let existed = dest.exists();
    if existed && !update {
        return Err(format!("«{}» è già installata: usa «Aggiorna»", m.name));
    }
    // copia in una cartella nuova accanto, poi scambio: un errore a metà non rovina quella installata
    let tmp = ext_dir(cfg).join(format!(".nuova-{}", m.id));
    let _ = std::fs::remove_dir_all(&tmp);
    if let Err(e) = copy_dir(src, &tmp, 0) {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    if existed {
        std::fs::remove_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    }
    std::fs::rename(&tmp, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    // nuovo codice: va approvato di nuovo
    let mut st = load_state(cfg);
    if let Some(a) = st.get_mut(&m.id) {
        a.on = false;
    }
    save_state(cfg, &st)?;
    Ok(format!("{} {} {}: è spenta finché non la attivi e approvi i permessi", m.name, m.version, if existed { "aggiornata" } else { "installata" }))
}

fn find(cfg: &Path, id: &str) -> Result<(PathBuf, lonecode_plugins::Manifest), String> {
    scan(cfg)
        .into_iter()
        .find_map(|f| match f.m {
            Ok(m) if m.id == id => Some((f.folder, m)),
            _ => None,
        })
        .ok_or_else(|| format!("estensione «{id}» non trovata"))
}

pub fn uninstall(cfg: &Path, id: &str) -> Result<String, String> {
    let (folder, m) = find(cfg, id)?;
    // solo dentro la cartella delle estensioni
    let base = std::fs::canonicalize(ext_dir(cfg)).map_err(|e| e.to_string())?;
    let real = std::fs::canonicalize(&folder).map_err(|e| e.to_string())?;
    if !real.starts_with(&base) || real == base {
        return Err("cartella fuori da quella delle estensioni".into());
    }
    std::fs::remove_dir_all(&real).map_err(|e| format!("{}: {e}", real.display()))?;
    let mut st = load_state(cfg);
    st.remove(id);
    save_state(cfg, &st)?;
    Ok(format!("{} disinstallata", m.name))
}

/// Accende (approvando le funzioni richieste per questo codice) o spegne.
pub fn set_on(cfg: &Path, id: &str, on: bool) -> Result<String, String> {
    let (folder, m) = find(cfg, id)?;
    let mut st = load_state(cfg);
    if on {
        if m.main.is_none() {
            return Err("questa estensione non contiene codice da eseguire (manca «main» nel manifesto)".into());
        }
        let h = fingerprint(&folder).ok_or("impossibile leggere il codice dell'estensione")?;
        st.insert(id.to_string(), Approved { on: true, hash: h, api: m.api.clone() });
    } else if let Some(a) = st.get_mut(id) {
        a.on = false;
    }
    save_state(cfg, &st)?;
    Ok(if on { format!("{} attivata", m.name) } else { format!("{} spenta", m.name) })
}

/// Codice delle estensioni attive e approvate (per il motore isolato dell'interfaccia).
pub fn active_code(cfg: &Path) -> String {
    let st = load_state(cfg);
    let mut out = Vec::new();
    for f in scan(cfg) {
        let Ok(m) = f.m else { continue };
        let h = fingerprint(&f.folder);
        if !effective(&st, &m.id, h.as_deref()).0 {
            continue;
        }
        let Some(code) = m.main.as_ref().and_then(|x| std::fs::read_to_string(f.folder.join(x)).ok()) else { continue };
        let api = st.get(&m.id).map(|a| a.api.clone()).unwrap_or_default();
        out.push(format!(r#"{{"id":{},"name":{},"api":[{}],"code":{}}}"#, json_str(&m.id), json_str(&m.name), api.iter().map(|x| json_str(x)).collect::<Vec<_>>().join(","), json_str(&code)));
    }
    format!("[{}]", out.join(","))
}

const EXAMPLE_MAN: &str = "id = \"maiuscole-esempio\"\nname = \"Maiuscole (esempio)\"\nversion = \"1.0.0\"\ndescription = \"Esempio di estensione: trasforma in maiuscolo il testo selezionato\"\nmain = \"main.js\"\napi = [\"editor.read\", \"editor.write\", \"commands\", \"notify\"]\n";
const EXAMPLE_JS: &str = "// Estensione di esempio di KlyvCode.\n// Gira in un riquadro isolato: niente rete, niente file. Può usare solo le funzioni\n// approvate: klyvcode.editor.getSelection(), klyvcode.editor.replaceSelection(testo),\n// klyvcode.editor.getText(), klyvcode.commands.register(id, titolo, funzione), klyvcode.notify(testo).\nklyvcode.commands.register(\"maiuscolo\", \"Selezione in MAIUSCOLO\", async () => {\n  const s = await klyvcode.editor.getSelection();\n  if (!s) { klyvcode.notify(\"Seleziona prima del testo.\"); return; }\n  await klyvcode.editor.replaceSelection(s.toUpperCase());\n  klyvcode.notify(\"Fatto: \" + s.length + \" caratteri.\");\n});\n";

/// Scrive un'estensione di esempio in una cartella nuova (mai sopra file esistenti).
pub fn make_example(parent: &Path) -> Result<PathBuf, String> {
    let d = parent.join("estensione-esempio");
    if d.exists() {
        return Err(format!("{} esiste già", d.display()));
    }
    std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    std::fs::write(d.join("manifest.toml"), EXAMPLE_MAN).map_err(|e| e.to_string())?;
    std::fs::write(d.join("main.js"), EXAMPLE_JS).map_err(|e| e.to_string())?;
    Ok(d)
}

pub fn api(name: &str, p: &Params) -> Option<Res> {
    if !name.starts_with("ext_") {
        return None;
    }
    let arg = |k: &str| p.get(k).map(String::as_str).unwrap_or("");
    let r: Result<String, String> = (|| {
        let cfg = cfg_dir()?;
        let need_confirm = || if arg("confirm") == "1" { Ok(()) } else { Err("serve la tua conferma".to_string()) };
        match name {
            "ext_list" => Ok(list_json(&cfg)),
            "ext_install" => {
                need_confirm()?;
                install(&cfg, Path::new(arg("src")), arg("update") == "1").map(|t| json_str(&t))
            }
            "ext_uninstall" => {
                need_confirm()?;
                uninstall(&cfg, arg("id")).map(|t| json_str(&t))
            }
            "ext_enable" => {
                if arg("on") == "1" {
                    need_confirm()?;
                }
                set_on(&cfg, arg("id"), arg("on") == "1").map(|t| json_str(&t))
            }
            "ext_code" => Ok(active_code(&cfg)),
            "ext_example" => {
                let dir = arg("dir");
                if dir.is_empty() {
                    return Err("scegli prima una cartella di lavoro".into());
                }
                make_example(Path::new(dir)).map(|d| json_str(&d.display().to_string()))
            }
            _ => Err(format!("{name}: sconosciuto")),
        }
    })();
    Some(r.map(|text| Reply { text }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_approve_change_update_uninstall() {
        let d = std::env::temp_dir().join(format!("lc_extx_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let cfg = d.join("cfg");
        std::fs::create_dir_all(&cfg).unwrap();
        let src = make_example(&d).unwrap();
        assert!(make_example(&d).is_err(), "mai sopra una cartella esistente");
        install(&cfg, &src, false).unwrap();
        assert!(install(&cfg, &src, false).is_err(), "già installata");
        let l = list_json(&cfg);
        assert!(l.contains(r#""id":"maiuscole-esempio""#) && l.contains(r#""on":false"#) && l.contains(r#""runnable":true"#), "{l}");
        assert_eq!(active_code(&cfg), "[]", "spenta: nessun codice consegnato");
        set_on(&cfg, "maiuscole-esempio", true).unwrap();
        let c = active_code(&cfg);
        assert!(c.contains("toUpperCase") && c.contains(r#""api":["editor.read","editor.write","commands","notify"]"#), "{c}");
        // il codice installato cambia: approvazione persa, torna spenta
        let inst = ext_dir(&cfg).join("maiuscole-esempio");
        std::fs::write(inst.join("main.js"), "lonecode.notify('altro');").unwrap();
        assert_eq!(active_code(&cfg), "[]");
        assert!(list_json(&cfg).contains(r#""changed":true"#));
        // aggiornamento dalla cartella originale: spenta finché non la riapprovi
        install(&cfg, &src, true).unwrap();
        assert_eq!(active_code(&cfg), "[]");
        set_on(&cfg, "maiuscole-esempio", true).unwrap();
        assert_ne!(active_code(&cfg), "[]");
        set_on(&cfg, "maiuscole-esempio", false).unwrap();
        assert_eq!(active_code(&cfg), "[]");
        // manifesto con «main» mancante o non valido
        let bad = d.join("bad");
        std::fs::create_dir_all(&bad).unwrap();
        std::fs::write(bad.join("manifest.toml"), "id = \"x\"\nname = \"X\"\nversion = \"1.0.0\"\nmain = \"manca.js\"\n").unwrap();
        assert!(install(&cfg, &bad, false).unwrap_err().contains("manca.js"));
        uninstall(&cfg, "maiuscole-esempio").unwrap();
        assert!(!inst.exists() && src.exists(), "si toglie solo la copia installata");
        assert!(uninstall(&cfg, "maiuscole-esempio").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
