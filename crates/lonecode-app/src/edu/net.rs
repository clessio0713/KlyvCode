//! Rete di Education.
//!
//! **Server** (server scolastico dedicato, `lonecode edu-server`): HTTP sulla rete della scuola, porta
//! predefinita 8740. Ogni richiesta è `POST /edu/<azione>` con i campi come modulo e il
//! token di sessione nell'intestazione `Authorization: Bearer …`. Le richieste dei
//! browser (con intestazione `Origin`) sono rifiutate: parlano con il server solo i
//! programmi LoneCode, così una pagina web aperta sulla rete non può usare la sessione.
//!
//! **Client** (ogni LoneCode, docente o studente): parla con il server per conto
//! dell'interfaccia. Il token di sessione resta nella cartella privata delle
//! impostazioni (su Windows cifrato con DPAPI, legato all'account di Windows). Se il
//! server non risponde, le consegne e i messaggi vanno in una coda su disco e partono
//! appena la rete torna (con un identificativo: non si duplicano); le ultime risposte
//! ricevute restano consultabili senza rete.

use super::db::{self, Db};
use crate::json::{self, Json};
use crate::server::{json_str, parse_form};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 8740;
const MAX_BODY: usize = 3 * 1024 * 1024;
const READ_ONLY: &[&str] = &[
    "status",
    "me",
    "users_list",
    "class_list",
    "assign_list",
    "submissions_list",
    "register",
    "stats",
    "monitor",
    "msg_list",
    "my_results",
];

// ------------------------------------------------------------ server

pub struct Server {
    pub port: u16,
    pub dir: PathBuf,
    db: Arc<Mutex<Db>>,
    stop: Arc<AtomicBool>,
    pub notes: Vec<String>,
}

impl Server {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(d) = self.db.lock() {
            let _ = db::save(&self.dir, &d);
        }
    }
}

fn resp(s: &mut TcpStream, status: u16, body: &str) {
    let head = format!(
        "HTTP/1.1 {status} {}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        if status == 200 { "OK" } else { "Error" },
        body.len()
    );
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body.as_bytes());
}

fn err_json(e: &str) -> String {
    format!(r#"{{"ok":false,"error":{}}}"#, json_str(e))
}

/// Richiesta HTTP letta: metodo, percorso, intestazioni, corpo.
type Req = (String, String, HashMap<String, String>, Vec<u8>);

fn read_req(s: &mut TcpStream) -> Result<Req, String> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > 32 * 1024 {
            return Err("intestazioni troppo grandi".into());
        }
        let n = s.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("connessione chiusa".into());
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).into_owned();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let mut h = HashMap::new();
    for l in lines {
        if let Some((k, v)) = l.split_once(':') {
            h.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    let len: usize = h
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if len > MAX_BODY {
        return Err("richiesta troppo grande".into());
    }
    let mut body = buf[end + 4..].to_vec();
    while body.len() < len {
        let n = s.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            return Err("richiesta incompleta".into());
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    Ok((method, path, h, body))
}

fn handle(mut s: TcpStream, dbm: &Mutex<Db>, dir: &Path) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(10)));
    let (method, path, h, body) = match read_req(&mut s) {
        Ok(r) => r,
        Err(e) => return resp(&mut s, 400, &err_json(&e)),
    };
    if h.contains_key("origin") {
        return resp(&mut s, 403, &err_json("richiesta da una pagina web rifiutata: il server di Education risponde solo a LoneCode"));
    }
    if method != "POST" {
        return resp(&mut s, 405, &err_json("usa POST"));
    }
    let Some(action) = path
        .strip_prefix("/edu/")
        .filter(|a| a.chars().all(|c| c.is_ascii_lowercase() || c == '_') && !a.is_empty())
    else {
        return resp(&mut s, 404, &err_json("percorso sconosciuto"));
    };
    let token = h
        .get("authorization")
        .and_then(|a| a.strip_prefix("Bearer "))
        .unwrap_or("")
        .trim()
        .to_string();
    let p = parse_form(&String::from_utf8_lossy(&body));
    let (status, out) = {
        let mut d = match dbm.lock() {
            Ok(d) => d,
            Err(e) => e.into_inner(),
        };
        match d.action(action, &token, &p) {
            Ok(j) => {
                // ogni modifica si salva subito (l'attività degli studenti con le altre modifiche)
                if !READ_ONLY.contains(&action) && action != "heartbeat" {
                    if let Err(e) = db::save(dir, &d) {
                        (500, err_json(&format!("dati non salvati: {e}")))
                    } else {
                        (200, j)
                    }
                } else {
                    (200, j)
                }
            }
            Err(e) => {
                // i tentativi di accesso sbagliati (blocco dopo 5) si salvano
                if matches!(action, "login" | "recover") {
                    let _ = db::save(dir, &d);
                }
                (if e.contains("sessione") { 401 } else { 400 }, err_json(&e))
            }
        }
    };
    resp(&mut s, status, &out);
}

