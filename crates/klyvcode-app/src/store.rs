//! Cartella delle impostazioni dell'utente e piccoli file di testo salvati lì.
//!
//! `%APPDATA%\KlyvCode\` su Windows, `$XDG_CONFIG_HOME/KlyvCode` o
//! `~/.config/KlyvCode` altrove. La variabile `KLYVCODE_CONFIG_DIR` (usata dai
//! test) ha la precedenza; poi la modalità portatile (`portable.txt` accanto
//! all'eseguibile → cartella `dati` lì accanto).
//! Non si salva nessun segreto qui.

use std::fs;
use std::path::{Path, PathBuf};

/// Modalità portatile: se accanto all'eseguibile c'è `portable.txt`, impostazioni
/// e dati stanno in `dati\` nella cartella del programma (niente in %APPDATA%).
pub fn portable_dir() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    exe_dir
        .join("portable.txt")
        .is_file()
        .then(|| exe_dir.join("dati"))
}

/// Cartella dei dati della finestra (WebView2) quando KlyvCode è INSTALLATO
/// (c'è `file_installati.txt` accanto all'exe, oppure la cartella non è
/// scrivibile, es. C:\Program Files): `%LOCALAPPDATA%\KlyvCode\WebView2`.
/// `None` = comportamento di prima (accanto all'exe), anche in modalità portatile.
pub fn webview_data_dir() -> Option<PathBuf> {
    if portable_dir().is_some() {
        return None;
    }
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let installed = exe_dir.join("file_installati.txt").is_file();
    let probe = exe_dir.join(".klyvcode-prova-scrittura");
    let writable = fs::write(&probe, b"x").is_ok();
    let _ = fs::remove_file(&probe);
    if !installed && writable {
        return None;
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| dir_base())?;
    Some(base.join("KlyvCode").join("WebView2"))
}

fn dir_base() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(PathBuf::from)
}

/// Cartella delle impostazioni per un test. È una variabile di tutto il processo: chi la cambia
/// tiene il blocco fino alla fine, altrimenti un altro test la sposterebbe a metà.
#[cfg(test)]
pub(crate) fn test_dir(d: &std::path::Path) -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    std::env::set_var("KLYVCODE_CONFIG_DIR", d);
    g
}

pub fn dir() -> Option<PathBuf> {
    if let Some(d) = std::env::var_os("KLYVCODE_CONFIG_DIR").filter(|d| !d.is_empty()) {
        return Some(PathBuf::from(d));
    }
    // i test non leggono né scrivono mai le impostazioni vere dell'utente
    if cfg!(test) {
        return Some(std::env::temp_dir().join(format!("lc_test_cfg_{}", std::process::id())));
    }
    if let Some(d) = portable_dir() {
        return Some(d);
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    // migrazione fallita (per esempio un file bloccato dalla versione precedente ancora aperta): per questo
    // avvio si usano i dati della versione precedente, così non si parte da zero, e al prossimo avvio si riprova
    static FAILED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *FAILED.get_or_init(|| migrate_from_old_name(&base).is_err()) {
        return Some(base.join("LoneCode"));
    }
    Some(base.join("KlyvCode"))
}

/// File di una sessione in corso, non impostazioni: copiarli farebbe consegnare i file
/// alla versione precedente ancora aperta (instance.txt) o bloccherebbe la copia (profilo finestra).
const RUNTIME: &[&str] = &["instance.txt", "instance.lock", "indirizzo.txt", "finestra"];

/// Prima apertura di KlyvCode dopo la versione con il nome precedente: copia la sua cartella in
/// `<base>\KlyvCode`. La copia va prima in una cartella temporanea, si verifica
/// (stessi file, stesse dimensioni) e solo allora prende il nome definitivo.
/// La cartella vecchia NON si tocca: resta come copia di sicurezza finché
/// l'utente non la cancella a mano. Se `KlyvCode` esiste già non fa nulla.
pub fn migrate_from_old_name(base: &Path) -> Result<bool, String> {
    let old = base.join("LoneCode");
    let new = base.join("KlyvCode");
    if new.exists() || !old.is_dir() {
        return Ok(false);
    }
    let tmp = base.join("KlyvCode.migrazione");
    let _ = fs::remove_dir_all(&tmp);
    let res = copy_tree(&old, &tmp, RUNTIME).and_then(|n| {
        let check = tree_sizes(&old)?;
        if check != tree_sizes(&tmp)? || check.len() != n {
            return Err("la copia non corrisponde all'originale".into());
        }
        fs::write(
            tmp.join("migrato-dalla-versione-precedente.txt"),
            format!(
                "Impostazioni copiate da {} ({} file). La cartella originale non è stata toccata: \
                 se KlyvCode funziona puoi cancellarla a mano.\n",
                old.display(),
                n
            ),
        )
        .map_err(|e| e.to_string())?;
        fs::rename(&tmp, &new).map_err(|e| e.to_string())
    });
    if res.is_err() {
        let _ = fs::remove_dir_all(&tmp);
    }
    res.map(|_| true)
}

fn copy_tree(from: &Path, to: &Path, skip: &[&str]) -> Result<usize, String> {
    fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut n = 0;
    for e in fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        if skip.iter().any(|s| e.file_name() == *s) {
            continue;
        }
        let t = e.file_type().map_err(|e| e.to_string())?;
        let dest = to.join(e.file_name());
        if t.is_dir() {
            n += copy_tree(&e.path(), &dest, &[])?;
        } else if t.is_file() {
            fs::copy(e.path(), &dest).map_err(|er| format!("{}: {er}", e.path().display()))?;
            n += 1;
        } // collegamenti simbolici: non si seguono
    }
    Ok(n)
}

