//! Esecuzione di processi e rilevamento toolchain di KlyvCode.
//!
//! IMPORTANTE: questo crate NON è una sandbox. Applica solo un timeout, un
//! limite all'output catturato e l'ambiente ripulito; l'isolamento reale
//! (namespaces, seccomp, Landlock, Seatbelt, AppContainer) è previsto in FASE 7.

pub mod bundled;
mod pty;
pub mod session;
pub use session::{Chunk, Poll, Session, SessionConfig};

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Tutte le occorrenze di un eseguibile nel PATH, nell'ordine del PATH.
pub fn find_all_in_path(name: &str) -> Vec<PathBuf> {
    let Some(paths) = std::env::var_os("PATH") else {
        return Vec::new();
    };
    std::env::split_paths(&paths)
        .map(|d| d.join(name))
        .filter_map(|p| real_executable(&p))
        .collect()
}

/// Il file vero dell'eseguibile: su Windows `...\\node` diventa `...\\node.exe` e `npm` diventa
/// `npm.cmd` (accanto c'è lo script `npm` per Linux, che Windows non sa avviare)
/// (serve a chi copia il programma, per esempio Crea programma).
#[cfg(unix)]
fn real_executable(p: &Path) -> Option<PathBuf> {
    is_executable(p).then(|| p.to_path_buf())
}

#[cfg(not(unix))]
fn real_executable(p: &Path) -> Option<PathBuf> {
    let with = |ext: &str| {
        let mut s = p.as_os_str().to_os_string();
        s.push(ext);
        PathBuf::from(s)
    };
    // il nome esatto viene prima solo se ha già un'estensione avviabile («prettier.cmd»)
    let ready = p.extension().is_some_and(|e| {
        ["exe", "cmd", "bat", "com"].iter().any(|x| e.eq_ignore_ascii_case(x))
    });
    let named = [with(".exe"), with(".cmd"), with(".bat")];
    let exact = p.to_path_buf();
    let order: Vec<PathBuf> = if ready {
        std::iter::once(exact).chain(named).collect()
    } else {
        named.into_iter().chain([exact]).collect()
    };
    order.into_iter().find(|c| c.is_file())
}

/// Cerca un eseguibile nel PATH.
pub fn find_in_path(name: &str) -> Option<PathBuf> {
    find_all_in_path(name).into_iter().next()
}

/// Su Windows `...\\WindowsApps\\python3.exe` può essere solo un collegamento al
/// Microsoft Store, non un programma installato.
pub fn is_windows_apps_alias(p: &Path) -> bool {
    p.to_string_lossy()
        .to_lowercase()
        .replace('/', "\\")
        .contains("\\windowsapps\\")
}

/// Un collegamento WindowsApps vale solo se `--version` termina con successo.
fn alias_works(p: &Path) -> bool {
    let cfg = RunConfig {
        timeout: Duration::from_secs(5),
        ..RunConfig::default()
    };
    matches!(
        run(&p.to_string_lossy(), &["--version"], &cfg),
        Ok(Output {
            exit_code: Some(0),
            timed_out: false,
            ..
        })
    )
}

#[cfg(unix)]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata()
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toolchain {
    pub language: &'static str,
    pub program: &'static str,
    pub path: PathBuf,
}

const KNOWN: [(&str, &[&str]); 22] = [
    ("Rust", &["cargo"]),
    ("C/C++", &["gcc", "clang"]),
    ("Python", &["python3", "python"]),
    ("Node.js", &["node"]),
    ("Go", &["go"]),
    ("Java", &["java"]),
    ("Kotlin", &["kotlinc"]),
    ("Swift", &["swift"]),
    ("C#/.NET", &["dotnet"]),
    ("PHP", &["php"]),
    ("Ruby", &["ruby"]),
    ("Dart", &["dart"]),
    ("Zig", &["zig"]),
    ("Lua", &["lua", "lua54", "luajit"]),
    ("Perl", &["perl"]),
    ("R", &["Rscript"]),
    ("Julia", &["julia"]),
    ("Haskell", &["ghc"]),
    ("Elixir", &["elixir"]),
    ("Deno", &["deno"]),
    ("TypeScript", &["tsc"]),
    ("PowerShell", &["pwsh"]),
];