/// Avvia il server su tutte le interfacce di rete (`0.0.0.0`), porta `port` (0 = libera).
pub fn start(dir: &Path, port: u16) -> Result<Server, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (d, notes) = db::load(dir)?;
    let listener = TcpListener::bind(("0.0.0.0", port))
        .map_err(|e| format!("porta {port} non disponibile ({e}): forse il server è già avviato o un altro programma la usa"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let db = Arc::new(Mutex::new(d));
    let stop = Arc::new(AtomicBool::new(false));
    let _ = listener.set_nonblocking(true);
    {
        let db = Arc::clone(&db);
        let stop = Arc::clone(&stop);
        let dir = dir.to_path_buf();
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((s, _)) => {
                        let _ = s.set_nonblocking(false);
                        let db = Arc::clone(&db);
                        let dir = dir.clone();
                        std::thread::spawn(move || handle(s, &db, &dir));
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(40))
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(200)),
                }
            }
        });
    }
    Ok(Server {
        port,
        dir: dir.to_path_buf(),
        db,
        stop,
        notes,
    })
}

/// Indirizzi IPv4 di questo PC sulla rete (da dare agli studenti). Nessun pacchetto viene
/// inviato: si chiede al sistema quale interfaccia userebbe.
pub fn local_ips() -> Vec<String> {
    let mut v = Vec::new();
    for probe in ["10.255.255.255:1", "192.168.255.255:1", "172.31.255.255:1"] {
        if let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if s.connect(probe).is_ok() {
                if let Ok(a) = s.local_addr() {
                    let ip = a.ip().to_string();
                    if ip != "0.0.0.0" && !v.contains(&ip) {
                        v.push(ip);
                    }
                }
            }
        }
    }
    v
}

/// Server scolastico dedicato: `lonecode edu-server [--port N] [--dir CARTELLA]`.
pub fn run_headless(port: u16, dir: &Path) -> Result<(), String> {
    let s = start(dir, port)?;
    for n in &s.notes {
        println!("{n}");
    }
    println!("LoneCode Education: server avviato sulla porta {}", s.port);
    println!("Dati: {}", s.dir.display());
    for ip in local_ips() {
        println!("Indirizzo da dare a docenti e studenti: {ip}:{}", s.port);
    }
    println!("Per fermarlo: Ctrl+C (i dati sono salvati a ogni modifica).");
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

// ------------------------------------------------------------ client

fn enc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// Errore di rete (server irraggiungibile): la richiesta si può rimandare.
#[derive(Debug)]
pub enum CallErr {
    Net(String),
    Server(String),
}

/// Una richiesta al server. `addr` = "host:porta".
pub fn call(
    addr: &str,
    action: &str,
    token: &str,
    p: &[(String, String)],
) -> Result<String, CallErr> {
    let a = addr
        .to_socket_addrs()
        .map_err(|e| CallErr::Net(format!("indirizzo «{addr}» non valido: {e}")))?
        .next()
        .ok_or_else(|| CallErr::Net(format!("indirizzo «{addr}» non trovato")))?;
    let mut s = TcpStream::connect_timeout(&a, Duration::from_secs(4))
        .map_err(|e| CallErr::Net(format!("server {addr} non raggiungibile ({e})")))?;
    let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(20)));
    let body: Vec<String> = p
        .iter()
        .map(|(k, v)| format!("{}={}", enc(k), enc(v)))
        .collect();
    let body = body.join("&");
    let auth = if token.is_empty() {
        String::new()
    } else {
        format!("Authorization: Bearer {token}\r\n")
    };
    let req = format!(
        "POST /edu/{action} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n{auth}Connection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes())
        .map_err(|e| CallErr::Net(e.to_string()))?;
    let mut out = Vec::new();
    s.read_to_end(&mut out)
        .map_err(|e| CallErr::Net(e.to_string()))?;
    let text = String::from_utf8_lossy(&out).into_owned();
    let (_, body) = text
        .split_once("\r\n\r\n")
        .ok_or_else(|| CallErr::Net("risposta non valida".into()))?;
    let j = json::parse(body).map_err(|_| {
        CallErr::Net(
            "risposta non valida dal server (è davvero un server LoneCode Education?)".into(),
        )
    })?;
    if j.get("ok").and_then(Json::as_bool) == Some(true) {
        Ok(body.to_string())
    } else {
        Err(CallErr::Server(
            j.get("error")
                .and_then(Json::as_str)
                .unwrap_or("errore del server")
                .to_string(),
        ))
    }
}