/// Percorso relativo → dimensione, per confrontare originale e copia.
fn tree_sizes(root: &Path) -> Result<std::collections::BTreeMap<PathBuf, u64>, String> {
    fn walk(
        root: &Path,
        d: &Path,
        out: &mut std::collections::BTreeMap<PathBuf, u64>,
    ) -> Result<(), String> {
        for e in fs::read_dir(d).map_err(|e| format!("{}: {e}", d.display()))? {
            let e = e.map_err(|e| e.to_string())?;
            let t = e.file_type().map_err(|e| e.to_string())?;
            let p = e.path();
            if t.is_dir() {
                walk(root, &p, out)?;
            } else if t.is_file() {
                let len = e.metadata().map_err(|e| e.to_string())?.len();
                out.insert(p.strip_prefix(root).unwrap_or(&p).to_path_buf(), len);
            }
        }
        Ok(())
    }
    let mut out = std::collections::BTreeMap::new();
    walk(root, root, &mut out)?;
    out.retain(|p, _| !p.components().next().is_some_and(|c| RUNTIME.iter().any(|r| c.as_os_str() == *r)));
    Ok(out)
}

/// Scrittura atomica (file temporaneo + rinomina), creando le cartelle.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, data).map_err(|e| format!("{}: {e}", path.display()))?;
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("{}: {e}", path.display())
    })
}

/// Hash breve e stabile (FNV-1a a 64 bit) per i nomi delle cartelle della cronologia.
pub fn short_hash(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

pub fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// `\t`, `\n`, `\r` e `\` come sequenze, per tenere un valore su una riga.
pub fn esc(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

pub fn unesc(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('t') => o.push('\t'),
                Some('n') => o.push('\n'),
                Some('r') => o.push('\r'),
                Some(x) => o.push(x),
                None => {}
            }
        } else {
            o.push(c);
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_roundtrip_and_hash_are_stable() {
        let s = "a\tb\nc\\d\re";
        assert_eq!(unesc(&esc(s)), s);
        assert!(!esc(s).contains('\n') && !esc(s).contains('\t'));
        assert_eq!(short_hash("x"), short_hash("x"));
        assert_ne!(short_hash("x"), short_hash("y"));
        assert_eq!(short_hash("").len(), 16);
    }

    #[test]
    fn atomic_write_creates_folders_and_leaves_no_temp() {
        let d = std::env::temp_dir().join(format!("lc_store_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let f = d.join("a/b/c.txt");
        write_atomic(&f, b"ciao").unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"ciao");
        assert!(!d.join("a/b/c.txt.tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn migration_copies_old_settings_once_and_keeps_the_original() {
        let b = std::env::temp_dir().join(format!("lc_migr_{}", std::process::id()));
        let _ = fs::remove_dir_all(&b);
        assert!(!migrate_from_old_name(&b).unwrap(), "nessuna cartella vecchia");
        write_atomic(&b.join("LoneCode/impostazioni.txt"), b"tema=scuro").unwrap();
        write_atomic(&b.join("LoneCode/cronologia/x/1.txt"), b"abc").unwrap();
        write_atomic(&b.join("LoneCode/instance.txt"), b"port=1\ntoken=x\n").unwrap();
        write_atomic(&b.join("LoneCode/finestra/Default/Cookies"), b"x").unwrap();
        assert!(migrate_from_old_name(&b).unwrap());
        assert_eq!(fs::read(b.join("KlyvCode/impostazioni.txt")).unwrap(), b"tema=scuro");
        assert_eq!(fs::read(b.join("KlyvCode/cronologia/x/1.txt")).unwrap(), b"abc");
        assert!(b.join("KlyvCode/migrato-dalla-versione-precedente.txt").is_file());
        assert!(!b.join("KlyvCode/instance.txt").exists(), "niente file della sessione della versione precedente");
        assert!(!b.join("KlyvCode/finestra").exists());
        assert!(b.join("LoneCode/impostazioni.txt").is_file(), "originale intatto");
        assert!(!b.join("KlyvCode.migrazione").exists());
        // seconda volta: KlyvCode esiste già, non si sovrascrive nulla
        write_atomic(&b.join("KlyvCode/impostazioni.txt"), b"tema=chiaro").unwrap();
        assert!(!migrate_from_old_name(&b).unwrap());
        assert_eq!(fs::read(b.join("KlyvCode/impostazioni.txt")).unwrap(), b"tema=chiaro");
        let _ = fs::remove_dir_all(&b);
    }
}
