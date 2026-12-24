//! Debugger per Java con `jdb`, il debugger ufficiale incluso nel JDK.
//!
//! Il programma parte (come processo normale di KlyvCode, con il suo terminale e il suo
//! input) con l'agente JDWP fermo all'avvio e in ascolto solo su 127.0.0.1; KlyvCode avvia
//! `jdb -attach` e lo comanda dallo stdin/stdout. Lo stato (fermo/in corsa, riga, call
//! stack, variabili) viene esposto con le stesse API `ndbg_*` del debugger di Node.js, così
//! l'interfaccia è la stessa.
//!
//! Niente è simulato: breakpoint, passi, variabili, espressioni e cambio di valore sono
//! quelli di jdb. Condizioni e «fermati alla N-esima volta» li calcola KlyvCode chiedendo a
//! jdb il valore della condizione a ogni passaggio (jdb da solo non le ha).

use crate::procs::Bp;
use crate::server::json_str;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

type Res = Result<crate::actions::Reply, String>;

#[derive(Default, Clone)]
struct Frame {
    name: String,
    file: String,
    line: u32,
}

#[derive(Default)]
struct State {
    version: u64,
    paused: bool,
    ended: bool,
    exc: String,
    frames: Vec<Frame>,
    vars: Vec<(String, String)>,
    /// livello del call stack selezionato in jdb (0 = quello dove il programma è fermo)
    cur: usize,
}

struct Shared {
    buf: Mutex<String>,
    bcv: Condvar,
    state: Mutex<State>,
    scv: Condvar,
}

/// Breakpoint impostato: classe, condizione, «alla volta numero» e passaggi contati.
struct BpInfo {
    class: String,
    cond: String,
    hits: u32,
    seen: u32,
}

pub struct Session {
    stdin: Mutex<ChildStdin>,
    child: Mutex<Child>,
    shared: Arc<Shared>,
    /// un solo scambio comando → risposta alla volta
    cmd: Mutex<()>,
    src_root: PathBuf,
    /// classe → righe che contiene (dalla LineNumberTable di `javap -l`)
    classes: Vec<(String, Vec<u32>)>,
    bps: Mutex<HashMap<u32, BpInfo>>,
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Ok(mut c) = self.child.lock() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

fn registry() -> &'static Mutex<HashMap<String, Arc<Session>>> {
    static R: OnceLock<Mutex<HashMap<String, Arc<Session>>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(HashMap::new()))
}

/// C'è una sessione jdb con questo id (le API `ndbg_*` vanno qui e non a Node.js).
pub fn has(id: &str) -> bool {
    registry().lock().unwrap().contains_key(id)
}

/// Fine del testo con il prompt di jdb: «main[1] » (fermo) oppure «> » (in corsa).
pub fn prompt_end(s: &str) -> Option<usize> {
    let t = s.trim_end_matches(' ');
    if !s.ends_with(' ') {
        return None;
    }
    if let Some(head) = t.strip_suffix('>') {
        if head.is_empty() || head.ends_with('\n') {
            return Some(head.len());
        }
    }
    if let Some(head) = t.strip_suffix(']') {
        let open = head.rfind('[')?;
        let (name_part, num) = (&head[..open], &head[open + 1..]);
        if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let start = name_part.rfind('\n').map_or(0, |i| i + 1);
        let name = &name_part[start..];
        if !name.is_empty() && !name.contains(' ') {
            return Some(start);
        }
    }
    None
}

/// Fine del primo prompt «nome[n] » contenuto nel testo.
fn first_prompt(s: &str) -> Option<usize> {
    s.match_indices("] ").map(|(i, _)| i + 2).find(|&e| prompt_end(&s[..e]).is_some())
}