/// Cartella dei dati di Education di questo PC (client e, se avviato qui, server).
pub fn base_dir() -> Result<PathBuf, String> {
    crate::store::dir()
        .map(|d| d.join("education"))
        .ok_or_else(|| "cartella delle impostazioni non disponibile".into())
}

// --- token protetto

#[cfg(windows)]
pub(crate) mod protect {
    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }
    #[link(name = "crypt32")]
    extern "system" {
        fn CryptProtectData(
            i: *const Blob,
            d: *const u16,
            e: *const Blob,
            r: *mut core::ffi::c_void,
            p: *mut core::ffi::c_void,
            f: u32,
            o: *mut Blob,
        ) -> i32;
        fn CryptUnprotectData(
            i: *const Blob,
            d: *mut *mut u16,
            e: *const Blob,
            r: *mut core::ffi::c_void,
            p: *mut core::ffi::c_void,
            f: u32,
            o: *mut Blob,
        ) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn LocalFree(p: *mut core::ffi::c_void) -> *mut core::ffi::c_void;
    }
    const UI_FORBIDDEN: u32 = 1;
    pub fn seal(b: &[u8]) -> Result<Vec<u8>, String> {
        let i = Blob {
            len: b.len() as u32,
            data: b.as_ptr() as *mut u8,
        };
        let mut o = Blob {
            len: 0,
            data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &i,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                UI_FORBIDDEN,
                &mut o,
            )
        };
        if ok == 0 {
            return Err("protezione del token (DPAPI) non riuscita".into());
        }
        let v = unsafe { std::slice::from_raw_parts(o.data, o.len as usize).to_vec() };
        unsafe { LocalFree(o.data as _) };
        Ok(v)
    }
    pub fn open(b: &[u8]) -> Result<Vec<u8>, String> {
        let i = Blob {
            len: b.len() as u32,
            data: b.as_ptr() as *mut u8,
        };
        let mut o = Blob {
            len: 0,
            data: std::ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &i,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                UI_FORBIDDEN,
                &mut o,
            )
        };
        if ok == 0 {
            return Err("token non leggibile (creato da un altro account di Windows?)".into());
        }
        let v = unsafe { std::slice::from_raw_parts(o.data, o.len as usize).to_vec() };
        unsafe { LocalFree(o.data as _) };
        Ok(v)
    }
}
#[cfg(not(windows))]
pub(crate) mod protect {
    pub fn seal(b: &[u8]) -> Result<Vec<u8>, String> {
        Ok(b.to_vec())
    }
    pub fn open(b: &[u8]) -> Result<Vec<u8>, String> {
        Ok(b.to_vec())
    }
}