/// Toolchain note trovate nel PATH. I collegamenti WindowsApps che non
/// funzionano (tipicamente quelli del Microsoft Store) vengono scartati.
pub fn detect_toolchains() -> Vec<Toolchain> {
    KNOWN
        .iter()
        .filter_map(|(language, programs)| {
            programs.iter().find_map(|program| {
                find_working(program).map(|path| Toolchain {
                    language,
                    program,
                    path,
                })
            })
        })
        .collect()
}

/// Su Windows: un programma vero, non un avviatore `.cmd`/`.bat` (altrove sempre `true`).
fn is_binary(p: &Path) -> bool {
    !cfg!(windows)
        || p.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("exe") || e.eq_ignore_ascii_case("com"))
}

/// Primo `program` nel PATH che funziona davvero (scarta i falsi collegamenti
/// WindowsApps del Microsoft Store). Su Windows un `.exe` vince su un avviatore
/// `.cmd`/`.bat`, anche se viene dopo nel PATH.
pub fn find_working(program: &str) -> Option<PathBuf> {
    binaries_first(find_all_in_path(program))
        .into_iter()
        .find(|p| !is_windows_apps_alias(p) || alias_works(p))
}

fn binaries_first(all: Vec<PathBuf>) -> Vec<PathBuf> {
    let (mut bin, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| is_binary(p));
    bin.extend(rest);
    bin
}

/// Come `find_working`, ma solo programmi veri: per chi copia l'eseguibile altrove o gli passa
/// testo su più righe, cose che con un avviatore `.cmd`/`.bat` non funzionano.
pub fn find_binary(program: &str) -> Option<PathBuf> {
    find_working(program).filter(|p| is_binary(p))
}

#[derive(Debug, Clone)]
pub struct RunConfig {
    pub timeout: Duration,
    /// Byte massimi catturati per stdout e per stderr (il resto è scartato).
    pub max_output: usize,
    pub cwd: Option<PathBuf>,
    /// Variabili d'ambiente da passare. L'ambiente ereditato è sempre svuotato.
    pub env: Vec<(String, String)>,
    /// Testo da dare al programma come input da tastiera (poi l'input si chiude).
    /// `None`: nessun input.
    pub stdin: Option<Vec<u8>>,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            max_output: 1 << 20,
            cwd: None,
            env: Vec::new(),
            stdin: None,
        }
    }
}

#[cfg(unix)]
fn kill_group(pid: u32) {
    let _ = Command::new("kill")
        .args(["-KILL", "--", &format!("-{pid}")])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(windows)]
fn kill_group(pid: u32) {
    use std::os::windows::process::CommandExt;
    // taskkill /T termina anche tutti i processi figli.
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .status();
}

#[cfg(not(any(unix, windows)))]
fn kill_group(_pid: u32) {}

/// Termina un processo e tutti i suoi discendenti.
pub fn kill_tree(pid: u32) {
    kill_group(pid);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
}

#[derive(Debug)]
pub enum RunError {
    Spawn(std::io::Error),
    Wait(std::io::Error),
}

fn capture<R: Read + Send + 'static>(mut r: R, limit: usize) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut kept = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            match r.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    // Continua a leggere anche oltre il limite, per non bloccare il figlio.
                    let room = limit.saturating_sub(kept.len());
                    kept.extend_from_slice(&buf[..n.min(room)]);
                }
            }
        }
        kept
    })
}

