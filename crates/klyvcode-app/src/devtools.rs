//! Strumenti per sviluppatori che hanno bisogno del computer (Universal Developer Hub):
//! - `http_request`: client HTTP/REST/GraphQL (API Studio). Parte solo con `confirm=1`,
//!   cioè dopo il permesso esplicito dell'utente per quell'indirizzo; solo http/https;
//!   risposta limitata a 5 MB; le intestazioni (eventuali token) arrivano a curl
//!   dall'input, non dalla riga di comando.
//! - `hex_dump`: visualizzatore esadecimale in sola lettura (finestra di 64 KB).
//! - `save_new_bytes`: salva un file NUOVO da Base64 (per esempio l'immagine di
//!   «Codice in immagine»); un file esistente non viene mai sovrascritto.
//! - `ssh_keygen`: chiavi SSH con lo `ssh-keygen` ufficiale (OpenSSH), con conferma,
//!   senza sovrascrivere chiavi esistenti.
//! - `auto_detect`: KlyvCode Auto-Detect, analisi in sola lettura di un progetto
//!   (linguaggi, framework, gestori di pacchetti, file principali, comandi, test, build).
//!   Non installa e non modifica niente.

use crate::actions::{Params, Reply};
use crate::server::json_str;
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

type Res = Result<Reply, String>;

fn arg<'a>(p: &'a Params, k: &str) -> &'a str {
    p.get(k).map(String::as_str).unwrap_or("")
}

fn need<'a>(p: &'a Params, k: &str) -> Result<&'a str, String> {
    let v = arg(p, k);
    if v.is_empty() {
        Err(format!("manca il parametro '{k}'"))
    } else {
        Ok(v)
    }
}

// ---------------------------------------------------------------- HTTP

pub const HTTP_MAX: u64 = 5 * 1024 * 1024;
const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

fn conf_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[derive(Debug, Clone, PartialEq)]
pub struct HttpResp {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub binary: bool,
    pub size: u64,
    pub ms: u64,
    pub truncated: bool,
}

/// Solo http:// e https://, senza credenziali nell'indirizzo, senza spazi.
pub fn check_url(u: &str) -> Result<(), String> {
    let l = u.trim().to_ascii_lowercase();
    if !(l.starts_with("http://") || l.starts_with("https://")) {
        return Err("l'indirizzo deve cominciare con http:// o https://".into());
    }
    if u.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("l'indirizzo non può contenere spazi".into());
    }
    let rest = &l[l.find("://").unwrap() + 3..];
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.contains('@') {
        return Err("niente nome utente o password nell'indirizzo: usa l'autenticazione della richiesta".into());
    }
    if host.is_empty() {
        return Err("manca il nome del server".into());
    }
    Ok(())
}