fn private_write(p: &Path, data: &[u8]) -> Result<(), String> {
    crate::store::write_atomic(p, data)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn save_token(dir: &Path, token: &str) -> Result<(), String> {
    private_write(&dir.join("sessione.bin"), &protect::seal(token.as_bytes())?)
}

fn load_token(dir: &Path) -> String {
    std::fs::read(dir.join("sessione.bin"))
        .ok()
        .and_then(|b| protect::open(&b).ok())
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default()
}

/// Stato del client: server, utente, coda delle richieste da rimandare, copie delle risposte.
pub struct Client {
    pub dir: PathBuf,
}

fn read_json(p: &Path) -> Json {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| json::parse(&t).ok())
        .unwrap_or(Json::Obj(vec![]))
}

fn set_key(j: &mut Json, k: &str, v: Json) {
    if let Json::Obj(o) = j {
        match o.iter_mut().find(|(x, _)| x == k) {
            Some(e) => e.1 = v,
            None => o.push((k.to_string(), v)),
        }
    }
}

/// Azioni che, se il server non risponde, si mettono in coda e si rimandano.
const QUEUEABLE: &[&str] = &["submit", "msg_send", "grade"];

impl Client {
    pub fn new(dir: PathBuf) -> Client {
        Client { dir }
    }
    fn conf(&self) -> Json {
        read_json(&self.dir.join("client.json"))
    }
    fn conf_set(&self, k: &str, v: Json) -> Result<(), String> {
        let mut c = self.conf();
        set_key(&mut c, k, v);
        private_write(&self.dir.join("client.json"), c.dump().as_bytes())
    }
    fn server(&self) -> String {
        self.conf()
            .get("server")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string()
    }
    fn outbox(&self) -> Vec<Json> {
        read_json(&self.dir.join("coda.json"))
            .as_array()
            .map(|a| a.to_vec())
            .unwrap_or_default()
    }
    fn outbox_set(&self, v: &[Json]) -> Result<(), String> {
        private_write(
            &self.dir.join("coda.json"),
            Json::Arr(v.to_vec()).dump().as_bytes(),
        )
    }
    fn cache_key(action: &str, p: &[(String, String)]) -> String {
        let mut k = action.to_string();
        for (a, b) in p {
            if a != "req" {
                k.push_str(&format!("|{a}={b}"));
            }
        }
        k
    }

    /// Stato per l'interfaccia.
    pub fn info(&self) -> String {
        let c = self.conf();
        let logged = !load_token(&self.dir).is_empty();
        let failed = read_json(&self.dir.join("non-consegnate.json"));
        format!(
            r#"{{"server":{},"logged":{},"user":{},"queued":{},"failed":{}}}"#,
            json_str(&self.server()),
            logged,
            c.get("user")
                .map(Json::dump)
                .unwrap_or_else(|| "null".into()),
            self.outbox().len(),
            failed.dump()
        )
    }

    pub fn set_server(&self, addr: &str) -> Result<String, String> {
        let addr = addr
            .trim()
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_string();
        let addr = if addr.contains(':') {
            addr
        } else {
            format!("{addr}:{DEFAULT_PORT}")
        };
        let r = call(&addr, "status", "", &[]).map_err(|e| match e {
            CallErr::Net(m) | CallErr::Server(m) => m,
        })?;
        if self.server() != addr {
            // server diverso: la sessione precedente non vale più
            let _ = std::fs::remove_file(self.dir.join("sessione.bin"));
            self.conf_set("user", Json::Null)?;
        }
        self.conf_set("server", Json::Str(addr))?;
        Ok(r)
    }

    pub fn login(&self, user: &str, pw: &str) -> Result<String, String> {
        let r = self.raw(
            "login",
            "",
            &[("user".into(), user.into()), ("password".into(), pw.into())],
        )?;
        let j = json::parse(&r)?;
        let token = j
            .get("token")
            .and_then(Json::as_str)
            .ok_or("risposta senza token")?;
        save_token(&self.dir, token)?;
        self.conf_set("user", j.get("user").cloned().unwrap_or(Json::Null))?;
        Ok(format!(
            r#"{{"ok":true,"user":{}}}"#,
            j.get("user").map(Json::dump).unwrap_or_default()
        ))
    }

