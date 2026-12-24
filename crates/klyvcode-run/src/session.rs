//! Sessioni di processo interattive: il programma resta in esecuzione, l'output
//! arriva a pezzi (si legge con `poll`) e l'input dell'utente viene scritto
//! nello stdin del processo VERO mentre gira.
//!
//! `spawn` usa le pipe: i programmi che controllano se stdout è un terminale
//! (curses, editor a schermo intero, `less`) non funzionano. `spawn_pty` usa uno
//! pseudo-terminale reale (ConPTY su Windows, posix_openpt su Linux): l'output
//! contiene le sequenze di controllo del terminale e stdout/stderr arrivano insieme.

use crate::pty::{self, Proc};
use crate::{kill_tree, RunError};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Memoria massima di output conservata per sessione (il più vecchio si scarta).
pub const MAX_KEPT: usize = 4 * 1024 * 1024;
/// Massimo di byte scrivibili in un solo invio.
pub const MAX_WRITE: usize = 64 * 1024;

#[derive(Debug, Clone, Default)]
pub struct SessionConfig {
    pub cwd: Option<PathBuf>,
    /// Variabili aggiunte all'ambiente.
    pub env: Vec<(String, String)>,
    /// `true`: l'ambiente ereditato viene svuotato (resta solo PATH più `env`).
    pub clear_env: bool,
    /// Tempo massimo; `None` = nessun limite (si ferma con `stop`).
    pub timeout: Option<Duration>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// `true` se arriva da stderr.
    pub err: bool,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Poll {
    pub chunks: Vec<Chunk>,
    /// Da passare come `from` alla prossima chiamata.
    pub next: usize,
    /// Parte dell'output più vecchio è stata scartata (superato `MAX_KEPT`).
    pub truncated: bool,
    /// `true` finché il processo gira.
    pub running: bool,
    /// Codice di uscita (solo a processo finito; `None` se terminato da un segnale).
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub stopped: bool,
    pub elapsed: Duration,
}

struct Shared {
    chunks: VecDeque<Chunk>,
    base: usize,
    kept: usize,
    truncated: bool,
}

pub struct Session {
    pid: u32,
    started: Instant,
    shared: Arc<Mutex<Shared>>,
    stdin: Mutex<Option<Box<dyn Write + Send>>>,
    exit: Arc<Mutex<Option<(Option<i32>, Instant)>>>,
    readers_left: Arc<AtomicUsize>,
    stopped: Arc<AtomicBool>,
    timed_out: Arc<AtomicBool>,
    child: Arc<Mutex<Proc>>,
    pty: Option<Arc<Mutex<pty::Master>>>,
}

/// Parte di `buf` che è UTF-8 completo; i byte finali di un carattere spezzato
/// restano in `buf` per il prossimo giro.
fn take_valid_utf8(buf: &mut Vec<u8>, flush_all: bool) -> String {
    match std::str::from_utf8(buf) {
        Ok(s) => {
            let out = s.to_string();
            buf.clear();
            out
        }
        Err(e) => {
            let good = e.valid_up_to();
            let mut out = String::from_utf8_lossy(&buf[..good]).into_owned();
            match e.error_len() {
                // sequenza incompleta alla fine: si aspetta il resto
                None if !flush_all => {
                    buf.drain(..good);
                }
                // byte non validi: si sostituiscono e si va avanti
                _ => {
                    let bad = e.error_len().unwrap_or(buf.len() - good);
                    out.push('\u{FFFD}');
                    buf.drain(..good + bad);
                    out.push_str(&take_valid_utf8(buf, flush_all));
                }
            }
            out
        }
    }
}

fn push(shared: &Mutex<Shared>, err: bool, text: String) {
    if text.is_empty() {
        return;
    }
    let mut g = shared.lock().unwrap();
    g.kept += text.len();
    g.chunks.push_back(Chunk { err, text });
    while g.kept > MAX_KEPT && g.chunks.len() > 1 {
        let old = g.chunks.pop_front().unwrap();
        g.kept -= old.text.len();
        g.base += 1;
        g.truncated = true;
    }
}

/// «\r\n» e «\n» diventano «\r» (Invio della console di Windows).
fn crlf_to_cr(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    for (i, &b) in data.iter().enumerate() {
        match b {
            b'\n' if i > 0 && data[i - 1] == b'\r' => {}
            b'\n' => out.push(b'\r'),
            _ => out.push(b),
        }
    }
    out
}

#[test]
fn newlines_become_the_windows_console_enter_key() {
    assert_eq!(crlf_to_cr(b"echo a\nexit 7\r\nx\r"), b"echo a\rexit 7\rx\r");
}

fn reader<R: Read + Send + 'static>(
    mut r: R,
    err: bool,
    shared: Arc<Mutex<Shared>>,
    left: Arc<AtomicUsize>,
) {
    thread::spawn(move || {
        let mut pending: Vec<u8> = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            match r.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    pending.extend_from_slice(&buf[..n]);
                    let t = take_valid_utf8(&mut pending, false);
                    push(&shared, err, t);
                }
            }
        }
        let t = take_valid_utf8(&mut pending, true);
        push(&shared, err, t);
        left.fetch_sub(1, Ordering::SeqCst);
    });
}