pub fn http_request(method: &str, url: &str, headers: &str, body: &str, follow: bool, timeout: u64) -> Result<HttpResp, String> {
    let method = method.trim().to_ascii_uppercase();
    if !METHODS.contains(&method.as_str()) {
        return Err(format!("metodo non supportato: {method}"));
    }
    check_url(url)?;
    let tmp = std::env::temp_dir();
    let id = format!("{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    let fb = tmp.join(format!("klyvcode-http-{id}.body"));
    let fh = tmp.join(format!("klyvcode-http-{id}.head"));
    let fo = tmp.join(format!("klyvcode-http-{id}.out"));
    let mut conf = format!("url = {}\nrequest = {}\n", conf_quote(url.trim()), conf_quote(&method));
    for line in headers.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if !line.contains(':') || line.chars().any(|c| c.is_control()) {
            return Err(format!("intestazione non valida (serve «Nome: valore»): {line}"));
        }
        conf.push_str(&format!("header = {}\n", conf_quote(line)));
    }
    if !body.is_empty() {
        std::fs::write(&fb, body).map_err(|e| e.to_string())?;
        conf.push_str(&format!("data-binary = {}\n", conf_quote(&format!("@{}", fb.display()))));
    }
    if method == "HEAD" {
        conf.push_str("head\n");
    }
    let mut c = Command::new("curl");
    c.args(["-sS", "--config", "-", "--proto", "=http,https", "--proto-redir", "=http,https", "--max-filesize"])
        .arg(HTTP_MAX.to_string())
        .arg("--max-time")
        .arg(timeout.clamp(1, 300).to_string())
        .arg("-D")
        .arg(&fh)
        .arg("-o")
        .arg(&fo)
        .args(["-w", "%{http_code} %{time_total} %{size_download}"]);
    if follow {
        c.args(["-L", "--max-redirs", "10"]);
    }
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = (|| {
        let mut ch = c.spawn().map_err(|e| format!("curl non disponibile ({e})"))?;
        ch.stdin.take().unwrap().write_all(conf.as_bytes()).map_err(|e| e.to_string())?;
        ch.wait_with_output().map_err(|e| e.to_string())
    })();
    let head = std::fs::read(&fh).unwrap_or_default();
    let raw = std::fs::read(&fo).unwrap_or_default();
    for f in [&fb, &fh, &fo] {
        let _ = std::fs::remove_file(f);
    }
    let out = out?;
    let w = String::from_utf8_lossy(&out.stdout).to_string();
    let mut it = w.split_whitespace();
    let status: u16 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let secs: f64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    if status == 0 {
        let e = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if e.is_empty() { "nessuna risposta".into() } else { e });
    }
    // con i reindirizzamenti ci sono più blocchi di intestazioni: si tiene l'ultimo
    let head = String::from_utf8_lossy(&head).replace("\r\n", "\n");
    let last = head.trim_end().rsplit("\n\n").next().unwrap_or("");
    let headers: Vec<(String, String)> = last
        .lines()
        .skip(1)
        .filter_map(|l| l.split_once(':').map(|(k, v)| (k.trim().to_string(), v.trim().to_string())))
        .collect();
    let truncated = raw.len() as u64 >= HTTP_MAX;
    let (body, binary) = match String::from_utf8(raw.clone()) {
        Ok(s) if !s.contains('\0') => (s, false),
        _ => (format!("(contenuto binario, {} byte)", raw.len()), true),
    };
    Ok(HttpResp { status, headers, body, binary, size: raw.len() as u64, ms: (secs * 1000.0) as u64, truncated })
}

fn http_json(r: &HttpResp) -> String {
    let h: Vec<String> = r.headers.iter().map(|(k, v)| format!("[{},{}]", json_str(k), json_str(v))).collect();
    format!(
        r#"{{"status":{},"headers":[{}],"body":{},"binary":{},"size":{},"ms":{},"truncated":{}}}"#,
        r.status,
        h.join(","),
        json_str(&r.body),
        r.binary,
        r.size,
        r.ms,
        r.truncated
    )
}

// ---------------------------------------------------------------- esadecimale

pub const HEX_WINDOW: u64 = 64 * 1024;

pub fn hex_dump(path: &Path, offset: u64, len: u64) -> Result<(String, u64), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.is_file() {
        return Err("non è un file".into());
    }
    let size = meta.len();
    let len = len.clamp(16, HEX_WINDOW);
    let offset = (offset.min(size) / 16) * 16;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    f.seek(SeekFrom::Start(offset)).map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; len.min(size - offset) as usize];
    f.read_exact(&mut buf).map_err(|e| e.to_string())?;
    let mut out = String::new();
    for (i, chunk) in buf.chunks(16).enumerate() {
        out.push_str(&format!("{:08x}  ", offset + (i as u64) * 16));
        for k in 0..16 {
            if k == 8 {
                out.push(' ');
            }
            match chunk.get(k) {
                Some(b) => out.push_str(&format!("{b:02x} ")),
                None => out.push_str("   "),
            }
        }
        out.push(' ');
        for b in chunk {
            out.push(if b.is_ascii_graphic() || *b == b' ' { *b as char } else { '.' });
        }
        out.push('\n');
    }
    Ok((out, size))
}

// ---------------------------------------------------------------- file nuovo da Base64

pub fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    let s = s.split_once("base64,").map(|(_, b)| b).unwrap_or(s);
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' | b' ' => continue,
            _ => return Err("Base64 non valido".into()),
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Ok(out)
}

fn safe_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 200 || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) || name.starts_with('.') || name.chars().any(char::is_control) {
        return Err(format!("nome di file non valido: {name}"));
    }
    Ok(())
}

