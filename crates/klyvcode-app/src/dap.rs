//! Client del Debug Adapter Protocol (DAP), lo standard dei debugger di VS Code.
//!
//! Primo adattatore: **debugpy** per Python (`python -m debugpy --listen 127.0.0.1:PORTA
//! --wait-for-client file.py`). Il programma gira come sessione normale (output e input nel
//! terminale di KlyvCode); questo modulo si collega in TCP solo su 127.0.0.1 e offre le stesse
//! API `ndbg_*` dei debugger di Node.js e Java: breakpoint (anche con condizione e conteggio),
//! passi, call stack, variabili, espressioni, modifica delle variabili, eccezioni non gestite.
//! Senza debugpy resta il debugger testuale con pdb.

use crate::json::{self, Json};
use crate::procs::Bp;
use crate::server::json_str;
use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

type Res = Result<crate::actions::Reply, String>;

#[derive(Default, Clone)]
struct Frame {
    id: i64,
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
    thread: i64,
    frames: Vec<Frame>,
    cur: usize,
    vars: Vec<(String, String)>,
    locals_ref: i64,
}

pub struct Dap {
    w: Mutex<TcpStream>,
    seq: AtomicI64,
    pending: Mutex<HashMap<i64, mpsc::Sender<Json>>>,
    state: Mutex<State>,
    cv: Condvar,
    initialized: (Mutex<bool>, Condvar),
    file: String,
    bps: Mutex<BTreeMap<u32, Bp>>,
    /// volte in cui la condizione di un breakpoint è stata vera (per «fermati alla N-esima volta»)
    hits: Mutex<HashMap<u32, u32>>,
}

fn registry() -> &'static Mutex<HashMap<String, Arc<Dap>>> {
    static R: OnceLock<Mutex<HashMap<String, Arc<Dap>>>> = OnceLock::new();
    R.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn has(id: &str) -> bool {
    registry().lock().unwrap().contains_key(id)
}

/// Legge un messaggio DAP: intestazioni, riga vuota, corpo JSON di `Content-Length` byte.
fn read_msg(r: &mut impl BufRead) -> Option<Json> {
    let mut len = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(v) = line.strip_prefix("Content-Length:") {
            len = v.trim().parse::<usize>().ok();
        }
    }
    let n = len.filter(|n| *n <= 64 << 20)?;
    let mut body = vec![0; n];
    r.read_exact(&mut body).ok()?;
    json::parse(&String::from_utf8_lossy(&body)).ok()
}

fn s(j: &Json, k: &str) -> String {
    j.get(k).and_then(Json::as_str).unwrap_or("").to_string()
}
fn n(j: &Json, k: &str) -> i64 {
    j.get(k).and_then(Json::as_f64).unwrap_or(0.0) as i64
}

impl Dap {
    fn send(&self, body: &str) -> Result<(), String> {
        let mut w = self.w.lock().unwrap();
        w.write_all(format!("Content-Length: {}\r\n\r\n{body}", body.len()).as_bytes())
            .and_then(|_| w.flush())
            .map_err(|e| format!("il debugger non risponde più: {e}"))
    }

    /// Richiesta DAP; restituisce il `body` della risposta (o il messaggio d'errore dell'adattatore).
    fn request(&self, cmd: &str, args: &str, wait: Duration) -> Result<Json, String> {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        self.pending.lock().unwrap().insert(seq, tx);
        self.send(&format!(
            r#"{{"seq":{seq},"type":"request","command":{},"arguments":{args}}}"#,
            json_str(cmd)
        ))?;
        let r = rx.recv_timeout(wait).map_err(|_| {
            self.pending.lock().unwrap().remove(&seq);
            format!("il debugger non ha risposto a «{cmd}»")
        })?;
        if r.get("success").and_then(Json::as_bool) == Some(true) {
            Ok(r.get("body").cloned().unwrap_or(Json::Null))
        } else {
            let m = r
                .get("body")
                .and_then(|b| b.get("error"))
                .and_then(|e| e.get("format"))
                .and_then(Json::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| s(&r, "message"));
            Err(if m.is_empty() { format!("«{cmd}» non riuscito") } else { m })
        }
    }

    fn bump(&self, f: impl FnOnce(&mut State)) {
        let mut st = self.state.lock().unwrap();
        f(&mut st);
        st.version += 1;
        self.cv.notify_all();
    }