impl Session {
    pub fn spawn(program: &str, args: &[&str], cfg: &SessionConfig) -> Result<Session, RunError> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if cfg.clear_env {
            cmd.env_clear();
            if let Some(p) = std::env::var_os("PATH") {
                cmd.env("PATH", p);
            }
        }
        for (k, v) in &cfg.env {
            cmd.env(k, v);
        }
        if let Some(d) = &cfg.cwd {
            cmd.current_dir(d);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().map_err(RunError::Spawn)?;
        let pid = child.id();
        let stdin = child
            .stdin
            .take()
            .map(|w| Box::new(w) as Box<dyn Write + Send>);
        let out = child.stdout.take().expect("stdout piped");
        let err = child.stderr.take().expect("stderr piped");
        Ok(Self::assemble(
            pid,
            Proc::Std(child),
            stdin,
            vec![(Box::new(out), false), (Box::new(err), true)],
            None,
            cfg.timeout,
        ))
    }

    /// Come `spawn`, ma con uno pseudo-terminale reale di `cols`×`rows` caratteri.
    /// Errore (con il motivo) dove il sistema non lo offre: chi chiama può usare `spawn`.
    pub fn spawn_pty(
        program: &str,
        args: &[&str],
        cfg: &SessionConfig,
        cols: u16,
        rows: u16,
    ) -> Result<Session, String> {
        let o = pty::open(program, args, cfg, cols, rows)?;
        Ok(Self::assemble(
            o.pid,
            o.proc,
            Some(Box::new(o.writer)),
            vec![(Box::new(o.reader), false)],
            Some(Arc::new(Mutex::new(o.master))),
            cfg.timeout,
        ))
    }