/// Esegue un programma con argomenti (senza passare da una shell: niente
/// interpretazione di metacaratteri) e restituisce l'output.
pub fn run(program: &str, args: &[&str], cfg: &RunConfig) -> Result<Output, RunError> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env_clear()
        .stdin(if cfg.stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // PATH minimo, così i comandi di sistema restano trovabili.
    if let Some(p) = std::env::var_os("PATH") {
        cmd.env("PATH", p);
    }
    for (k, v) in &cfg.env {
        cmd.env(k, v);
    }
    if let Some(dir) = &cfg.cwd {
        cmd.current_dir(dir);
    }

    // Il figlio guida un nuovo gruppo di processi: allo scadere del timeout si
    // uccide l'intero gruppo, inclusi i discendenti che altrimenti terrebbero
    // aperte le pipe.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    // Su Windows, un'app senza console non deve far comparire finestre nere
    // per i programmi che avvia.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }

    let mut child = cmd.spawn().map_err(RunError::Spawn)?;
    // L'input viene scritto da un thread a parte: se il programma non lo legge
    // tutto non deve bloccare noi; alla fine la pipe si chiude (fine dell'input).
    if let (Some(data), Some(mut pipe)) = (cfg.stdin.clone(), child.stdin.take()) {
        thread::spawn(move || {
            use std::io::Write;
            let _ = pipe.write_all(&data);
        });
    }
    let out = capture(child.stdout.take().expect("stdout piped"), cfg.max_output);
    let err = capture(child.stderr.take().expect("stderr piped"), cfg.max_output);

    let start = Instant::now();
    let mut timed_out = false;
    let status = loop {
        match child.try_wait().map_err(RunError::Wait)? {
            Some(s) => break s,
            None if start.elapsed() >= cfg.timeout => {
                timed_out = true;
                kill_group(child.id());
                let _ = child.kill();
                break child.wait().map_err(RunError::Wait)?;
            }
            None => thread::sleep(Duration::from_millis(10)),
        }
    };

    let stdout = String::from_utf8_lossy(&out.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&err.join().unwrap_or_default()).into_owned();
    Ok(Output {
        stdout,
        stderr,
        exit_code: status.code(),
        timed_out,
    })
}

#[cfg(test)]
mod alias_tests {
    use super::*;