pub fn save_new(dir: &Path, name: &str, data: &[u8]) -> Result<PathBuf, String> {
    safe_name(name)?;
    if !dir.is_dir() {
        return Err(format!("la cartella non esiste: {}", dir.display()));
    }
    if data.len() > 50 * 1024 * 1024 {
        return Err("file troppo grande".into());
    }
    let p = dir.join(name);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&p).map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            format!("esiste già «{name}»: scegli un altro nome (i file esistenti non vengono sovrascritti)")
        } else {
            format!("{}: {e}", p.display())
        }
    })?;
    f.write_all(data).map_err(|e| e.to_string())?;
    Ok(p)
}

// ---------------------------------------------------------------- chiavi SSH

pub fn ssh_keygen(dir: &Path, name: &str, kind: &str, comment: &str) -> Result<(PathBuf, String), String> {
    safe_name(name)?;
    let kind = match kind {
        "ed25519" | "" => "ed25519",
        "rsa" => "rsa",
        _ => return Err("tipo di chiave: ed25519 o rsa".into()),
    };
    if comment.chars().any(|c| c.is_control()) || comment.len() > 200 {
        return Err("commento non valido".into());
    }
    let key = dir.join(name);
    let pubk = dir.join(format!("{name}.pub"));
    if key.exists() || pubk.exists() {
        return Err(format!("esiste già una chiave «{name}» in questa cartella: non viene sovrascritta"));
    }
    if !dir.is_dir() {
        return Err(format!("la cartella non esiste: {}", dir.display()));
    }
    let exe = klyvcode_run::find_working("ssh-keygen").ok_or("ssh-keygen non trovato: installa il client OpenSSH (su Windows: Impostazioni → App → Funzionalità facoltative → Client OpenSSH)")?;
    let mut args = vec!["-q".to_string(), "-t".into(), kind.into(), "-N".into(), String::new(), "-f".into(), key.display().to_string(), "-C".into(), comment.into()];
    if kind == "rsa" {
        args.splice(3..3, ["-b".to_string(), "4096".into()]);
    }
    let r = klyvcode_run::run(&exe.to_string_lossy(), &args.iter().map(String::as_str).collect::<Vec<_>>(), &crate::runner::cfg(dir, 60, None)).map_err(|e| format!("ssh-keygen: {e:?}"))?;
    if r.exit_code != Some(0) || !pubk.exists() {
        return Err(format!("ssh-keygen non riuscito: {}{}", r.stdout, r.stderr));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&key, std::fs::Permissions::from_mode(0o600));
    }
    let pub_text = std::fs::read_to_string(&pubk).map_err(|e| e.to_string())?;
    Ok((key, pub_text.trim().to_string()))
}

// ---------------------------------------------------------------- Auto-Detect

const SKIP: [&str; 12] = ["node_modules", ".git", "target", "__pycache__", ".venv", "venv", "dist", "build", "bin", "obj", ".klyvcode-snapshots", ".idea"];

#[derive(Debug, Default)]
pub struct Detect {
    pub langs: BTreeMap<String, usize>,
    pub files: usize,
    pub truncated: bool,
    pub frameworks: Vec<String>,
    pub managers: Vec<String>,
    pub main: Vec<String>,
    pub build: Vec<String>,
    pub tests: Vec<String>,
    pub commands: Vec<(String, String)>,
    pub debug: Vec<String>,
    pub dirs: Vec<String>,
    pub libs: Vec<String>,
}

fn push(v: &mut Vec<String>, s: &str) {
    if !v.iter().any(|x| x == s) {
        v.push(s.to_string());
    }
}