/// Classe e righe dalla tabella delle righe di `javap -l`.
pub fn parse_javap(text: &str) -> Vec<(String, Vec<u32>)> {
    let mut out: Vec<(String, Vec<u32>)> = Vec::new();
    for l in text.lines() {
        let t = l.trim();
        if !l.starts_with(' ') && t.ends_with('{') && (t.contains("class ") || t.contains("interface ") || t.contains("enum ") || t.contains("record ")) {
            let words: Vec<&str> = t.trim_end_matches('{').split_whitespace().collect();
            if let Some(i) = words.iter().position(|w| matches!(*w, "class" | "interface" | "enum" | "record")) {
                if let Some(n) = words.get(i + 1) {
                    let n = n.split('<').next().unwrap_or(n);
                    out.push((n.to_string(), Vec::new()));
                }
            }
        } else if let Some(rest) = t.strip_prefix("line ") {
            if let (Some(c), Some(n)) = (out.last_mut(), rest.split(':').next().and_then(|x| x.trim().parse().ok())) {
                c.1.push(n);
            }
        }
    }
    out
}

/// La classe a cui appartiene una riga: quella con la riga più vicina (la più interna).
fn class_for(classes: &[(String, Vec<u32>)], line: u32) -> Option<String> {
    if let Some(c) = classes.iter().find(|c| c.1.contains(&line)) {
        // classi interne: la riga esatta vince
        return Some(c.0.clone());
    }
    None
}

/// «[1] pacchetto.Classe.metodo (Classe.java:12)» → livello del call stack.
fn parse_where(text: &str, root: &Path) -> Vec<Frame> {
    let mut v = Vec::new();
    for l in text.lines() {
        let t = l.trim();
        let Some(rest) = t.strip_prefix('[').and_then(|r| r.split_once("] ")).map(|x| x.1) else {
            continue;
        };
        let Some((name, loc)) = rest.rsplit_once(" (") else { continue };
        let loc = loc.trim_end_matches(')');
        let (fname, line) = match loc.rsplit_once(':') {
            Some((f, n)) => (f, n.replace([',', '.'], "").parse().unwrap_or(0)),
            None => (loc, 0),
        };
        // pacchetto dal nome qualificato: a.b.Classe.metodo → a/b/File.java
        let parts: Vec<&str> = name.split('.').collect();
        let pkg = if parts.len() > 2 { parts[..parts.len() - 2].join("/") } else { String::new() };
        let file = if fname.ends_with(".java") {
            let p = if pkg.is_empty() { root.join(fname) } else { root.join(&pkg).join(fname) };
            if p.is_file() { p.display().to_string() } else { fname.to_string() }
        } else {
            fname.to_string()
        };
        v.push(Frame { name: name.to_string(), file, line });
    }
    v
}

/// «nome = valore» delle variabili (argomenti e locali) dalla risposta di `locals`.
fn parse_locals(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let (n, v) = l.split_once(" = ")?;
            let n = n.trim();
            (!n.is_empty() && n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$'))
                .then(|| (n.to_string(), v.trim().to_string()))
        })
        .collect()
}

/// Valore di `print espr`: « espr = valore».
fn parse_print(text: &str, expr: &str) -> Result<String, String> {
    let t = text.trim();
    if t.contains("ParseException") || t.contains("Name unknown") || t.starts_with("No ") || t.contains("Exception") && !t.contains(" = ") {
        return Err(t.lines().last().unwrap_or(t).replace("com.sun.tools.example.debug.expr.", ""));
    }
    let pre = format!("{expr} = ");
    Ok(t.strip_prefix(&pre).map(str::to_string).unwrap_or_else(|| t.split_once(" = ").map_or(t.to_string(), |x| x.1.to_string())))
}