    /// Su Windows «npm» è lo script per Linux: va avviato «npm.cmd».
    #[cfg(windows)]
    #[test]
    fn npm_style_launchers_are_preferred_to_the_linux_script() {
        let d = std::env::temp_dir().join(format!("lc_launcher_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("finto"), "#!/bin/sh\necho no\n").unwrap();
        assert_eq!(real_executable(&d.join("finto")), Some(d.join("finto")));
        std::fs::write(d.join("finto.cmd"), "@echo partito %~1\r\n").unwrap();
        let p = real_executable(&d.join("finto")).unwrap();
        assert_eq!(p, d.join("finto.cmd"));
        assert_eq!(real_executable(&d.join("finto.cmd")), Some(p.clone()));
        let o = run(&p.to_string_lossy(), &["ok"], &RunConfig::default()).unwrap();
        assert_eq!(o.stdout.trim(), "partito ok");
        // un .exe più avanti nel PATH vince; senza, l'avviatore non passa per programma vero
        let exe = d.join("altra").join("finto.exe");
        assert_eq!(binaries_first(vec![p.clone(), exe.clone()]), [exe, p.clone()]);
        assert!(!is_binary(&p) && is_binary(Path::new("X.EXE")));
        std::fs::write(d.join("finto.exe"), "x").unwrap();
        assert_eq!(real_executable(&d.join("finto")), Some(d.join("finto.exe")));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn stdin_text_reaches_the_program_and_then_closes() {
        // «cat» e «true» di Windows
        let (cat, cat_args, nop, nop_args): (&str, &[&str], &str, &[&str]) = if cfg!(windows) {
            ("findstr", &["^"], "cmd", &["/D", "/C", "exit 0"])
        } else {
            ("cat", &[], "true", &[])
        };
        let cfg = RunConfig {
            stdin: Some(b"uno\ndue\n".to_vec()),
            ..RunConfig::default()
        };
        let o = run(cat, cat_args, &cfg).unwrap();
        assert_eq!(o.stdout.replace("\r\n", "\n"), "uno\ndue\n");
        assert_eq!(o.exit_code, Some(0));
        // senza input il programma vede subito la fine del file
        assert_eq!(run(cat, cat_args, &RunConfig::default()).unwrap().stdout, "");
        // un programma che non legge l'input non blocca
        let big = RunConfig {
            stdin: Some(vec![b'x'; 5_000_000]),
            timeout: Duration::from_secs(5),
            ..RunConfig::default()
        };
        assert_eq!(run(nop, nop_args, &big).unwrap().exit_code, Some(0));
    }

    #[test]
    fn recognises_windows_apps_alias() {
        assert!(is_windows_apps_alias(Path::new(
            r"C:\Users\X\AppData\Local\Microsoft\WindowsApps\python3.exe"
        )));
        assert!(is_windows_apps_alias(Path::new(
            "C:/Users/X/appdata/local/microsoft/windowsapps/python3"
        )));
        assert!(!is_windows_apps_alias(Path::new(
            r"C:\Python312\python.exe"
        )));
        assert!(!is_windows_apps_alias(Path::new("/usr/bin/python3")));
    }

    #[test]
    fn find_all_returns_every_match_in_order() {
        let all = find_all_in_path("sh");
        assert_eq!(all.first(), find_in_path("sh").as_ref());
    }
}

/// Lo stesso comando per la shell del sistema: `sh` o `cmd` (solo per i test).
#[cfg(test)]
pub(crate) fn test_shell<'a>(unix: &'a str, win: &'a str) -> (&'static str, Vec<&'a str>) {
    if cfg!(windows) {
        ("cmd", vec!["/D", "/V:ON", "/C", win])
    } else {
        ("sh", vec!["-c", unix])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(unix: &str, win: &str, cfg: &RunConfig) -> Output {
        let (p, a) = test_shell(unix, win);
        run(p, &a, cfg).unwrap()
    }

    #[test]
    fn captures_stdout_and_exit_code() {
        let o = sh("echo ciao; exit 3", "echo ciao& exit 3", &RunConfig::default());
        assert_eq!(o.stdout.trim(), "ciao");
        assert_eq!(o.exit_code, Some(3));
        assert!(!o.timed_out);
    }

    #[test]
    fn captures_stderr() {
        let o = sh("echo errore >&2", "echo errore>&2", &RunConfig::default());
        assert_eq!(o.stderr.trim(), "errore");
    }

    #[test]
    fn timeout_kills_process() {
        let cfg = RunConfig {
            timeout: Duration::from_millis(200),
            ..RunConfig::default()
        };
        let t = Instant::now();
        let o = sh("sleep 10", "ping -n 10 127.0.0.1", &cfg);
        assert!(o.timed_out);
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn output_is_limited() {
        let cfg = RunConfig {
            max_output: 100,
            ..RunConfig::default()
        };
        let o = sh("yes x | head -c 100000", "for /L %i in (1,1,2000) do @echo xxxxxxxx", &cfg);
        assert_eq!(o.stdout.len(), 100);
    }

    #[test]
    fn environment_is_cleared() {
        std::env::set_var("LC_SECRET_TEST", "leak");
        let o = sh(
            "echo ${LC_SECRET_TEST:-vuoto}",
            "if defined LC_SECRET_TEST (echo leak) else (echo vuoto)",
            &RunConfig::default(),
        );
        assert_eq!(o.stdout.trim(), "vuoto");
        let cfg = RunConfig {
            env: vec![("LC_SECRET_TEST".into(), "ok".into())],
            ..RunConfig::default()
        };
        let o = sh("echo $LC_SECRET_TEST", "echo %LC_SECRET_TEST%", &cfg);
        assert_eq!(o.stdout.trim(), "ok");
    }

    #[test]
    fn missing_program_is_error() {
        assert!(matches!(
            run("klyvcode-no-such-bin", &[], &RunConfig::default()),
            Err(RunError::Spawn(_))
        ));
    }

    #[test]
    fn finds_the_system_shell_in_path() {
        assert!(find_in_path(if cfg!(windows) { "cmd" } else { "sh" }).is_some());
        assert!(find_in_path("klyvcode-no-such-bin").is_none());
    }
}