    pub fn logout(&self) -> Result<String, String> {
        let t = load_token(&self.dir);
        if !t.is_empty() {
            let _ = call(&self.server(), "logout", &t, &[]);
        }
        let _ = std::fs::remove_file(self.dir.join("sessione.bin"));
        let _ = std::fs::remove_file(self.dir.join("risposte.json"));
        self.conf_set("user", Json::Null)?;
        Ok(r#"{"ok":true}"#.into())
    }

    fn raw(&self, action: &str, token: &str, p: &[(String, String)]) -> Result<String, String> {
        let addr = self.server();
        if addr.is_empty() {
            return Err("nessun server di Education: collegati prima a un server".into());
        }
        call(&addr, action, token, p).map_err(|e| match e {
            CallErr::Net(m) | CallErr::Server(m) => m,
        })
    }

    /// Una richiesta con la sessione salvata. Senza rete: le letture rispondono con l'ultima
    /// copia (con `"offline":true`), le consegne e i messaggi vanno in coda.
    pub fn request(&self, action: &str, mut p: Vec<(String, String)>) -> Result<String, String> {
        let token = load_token(&self.dir);
        if token.is_empty() && !matches!(action, "status" | "register_teacher" | "recover") {
            return Err("accedi prima a Education".into());
        }
        if QUEUEABLE.contains(&action) && !p.iter().any(|x| x.0 == "req") {
            p.push(("req".into(), super::crypto::random_hex(12)?));
        }
        if action == "submit" && !p.iter().any(|x| x.0 == "time") {
            p.push(("time".into(), db::now().to_string()));
        }
        let key = Self::cache_key(action, &p);
        let addr = self.server();
        if addr.is_empty() {
            return Err("nessun server di Education: collegati prima a un server".into());
        }
        match call(&addr, action, &token, &p) {
            Ok(r) => {
                if READ_ONLY.contains(&action) {
                    let mut c = read_json(&self.dir.join("risposte.json"));
                    if let Ok(j) = json::parse(&r) {
                        set_key(&mut c, &key, j);
                        let _ = private_write(&self.dir.join("risposte.json"), c.dump().as_bytes());
                    }
                }
                if action == "me" {
                    if let Some(u) = json::parse(&r).ok().and_then(|j| j.get("user").cloned()) {
                        let _ = self.conf_set("user", u);
                    }
                }
                Ok(r)
            }
            Err(CallErr::Server(m)) => {
                if m.contains("sessione scaduta") {
                    let _ = std::fs::remove_file(self.dir.join("sessione.bin"));
                }
                Err(m)
            }
            Err(CallErr::Net(m)) => {
                if QUEUEABLE.contains(&action) {
                    let mut q = self.outbox();
                    let fields: Vec<(String, Json)> = p
                        .iter()
                        .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                        .collect();
                    q.push(Json::Obj(vec![
                        ("action".into(), Json::Str(action.into())),
                        ("p".into(), Json::Obj(fields)),
                        ("time".into(), Json::Num(db::now() as f64)),
                    ]));
                    self.outbox_set(&q)?;
                    return Ok(format!(
                        r#"{{"ok":true,"queued":true,"note":{}}}"#,
                        json_str(&format!(
                            "{m}: salvato sul PC, verrà inviato appena il server risponde"
                        ))
                    ));
                }
                let c = read_json(&self.dir.join("risposte.json"));
                match c.get(&key) {
                    Some(Json::Obj(o)) => {
                        let mut o = o.clone();
                        o.push(("offline".into(), Json::Bool(true)));
                        o.push(("offline_note".into(), Json::Str(m)));
                        Ok(Json::Obj(o).dump())
                    }
                    _ => Err(m),
                }
            }
        }
    }

    /// Rimanda la coda (in ordine) e segnala l'attività. Si ferma al primo errore di rete.
    pub fn sync(&self, state: &str, detail: &str) -> String {
        let token = load_token(&self.dir);
        if token.is_empty() || self.server().is_empty() {
            return self.info();
        }
        let mut q = self.outbox();
        let mut sent = 0;
        let mut failed = read_json(&self.dir.join("non-consegnate.json"))
            .as_array()
            .map(|a| a.to_vec())
            .unwrap_or_default();
        while let Some(item) = q.first().cloned() {
            let action = item
                .get("action")
                .and_then(Json::as_str)
                .unwrap_or("")
                .to_string();
            let p: Vec<(String, String)> = match item.get("p") {
                Some(Json::Obj(o)) => o
                    .iter()
                    .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
                    .collect(),
                _ => vec![],
            };
            match call(&self.server(), &action, &token, &p) {
                Ok(_) => {
                    sent += 1;
                    q.remove(0);
                }
                Err(CallErr::Server(m)) => {
                    // rifiutata dal server (per esempio compito eliminato): resta visibile all'utente, non si perde
                    let mut it = item.clone();
                    set_key(&mut it, "error", Json::Str(m));
                    failed.push(it);
                    q.remove(0);
                }
                Err(CallErr::Net(_)) => break,
            }
        }
        let _ = self.outbox_set(&q);
        let _ = private_write(
            &self.dir.join("non-consegnate.json"),
            Json::Arr(failed).dump().as_bytes(),
        );
        let online = call(
            &self.server(),
            "heartbeat",
            &token,
            &[
                ("state".into(), state.into()),
                ("detail".into(), detail.into()),
            ],
        )
        .is_ok();
        let info = self.info();
        format!(r#"{{"online":{online},"sent":{sent},"info":{info}}}"#)
    }
}

// ------------------------------------------------------------ API per l'interfaccia

pub fn api(name: &str, p: &crate::actions::Params) -> Option<Result<String, String>> {
    let client = || base_dir().map(Client::new);
    let get = |k: &str| p.get(k).cloned().unwrap_or_default();
    Some(match name {
        "edu_info" => client().map(|c| c.info()),
        "edu_server_set" => client().and_then(|c| c.set_server(&get("server"))),
        "edu_login" => client().and_then(|c| c.login(&get("user"), &get("password"))),
        "edu_logout" => client().and_then(|c| c.logout()),
        "edu_sync" => client().map(|c| c.sync(&get("state"), &get("detail"))),
        "edu_call" => (|| {
            let action = get("action");
            if !action.chars().all(|c| c.is_ascii_lowercase() || c == '_') || action.is_empty() {
                return Err("azione non valida".to_string());
            }
            let fields: Vec<(String, String)> = p
                .iter()
                .filter(|(k, _)| k.as_str() != "action")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            client()?.request(&action, fields)
        })(),
        "edu_dropped_clear" => client().and_then(|c| {
            private_write(&c.dir.join("non-consegnate.json"), b"[]")?;
            Ok(c.info())
        }),
        // compito → raccolta del Laboratorio sul PC dello studente (senza soluzioni)
        "edu_lab_file" => (|| {
            let lab = get("lab");
            let c = crate::lab::parse(&lab)?;
            let id: u64 = get("assignment")
                .parse()
                .map_err(|_| "compito non valido")?;
            let dir = base_dir()?.join("compiti");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let f = dir.join(format!("compito-{id}.lclab.json"));
            std::fs::write(&f, crate::lab::collection_json(&c, false))
                .map_err(|e| e.to_string())?;
            Ok(json_str(&f.to_string_lossy()))
        })(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kv(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn lan_server_and_clients_with_offline_queue_and_restart() {
        let base = std::env::temp_dir().join(format!("lc-edu-net-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let sdir = base.join("server");
        let srv = start(&sdir, 0).unwrap();
        srv.db.lock().unwrap().iter = 1000;
        let addr = format!("127.0.0.1:{}", srv.port);
        // il docente (client 1) registra l'account, crea classe, studente e compito
        let teacher = Client::new(base.join("docente"));
        std::fs::create_dir_all(&teacher.dir).unwrap();
        let st: Json = json::parse(&teacher.set_server(&addr).unwrap()).unwrap();
        assert_eq!(st.get("initialized").unwrap().as_bool(), Some(false));
        teacher
            .raw(
                "register_teacher",
                "",
                &kv(&[
                    ("user", "rossi"),
                    ("name", "Prof. Rossi"),
                    ("password", "Docente-1"),
                ]),
            )
            .unwrap();
        teacher.login("rossi", "Docente-1").unwrap();
        let c = json::parse(
            &teacher
                .request("class_create", kv(&[("name", "3A")]))
                .unwrap(),
        )
        .unwrap();
        let cid = c.get("id").unwrap().as_f64().unwrap().to_string();
        let s = json::parse(
            &teacher
                .request(
                    "student_create",
                    kv(&[("class", &cid), ("user", "anna"), ("name", "Anna")]),
                )
                .unwrap(),
        )
        .unwrap();
        let tmp = s.get("password").unwrap().as_str().unwrap().to_string();
        let lab = r#"{"title":"Prova","exercises":[{"title":"Uno","ext":"py","solution":"print(1)","tests":[{"input":"","expected":"1"}]}]}"#;
        let a = json::parse(
            &teacher
                .request("assign_create", kv(&[("class", &cid), ("lab", lab)]))
                .unwrap(),
        )
        .unwrap();
        let aid = a.get("id").unwrap().as_f64().unwrap().to_string();
        // lo studente (client 2) entra, vede il compito senza soluzione, consegna
        let student = Client::new(base.join("studente"));
        std::fs::create_dir_all(&student.dir).unwrap();
        student.set_server(&addr).unwrap();
        student.login("anna", &tmp).unwrap();
        let tok = load_token(&student.dir);
        assert_eq!(tok.len(), 64);
        let l = student
            .request("assign_list", kv(&[("class", &cid)]))
            .unwrap();
        assert!(
            !l.contains("print(1)"),
            "soluzione non inviata allo studente"
        );
        // uno studente non può usare le azioni del docente
        assert!(student.request("monitor", kv(&[("class", &cid)])).is_err());
        // una pagina web (con Origin) viene rifiutata
        let mut raw = TcpStream::connect(&addr).unwrap();
        raw.write_all(b"POST /edu/status HTTP/1.1\r\nHost: x\r\nOrigin: http://evil\r\nContent-Length: 0\r\n\r\n").unwrap();
        let mut o = String::new();
        raw.read_to_string(&mut o).unwrap();
        assert!(o.starts_with("HTTP/1.1 403"));
        // server spento: la consegna va in coda, la lista resta consultabile
        srv.stop();
        drop(srv);
        std::thread::sleep(Duration::from_millis(150));
        let q = student
            .request(
                "submit",
                kv(&[
                    ("assignment", &aid),
                    ("exercise", "0"),
                    ("code", "print(1)"),
                    ("passed", "1"),
                    ("total", "1"),
                ]),
            )
            .unwrap();
        assert!(q.contains("\"queued\":true"), "{q}");
        let off = student
            .request("assign_list", kv(&[("class", &cid)]))
            .unwrap();
        assert!(off.contains("\"offline\":true"));
        let s1 = json::parse(&student.sync("esercizio", "Prova · Uno")).unwrap();
        assert_eq!(s1.get("online").unwrap().as_bool(), Some(false));
        assert_eq!(student.outbox().len(), 1);
        // il server riparte sulla stessa porta con gli stessi dati: account e sessioni ci sono ancora
        let port: u16 = addr.rsplit(':').next().unwrap().parse().unwrap();
        let srv2 = start(&sdir, port).unwrap();
        let s2 = json::parse(&student.sync("esercizio", "Prova · Uno")).unwrap();
        assert_eq!(s2.get("online").unwrap().as_bool(), Some(true));
        assert_eq!(s2.get("sent").unwrap().as_f64(), Some(1.0));
        assert_eq!(student.outbox().len(), 0);
        // il docente vede consegna e stato online
        let m = teacher.request("monitor", kv(&[("class", &cid)])).unwrap();
        let mj = json::parse(&m).unwrap();
        let s0 = mj.get("students").unwrap().idx(0).unwrap();
        assert_eq!(
            s0.get("student").unwrap().get("online").unwrap().as_bool(),
            Some(true)
        );
        assert_eq!(
            s0.get("last_submission")
                .unwrap()
                .get("passed")
                .unwrap()
                .as_f64(),
            Some(1.0)
        );
        // rimandare la stessa richiesta non duplica la consegna
        assert_eq!(srv2.db.lock().unwrap().submissions.len(), 1);
        srv2.stop();
        let _ = std::fs::remove_dir_all(&base);
    }
}