impl Session {
    /// Invia un comando e aspetta il prompt successivo; ritorna il testo della risposta.
    fn send(&self, cmd: &str, timeout: Duration) -> Result<String, String> {
        let _g = self.cmd.lock().unwrap();
        let start = self.shared.buf.lock().unwrap().len();
        {
            let mut w = self.stdin.lock().unwrap();
            w.write_all(format!("{cmd}\n").as_bytes()).map_err(|e| format!("jdb non risponde: {e}"))?;
            let _ = w.flush();
        }
        let deadline = Instant::now() + timeout;
        let mut b = self.shared.buf.lock().unwrap();
        loop {
            let tail = &b[start.min(b.len())..];
            if let Some(e) = prompt_end(tail) {
                return Ok(tail[..e].to_string());
            }
            if self.shared.state.lock().unwrap().ended {
                return Err("il programma è terminato".into());
            }
            let now = Instant::now();
            if now >= deadline {
                return Err("jdb non ha risposto in tempo".into());
            }
            b = self.shared.bcv.wait_timeout(b, deadline - now).unwrap().0;
        }
    }

    /// Invia un comando senza aspettare (continua, passo): la fermata arriva come evento.
    fn fire(&self, cmd: &str) -> Result<(), String> {
        let _g = self.cmd.lock().unwrap();
        let mut w = self.stdin.lock().unwrap();
        w.write_all(format!("{cmd}\n").as_bytes()).map_err(|e| format!("jdb non risponde: {e}"))?;
        let _ = w.flush();
        Ok(())
    }

    fn bump(&self, f: impl FnOnce(&mut State)) {
        let mut st = self.shared.state.lock().unwrap();
        f(&mut st);
        st.version += 1;
        self.shared.scv.notify_all();
    }

    /// Rilegge call stack e variabili del livello `frame`.
    fn refresh(&self, frame: usize) {
        let w = self.send("where", Duration::from_secs(10)).unwrap_or_default();
        let frames = parse_where(&w, &self.src_root);
        let frame = frame.min(frames.len().saturating_sub(1));
        let cur = self.shared.state.lock().unwrap().cur;
        if frame > cur {
            let _ = self.send(&format!("up {}", frame - cur), Duration::from_secs(10));
        } else if frame < cur {
            let _ = self.send(&format!("down {}", cur - frame), Duration::from_secs(10));
        }
        let l = self.send("locals", Duration::from_secs(10)).unwrap_or_default();
        let vars = parse_locals(&l);
        self.bump(|st| {
            st.frames = frames;
            st.vars = vars;
            st.cur = frame;
        });
    }

    /// Una fermata (breakpoint, passo, eccezione) letta da jdb.
    fn on_stop(&self, kind: &str, block: &str) {
        let line = block
            .split("line=")
            .nth(1)
            .and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next())
            .and_then(|n| n.parse::<u32>().ok())
            .unwrap_or(0);
        if kind == "bp" {
            // condizione e conteggio: se non è il momento di fermarsi si riparte
            let (cond, hits) = match self.bps.lock().unwrap().get(&line) {
                Some(b) => (b.cond.clone(), b.hits),
                None => (String::new(), 0),
            };
            if !cond.is_empty() {
                let v = self.send(&format!("print {cond}"), Duration::from_secs(10)).ok().and_then(|t| parse_print(&t, &cond).ok());
                if v.as_deref() != Some("true") {
                    let _ = self.fire("cont");
                    return;
                }
            }
            if hits > 1 {
                let n = {
                    let mut m = self.bps.lock().unwrap();
                    let b = m.get_mut(&line);
                    b.map(|b| {
                        b.seen += 1;
                        b.seen
                    })
                    .unwrap_or(hits)
                };
                if n < hits {
                    let _ = self.fire("cont");
                    return;
                }
            }
        }
        let exc = if kind == "exc" {
            block
                .split("Exception occurred:")
                .nth(1)
                .map(|r| r.split('"').next().unwrap_or("").trim().to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };
        {
            // una sola notifica, quando call stack e variabili sono pronti
            let mut st = self.shared.state.lock().unwrap();
            st.paused = true;
            st.exc = exc;
            st.cur = 0;
        }
        self.refresh(0);
    }
}