pub fn auto_detect(dir: &Path) -> Result<Detect, String> {
    if !dir.is_dir() {
        return Err(format!("la cartella non esiste: {}", dir.display()));
    }
    let mut d = Detect::default();
    let mut names: Vec<String> = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), 0usize)];
    while let Some((p, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&p) else { continue };
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            let rel = e.path().strip_prefix(dir).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            if ft.is_dir() {
                if depth == 0 && !fname.starts_with('.') {
                    d.dirs.push(fname.clone());
                }
                if depth < 6 && !SKIP.contains(&fname.as_str()) && !fname.starts_with('.') {
                    stack.push((e.path(), depth + 1));
                }
                continue;
            }
            d.files += 1;
            if d.files > 20_000 {
                d.truncated = true;
                break;
            }
            let lname = fname.to_ascii_lowercase();
            let ext = match lname.as_str() {
                "dockerfile" => "dockerfile".to_string(),
                "makefile" => "makefile".to_string(),
                "cmakelists.txt" => "cmake".to_string(),
                _ => lname.rsplit_once('.').map(|(_, x)| x.to_string()).unwrap_or_default(),
            };
            if let Some(l) = crate::catalog::by_ext(&ext) {
                if !matches!(l.name, "Testo" | "Markdown" | "JSON" | "YAML" | "TOML" | "INI" | "XML" | "CSV" | "Properties" | "Gitignore") {
                    *d.langs.entry(l.name.to_string()).or_default() += 1;
                }
            }
            if depth <= 2 {
                names.push(rel);
            }
        }
        if d.truncated {
            break;
        }
    }
    d.dirs.sort();
    names.sort();
    let has = |n: &str| names.iter().any(|x| x == n || x.ends_with(&format!("/{n}")));
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap_or_default();
    // gestori di pacchetti e build
    if has("package.json") {
        let pj = read("package.json");
        let mgr = if has("pnpm-lock.yaml") { "pnpm" } else if has("yarn.lock") { "yarn" } else if has("bun.lockb") { "bun" } else { "npm" };
        push(&mut d.managers, mgr);
        for (dep, fw) in [("react", "React"), ("next", "Next.js"), ("vue", "Vue"), ("nuxt", "Nuxt"), ("@angular/core", "Angular"), ("svelte", "Svelte"), ("express", "Express"), ("fastify", "Fastify"), ("electron", "Electron"), ("vite", "Vite"), ("typescript", "TypeScript"), ("@nestjs/core", "NestJS")] {
            if pj.contains(&format!("\"{dep}\"")) {
                push(&mut d.frameworks, fw);
            }
        }
        for (dep, t) in [("jest", "Jest"), ("vitest", "Vitest"), ("mocha", "Mocha"), ("@playwright/test", "Playwright"), ("cypress", "Cypress")] {
            if pj.contains(&format!("\"{dep}\"")) {
                push(&mut d.tests, t);
            }
        }
        for s in ["start", "dev", "build", "test", "lint"] {
            if pj.contains(&format!("\"{s}\":")) {
                d.commands.push((format!("script «{s}»"), format!("{mgr} run {s}")));
            }
        }
        for dep in crate::deplist::npm_deps(&pj).into_iter().take(40) {
            push(&mut d.libs, &dep.name);
        }
    }
    let py_txt = format!("{}\n{}", read("requirements.txt"), read("pyproject.toml"));
    if has("requirements.txt") || has("pyproject.toml") || has("setup.py") || has("Pipfile") {
        push(&mut d.managers, if has("uv.lock") { "uv" } else if has("poetry.lock") { "Poetry" } else if has("Pipfile") { "Pipenv" } else { "pip" });
        let low = py_txt.to_ascii_lowercase();
        for (dep, fw) in [("django", "Django"), ("flask", "Flask"), ("fastapi", "FastAPI"), ("numpy", "NumPy"), ("pandas", "pandas"), ("torch", "PyTorch"), ("tensorflow", "TensorFlow"), ("streamlit", "Streamlit"), ("pygame", "pygame")] {
            if low.lines().any(|l| l.trim_start().starts_with(dep) || l.contains(&format!("\"{dep}"))) {
                push(&mut d.frameworks, fw);
            }
        }
        if low.contains("pytest") {
            push(&mut d.tests, "pytest");
        }
        for dep in crate::deplist::requirements_deps(&read("requirements.txt")).into_iter().take(40) {
            push(&mut d.libs, &dep.name);
        }
        d.commands.push(("installa le dipendenze".into(), if has("requirements.txt") { "pip install -r requirements.txt".into() } else { "pip install -e .".into() }));
    }
    if names.iter().any(|n| n.ends_with(".py")) && names.iter().any(|n| n.rsplit('/').next().is_some_and(|b| b.starts_with("test_") || b.ends_with("_test.py"))) {
        push(&mut d.tests, "pytest / unittest");
    }
    if has("Cargo.toml") {
        push(&mut d.managers, "Cargo");
        push(&mut d.build, "Cargo");
        push(&mut d.tests, "cargo test");
        let ct = read("Cargo.toml");
        for (dep, fw) in [("tokio", "Tokio"), ("actix-web", "Actix Web"), ("axum", "Axum"), ("serde", "Serde"), ("bevy", "Bevy"), ("tauri", "Tauri"), ("egui", "egui")] {
            if ct.contains(dep) {
                push(&mut d.frameworks, fw);
            }
        }
        for dep in crate::deplist::cargo_deps(&ct).into_iter().take(40) {
            push(&mut d.libs, &dep.name);
        }
        d.commands.push(("compila".into(), "cargo build".into()));
        d.commands.push(("esegui".into(), "cargo run".into()));
        d.commands.push(("test".into(), "cargo test".into()));
    }
    if has("go.mod") {
        push(&mut d.managers, "Go Modules");
        push(&mut d.tests, "go test");
        d.commands.push(("esegui".into(), "go run .".into()));
        d.commands.push(("test".into(), "go test ./...".into()));
    }
    if has("pom.xml") {
        push(&mut d.managers, "Maven");
        push(&mut d.build, "Maven");
        if read("pom.xml").contains("spring-boot") {
            push(&mut d.frameworks, "Spring Boot");
        }
        push(&mut d.tests, "JUnit (Maven)");
        d.commands.push(("compila".into(), "mvn package".into()));
    }
    if has("build.gradle") || has("build.gradle.kts") {
        push(&mut d.managers, "Gradle");
        push(&mut d.build, "Gradle");
        d.commands.push(("compila".into(), "gradle build".into()));
    }
    if names.iter().any(|n| n.ends_with(".csproj") || n.ends_with(".vbproj") || n.ends_with(".sln")) {
        push(&mut d.managers, "NuGet (.NET)");
        push(&mut d.build, "dotnet");
        d.commands.push(("compila".into(), "dotnet build".into()));
        d.commands.push(("esegui".into(), "dotnet run".into()));
    }
    if has("composer.json") {
        push(&mut d.managers, "Composer");
        let c = read("composer.json");
        if c.contains("laravel/framework") {
            push(&mut d.frameworks, "Laravel");
        }
        if c.contains("symfony/") {
            push(&mut d.frameworks, "Symfony");
        }
    }
    if has("Gemfile") {
        push(&mut d.managers, "Bundler");
        if read("Gemfile").contains("rails") {
            push(&mut d.frameworks, "Ruby on Rails");
        }
    }
    if has("Makefile") {
        push(&mut d.build, "Make");
        d.commands.push(("compila".into(), "make".into()));
    }
    if has("CMakeLists.txt") {
        push(&mut d.build, "CMake");
        d.commands.push(("configura e compila".into(), "cmake -B build && cmake --build build".into()));
    }
    if has("Dockerfile") || has("docker-compose.yml") || has("compose.yaml") {
        push(&mut d.build, "Docker");
    }
    if names.iter().any(|n| n.starts_with(".github/workflows/")) {
        push(&mut d.build, "GitHub Actions");
    }
    // file principali
    for m in ["main.py", "app.py", "manage.py", "index.js", "main.js", "server.js", "index.ts", "src/index.ts", "src/main.ts", "src/main.rs", "src/lib.rs", "main.go", "Main.java", "Program.cs", "main.c", "main.cpp", "index.html", "index.php"] {
        if names.iter().any(|n| n == m) {
            push(&mut d.main, m);
        }
    }
    // debugger disponibili in KlyvCode (dove esiste davvero)
    for (lang, how) in [("Python", "Python (debugger passo passo e debugger visuale)"), ("JavaScript", "JavaScript (Node.js)"), ("TypeScript", "TypeScript (Node.js)"), ("C", "C (gdb)"), ("C++", "C++ (gdb)"), ("Rust", "Rust (gdb)")] {
        if d.langs.contains_key(lang) {
            push(&mut d.debug, how);
        }
    }
    Ok(d)
}