    fn assemble(
        pid: u32,
        proc: Proc,
        stdin: Option<Box<dyn Write + Send>>,
        readers: Vec<(Box<dyn Read + Send>, bool)>,
        pty: Option<Arc<Mutex<pty::Master>>>,
        timeout: Option<Duration>,
    ) -> Session {
        let shared = Arc::new(Mutex::new(Shared {
            chunks: VecDeque::new(),
            base: 0,
            kept: 0,
            truncated: false,
        }));
        let left = Arc::new(AtomicUsize::new(readers.len()));
        for (r, err) in readers {
            reader(r, err, Arc::clone(&shared), Arc::clone(&left));
        }

        let child = Arc::new(Mutex::new(proc));
        let exit: Arc<Mutex<Option<(Option<i32>, Instant)>>> = Arc::new(Mutex::new(None));
        let stopped = Arc::new(AtomicBool::new(false));
        let timed_out = Arc::new(AtomicBool::new(false));
        let started = Instant::now();
        {
            let (child, exit, timed_out, pty) = (
                Arc::clone(&child),
                Arc::clone(&exit),
                Arc::clone(&timed_out),
                pty.clone(),
            );
            thread::spawn(move || loop {
                let st = child.lock().unwrap().try_wait();
                match st {
                    Ok(Some(code)) => {
                        *exit.lock().unwrap() = Some((code, Instant::now()));
                        // ConPTY tiene aperto l'output finché la console virtuale non si chiude
                        if let Some(m) = &pty {
                            m.lock().unwrap().close();
                        }
                        break;
                    }
                    Ok(None) => {
                        if timeout.is_some_and(|t| started.elapsed() >= t)
                            && !timed_out.swap(true, Ordering::SeqCst)
                        {
                            kill_tree(pid);
                            child.lock().unwrap().kill();
                        }
                    }
                    Err(_) => {
                        *exit.lock().unwrap() = Some((None, Instant::now()));
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(20));
            });
        }
        Session {
            pid,
            started,
            shared,
            stdin: Mutex::new(stdin),
            exit,
            readers_left: left,
            stopped,
            timed_out,
            child,
            pty,
        }
    }

    /// `true` se la sessione usa uno pseudo-terminale.
    pub fn is_pty(&self) -> bool {
        self.pty.is_some()
    }

    /// Nuove dimensioni del terminale (solo sessioni con pseudo-terminale).
    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        match &self.pty {
            Some(m) => m.lock().unwrap().resize(cols, rows),
            None => Err("questa sessione non ha un terminale da ridimensionare".into()),
        }
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Output a partire dal pezzo numero `from`.
    pub fn poll(&self, from: usize) -> Poll {
        let g = self.shared.lock().unwrap();
        let start = from.max(g.base);
        let truncated = g.truncated && from < g.base;
        let chunks: Vec<Chunk> = g.chunks.iter().skip(start - g.base).cloned().collect();
        let next = g.base + g.chunks.len();
        drop(g);
        let ex = *self.exit.lock().unwrap();
        // Finito = il processo è uscito e le pipe sono chiuse (oppure sono passati 300 ms:
        // un discendente rimasto vivo potrebbe tenerle aperte).
        let finished = ex.is_some_and(|(_, at)| {
            self.readers_left.load(Ordering::SeqCst) == 0
                || at.elapsed() > Duration::from_millis(300)
        });
        Poll {
            chunks,
            next,
            truncated,
            running: !finished,
            exit_code: ex.and_then(|(c, _)| c),
            timed_out: self.timed_out.load(Ordering::SeqCst),
            stopped: self.stopped.load(Ordering::SeqCst),
            elapsed: ex.map_or_else(
                || self.started.elapsed(),
                |(_, at)| at.duration_since(self.started),
            ),
        }
    }

    pub fn is_running(&self) -> bool {
        self.poll(usize::MAX).running
    }

    /// Scrive nello stdin del processo vivo.
    pub fn write(&self, data: &[u8]) -> Result<(), String> {
        if data.len() > MAX_WRITE {
            return Err("testo troppo lungo per un solo invio".into());
        }
        let mut g = self.stdin.lock().unwrap();
        let Some(w) = g.as_mut() else {
            return Err("l'input è già stato chiuso".into());
        };
        if self.exit.lock().unwrap().is_some() {
            return Err("il programma è terminato".into());
        }
        // la console di Windows (ConPTY) prende Invio come «\r»: un «\n» da solo non esegue il comando
        let data = if cfg!(windows) && self.pty.is_some() {
            std::borrow::Cow::Owned(crlf_to_cr(data))
        } else {
            std::borrow::Cow::Borrowed(data)
        };
        w.write_all(&data)
            .and_then(|_| w.flush())
            .map_err(|e| format!("il programma non accetta più input ({e})"))
    }

    /// Chiude lo stdin (come Ctrl+D / Ctrl+Z): il programma vede la fine dell'input.
    pub fn close_stdin(&self) {
        *self.stdin.lock().unwrap() = None;
    }

    /// Ferma il processo e tutti i suoi discendenti.
    pub fn stop(&self) {
        if self.exit.lock().unwrap().is_none() {
            self.stopped.store(true, Ordering::SeqCst);
        }
        kill_tree(self.pid);
        self.child.lock().unwrap().kill();
        self.close_stdin();
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.exit.lock().unwrap().is_none() {
            kill_tree(self.pid);
            self.child.lock().unwrap().kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(unix: &str, win: &str, cfg: &SessionConfig) -> Session {
        let (p, a) = crate::test_shell(unix, win);
        Session::spawn(p, &a, cfg).unwrap()
    }

    fn wait_done(s: &Session) -> Poll {
        let t = Instant::now();
        loop {
            let p = s.poll(0);
            if !p.running || t.elapsed() > Duration::from_secs(10) {
                return p;
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn text(p: &Poll) -> String {
        p.chunks.iter().map(|c| c.text.as_str()).collect()
    }

    // su Windows c'è conpty_session_runs_cmd_interactively_and_ends
    #[cfg(unix)]
    #[test]
    fn pty_session_is_a_real_terminal_with_size_input_and_resize() {
        let s = Session::spawn_pty(
            "sh",
            &["-c", "test -t 0 && test -t 1 && echo SI_TERMINALE; stty size; read r; stty size; echo \"letto $r\""],
            &SessionConfig::default(),
            100,
            30,
        )
        .unwrap();
        assert!(s.is_pty());
        let wait = |what: &str| {
            let t = Instant::now();
            while !text(&s.poll(0)).contains(what) && t.elapsed() < Duration::from_secs(5) {
                thread::sleep(Duration::from_millis(10));
            }
            text(&s.poll(0))
        };
        let out = wait("30 100");
        assert!(
            out.contains("SI_TERMINALE") && out.contains("30 100"),
            "{out:?}"
        );
        s.resize(120, 40).unwrap();
        s.write(b"ok\r").unwrap();
        let out = wait("letto ok");
        assert!(
            out.contains("40 120"),
            "dimensioni dopo il ridimensionamento: {out:?}"
        );
        let p = wait_done(&s);
        assert!(!p.running);
        assert_eq!(p.exit_code, Some(0));
        assert!(Session::spawn("true", &[], &SessionConfig::default())
            .unwrap()
            .resize(1, 1)
            .is_err());
    }

    #[test]
    fn stopping_a_pty_session_ends_the_whole_process_group() {
        let (p, a) = crate::test_shell("sleep 30 & sleep 30", "ping -n 30 127.0.0.1");
        let s = Session::spawn_pty(
            p,
            &a,
            &SessionConfig::default(),
            80,
            24,
        )
        .unwrap();
        thread::sleep(Duration::from_millis(200));
        s.stop();
        let p = wait_done(&s);
        assert!(!p.running && p.stopped);
    }

    #[test]
    fn input_reaches_the_running_process_and_output_streams_back() {
        // Il programma chiede un nome, risponde, poi chiede un secondo valore: l'input
        // arriva DOPO l'avvio, mentre il processo è vivo.
        let s = sh(
            "printf 'Nome? '; read n; echo \"Ciao $n\"; read m; echo \"Hai scritto $m\"",
            "set /p n=Nome? & echo Ciao !n!& set /p m=& echo Hai scritto !m!",
            &SessionConfig::default(),
        );
        let t = Instant::now();
        while !text(&s.poll(0)).contains("Nome?") && t.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(s.is_running(), "il programma aspetta ancora l'input");
        s.write(b"Clessio\n").unwrap();
        let t = Instant::now();
        while !text(&s.poll(0)).contains("Ciao Clessio") && t.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(10));
        }
        assert!(s.is_running(), "aspetta il secondo input");
        s.write(b"42\n").unwrap();
        let p = wait_done(&s);
        assert!(!p.running);
        assert_eq!(p.exit_code, Some(0));
        let out = text(&p);
        assert!(
            out.contains("Ciao Clessio") && out.contains("Hai scritto 42"),
            "{out}"
        );
    }

    #[test]
    fn poll_is_incremental_and_marks_stderr() {
        let s = sh(
            "echo uno; echo due >&2",
            "echo uno& echo due>&2",
            &SessionConfig::default(),
        );
        let p = wait_done(&s);
        assert!(p.chunks.iter().any(|c| !c.err && c.text.contains("uno")));
        assert!(p.chunks.iter().any(|c| c.err && c.text.contains("due")));
        let again = s.poll(p.next);
        assert!(again.chunks.is_empty(), "niente di nuovo dopo il cursore");
    }

    #[test]
    fn stop_kills_the_whole_process_tree() {
        let d = std::env::temp_dir().join(format!("lc_sess_tree_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let marker = d.join("figlio-vivo");
        let cfg = SessionConfig {
            cwd: Some(d.clone()),
            ..Default::default()
        };
        let s = sh(
            "(sleep 1; echo vivo > figlio-vivo) & wait",
            "(ping -n 2 127.0.0.1 >nul & echo vivo>figlio-vivo) | ping -n 30 127.0.0.1",
            &cfg,
        );
        thread::sleep(Duration::from_millis(200));
        s.stop();
        let p = wait_done(&s);
        assert!(!p.running && p.stopped);
        thread::sleep(Duration::from_millis(1500));
        assert!(
            !marker.exists(),
            "il processo figlio doveva essere ucciso insieme al padre"
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn timeout_stops_the_session() {
        let cfg = SessionConfig {
            timeout: Some(Duration::from_millis(300)),
            ..Default::default()
        };
        let s = sh("sleep 20", "ping -n 20 127.0.0.1", &cfg);
        let p = wait_done(&s);
        assert!(!p.running && p.timed_out);
    }

    #[test]
    fn closing_stdin_gives_end_of_input_and_write_after_exit_fails() {
        let s = sh("cat", "findstr ^^", &SessionConfig::default());
        s.write(b"ciao\n").unwrap();
        s.close_stdin();
        let p = wait_done(&s);
        assert_eq!(text(&p).replace("\r\n", "\n"), "ciao\n");
        assert_eq!(p.exit_code, Some(0));
        assert!(s.write(b"x").is_err());
    }

    #[test]
    fn multibyte_characters_split_across_reads_stay_intact() {
        let mut buf = vec![0xC3];
        assert_eq!(take_valid_utf8(&mut buf, false), "");
        buf.push(0xA8);
        assert_eq!(take_valid_utf8(&mut buf, false), "è");
        let mut bad = vec![b'a', 0xFF, b'b'];
        assert_eq!(take_valid_utf8(&mut bad, false), "a\u{FFFD}b");
    }

    #[test]
    fn old_output_is_dropped_beyond_the_limit_and_reported() {
        let d = std::env::temp_dir().join(format!("lc_sess_big_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("grande.txt"), "abcdefghij\n".repeat(550_000)).unwrap();
        let cfg = SessionConfig {
            cwd: Some(d.clone()),
            ..Default::default()
        };
        let s = sh("cat grande.txt", "type grande.txt", &cfg);
        let p = wait_done(&s);
        let from_start = s.poll(0);
        assert!(from_start.truncated, "i primi pezzi sono stati scartati");
        let kept: usize = from_start.chunks.iter().map(|c| c.text.len()).sum();
        assert!(kept <= MAX_KEPT + 8192, "{kept}");
        assert!(!p.running);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn environment_can_be_cleared() {
        std::env::set_var("LC_SESS_SECRET", "x");
        let cfg = SessionConfig {
            clear_env: true,
            ..Default::default()
        };
        let s = sh(
            "echo ${LC_SESS_SECRET:-vuoto}",
            "if defined LC_SESS_SECRET (echo pieno) else (echo vuoto)",
            &cfg,
        );
        assert_eq!(text(&wait_done(&s)).trim(), "vuoto");
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    fn text(s: &Session) -> String {
        s.poll(0).chunks.iter().map(|c| c.text.as_str()).collect()
    }

    /// ConPTY reale: cmd.exe vede una console, risponde all'input, si ridimensiona ed esce.
    #[test]
    fn conpty_session_runs_cmd_interactively_and_ends() {
        let s = Session::spawn_pty("cmd.exe", &["/Q", "/D"], &SessionConfig::default(), 100, 30)
            .expect("ConPTY richiede Windows 10 1809 o successivo");
        assert!(s.is_pty());
        s.write(b"echo X%OS%Y\r").unwrap();
        s.write(b"mode con\r").unwrap();
        let t = Instant::now();
        while !(text(&s).contains("XWindows_NTY") && text(&s).contains("100"))
            && t.elapsed() < Duration::from_secs(10)
        {
            thread::sleep(Duration::from_millis(20));
        }
        let out = text(&s);
        assert!(
            out.contains("XWindows_NTY") && out.contains("100"),
            "{out:?}"
        );
        s.resize(80, 25).unwrap();
        s.write(b"exit 4\r").unwrap();
        let t = Instant::now();
        while s.poll(0).running && t.elapsed() < Duration::from_secs(10) {
            thread::sleep(Duration::from_millis(20));
        }
        let p = s.poll(0);
        assert!(
            !p.running,
            "la sessione finisce (la console virtuale si chiude)"
        );
        assert_eq!(p.exit_code, Some(4));
    }
}