/// Legge l'output di jdb e riconosce le fermate e la fine del programma.
fn watch_events(sess: Arc<Session>) {
    let mut cursor = 0usize;
    loop {
        let (block, kind, next) = {
            let mut b = sess.shared.buf.lock().unwrap();
            loop {
                if sess.shared.state.lock().unwrap().ended {
                    return;
                }
                let tail = &b[cursor.min(b.len())..];
                let marks = [("Breakpoint hit:", "bp"), ("Step completed:", "step"), ("Exception occurred:", "exc"), ("The application exited", "end"), ("application disconnected", "end")];
                let found = marks.iter().filter_map(|(m, k)| tail.find(m).map(|i| (i, *k))).min_by_key(|x| x.0);
                match found {
                    Some((_, "end")) => {
                        break (String::new(), "end", b.len());
                    }
                    Some((i, k)) => {
                        // il blocco è completo quando arriva il prompt dopo la fermata
                        let after = &tail[i..];
                        if let Some(e) = first_prompt(after) {
                            let end = cursor + i + e;
                            break (after[..e].to_string(), k, end);
                        }
                    }
                    None => {
                        cursor = b.len().saturating_sub(40).max(cursor);
                    }
                }
                b = sess.shared.bcv.wait_timeout(b, Duration::from_millis(500)).unwrap().0;
            }
        };
        cursor = next;
        if kind == "end" {
            sess.bump(|st| {
                st.ended = true;
                st.paused = false;
            });
            return;
        }
        sess.on_stop(kind, &block);
    }
}

/// Compila con le informazioni di debug in una cartella temporanea.
/// Ritorna (cartella delle classi, classe principale, radice dei sorgenti).
pub fn compile(file: &Path) -> Result<(PathBuf, String, PathBuf), String> {
    let javac = klyvcode_run::find_working("javac").ok_or("javac non è installato: per il debug di Java serve il JDK (installalo da «Compilatori e interpreti»)")?;
    let out = crate::selfcheck::private_temp_dir("klyvcode-jdb")?;
    let src = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let pkg = src
        .lines()
        .map(str::trim)
        .find_map(|l| l.strip_prefix("package ").map(|r| r.trim_end_matches(';').trim().to_string()))
        .unwrap_or_default();
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("Main").to_string();
    let main = if pkg.is_empty() { stem } else { format!("{pkg}.{stem}") };
    let dir = file.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf();
    let mut root = dir.clone();
    if !pkg.is_empty() {
        for _ in pkg.split('.') {
            root = root.parent().map(Path::to_path_buf).unwrap_or(root);
        }
    }
    let r = klyvcode_run::run(
        &javac.to_string_lossy(),
        &["-g", "-encoding", "UTF-8", "-d", &out.to_string_lossy(), &file.to_string_lossy()],
        &klyvcode_run::RunConfig {
            timeout: Duration::from_secs(120),
            cwd: Some(dir),
            env: crate::runner::host_env(),
            ..Default::default()
        },
    );
    match r {
        Ok(o) if o.exit_code == Some(0) => Ok((out, main, root)),
        Ok(o) => {
            let _ = std::fs::remove_dir_all(&out);
            Err(format!("javac: errori di compilazione\n{}", o.stderr.trim()))
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&out);
            Err(format!("javac non si avvia: {e:?}"))
        }
    }
}

/// Classi compilate e righe di ciascuna (per «stop at Classe:riga»).
fn class_lines(classes_dir: &Path) -> Vec<(String, Vec<u32>)> {
    let mut names = Vec::new();
    fn walk(d: &Path, base: &Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, base, out);
            } else if p.extension().is_some_and(|x| x == "class") {
                if let Ok(r) = p.strip_prefix(base) {
                    let s = r.with_extension("").to_string_lossy().replace(['/', '\\'], ".");
                    out.push(s);
                }
            }
        }
    }
    walk(classes_dir, classes_dir, &mut names);
    let Some(javap) = klyvcode_run::find_working("javap") else { return Vec::new() };
    let mut args: Vec<String> = vec!["-l".into(), "-p".into(), "-cp".into(), classes_dir.display().to_string()];
    args.extend(names);
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    klyvcode_run::run(
        &javap.to_string_lossy(),
        &a,
        &klyvcode_run::RunConfig { timeout: Duration::from_secs(60), env: crate::runner::host_env(), ..Default::default() },
    )
    .map(|o| parse_javap(&o.stdout))
    .unwrap_or_default()
}