    /// Variabili locali (e globali) di un frame; i gruppi «… variables» di debugpy esclusi.
    fn load_vars(&self, frame: usize) {
        let fid = match self.state.lock().unwrap().frames.get(frame) {
            Some(f) => f.id,
            None => return,
        };
        let w = Duration::from_secs(10);
        let Ok(sc) = self.request("scopes", &format!(r#"{{"frameId":{fid}}}"#), w) else {
            return;
        };
        let scopes = sc.get("scopes").and_then(Json::as_array).unwrap_or(&[]);
        let mut vars: Vec<(String, String)> = Vec::new();
        let mut locals_ref = 0;
        for (i, scope) in scopes.iter().take(2).enumerate() {
            let r = n(scope, "variablesReference");
            if r == 0 {
                continue;
            }
            if i == 0 {
                locals_ref = r;
            }
            if let Ok(v) = self.request("variables", &format!(r#"{{"variablesReference":{r}}}"#), w) {
                for x in v.get("variables").and_then(Json::as_array).unwrap_or(&[]) {
                    let name = s(x, "name");
                    if name.ends_with(" variables") || name.starts_with("__") || vars.iter().any(|(k, _)| *k == name) {
                        continue;
                    }
                    vars.push((name, s(x, "value")));
                }
            }
        }
        let mut st = self.state.lock().unwrap();
        st.vars = vars;
        st.locals_ref = locals_ref;
        st.cur = frame;
    }

    fn on_stopped(self: &Arc<Self>, ev: Json) {
        let body = ev.get("body").cloned().unwrap_or(Json::Null);
        let tid = n(&body, "threadId");
        let reason = s(&body, "reason");
        let me = Arc::clone(self);
        // le richieste si fanno da un altro thread: il lettore deve restare libero per le risposte
        thread::spawn(move || {
            let w = Duration::from_secs(10);
            let frames: Vec<Frame> = me
                .request("stackTrace", &format!(r#"{{"threadId":{tid},"levels":30}}"#), w)
                .ok()
                .and_then(|b| b.get("stackFrames").and_then(Json::as_array).map(|a| a.to_vec()))
                .unwrap_or_default()
                .iter()
                .map(|f| Frame {
                    id: n(f, "id"),
                    name: s(f, "name"),
                    file: f.get("source").map(|x| s(x, "path")).unwrap_or_default(),
                    line: n(f, "line") as u32,
                })
                .collect();
            // conteggio fatto da KlyvCode: debugpy con condizione e conteggio insieme ignora la condizione
            if reason == "breakpoint" {
                let line = frames.first().map_or(0, |f| f.line);
                let need = me.bps.lock().unwrap().get(&line).map_or(0, |b| b.hits);
                if need > 1 {
                    let mut h = me.hits.lock().unwrap();
                    let c = h.entry(line).or_insert(0);
                    *c += 1;
                    if *c < need {
                        drop(h);
                        let _ = me.request("continue", &format!(r#"{{"threadId":{tid}}}"#), w);
                        return;
                    }
                }
            }
            let exc = if reason == "exception" {
                me.request("exceptionInfo", &format!(r#"{{"threadId":{tid}}}"#), w)
                    .map(|b| {
                        let id = s(&b, "exceptionId");
                        let d = s(&b, "description");
                        if d.is_empty() {
                            id
                        } else {
                            format!("{id}: {d}")
                        }
                    })
                    .unwrap_or_else(|_| s(&body, "text"))
            } else {
                String::new()
            };
            {
                let mut st = me.state.lock().unwrap();
                st.thread = tid;
                st.frames = frames;
                st.exc = exc;
            }
            me.load_vars(0);
            me.bump(|st| st.paused = true);
        });
    }

    fn reader(self: Arc<Self>, stream: TcpStream) {
        let mut r = BufReader::new(stream);
        while let Some(m) = read_msg(&mut r) {
            match m.get("type").and_then(Json::as_str) {
                Some("response") => {
                    if let Some(tx) = self.pending.lock().unwrap().remove(&n(&m, "request_seq")) {
                        let _ = tx.send(m);
                    }
                }
                Some("event") => match m.get("event").and_then(Json::as_str) {
                    Some("initialized") => {
                        *self.initialized.0.lock().unwrap() = true;
                        self.initialized.1.notify_all();
                    }
                    Some("stopped") => self.on_stopped(m),
                    Some("continued") => self.bump(|st| {
                        st.paused = false;
                        st.exc.clear();
                    }),
                    Some("terminated") | Some("exited") => self.bump(|st| {
                        st.paused = false;
                        st.ended = true;
                    }),
                    _ => {}
                },
                _ => {}
            }
        }
        self.bump(|st| {
            st.paused = false;
            st.ended = true;
        });
    }

    fn set_breakpoints(&self) -> Result<(), String> {
        let list: Vec<String> = self
            .bps
            .lock()
            .unwrap()
            .values()
            .map(|b| {
                let mut o = format!(r#"{{"line":{}"#, b.line);
                if !b.cond.is_empty() {
                    o.push_str(&format!(r#","condition":{}"#, json_str(&b.cond)));
                }
                o + "}"
            })
            .collect();
        self.request(
            "setBreakpoints",
            &format!(
                r#"{{"source":{{"path":{}}},"breakpoints":[{}]}}"#,
                json_str(&self.file),
                list.join(",")
            ),
            Duration::from_secs(10),
        )
        .map(|_| ())
    }
}

/// Si collega all'adattatore (debugpy in ascolto), imposta breakpoint ed eccezioni e fa partire il programma.
pub fn attach(id: &str, port: u16, file: &str, bps: &[Bp]) -> Result<(), String> {
    let deadline = Instant::now() + Duration::from_secs(20);
    let stream = loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(s) => break s,
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(format!("debugpy non risponde sulla porta {port}: {e}")),
        }
    };
    let d = Arc::new(Dap {
        w: Mutex::new(stream.try_clone().map_err(|e| e.to_string())?),
        seq: AtomicI64::new(1),
        pending: Mutex::new(HashMap::new()),
        state: Mutex::new(State::default()),
        cv: Condvar::new(),
        initialized: (Mutex::new(false), Condvar::new()),
        file: file.to_string(),
        bps: Mutex::new(bps.iter().map(|b| (b.line, b.clone())).collect()),
        hits: Mutex::new(HashMap::new()),
    });
    thread::spawn({
        let d = Arc::clone(&d);
        move || d.reader(stream)
    });
    let w = Duration::from_secs(15);
    d.request(
        "initialize",
        r#"{"clientID":"klyvcode","clientName":"KlyvCode","adapterID":"debugpy","pathFormat":"path","linesStartAt1":true,"columnsStartAt1":true}"#,
        w,
    )?;
    // la risposta ad «attach» arriva dopo configurationDone: si manda senza aspettarla
    let seq = d.seq.fetch_add(1, Ordering::SeqCst);
    d.send(&format!(
        r#"{{"seq":{seq},"type":"request","command":"attach","arguments":{{"justMyCode":true}}}}"#
    ))?;
    {
        let mut ok = d.initialized.0.lock().unwrap();
        while !*ok {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("debugpy non ha completato l'avvio".into());
            }
            ok = d.initialized.1.wait_timeout(ok, left).unwrap().0;
        }
    }
    d.set_breakpoints()?;
    d.request("setExceptionBreakpoints", r#"{"filters":["uncaught"]}"#, w)?;
    registry().lock().unwrap().insert(id.to_string(), Arc::clone(&d));
    d.request("configurationDone", "{}", w)?;
    Ok(())
}

fn state_json(d: &Dap) -> String {
    let st = d.state.lock().unwrap();
    let f = st.frames.get(st.cur).cloned().unwrap_or_default();
    let fl: Vec<String> = st
        .frames
        .iter()
        .enumerate()
        .map(|(i, f)| {
            format!(
                r#"{{"i":{i},"name":{},"file":{},"line":{}}}"#,
                json_str(&f.name),
                json_str(&f.file),
                f.line
            )
        })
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
        st.vars
            .iter()
            .map(|(n, v)| format!("[{},{}]", json_str(n), json_str(v)))
            .collect::<Vec<_>>()
            .join(",")
    )
}

/// API `ndbg_*` per le sessioni DAP (stessa forma dei debugger di Node.js e Java).
pub fn handle(name: &str, p: &crate::actions::Params) -> Option<Res> {
    let r: Result<String, String> = (|| {
        let key = p.get("id").map(String::as_str).unwrap_or("");
        let d = registry()
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or("il debugger non è attivo")?;
        let paused = || d.state.lock().unwrap().paused;
        let w = Duration::from_secs(10);
        match name {
            "ndbg_wait" => {
                let since: u64 = p.get("since").and_then(|v| v.parse().ok()).unwrap_or(0);
                let deadline = Instant::now() + Duration::from_secs(20);
                {
                    let mut st = d.state.lock().unwrap();
                    while st.version <= since && !st.ended {
                        let now = Instant::now();
                        if now >= deadline {
                            break;
                        }
                        st = d.cv.wait_timeout(st, deadline - now).unwrap().0;
                    }
                }
                let out = state_json(&d);
                if d.state.lock().unwrap().ended {
                    registry().lock().unwrap().remove(key);
                }
                Ok(out)
            }
            "ndbg_state" => {
                if let Some(f) = p.get("frame").and_then(|f| f.parse::<usize>().ok()) {
                    if paused() {
                        d.load_vars(f);
                    }
                }
                Ok(state_json(&d))
            }
            "ndbg_cmd" => {
                let c = match p.get("cmd").map(String::as_str).unwrap_or("") {
                    "c" => "continue",
                    "n" => "next",
                    "s" => "stepIn",
                    "r" => "stepOut",
                    c => return Err(format!("comando sconosciuto: {c}")),
                };
                if !paused() {
                    return Err("il programma non è fermo".into());
                }
                let tid = d.state.lock().unwrap().thread;
                d.bump(|st| {
                    st.paused = false;
                    st.exc.clear();
                });
                d.request(c, &format!(r#"{{"threadId":{tid}}}"#), w)?;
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
                let fid = {
                    let st = d.state.lock().unwrap();
                    let i = p
                        .get("frame")
                        .and_then(|f| f.parse::<usize>().ok())
                        .unwrap_or(st.cur);
                    st.frames.get(i).map_or(0, |f| f.id)
                };
                let b = d.request(
                    "evaluate",
                    &format!(
                        r#"{{"expression":{},"frameId":{fid},"context":"repl"}}"#,
                        json_str(expr)
                    ),
                    w,
                )?;
                Ok(s(&b, "result"))
            }
            "ndbg_setvar" => {
                let nm = p.get("name").map(|v| v.trim()).unwrap_or("");
                let v = p.get("value").map(|v| v.trim()).unwrap_or("");
                if nm.is_empty() || v.is_empty() || v.contains(['\n', '\r']) {
                    return Err("servono il nome di una variabile e il nuovo valore".into());
                }
                if !paused() {
                    return Err("il programma non è fermo".into());
                }
                let (r, cur) = {
                    let st = d.state.lock().unwrap();
                    (st.locals_ref, st.cur)
                };
                let b = d.request(
                    "setVariable",
                    &format!(
                        r#"{{"variablesReference":{r},"name":{},"value":{}}}"#,
                        json_str(nm),
                        json_str(v)
                    ),
                    w,
                )?;
                d.load_vars(cur);
                d.bump(|_| {});
                Ok(s(&b, "value"))
            }
            "ndbg_break" => {
                let line: u32 = p
                    .get("line")
                    .and_then(|l| l.parse().ok())
                    .ok_or("manca la riga")?;
                if p.get("remove").is_some_and(|v| v == "1") {
                    d.bps.lock().unwrap().remove(&line);
                } else {
                    let b = crate::procs::breakpoints(p)?
                        .into_iter()
                        .next()
                        .unwrap_or(Bp { line, cond: String::new(), hits: 0 });
                    d.bps.lock().unwrap().insert(line, Bp { line, ..b });
                }
                d.set_breakpoints()?;
                Ok(String::new())
            }
            _ => Err(format!("{name}: non disponibile con questo debugger")),
        }
    })();
    Some(r.map(|text| crate::actions::Reply { text }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_framed_by_content_length() {
        let raw = "Content-Length: 24\r\n\r\n{\"type\":\"event\",\"seq\":1}Content-Length: 2\r\nX: y\r\n\r\n{}";
        let mut r = BufReader::new(raw.as_bytes());
        let first = read_msg(&mut r).unwrap();
        assert_eq!(first.get("type").and_then(Json::as_str), Some("event"));
        assert!(matches!(read_msg(&mut r), Some(Json::Obj(_))));
        assert!(read_msg(&mut r).is_none());
        let mut bad = BufReader::new("Content-Length: 99999999999\r\n\r\n".as_bytes());
        assert!(read_msg(&mut bad).is_none(), "corpo enorme rifiutato");
    }
}