fn arr(v: &[String]) -> String {
    format!("[{}]", v.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(","))
}

fn detect_json(d: &Detect) -> String {
    let mut langs: Vec<(&String, &usize)> = d.langs.iter().collect();
    langs.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let l: Vec<String> = langs.iter().map(|(n, c)| format!("[{},{}]", json_str(n), c)).collect();
    let c: Vec<String> = d.commands.iter().map(|(a, b)| format!("[{},{}]", json_str(a), json_str(b))).collect();
    format!(
        r#"{{"files":{},"truncated":{},"langs":[{}],"frameworks":{},"managers":{},"main":{},"build":{},"tests":{},"commands":[{}],"debug":{},"dirs":{},"libs":{}}}"#,
        d.files,
        d.truncated,
        l.join(","),
        arr(&d.frameworks),
        arr(&d.managers),
        arr(&d.main),
        arr(&d.build),
        arr(&d.tests),
        c.join(","),
        arr(&d.debug),
        arr(&d.dirs),
        arr(&d.libs)
    )
}

// ---------------------------------------------------------------- API

pub fn api(name: &str, p: &Params) -> Option<Res> {
    let ok = |t: String| Ok(Reply { text: t });
    let r = match name {
        "http_request" => (|| {
            if arg(p, "confirm") != "1" {
                return Err("serve il permesso dell'utente per questa richiesta di rete".into());
            }
            // {{chiave:NOME}} → chiave salvata nel Catalogo API, solo qui, mai nell'interfaccia
            let headers = crate::apicat::fill_keys(arg(p, "headers"))?;
            let r = http_request(arg(p, "method"), need(p, "url")?, &headers, arg(p, "body"), arg(p, "follow") == "1", arg(p, "timeout").parse().unwrap_or(30))?;
            ok(http_json(&r))
        })(),
        "hex_dump" => (|| {
            let (t, size) = hex_dump(Path::new(need(p, "path")?), arg(p, "offset").parse().unwrap_or(0), arg(p, "len").parse().unwrap_or(4096))?;
            ok(format!(r#"{{"size":{size},"text":{}}}"#, json_str(&t)))
        })(),
        "save_new_bytes" => (|| {
            let data = b64_decode(need(p, "data")?)?;
            let path = save_new(Path::new(need(p, "dir")?), need(p, "name")?, &data)?;
            ok(json_str(&path.display().to_string()))
        })(),
        "ssh_keygen" => (|| {
            if arg(p, "confirm") != "1" {
                return Err("serve la conferma dell'utente".into());
            }
            let (k, pubk) = ssh_keygen(Path::new(need(p, "dir")?), need(p, "name")?, arg(p, "kind"), arg(p, "comment"))?;
            ok(format!(r#"{{"key":{},"pub":{}}}"#, json_str(&k.display().to_string()), json_str(&pubk)))
        })(),
        "auto_detect" => (|| ok(detect_json(&auto_detect(Path::new(need(p, "dir")?))?)))(),
        _ => return None,
    };
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lc_dt_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn http_client_sends_method_headers_body_and_reads_the_answer() {
        if klyvcode_run::find_working("curl").is_none() {
            return;
        }
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let h = std::thread::spawn(move || {
            let (mut c, _) = l.accept().unwrap();
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut head = String::new();
            let mut len = 0;
            loop {
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                head.push_str(&line);
            }
            let mut b = vec![0; len];
            r.read_exact(&mut b).unwrap();
            let reply = r#"{"ok":true}"#;
            c.write_all(format!("HTTP/1.1 201 Created\r\nX-Prova: sì\r\nContent-Length: {}\r\n\r\n{reply}", reply.len()).as_bytes()).unwrap();
            (head, String::from_utf8(b).unwrap())
        });
        let r = http_request("post", &format!("http://127.0.0.1:{port}/api/x?q=1"), "Authorization: Bearer tok-123\nContent-Type: application/json", r#"{"a":1}"#, false, 10).unwrap();
        let (head, body) = h.join().unwrap();
        assert!(head.starts_with("POST /api/x?q=1 HTTP/1.1"), "{head}");
        assert!(head.contains("Authorization: Bearer tok-123"), "{head}");
        assert_eq!(body, r#"{"a":1}"#);
        assert_eq!(r.status, 201);
        assert_eq!(r.body, r#"{"ok":true}"#);
        assert!(r.headers.iter().any(|(k, v)| k == "X-Prova" && v == "sì"), "{:?}", r.headers);
        // permesso: senza conferma non parte
        let mut pm = Params::new();
        pm.insert("url".into(), format!("http://127.0.0.1:{port}/"));
        assert!(api("http_request", &pm).unwrap().unwrap_err().contains("permesso"));
    }

    #[test]
    fn urls_are_checked() {
        assert!(check_url("https://api.github.com/repos").is_ok());
        assert!(check_url("file:///etc/passwd").is_err());
        assert!(check_url("ftp://x").is_err());
        assert!(check_url("http://utente:pw@host/").is_err());
        assert!(check_url("http://host/a b").is_err());
        assert!(http_request("TRACE", "http://x/", "", "", false, 5).is_err());
        assert!(http_request("GET", "http://127.0.0.1:1/", "senza-due-punti", "", false, 5).unwrap_err().contains("intestazione"));
    }

    #[test]
    fn hex_view_base64_and_new_files() {
        let d = tmpdir("hex");
        let f = d.join("dati.bin");
        std::fs::write(&f, b"Ciao\x00\x01\xffKlyvCode!!!!!!!!!!!").unwrap();
        let (t, size) = hex_dump(&f, 0, 4096).unwrap();
        assert_eq!(size, 26);
        assert!(t.starts_with("00000000  43 69 61 6f 00 01 ff 4b  6c 79 76 43 6f 64 65 21  Ciao...KlyvCode!"), "{t}");
        assert!(t.lines().nth(1).unwrap().starts_with("00000010  21 21"));
        assert!(hex_dump(&d, 0, 16).is_err());
        assert_eq!(b64_decode("Q2lhbw==").unwrap(), b"Ciao");
        assert_eq!(b64_decode("data:image/png;base64,TG9uZQ").unwrap(), b"Lone");
        assert!(b64_decode("@@").is_err());
        let p = save_new(&d, "img.png", b"x").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"x");
        assert!(save_new(&d, "img.png", b"y").unwrap_err().contains("esiste"));
        assert_eq!(std::fs::read(&p).unwrap(), b"x", "il file esistente resta com'era");
        assert!(save_new(&d, "../fuori.png", b"y").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ssh_keys_are_generated_without_overwriting() {
        if klyvcode_run::find_working("ssh-keygen").is_none() {
            return;
        }
        let d = tmpdir("ssh");
        let (k, pubk) = ssh_keygen(&d, "id_prova", "ed25519", "prova@klyvcode").unwrap();
        assert!(k.exists());
        assert!(pubk.starts_with("ssh-ed25519 ") && pubk.ends_with("prova@klyvcode"), "{pubk}");
        let before = std::fs::read(&k).unwrap();
        assert!(ssh_keygen(&d, "id_prova", "ed25519", "").unwrap_err().contains("esiste"));
        assert_eq!(std::fs::read(&k).unwrap(), before);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn auto_detect_reads_a_project_without_touching_it() {
        let d = tmpdir("ad");
        std::fs::write(d.join("package.json"), r#"{"name":"x","scripts":{"dev":"vite","test":"vitest"},"dependencies":{"react":"^18"},"devDependencies":{"vitest":"1","typescript":"5"}}"#).unwrap();
        std::fs::write(d.join("pnpm-lock.yaml"), "").unwrap();
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("src/main.ts"), "console.log(1)").unwrap();
        std::fs::write(d.join("src/App.tsx"), "x").unwrap();
        std::fs::create_dir_all(d.join("node_modules/react")).unwrap();
        std::fs::write(d.join("node_modules/react/index.js"), "x").unwrap();
        std::fs::write(d.join("requirements.txt"), "flask==3\npytest\n").unwrap();
        std::fs::write(d.join("app.py"), "x").unwrap();
        std::fs::write(d.join("Dockerfile"), "FROM x").unwrap();
        let before: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name()).collect();
        let r = auto_detect(&d).unwrap();
        assert_eq!(r.langs.get("TypeScript"), Some(&1));
        assert_eq!(r.langs.get("TSX"), Some(&1));
        assert!(!r.langs.contains_key("JavaScript"), "node_modules va saltata: {:?}", r.langs);
        assert!(r.managers.contains(&"pnpm".to_string()) && r.managers.contains(&"pip".to_string()), "{:?}", r.managers);
        assert!(r.frameworks.contains(&"React".to_string()) && r.frameworks.contains(&"Flask".to_string()), "{:?}", r.frameworks);
        assert!(r.tests.contains(&"Vitest".to_string()) && r.tests.contains(&"pytest".to_string()), "{:?}", r.tests);
        assert!(r.commands.iter().any(|(_, c)| c == "pnpm run dev"), "{:?}", r.commands);
        assert!(r.main.contains(&"src/main.ts".to_string()) && r.main.contains(&"app.py".to_string()));
        assert!(r.build.contains(&"Docker".to_string()));
        let after: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(before.len(), after.len(), "Auto-Detect non crea file");
        let j = crate::json::parse(&detect_json(&r)).unwrap();
        assert!(j.get("langs").is_some());
        let _ = std::fs::remove_dir_all(&d);
    }
}