/// Si collega con jdb al programma in ascolto su `port` e imposta i breakpoint.
pub fn attach(id: &str, port: u16, classes_dir: &Path, src_root: &Path, bps: &[Bp], exceptions: bool) -> Result<(), String> {
    let jdb = klyvcode_run::find_working("jdb").ok_or("jdb non è installato: è incluso nel JDK (installalo da «Compilatori e interpreti»)")?;
    let classes = class_lines(classes_dir);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let mut cmd = Command::new(&jdb);
        // non «-attach»: su Windows jdb lo intende come memoria condivisa, non come porta
        cmd.args(["-connect", &format!("com.sun.jdi.SocketAttach:hostname=127.0.0.1,port={port}"), "-sourcepath", &src_root.display().to_string()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().map_err(|e| format!("jdb non si avvia: {e}"))?;
        let stdin = child.stdin.take().ok_or("jdb: stdin")?;
        let mut stdout = child.stdout.take().ok_or("jdb: stdout")?;
        let mut stderr = child.stderr.take().ok_or("jdb: stderr")?;
        let shared = Arc::new(Shared { buf: Mutex::new(String::new()), bcv: Condvar::new(), state: Mutex::new(State::default()), scv: Condvar::new() });
        let sh = Arc::clone(&shared);
        std::thread::spawn(move || {
            let mut b = [0u8; 4096];
            loop {
                match stdout.read(&mut b) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let mut s = sh.buf.lock().unwrap();
                        s.push_str(&String::from_utf8_lossy(&b[..n]).replace('\r', ""));
                        sh.bcv.notify_all();
                    }
                }
            }
            let mut st = sh.state.lock().unwrap();
            st.ended = true;
            st.paused = false;
            st.version += 1;
            sh.scv.notify_all();
            sh.bcv.notify_all();
        });
        let sh2 = Arc::clone(&shared);
        std::thread::spawn(move || {
            let mut b = [0u8; 4096];
            while let Ok(n) = stderr.read(&mut b) {
                if n == 0 {
                    break;
                }
                let mut s = sh2.buf.lock().unwrap();
                s.push_str(&String::from_utf8_lossy(&b[..n]).replace('\r', ""));
                sh2.bcv.notify_all();
            }
        });
        // primo prompt: collegato (oppure jdb è uscito perché il programma non ascoltava ancora)
        let ok = {
            let until = Instant::now() + Duration::from_secs(10);
            let mut b = shared.buf.lock().unwrap();
            loop {
                if prompt_end(&b).is_some() {
                    break true;
                }
                if shared.state.lock().unwrap().ended || Instant::now() >= until {
                    break false;
                }
                b = shared.bcv.wait_timeout(b, Duration::from_millis(200)).unwrap().0;
            }
        };
        if !ok {
            let _ = child.kill();
            let _ = child.wait();
            if Instant::now() >= deadline {
                return Err("jdb non riesce a collegarsi al programma Java".into());
            }
            std::thread::sleep(Duration::from_millis(300));
            continue;
        }
        let sess = Arc::new(Session {
            stdin: Mutex::new(stdin),
            child: Mutex::new(child),
            shared,
            cmd: Mutex::new(()),
            src_root: src_root.to_path_buf(),
            classes,
            bps: Mutex::new(HashMap::new()),
        });
        // eccezioni non gestite: jdb si ferma da solo; si spegne se non richiesto
        if !exceptions {
            let _ = sess.send("ignore uncaught java.lang.Throwable", Duration::from_secs(10));
        }
        for b in bps {
            set_break(&sess, b)?;
        }
        registry().lock().unwrap().insert(id.to_string(), Arc::clone(&sess));
        let s2 = Arc::clone(&sess);
        std::thread::spawn(move || watch_events(s2));
        sess.fire("resume")?;
        return Ok(());
    }
}

fn set_break(sess: &Session, b: &Bp) -> Result<(), String> {
    let class = class_for(&sess.classes, b.line).ok_or_else(|| format!("riga {}: non contiene codice eseguibile (scegli una riga con un'istruzione)", b.line))?;
    let r = sess.send(&format!("stop at {class}:{}", b.line), Duration::from_secs(10))?;
    if r.contains("Unable to set") || r.contains("No code at line") {
        return Err(format!("riga {}: {}", b.line, r.trim()));
    }
    sess.bps.lock().unwrap().insert(b.line, BpInfo { class, cond: b.cond.clone(), hits: b.hits, seen: 0 });
    Ok(())
}

fn get(p: &crate::actions::Params) -> Result<Arc<Session>, String> {
    let id = p.get("id").map(String::as_str).unwrap_or("");
    registry().lock().unwrap().get(id).cloned().ok_or_else(|| "il debugger non è attivo".to_string())
}

fn state_json(s: &Session) -> String {
    let st = s.shared.state.lock().unwrap();
    let f = st.frames.get(st.cur).cloned().unwrap_or_default();
    let fl: Vec<String> = st
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| format!(r#"{{"i":{i},"name":{},"file":{},"line":{}}}"#, json_str(&f.name), json_str(&f.file), f.line))
        .collect();
    format!(
        r#"{{"version":{},"paused":{},"ended":{},"reason":"","exc":{},"file":{},"line":{},"frame":{},"frames":[{}],"vars":[{}]}}"#,
        st.version,
        st.paused,
        st.ended,
        json_str(&st.exc),
        json_str(if st.paused { &f.file } else { "" }),
        if st.paused { f.line } else { 0 },
        st.cur,
        fl.join(","),
        st.vars.iter().map(|(n, v)| format!("[{},{}]", json_str(n), json_str(v))).collect::<Vec<_>>().join(",")
    )
}

/// API `ndbg_*` per le sessioni jdb (stessa forma del debugger di Node.js).
pub fn handle(name: &str, p: &crate::actions::Params) -> Option<Res> {
    let r: Result<String, String> = (|| {
        let s = get(p)?;
        let paused = || s.shared.state.lock().unwrap().paused;
        match name {
            "ndbg_wait" => {
                let since: u64 = p.get("since").and_then(|v| v.parse().ok()).unwrap_or(0);
                let deadline = Instant::now() + Duration::from_secs(20);
                {
                    let mut st = s.shared.state.lock().unwrap();
                    while st.version <= since && !st.ended {
                        let now = Instant::now();
                        if now >= deadline {
                            break;
                        }
                        st = s.shared.scv.wait_timeout(st, deadline - now).unwrap().0;
                    }
                }
                let out = state_json(&s);
                if s.shared.state.lock().unwrap().ended {
                    registry().lock().unwrap().remove(p.get("id").map(String::as_str).unwrap_or(""));
                }
                Ok(out)
            }
            "ndbg_state" => {
                if let Some(f) = p.get("frame").and_then(|f| f.parse::<usize>().ok()) {
                    if paused() {
                        s.refresh(f);
                    }
                }
                Ok(state_json(&s))
            }
            "ndbg_cmd" => {
                let c = match p.get("cmd").map(String::as_str).unwrap_or("") {
                    "c" => "cont",
                    "n" => "next",
                    "s" => "step",
                    "r" => "step up",
                    c => return Err(format!("comando sconosciuto: {c}")),
                };
                if !paused() {
                    return Err("il programma non è fermo".into());
                }
                s.bump(|st| {
                    st.paused = false;
                    st.exc.clear();
                });
                s.fire(c)?;
                Ok(String::new())
            }
            "ndbg_eval" => {
                let expr = p.get("expr").map(|e| e.trim()).unwrap_or("");
                if expr.is_empty() || expr.contains(['\n', '\r']) {
                    return Err("scrivi un'espressione su una riga".into());
                }
                if !paused() {
                    return Err("il programma non è fermo: le espressioni si calcolano quando è fermo".into());
                }
                let t = s.send(&format!("print {expr}"), Duration::from_secs(10))?;
                parse_print(&t, expr)
            }
            "ndbg_setvar" => {
                let n = p.get("name").map(|v| v.trim()).unwrap_or("");
                let v = p.get("value").map(|v| v.trim()).unwrap_or("");
                if n.is_empty() || v.is_empty() || v.contains(['\n', '\r']) || !n.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$' || c == '.') {
                    return Err("servono il nome di una variabile e il nuovo valore".into());
                }
                if !paused() {
                    return Err("il programma non è fermo".into());
                }
                let t = s.send(&format!("set {n} = {v}"), Duration::from_secs(10))?;
                if t.contains("Exception") || t.contains("Name unknown") || !t.contains(" = ") {
                    return Err(format!("valore non valido: {}", t.trim()));
                }
                let cur = s.shared.state.lock().unwrap().cur;
                s.refresh(cur);
                let after = s.send(&format!("print {n}"), Duration::from_secs(10))?;
                parse_print(&after, n)
            }
            "ndbg_break" => {
                let line: u32 = p.get("line").and_then(|l| l.parse().ok()).ok_or("manca la riga")?;
                if let Some(old) = s.bps.lock().unwrap().remove(&line) {
                    let _ = s.send(&format!("clear {}:{line}", old.class), Duration::from_secs(10));
                }
                if p.get("remove").is_some_and(|v| v == "1") {
                    return Ok(String::new());
                }
                let b = crate::procs::breakpoints(p)?.into_iter().next().unwrap_or(Bp { line, cond: String::new(), hits: 0 });
                set_break(&s, &Bp { line, ..b })?;
                Ok(String::new())
            }
            _ => Err(format!("{name}: non disponibile per Java")),
        }
    })();
    Some(r.map(|text| crate::actions::Reply { text }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_and_parsing() {
        assert_eq!(prompt_end("Set uncaught\nmain[1] "), Some(13));
        assert_eq!(prompt_end("All threads resumed.\n> "), Some(21));
        assert_eq!(prompt_end("> "), Some(0));
        assert_eq!(prompt_end("Breakpoint hit: ...\n3   int c;\n"), None);
        assert_eq!(prompt_end("x = a[1] "), None);
        let w = parse_where("  [1] Ciao.somma (Ciao.java:3)\n  [2] Ciao.main (Ciao.java:1.234)\n", Path::new("/nessuna"));
        assert_eq!(w.len(), 2);
        assert_eq!((w[0].name.as_str(), w[0].line), ("Ciao.somma", 3));
        assert_eq!(w[1].line, 1234);
        let l = parse_locals("Method arguments:\na = 3\nb = 4\nLocal variables:\ns = \"ok\"\n");
        assert_eq!(l, vec![("a".into(), "3".into()), ("b".into(), "4".into()), ("s".into(), "\"ok\"".into())]);
        assert_eq!(parse_print(" a+b = 7\n", "a+b").unwrap(), "7");
        assert!(parse_print("com.sun.tools.example.debug.expr.ParseException: Name unknown: z\n", "z").is_err());
        let c = parse_javap("Compiled from \"A.java\"\npublic class A {\n  static int f();\n    LineNumberTable:\n      line 3: 0\n      line 4: 4\n}\nclass B {\n    LineNumberTable:\n      line 9: 0\n}\n");
        assert_eq!(c, vec![("A".to_string(), vec![3, 4]), ("B".to_string(), vec![9])]);
        assert_eq!(class_for(&c, 9).as_deref(), Some("B"));
        assert_eq!(class_for(&c, 7), None);
    }
}
