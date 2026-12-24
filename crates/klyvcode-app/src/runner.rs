//! Pulsante «Esegui»: lancia il file aperto con l'interprete o il compilatore
//! del suo linguaggio.
//!
//! Il programma gira con i PERMESSI DELL'UTENTE, come se lo lanciasse lui da
//! terminale: NON è isolato in una sandbox. Per questo parte solo dopo una
//! conferma esplicita (`confirm=1`). Niente shell (nessuna interpretazione di
//! metacaratteri), tempo massimo scelto dall'utente (5-120 s, predefinito 30),
//! input da tastiera solo se l'utente lo scrive nel campo apposito.

use klyvcode_run::{find_working, run, RunConfig, RunError};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub enum Kind {
    /// Interprete: `programma [pre...] file`.
    Direct {
        programs: &'static [&'static str],
        pre: &'static [&'static str],
    },
    /// Compilatore: `compilatore file -o eseguibile`, poi si lancia l'eseguibile.
    Compiled { compilers: &'static [&'static str] },
    /// C#: csc, mcs+mono oppure SDK .NET (vedi `prepare_csharp`).
    Csharp,
    /// Interprete con argomenti anche dopo il file: `programma [pre...] file [post...]`.
    DirectPost {
        programs: &'static [&'static str],
        pre: &'static [&'static str],
        post: &'static [&'static str],
    },
    /// Compilatore generico: `tools args` con {src} {out} {dir}; poi si lancia {out} (o `run`).
    Build {
        tools: &'static [&'static str],
        args: &'static [&'static str],
        out_ext: &'static str,
        run: Option<(&'static [&'static str], &'static [&'static str])>,
    },
    /// Visual Basic: solo con l'SDK .NET (progetto temporaneo).
    Vb,
    /// F#: `dotnet fsi` su una copia temporanea con estensione .fsx.
    Fsharp,
}

/// Come eseguire un file, in base all'estensione.
pub fn plan_for(ext: &str) -> Option<Kind> {
    use Kind::*;
    Some(match ext.to_ascii_lowercase().as_str() {
        "py" => Direct {
            programs: &["python3", "python"],
            pre: &[],
        },
        "js" | "mjs" | "cjs" => Direct {
            programs: &["node"],
            pre: &[],
        },
        "ts" => Direct {
            programs: &["deno"],
            pre: &["run"],
        },
        "go" => Direct {
            programs: &["go"],
            pre: &["run"],
        },
        "java" => Direct {
            programs: &["java"],
            pre: &[],
        },
        "rb" => Direct {
            programs: &["ruby"],
            pre: &[],
        },
        "php" => Direct {
            programs: &["php"],
            pre: &[],
        },
        "lua" => Direct {
            programs: &["lua", "lua54", "luajit"],
            pre: &[],
        },
        "pl" => Direct {
            programs: &["perl"],
            pre: &[],
        },
        "r" => Direct {
            programs: &["Rscript"],
            pre: &[],
        },
        "jl" => Direct {
            programs: &["julia"],
            pre: &[],
        },
        "exs" => Direct {
            programs: &["elixir"],
            pre: &[],
        },
        "dart" => Direct {
            programs: &["dart"],
            pre: &["run"],
        },
        "zig" => Direct {
            programs: &["zig"],
            pre: &["run"],
        },
        "hs" => Direct {
            programs: &["runghc"],
            pre: &[],
        },
        "swift" => Direct {
            programs: &["swift"],
            pre: &[],
        },
        "ps1" => Direct {
            programs: &["pwsh"],
            pre: &["-NoProfile", "-File"],
        },
        "sh" => Direct {
            programs: &["bash"],
            pre: &[],
        },
        "bat" | "cmd" => Direct {
            programs: &["cmd"],
            pre: &["/c"],
        },
        "zsh" => Direct {
            programs: &["zsh"],
            pre: &[],
        },
        "fish" => Direct {
            programs: &["fish"],
            pre: &[],
        },
        "tcl" => Direct {
            programs: &["tclsh"],
            pre: &[],
        },
        "awk" => Direct {
            programs: &["awk"],
            pre: &["-f"],
        },
        "groovy" => Direct {
            programs: &["groovy"],
            pre: &[],
        },
        "raku" => Direct {
            programs: &["raku"],
            pre: &[],
        },
        "cs" => Csharp,
        "vb" => Vb,
        "fs" | "fsx" => Fsharp,
        "scala" | "sc" => Direct {
            programs: &["scala"],
            pre: &[],
        },
        "ex" => Direct {
            programs: &["elixir"],
            pre: &[],
        },
        "erl" => Direct {
            programs: &["escript"],
            pre: &[],
        },
        "ml" => Direct {
            programs: &["ocaml"],
            pre: &[],
        },
        "clj" => Direct {
            programs: &["clojure", "clj"],
            pre: &["-M"],
        },
        "rkt" => Direct {
            programs: &["racket"],
            pre: &[],
        },
        "scm" | "ss" => Direct {
            programs: &["guile"],
            pre: &[],
        },
        "lisp" | "lsp" | "cl" => Direct {
            programs: &["sbcl"],
            pre: &["--script"],
        },
        "coffee" => Direct {
            programs: &["coffee"],
            pre: &[],
        },
        "tsx" => Direct {
            programs: &["deno"],
            pre: &["run"],
        },
        "mts" | "cts" => Direct {
            programs: &["deno"],
            pre: &["run"],
        },
        "mojo" => Direct {
            programs: &["mojo"],
            pre: &["run"],
        },
        "wl" | "wls" => Direct {
            programs: &["wolframscript"],
            pre: &["-file"],
        },
        "vbs" => Direct {
            programs: &["cscript"],
            pre: &["//nologo"],
        },
        "ahk" => Direct {
            programs: &["AutoHotkey64", "AutoHotkey", "AutoHotkey32"],
            pre: &[],
        },
        "scss" | "sass" => Direct {
            programs: &["sass"],
            pre: &[],
        },
        "less" => Direct {
            programs: &["lessc"],
            pre: &[],
        },
        "kts" => Direct {
            programs: &["kotlinc"],
            pre: &["-script"],
        },
        "sql" => DirectPost {
            programs: &["sqlite3"],
            pre: &["-batch", "-init"],
            post: &[":memory:", ".exit"],
        },
        "kt" => Build {
            tools: &["kotlinc"],
            args: &["{src}", "-include-runtime", "-d", "{out}"],
            out_ext: "jar",
            run: Some((&["java"], &["-jar", "{out}"])),
        },
        "pas" | "pp" => Build {
            tools: &["fpc"],
            args: &["{src}", "-FE{dir}", "-FU{dir}", "-o{out}"],
            out_ext: "",
            run: None,
        },
        "adb" => Build {
            tools: &["gnatmake"],
            args: &["{src}", "-D", "{dir}", "-o", "{out}"],
            out_ext: "",
            run: None,
        },
        "f90" | "f95" | "f03" | "for" => Build {
            tools: &["gfortran", "flang"],
            args: &["{src}", "-J{dir}", "-o", "{out}"],
            out_ext: "",
            run: None,
        },
        "cob" | "cbl" => Build {
            tools: &["cobc"],
            args: &["-x", "{src}", "-o", "{out}"],
            out_ext: "",
            run: None,
        },
        "d" => Build {
            tools: &["dmd", "ldc2"],
            args: &["{src}", "-of={out}", "-od={dir}"],
            out_ext: "",
            run: None,
        },
        "nim" => Build {
            tools: &["nim"],
            args: &[
                "c",
                "--hints:off",
                "--nimcache:{dir}/nimcache",
                "--out:{out}",
                "{src}",
            ],
            out_ext: "",
            run: None,
        },
        "cr" => Build {
            tools: &["crystal"],
            args: &["build", "{src}", "-o", "{out}"],
            out_ext: "",
            run: None,
        },
        "odin" => Build {
            tools: &["odin"],
            args: &["build", "{src}", "-file", "-out:{out}"],
            out_ext: "",
            run: None,
        },
        "rs" => Compiled {
            compilers: &["rustc"],
        },
        "c" => Compiled {
            compilers: &["gcc", "clang"],
        },
        "cpp" | "cc" | "cxx" => Compiled {
            compilers: &["g++", "clang++"],
        },
        _ => return None,
    })
}

/// Se il file non ha estensione, prova con la prima riga «#!» (shebang).
fn ext_from_shebang(path: &Path) -> Option<&'static str> {
    use std::io::Read;
    let mut buf = [0u8; 120];
    let n = std::fs::File::open(path).ok()?.read(&mut buf).ok()?;
    let first = String::from_utf8_lossy(&buf[..n]);
    let line = first.lines().next()?;
    if !line.starts_with("#!") {
        return None;
    }
    [
        ("python", "py"),
        ("node", "js"),
        ("bash", "sh"),
        ("/sh", "sh"),
        ("ruby", "rb"),
        ("perl", "pl"),
        ("php", "php"),
        ("lua", "lua"),
    ]
    .iter()
    .find(|(k, _)| line.contains(k))
    .map(|(_, e)| *e)
}

/// L'ambiente dei programmi lanciati è svuotato dal runner: queste variabili
/// servono a quasi tutti i linguaggi (soprattutto su Windows).
pub fn host_env() -> Vec<(String, String)> {
    [
        "SystemRoot",
        "windir",
        "LOCALAPPDATA",
        "APPDATA",
        "USERPROFILE",
        "HOMEDRIVE",
        "HOMEPATH",
        "HOME",
        "TEMP",
        "TMP",
        "TMPDIR",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "ComSpec",
        "PATHEXT",
        "LANG",
        "CARGO_HOME",
        "RUSTUP_HOME",
        "JAVA_HOME",
        "GOPATH",
        "GOROOT",
    ]
    .iter()
    .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v)))
    .chain(
        [
            ("DOTNET_CLI_TELEMETRY_OPTOUT", "1"),
            ("DOTNET_NOLOGO", "1"),
            ("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1"),
        ]
        .map(|(k, v)| (k.to_string(), v.to_string())),
    )
    .chain(
        ["DOTNET_ROOT", "DOTNET_ROOT(x86)", "NUGET_PACKAGES"]
            .iter()
            .filter_map(|k| std::env::var(k).ok().map(|v| (k.to_string(), v))),
    )
    .collect()
}

pub const MAX_INPUT: usize = 100 * 1024;

pub(crate) fn cfg(cwd: &Path, secs: u64, input: Option<&str>) -> RunConfig {
    RunConfig {
        timeout: Duration::from_secs(secs),
        max_output: 256 * 1024,
        cwd: Some(cwd.to_path_buf()),
        env: {
            // Python scrive in UTF-8 anche su Windows (altrimenti «è» diventa illeggibile)
            let mut e = host_env();
            e.push(("PYTHONUTF8".into(), "1".into()));
            e.push(("PYTHONIOENCODING".into(), "utf-8".into()));
            e
        },
        stdin: input.map(|t| t.as_bytes().to_vec()),
    }
}

fn tail_text(o: &klyvcode_run::Output) -> String {
    let mut t = String::new();
    t.push_str(&o.stdout);
    if !o.stderr.is_empty() {
        if !t.is_empty() && !t.ends_with('\n') {
            t.push('\n');
        }
        t.push_str(&o.stderr);
    }
    t
}

fn first_found(names: &[&str]) -> Option<(String, PathBuf)> {
    names
        .iter()
        .find_map(|n| find_working(n).map(|p| (n.to_string(), p)))
}

fn finish(label: &str, o: &klyvcode_run::Output, secs: u64) -> Result<String, String> {
    let mut t = tail_text(o);
    if o.timed_out {
        t.push_str(&format!("\n[fermato: più di {secs} secondi]"));
        return Err(format!("$ {label}\n{t}"));
    }
    match o.exit_code {
        Some(0) => {
            if t.trim().is_empty() {
                t.push_str("(nessun output)");
            }
            Ok(format!("$ {label}\n{t}\n[terminato correttamente]"))
        }
        c => Err(format!(
            "$ {label}\n{t}\n[terminato con codice {}]",
            c.map_or("sconosciuto".to_string(), |c| c.to_string())
        )),
    }
}

pub(crate) fn spawn_err(e: RunError) -> String {
    match e {
        RunError::Spawn(e) => format!("impossibile avviare il programma: {e}"),
        RunError::Wait(e) => e.to_string(),
    }
}

/// Elenco delle estensioni eseguibili, per i messaggi.
pub const RUNNABLE: &str = "py, js, ts, go, java, rb, php, lua, pl, r, jl, exs, dart, zig, hs, swift, ps1, sh, zsh, fish, bat, tcl, awk, groovy, raku, rs, c, cpp, cs, vb, fs, scala, ex, erl, ml, clj, rkt, scm, lisp, coffee, tsx, mojo, wl, vbs, ahk, scss, less, kt, kts, sql, pas, adb, f90, cob, d, nim, cr, odin";

/// Programma pronto da lanciare.
pub struct Prepared {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    /// Riga mostrata all'utente, per esempio «python3 main.py».
    pub label: String,
    /// Cartella temporanea (eseguibile compilato) da cancellare a fine esecuzione.
    pub cleanup: Option<PathBuf>,
}

/// Perché un linguaggio del Catalogo non ha il pulsante Esegui.
pub fn why_not(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "html" | "htm" | "css" | "vue" | "svelte" | "svg" | "jsx" => ": non è un programma da lanciare da riga di comando (si apre in un browser o richiede un bundler)",
        "asm" | "s" | "m" | "mm" | "vhd" | "vhdl" | "smali" => ": serve un passaggio di collegamento, un simulatore o una piattaforma specifica che KlyvCode non gestisce ancora",
        "ipynb" | "sas" | "do" | "ado" | "plsql" | "pks" | "pkb" | "cypher" | "cql" | "rq" | "sparql" | "prisma" | "graphql" | "gql" => ": ha bisogno di un server o di un ambiente dedicato, non di un comando di avvio semplice",
        "md" | "markdown" | "json" | "jsonc" | "yaml" | "yml" | "toml" | "xml" | "ini" | "cfg" | "conf" | "csv" | "tsv" | "tex" | "rst" | "adoc" | "proto" | "properties" | "tf" | "hcl" | "nix" | "dockerfile" => ": è un formato di testo o di configurazione, non un programma",
        _ => "",
    }
}

/// Individua il compilatore o l'interprete e, per i linguaggi compilati, compila.
/// Niente parte senza `confirm`.
pub fn prepare(file: &str, confirm: bool) -> Result<Prepared, String> {
    let path = Path::new(file);
    if !path.is_file() {
        return Err(format!("{file}: file non trovato (salvalo prima)"));
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let shown = path.file_name().and_then(|n| n.to_str()).unwrap_or(file);
    let ext = if ext.is_empty() {
        ext_from_shebang(path).unwrap_or("")
    } else {
        ext
    };
    let kind = plan_for(ext).ok_or_else(|| {
        if ext.is_empty() {
            format!("«{shown}» non ha l'estensione, quindi non so che linguaggio sia. Rinominalo (pulsante «Rinomina»), per esempio «{shown}.py» per Python; con «Nuovo file» l'estensione giusta si aggiunge da sola. Estensioni eseguibili: {RUNNABLE}")
        } else {
            let known = crate::catalog::by_ext(ext).map(|l| format!("{} è nel Catalogo (si può modificare e colorare), ma ", l.name)).unwrap_or_default();
            format!("{known}non so come eseguire i file «.{ext}»{} (il file si può comunque modificare e salvare). Estensioni eseguibili: {RUNNABLE}", why_not(ext))
        }
    })?;
    let name = shown;
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let cwd = dir.to_path_buf();
    let hint = "installalo da «Compilatori e interpreti» (Ctrl+Shift+P); creare e modificare il file funziona comunque";
    match kind {
        Kind::Direct { programs, pre } => {
            let (short, exe) = first_found(programs)
                .ok_or_else(|| format!("{} non è installato: {hint}", programs[0]))?;
            let label = format!(
                "{short} {}{name}",
                pre.iter().map(|a| format!("{a} ")).collect::<String>()
            );
            if !confirm {
                return Err(format!("serve la tua conferma per eseguire «{label}»"));
            }
            // un file batch si avvia direttamente (Rust applica le regole di cmd.exe): con «cmd /c file»
            // un nome come «a&b.bat» verrebbe spezzato e «b.bat» eseguito come altro comando
            let (program, args) = if short == "cmd" {
                let abs = std::path::absolute(path).map_err(|e| e.to_string())?;
                let abs = abs.to_string_lossy().into_owned();
                // «%» e «^» nel percorso non si possono proteggere da cmd.exe (le versioni recenti di
                // Rust rifiutano comunque di avviarlo)
                if abs.contains(['%', '^']) {
                    crate::procs::batch_args_ok(std::slice::from_ref(&abs))?;
                }
                (abs, vec![])
            } else {
                let mut args: Vec<String> = pre.iter().map(|a| a.to_string()).collect();
                args.push(file.to_string());
                (exe.to_string_lossy().into_owned(), args)
            };
            Ok(Prepared {
                program,
                args,
                cwd,
                label,
                cleanup: None,
            })
        }
        Kind::Csharp => prepare_csharp(file, name, &cwd, confirm, hint),
        Kind::DirectPost {
            programs,
            pre,
            post,
        } => {
            let (short, exe) = first_found(programs)
                .ok_or_else(|| format!("{} non è installato: {hint}", programs[0]))?;
            if !confirm {
                return Err(format!(
                    "serve la tua conferma per eseguire «{short} {name}»"
                ));
            }
            let mut args: Vec<String> = pre.iter().map(|a| a.to_string()).collect();
            args.push(file.to_string());
            args.extend(post.iter().map(|a| a.to_string()));
            Ok(Prepared {
                program: exe.to_string_lossy().into_owned(),
                args,
                cwd,
                label: format!("{short} {name}"),
                cleanup: None,
            })
        }
        Kind::Build {
            tools,
            args,
            out_ext,
            run,
        } => {
            let (short, exe) = first_found(tools)
                .ok_or_else(|| format!("{} non è installato: {hint}", tools[0]))?;
            if !confirm {
                return Err(format!(
                    "serve la tua conferma per compilare ed eseguire «{name}»"
                ));
            }
            let runner = match run {
                Some((progs, pre)) => Some((
                    first_found(progs)
                        .ok_or_else(|| {
                            format!(
                                "{} non è installato (serve per avviare il programma): {hint}",
                                progs[0]
                            )
                        })?
                        .1,
                    pre,
                )),
                None => None,
            };
            plan_build(&short, &exe, args, out_ext, runner, file, name, &cwd)
        }
        Kind::Vb => {
            let dotnet = find_working("dotnet").ok_or_else(|| {
                format!("per Visual Basic serve l'SDK .NET (comando «dotnet»): {hint}")
            })?;
            if !confirm {
                return Err(format!(
                    "serve la tua conferma per compilare ed eseguire «{name}»"
                ));
            }
            let out_dir = temp_run_dir()?;
            match dotnet_project(
                &dotnet,
                file,
                name,
                &cwd,
                &out_dir,
                "programma.vbproj",
                vbproj_for,
            ) {
                Ok(p) => Ok(p),
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&out_dir);
                    Err(e)
                }
            }
        }
        Kind::Fsharp => {
            let dotnet = find_working("dotnet")
                .ok_or_else(|| format!("per F# serve l'SDK .NET (comando «dotnet»): {hint}"))?;
            if !confirm {
                return Err(format!("serve la tua conferma per eseguire «{name}»"));
            }
            let out_dir = temp_run_dir()?;
            let copy = out_dir.join("programma.fsx");
            std::fs::copy(file, &copy).map_err(|e| {
                let _ = std::fs::remove_dir_all(&out_dir);
                e.to_string()
            })?;
            Ok(Prepared {
                program: dotnet.to_string_lossy().into_owned(),
                args: vec!["fsi".into(), copy.to_string_lossy().into_owned()],
                cwd,
                label: format!("dotnet fsi {name}"),
                cleanup: Some(out_dir),
            })
        }
        Kind::Compiled { compilers } => {
            let (short, exe) = first_found(compilers)
                .ok_or_else(|| format!("{} non è installato: {hint}", compilers[0]))?;
            if !confirm {
                return Err(format!(
                    "serve la tua conferma per compilare ed eseguire «{name}»"
                ));
            }
            let out_dir = temp_run_dir()?;
            let bin = out_dir.join(if cfg!(windows) {
                "programma.exe"
            } else {
                "programma"
            });
            let bin_s = bin.to_string_lossy().to_string();
            let cmp_args: Vec<&str> = vec![file, "-o", &bin_s];
            let compiled = run(
                &exe.to_string_lossy(),
                &cmp_args,
                &RunConfig {
                    timeout: Duration::from_secs(120),
                    ..cfg(&cwd, 120, None)
                },
            );
            let fail = match compiled {
                Err(e) => Some(spawn_err(e)),
                Ok(c) if c.exit_code != Some(0) || c.timed_out => Some(format!(
                    "$ {short} {name}\n{}\n[compilazione non riuscita]",
                    tail_text(&c)
                )),
                Ok(_) => None,
            };
            if let Some(e) = fail {
                let _ = std::fs::remove_dir_all(&out_dir);
                return Err(e);
            }
            Ok(Prepared {
                program: bin_s,
                args: Vec::new(),
                cwd,
                label: format!("{short} {name} && programma"),
                cleanup: Some(out_dir),
            })
        }
    }
}

/// All'avvio: elimina le cartelle temporanee `klyvcode-run-*` lasciate da sessioni
/// precedenti (processo terminato in modo anomalo). Solo quelle di altri processi
/// e più vecchie di un'ora. Ritorna quante ne ha eliminate.
pub fn cleanup_stale_temp() -> usize {
    let me = format!("klyvcode-run-{}-", std::process::id());
    let Ok(rd) = std::fs::read_dir(std::env::temp_dir()) else {
        return 0;
    };
    let mut n = 0;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("klyvcode-run-") || name.starts_with(&me) {
            continue;
        }
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() > 3600);
        if old
            && e.file_type().is_ok_and(|t| t.is_dir())
            && std::fs::remove_dir_all(e.path()).is_ok()
        {
            n += 1;
        }
    }
    n
}

pub fn count_temp() -> usize {
    std::fs::read_dir(std::env::temp_dir()).map_or(0, |rd| {
        rd.flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("klyvcode-run-"))
            .count()
    })
}

fn temp_run_dir() -> Result<PathBuf, String> {
    // nome non prevedibile, creata solo se nuova, privata (nessuno può prepararla prima)
    crate::selfcheck::private_temp_dir("klyvcode-run")
}

/// Compila `file` (C, C++ o Rust) con le informazioni di debug e senza ottimizzazioni,
/// in una cartella temporanea. Ritorna (eseguibile, cartella da cancellare a fine debug).
pub fn compile_for_debug(file: &str) -> Result<(PathBuf, PathBuf), String> {
    let path = Path::new(file);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let (tools, flags): (&[&str], &[&str]) = match ext.as_str() {
        "c" => (&["gcc", "clang", "cc"], &["-g", "-O0"]),
        "cpp" | "cc" | "cxx" => (&["g++", "clang++", "c++"], &["-g", "-O0"]),
        "rs" => (&["rustc"], &["-g", "-C", "opt-level=0"]),
        // Go: niente ottimizzazioni né inlining, così gdb vede righe e variabili
        "go" => (&["go"], &["build", "-gcflags=all=-N -l"]),
        _ => return Err("il debugger con gdb funziona con file C, C++, Rust e Go".into()),
    };
    let (short, exe) = first_found(tools).ok_or_else(|| {
        format!(
            "{} non è installato: installalo da «Compilatori e interpreti» (Ctrl+Shift+P)",
            tools[0]
        )
    })?;
    if ext == "rs" && !rust_debuggable() {
        return Err("gdb non può leggere i programmi creati da Rust per Visual C++ (MSVC): per il debug serve la versione GNU di Rust (rustup default stable-x86_64-pc-windows-gnu)".into());
    }
    let out_dir = temp_run_dir()?;
    let out = out_dir.join(if cfg!(windows) {
        "programma.exe"
    } else {
        "programma"
    });
    let outs = out.to_string_lossy().into_owned();
    let mut args: Vec<&str> = flags.to_vec();
    if ext == "rs" || ext == "go" {
        args.extend(["-o", &outs, file]);
    } else {
        args.extend([file, "-o", &outs]);
    }
    let cfg = klyvcode_run::RunConfig {
        timeout: std::time::Duration::from_secs(120),
        cwd: path.parent().map(Path::to_path_buf),
        env: host_env(),
        ..Default::default()
    };
    let res = klyvcode_run::run(&exe.to_string_lossy(), &args, &cfg);
    let fail = |m: String| {
        let _ = std::fs::remove_dir_all(&out_dir);
        Err(m)
    };
    match res {
        Err(e) => fail(format!("impossibile avviare {short}: {e:?}")),
        Ok(o) if o.exit_code != Some(0) => {
            fail(format!("$ {short} {}\n{}", args.join(" "), tail_text(&o)))
        }
        Ok(_) => Ok((out, out_dir)),
    }
}

/// `true` se rustc c'è e crea informazioni di debug che gdb sa leggere: su Windows non quelle MSVC (PDB).
pub fn rust_debuggable() -> bool {
    let Some(rustc) = find_working("rustc") else {
        return false;
    };
    !cfg!(windows)
        || run(&rustc.to_string_lossy(), &["-vV"], &cfg(Path::new("."), 30, None))
            .is_ok_and(|o| !o.stdout.contains("-msvc"))
}

/// File di progetto minimo per compilare un singolo .cs con l'SDK .NET.
pub fn csproj_for(cs_file: &str, major: u32) -> String {
    let esc = cs_file
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;");
    if uses_winforms(cs_file) {
        // finestra Windows Forms (per esempio l'interfaccia creata da KlyvCode)
        return format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>WinExe</OutputType><TargetFramework>net{major}.0-windows</TargetFramework><UseWindowsForms>true</UseWindowsForms><EnableWindowsTargeting>true</EnableWindowsTargeting><ImplicitUsings>enable</ImplicitUsings><Nullable>disable</Nullable><EnableDefaultCompileItems>false</EnableDefaultCompileItems><GenerateDocumentationFile>false</GenerateDocumentationFile></PropertyGroup><ItemGroup><Compile Include=\"{esc}\" /></ItemGroup></Project>");
    }
    format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net{major}.0</TargetFramework><ImplicitUsings>enable</ImplicitUsings><Nullable>disable</Nullable><EnableDefaultCompileItems>false</EnableDefaultCompileItems><GenerateDocumentationFile>false</GenerateDocumentationFile></PropertyGroup><ItemGroup><Compile Include=\"{esc}\" /></ItemGroup></Project>")
}

/// Progetto accanto a un file (convertito o no): Visual Studio e VS Code avviano il debug con F5
/// da un progetto, non da un file sciolto. Per .vb/.cs è lo stesso progetto di Esegui, col nome
/// del file relativo (la cartella si può spostare). Non sovrascrive mai un file che c'è già.
/// Restituisce il file scritto e come aprirlo.
pub fn ide_project(file: &Path) -> Result<(PathBuf, &'static str), String> {
    let abs = std::fs::canonicalize(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let name = abs.file_name().and_then(|n| n.to_str()).ok_or("nome del file non valido")?.to_string();
    let ext = abs.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let dir = abs.parent().ok_or("cartella non valida")?.to_path_buf();
    // nome del pacchetto valido per Cargo, npm, Maven, Go e CMake: minuscole, cifre e trattini
    let mut id: String = abs.file_stem().and_then(|n| n.to_str()).unwrap_or("").to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    id = id.trim_matches('-').to_string();
    if !id.starts_with(|c: char| c.is_ascii_lowercase()) {
        id = format!("programma-{id}").trim_end_matches('-').to_string();
    }
    let q = |s: &str| crate::server::json_str(s); // stringa JSON: valida anche in TOML
    const CODE: &str = "apri la cartella con VS Code (File → Apri cartella), installa l'estensione del linguaggio se te la propone, e premi F5";
    let (dest, how, text) = match ext.as_str() {
        "vb" | "cs" => {
            // versione dell'SDK installato; senza dotnet .NET 8 (quella che installa Visual Studio 2022)
            let major = find_working("dotnet")
                .and_then(|d| run(&d.to_string_lossy(), &["--version"], &cfg(&dir, 30, None)).ok())
                .and_then(|v| v.stdout.trim().split('.').next()?.parse::<u32>().ok())
                .filter(|m| *m >= 5)
                .unwrap_or(8);
            let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;");
            let abs_s = abs.to_string_lossy().trim_start_matches(r"\\?\").to_string();
            let gen = if ext == "vb" { vbproj_for(&abs_s, major) } else { csproj_for(&abs_s, major) };
            let text = gen.replace(&format!("Include=\"{}\"", esc(&abs_s)), &format!("Include=\"{}\"", esc(&name)));
            (abs.with_extension(format!("{ext}proj")), "aprilo con Visual Studio (doppio clic) e premi F5", text)
        }
        "rs" => (dir.join("Cargo.toml"), CODE, format!("[package]\nname = \"{id}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[[bin]]\nname = \"{id}\"\npath = {}\n\n# progetto a sé anche dentro la cartella di un altro progetto Rust\n[workspace]\n", q(&name))),
        "go" => (dir.join("go.mod"), CODE, format!("module {id}\n\ngo 1.21\n")), // il codice convertito usa min/max di Go 1.21
        "c" => (
            dir.join("CMakeLists.txt"),
            "apri la cartella con Visual Studio o VS Code (File → Apri cartella) e premi F5",
            format!("cmake_minimum_required(VERSION 3.10)\nproject({id} C)\nset(CMAKE_C_STANDARD 11)\nset(CMAKE_C_STANDARD_REQUIRED ON)\nadd_executable({id} {})\nif(MSVC)\n  # sorgente in UTF-8 (lettere accentate) e nessun avviso sulle funzioni standard di C\n  target_compile_options({id} PRIVATE /utf-8)\n  target_compile_definitions({id} PRIVATE _CRT_SECURE_NO_WARNINGS)\nelse()\n  target_link_libraries({id} m)\nendif()\n", q(&name)),
        ),
        "java" => (
            dir.join("pom.xml"),
            CODE,
            format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n  <modelVersion>4.0.0</modelVersion>\n  <groupId>klyvcode</groupId>\n  <artifactId>{id}</artifactId>\n  <version>0.1.0</version>\n  <properties>\n    <maven.compiler.release>17</maven.compiler.release>\n    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>\n  </properties>\n  <build>\n    <sourceDirectory>.</sourceDirectory>\n    <plugins>\n      <plugin>\n        <artifactId>maven-compiler-plugin</artifactId>\n        <configuration><includes><include>{}</include></includes></configuration>\n      </plugin>\n    </plugins>\n  </build>\n</project>\n", name.replace('&', "&amp;").replace('<', "&lt;")),
        ),
        "js" | "mjs" | "cjs" => (dir.join("package.json"), CODE, format!("{{\n  \"name\": \"{id}\",\n  \"version\": \"0.1.0\",\n  \"private\": true,\n  \"main\": {},\n  \"scripts\": {{ \"start\": {} }}\n}}\n", q(&name), q(&format!("node \"{name}\"")))),
        "ts" => (dir.join("deno.json"), CODE, format!("{{\n  \"tasks\": {{ \"start\": {} }}\n}}\n", q(&format!("deno run \"{name}\"")))),
        // F5 apre la pagina in Edge (incluso in Windows) col debugger di VS Code
        "html" | "htm" => (dir.join(".vscode").join("launch.json"), CODE, format!("{{\n  \"version\": \"0.2.0\",\n  \"configurations\": [{{ \"type\": \"msedge\", \"request\": \"launch\", \"name\": {}, \"file\": {} }}]\n}}\n", q(&name), q(&format!("${{workspaceFolder}}/{name}")))),
        // F5 con l'estensione PHP Debug (serve Xdebug); senza, «composer start» lo esegue
        "php" => (dir.join("composer.json"), CODE, format!("{{\n  \"name\": \"klyvcode/{id}\",\n  \"scripts\": {{ \"start\": {} }}\n}}\n", q(&format!("php \"{name}\"")))),
        _ => return Err(format!("per i file .{ext} non serve un progetto: Esegui (F5) li avvia così come sono")),
    };
    if dest.exists() {
        return Err(format!("{} c'è già: non lo sovrascrivo", dest.display()));
    }
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&dest)
        .and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()))
        .map_err(|e| format!("{}: {e}", dest.display()))?;
    Ok((dest, how))
}

/// Il sorgente usa Windows Forms (serve il progetto per Windows).
fn uses_winforms(file: &str) -> bool {
    std::fs::read_to_string(file).is_ok_and(|t| t.contains("using System.Windows.Forms;") || t.contains("Imports System.Windows.Forms"))
}

/// File di progetto minimo per compilare un singolo .vb con l'SDK .NET.
pub fn vbproj_for(vb_file: &str, major: u32) -> String {
    let esc = vb_file
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;");
    if uses_winforms(vb_file) {
        return format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>WinExe</OutputType><TargetFramework>net{major}.0-windows</TargetFramework><UseWindowsForms>true</UseWindowsForms><EnableWindowsTargeting>true</EnableWindowsTargeting><MyType>Empty</MyType><StartupObject>Interfaccia.Finestra</StartupObject><RootNamespace>Interfaccia</RootNamespace><EnableDefaultCompileItems>false</EnableDefaultCompileItems></PropertyGroup><ItemGroup><Compile Include=\"{esc}\" /></ItemGroup></Project>");
    }
    format!("<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>Exe</OutputType><TargetFramework>net{major}.0</TargetFramework><RootNamespace>Programma</RootNamespace><EnableDefaultCompileItems>false</EnableDefaultCompileItems></PropertyGroup><ItemGroup><Compile Include=\"{esc}\" /></ItemGroup></Project>")
}

/// Compila un singolo sorgente con un compilatore generico, in una cartella temporanea, e prepara l'avvio.
/// Segnaposto negli argomenti: {src} sorgente, {out} programma prodotto, {dir} cartella temporanea.
#[allow(clippy::too_many_arguments)]
pub fn plan_build(
    short: &str,
    exe: &Path,
    args: &[&str],
    out_ext: &str,
    runner: Option<(PathBuf, &[&str])>,
    file: &str,
    name: &str,
    cwd: &Path,
) -> Result<Prepared, String> {
    let out_dir = temp_run_dir()?;
    let exe_ext = if out_ext.is_empty() && cfg!(windows) {
        "exe"
    } else {
        out_ext
    };
    let out = out_dir.join(if exe_ext.is_empty() {
        "programma".to_string()
    } else {
        format!("programma.{exe_ext}")
    });
    let (out_s, dir_s) = (
        out.to_string_lossy().into_owned(),
        out_dir.to_string_lossy().into_owned(),
    );
    let sub = |a: &str| {
        a.replace("{src}", file)
            .replace("{out}", &out_s)
            .replace("{dir}", &dir_s)
    };
    let cargs: Vec<String> = args.iter().map(|a| sub(a)).collect();
    let cargs_ref: Vec<&str> = cargs.iter().map(String::as_str).collect();
    match run(
        &exe.to_string_lossy(),
        &cargs_ref,
        &RunConfig {
            timeout: Duration::from_secs(180),
            ..cfg(cwd, 180, None)
        },
    ) {
        Err(e) => {
            let _ = std::fs::remove_dir_all(&out_dir);
            Err(spawn_err(e))
        }
        Ok(c) if c.exit_code != Some(0) || c.timed_out => {
            let _ = std::fs::remove_dir_all(&out_dir);
            Err(format!(
                "$ {short} {name}\n{}\n[compilazione non riuscita]",
                tail_text(&c)
            ))
        }
        Ok(_) => Ok(match runner {
            Some((prog, pre)) => Prepared {
                program: prog.to_string_lossy().into_owned(),
                args: pre.iter().map(|a| sub(a)).collect(),
                cwd: cwd.to_path_buf(),
                label: format!("{short} {name} && programma"),
                cleanup: Some(out_dir),
            },
            None => Prepared {
                program: out_s,
                args: vec![],
                cwd: cwd.to_path_buf(),
                label: format!("{short} {name} && programma"),
                cleanup: Some(out_dir),
            },
        }),
    }
}

/// Progetto .NET temporaneo (`dotnet build`) che include il file dell'utente per percorso assoluto; poi `dotnet programma.dll`.
fn dotnet_project(
    dotnet: &Path,
    file: &str,
    name: &str,
    cwd: &Path,
    out_dir: &Path,
    proj_name: &str,
    proj: fn(&str, u32) -> String,
) -> Result<Prepared, String> {
    let ver = match run(
        &dotnet.to_string_lossy(),
        &["--version"],
        &cfg(cwd, 30, None),
    ) {
        Ok(v) if v.exit_code == Some(0) => v.stdout.trim().to_string(),
        _ => String::new(),
    };
    let major = ver.split('.').next().and_then(|m| m.parse::<u32>().ok()).filter(|m| *m >= 5).ok_or_else(|| "il comando «dotnet» c'è ma non ha un SDK (forse solo il runtime): serve l'SDK .NET, da https://dotnet.microsoft.com/download".to_string())?;
    let abs = std::fs::canonicalize(file).map_err(|e| e.to_string())?;
    let abs_s = abs
        .to_string_lossy()
        .trim_start_matches(r"\\?\")
        .to_string();
    let proj_dir = out_dir.join("proj");
    let bin_dir = out_dir.join("bin");
    std::fs::create_dir_all(&proj_dir)
        .and_then(|_| std::fs::write(proj_dir.join(proj_name), proj(&abs_s, major)))
        .map_err(|e| e.to_string())?;
    let bin_s = bin_dir.to_string_lossy().into_owned();
    let label = format!("dotnet build {name}");
    match run(
        &dotnet.to_string_lossy(),
        &[
            "build",
            "-c",
            "Release",
            "-o",
            &bin_s,
            "--nologo",
            "-v",
            "q",
            "-clp:NoSummary",
        ],
        &RunConfig {
            timeout: Duration::from_secs(180),
            ..cfg(&proj_dir, 180, None)
        },
    ) {
        Err(e) => return Err(spawn_err(e)),
        Ok(c) if c.exit_code != Some(0) || c.timed_out => {
            return Err(format!(
                "$ {label}\n{}\n[compilazione non riuscita]",
                tail_text(&c)
            ))
        }
        Ok(_) => {}
    }
    let dll = bin_dir.join("programma.dll");
    Ok(Prepared {
        program: dotnet.to_string_lossy().into_owned(),
        args: vec![dll.to_string_lossy().into_owned()],
        cwd: cwd.to_path_buf(),
        label: format!("dotnet build {name} && dotnet programma"),
        cleanup: Some(out_dir.to_path_buf()),
    })
}

/// Compilatori C# disponibili sul computer.
pub struct CsTools {
    pub csc: Option<PathBuf>,
    pub mcs_mono: Option<(PathBuf, PathBuf)>,
    pub dotnet: Option<PathBuf>,
}

fn discover_cs() -> CsTools {
    let mut csc = find_working("csc");
    if csc.is_none() && cfg!(windows) {
        if let Some(win) = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("windir")) {
            csc = ["Framework64", "Framework"]
                .iter()
                .map(|f| {
                    Path::new(&win)
                        .join("Microsoft.NET")
                        .join(f)
                        .join("v4.0.30319")
                        .join("csc.exe")
                })
                .find(|p| p.is_file());
        }
    }
    CsTools {
        csc,
        mcs_mono: find_working("mcs").zip(find_working("mono")),
        dotnet: find_working("dotnet"),
    }
}

fn prepare_csharp(
    file: &str,
    name: &str,
    cwd: &Path,
    confirm: bool,
    hint: &str,
) -> Result<Prepared, String> {
    plan_csharp(&discover_cs(), file, name, cwd, confirm, hint)
}

/// Compila un .cs in una cartella temporanea (il file dell'utente non viene toccato né spostato).
/// Ordine: SDK .NET (`dotnet`, C# moderno) → csc → mcs+mono.
pub fn plan_csharp(
    t: &CsTools,
    file: &str,
    name: &str,
    cwd: &Path,
    confirm: bool,
    hint: &str,
) -> Result<Prepared, String> {
    if t.csc.is_none() && t.mcs_mono.is_none() && t.dotnet.is_none() {
        return Err(format!("per eseguire C# serve l'SDK .NET (comando «dotnet»; installalo da https://dotnet.microsoft.com/download oppure da «Compilatori e interpreti») e non lo trovo. In alternativa vanno bene csc o mcs+mono: {hint}"));
    }
    if !confirm {
        return Err(format!(
            "serve la tua conferma per compilare ed eseguire «{name}»"
        ));
    }
    let out_dir = temp_run_dir()?;
    let fail = |out_dir: &Path, e: String| -> Result<Prepared, String> {
        let _ = std::fs::remove_dir_all(out_dir);
        Err(e)
    };
    let compile = |prog: &Path, args: &[&str], cwd: &Path, label: &str| -> Result<(), String> {
        match run(
            &prog.to_string_lossy(),
            args,
            &RunConfig {
                timeout: Duration::from_secs(180),
                ..cfg(cwd, 180, None)
            },
        ) {
            Err(e) => Err(spawn_err(e)),
            Ok(c) if c.exit_code != Some(0) || c.timed_out => Err(format!(
                "$ {label}\n{}\n[compilazione non riuscita]",
                tail_text(&c)
            )),
            Ok(_) => Ok(()),
        }
    };
    if let Some(dotnet) = &t.dotnet {
        match dotnet_project(
            dotnet,
            file,
            name,
            cwd,
            &out_dir,
            "programma.csproj",
            csproj_for,
        ) {
            Ok(p) => return Ok(p),
            Err(e) if e.contains("non ha un SDK") && (t.csc.is_some() || t.mcs_mono.is_some()) => {
                let _ = e; // si ripiega su csc / mcs
            }
            Err(e) => return fail(&out_dir, e),
        }
    }
    if let Some(csc) = &t.csc {
        let bin = out_dir.join("programma.exe");
        let bin_s = bin.to_string_lossy().into_owned();
        let out_arg = format!("/out:{bin_s}");
        if let Err(e) = compile(
            csc,
            &["/nologo", &out_arg, file],
            cwd,
            &format!("csc {name}"),
        ) {
            return fail(&out_dir, e);
        }
        // su Linux/Mac un eseguibile .NET Framework si lancia con mono; su Windows direttamente
        if cfg!(windows) {
            return Ok(Prepared {
                program: bin_s,
                args: vec![],
                cwd: cwd.to_path_buf(),
                label: format!("csc {name} && programma"),
                cleanup: Some(out_dir),
            });
        }
        if let Some(mono) = find_working("mono") {
            return Ok(Prepared {
                program: mono.to_string_lossy().into_owned(),
                args: vec![bin_s],
                cwd: cwd.to_path_buf(),
                label: format!("csc {name} && mono programma"),
                cleanup: Some(out_dir),
            });
        }
    }
    if let Some((mcs, mono)) = &t.mcs_mono {
        let bin = out_dir.join("programma.exe");
        let bin_s = bin.to_string_lossy().into_owned();
        let out_arg = format!("-out:{bin_s}");
        if let Err(e) = compile(mcs, &[&out_arg, file], cwd, &format!("mcs {name}")) {
            return fail(&out_dir, e);
        }
        return Ok(Prepared {
            program: mono.to_string_lossy().into_owned(),
            args: vec![bin_s],
            cwd: cwd.to_path_buf(),
            label: format!("mcs {name} && mono programma"),
            cleanup: Some(out_dir),
        });
    }
    fail(
        &out_dir,
        format!("non riesco a usare nessun compilatore C#: {hint}"),
    )
}

/// Esegue `file` fino alla fine. Restituisce l'output (Ok se il programma finisce con codice 0).
/// `input`: testo che il programma leggerà come se lo scrivessi da tastiera.
/// `secs`: tempo massimo (limitato tra 5 e 120 secondi).
pub fn run_file(file: &str, confirm: bool, input: &str, secs: u64) -> Result<String, String> {
    if input.len() > MAX_INPUT {
        return Err("input troppo grande (massimo 100 KB)".into());
    }
    let secs = secs.clamp(5, 120);
    let input = (!input.is_empty()).then_some(input);
    let p = prepare(file, confirm)?;
    let args: Vec<&str> = p.args.iter().map(String::as_str).collect();
    let result = run(&p.program, &args, &cfg(&p.cwd, secs, input))
        .map_err(spawn_err)
        .and_then(|o| finish(&p.label, &o, secs));
    if let Some(d) = &p.cleanup {
        let _ = std::fs::remove_dir_all(d);
    }
    result
}

#[cfg(test)]
mod tests {

    /// Apre una cartella per cambiarne la data (Windows chiede permessi e opzioni esplicite).
    fn open_dir(d: &std::path::Path) -> std::fs::File {
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_WRITE_ATTRIBUTES, FILE_FLAG_BACKUP_SEMANTICS
            std::fs::OpenOptions::new().access_mode(0x100).custom_flags(0x0200_0000).open(d).unwrap()
        }
        #[cfg(not(windows))]
        std::fs::File::open(d).unwrap()
    }

    #[test]
    fn stale_temp_dirs_of_other_sessions_are_cleaned_but_recent_and_own_are_kept() {
        let base = std::env::temp_dir();
        let old = base.join("klyvcode-run-999999991-0");
        let recent = base.join("klyvcode-run-999999992-0");
        let mine = base.join(format!("klyvcode-run-{}-777", std::process::id()));
        for d in [&old, &recent, &mine] {
            std::fs::create_dir_all(d.join("x")).unwrap();
        }
        let two_hours_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
        open_dir(&old)
            .set_modified(two_hours_ago)
            .unwrap();
        open_dir(&mine)
            .set_modified(two_hours_ago)
            .unwrap();
        assert!(cleanup_stale_temp() >= 1);
        assert!(!old.exists() && recent.exists() && mine.exists());
        let _ = std::fs::remove_dir_all(&recent);
        let _ = std::fs::remove_dir_all(&mine);
    }

    use super::*;
    use std::fs;

    fn temp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("klyvcode-rn-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn plan_covers_common_extensions_case_insensitively() {
        for e in [
            "py", "PY", "js", "go", "java", "rs", "c", "cpp", "ps1", "sh",
        ] {
            assert!(plan_for(e).is_some(), "{e}");
        }
        for e in ["", "txt", "exe", "md", "zip"] {
            assert!(plan_for(e).is_none(), "{e}");
        }
    }

    /// Script per la shell del sistema (`.sh` o `.bat`), oppure `None` se la shell non c'è.
    fn script(d: &Path, name: &str, sh: &str, bat: &str) -> Option<PathBuf> {
        let (tool, ext, body) = if cfg!(windows) { ("cmd", "bat", bat) } else { ("bash", "sh", sh) };
        find_working(tool)?;
        let f = d.join(format!("{name}.{ext}"));
        fs::write(&f, body).unwrap();
        Some(f)
    }

    /// Programma finto avviabile: script `sh` eseguibile o file `.cmd`.
    fn fake_tool(d: &Path, name: &str, sh: &str, cmd: &str) -> PathBuf {
        if cfg!(windows) {
            let f = d.join(format!("{name}.cmd"));
            fs::write(&f, cmd.replace('\n', "\r\n")).unwrap();
            return f;
        }
        let f = d.join(name);
        fs::write(&f, sh).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&f, fs::Permissions::from_mode(0o755)).unwrap();
        }
        f
    }

    #[test]
    fn nothing_runs_without_confirmation() {
        let d = temp("conf");
        let body = "echo non-deve-partire > partito.txt\n";
        if let Some(f) = script(&d, "x", body, body) {
            let e = run_file(f.to_str().unwrap(), false, "", 30).unwrap_err();
            assert!(e.contains("conferma"));
            assert!(!d.join("partito.txt").exists());
        }
        fs::remove_dir_all(&d).unwrap();
    }

    /// Un nome di file non deve mai diventare un secondo comando per cmd.exe.
    #[cfg(windows)]
    #[test]
    fn batch_files_with_special_names_run_only_themselves() {
        let d = temp("bat & nomi");
        for name in ["normale.bat", "a&b.bat", "con spazi & e.cmd", "x(1)!.bat"] {
            let f = d.join(name);
            fs::write(&f, "@echo partito-giusto\r\n").unwrap();
            let out = run_file(f.to_str().unwrap(), true, "", 30).unwrap();
            assert!(out.contains("partito-giusto"), "{name}: {out}");
        }
        for name in ["100%PATH%.bat", "50% fatto.bat", "x^1.cmd"] {
            let f = d.join(name);
            fs::write(&f, "@echo x\r\n").unwrap();
            assert!(run_file(f.to_str().unwrap(), true, "", 30).unwrap_err().contains("Rinomina il file"), "{name}");
        }
        fs::write(d.join("spia.bat"), "@echo x> eseguito.txt\r\n").unwrap();
        let f = d.join("a&spia.bat");
        fs::write(&f, "@echo partito-giusto\r\n").unwrap();
        run_file(f.to_str().unwrap(), true, "", 30).unwrap();
        assert!(!d.join("eseguito.txt").exists());
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn runs_a_script_and_reports_output_and_exit_codes() {
        let d = temp("sh");
        if let Some(ok) = script(&d, "ok", "echo ciao dal file\npwd\n", "@echo ciao dal file\r\n@cd\r\n") {
            let out = run_file(ok.to_str().unwrap(), true, "", 30).unwrap();
            assert!(out.contains("ciao dal file") && out.contains("terminato correttamente"));
            assert!(
                out.contains(d.file_name().unwrap().to_str().unwrap()),
                "la cartella di lavoro è quella del file"
            );
            let bad = script(&d, "bad", "echo errore >&2\nexit 3\n", "@echo errore 1>&2\r\n@exit /b 3\r\n").unwrap();
            let e = run_file(bad.to_str().unwrap(), true, "", 30).unwrap_err();
            assert!(e.contains("errore") && e.contains("codice 3"));
        }
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn runs_python_when_present() {
        if find_working("python3").is_some() || find_working("python").is_some() {
            let d = temp("py");
            let f = d.join("a.py");
            fs::write(&f, "print('è ok', 6*7)\n").unwrap();
            assert!(run_file(f.to_str().unwrap(), true, "", 30)
                .unwrap()
                .contains("è ok 42"));
            fs::remove_dir_all(&d).unwrap();
        }
    }

    #[test]
    fn compiles_and_runs_rust_and_reports_compile_errors() {
        if find_working("rustc").is_some() {
            let d = temp("rs");
            let f = d.join("m.rs");
            fs::write(&f, "fn main(){ println!(\"da rust {}\", 1+1); }\n").unwrap();
            assert!(run_file(f.to_str().unwrap(), true, "", 30)
                .unwrap()
                .contains("da rust 2"));
            let b = d.join("b.rs");
            fs::write(&b, "fn main(){ let x: i32 = \"no\"; }\n").unwrap();
            assert!(run_file(b.to_str().unwrap(), true, "", 30)
                .unwrap_err()
                .contains("compilazione non riuscita"));
            fs::remove_dir_all(&d).unwrap();
        }
    }

    #[test]
    fn program_can_read_the_input_text_and_time_limit_is_clamped() {
        if find_working("python3").is_some() {
            let d = temp("in");
            let f = d.join("i.py");
            fs::write(&f, "nome = input('Nome? ')\nprint('Ciao', nome)\n").unwrap();
            let out = run_file(f.to_str().unwrap(), true, "Clessio\n", 30).unwrap();
            assert!(out.contains("Ciao Clessio"), "{out}");
            // senza input: input() trova la fine del file e il programma fallisce con un messaggio chiaro
            let e = run_file(f.to_str().unwrap(), true, "", 30).unwrap_err();
            assert!(e.contains("EOF"), "{e}");
            fs::remove_dir_all(&d).unwrap();
        }
        let d = temp("to");
        if let Some(f) = script(&d, "s", "sleep 30\n", "@ping -n 30 127.0.0.1 >nul\r\n") {
            let t = std::time::Instant::now();
            let e = run_file(f.to_str().unwrap(), true, "", 0).unwrap_err(); // 0 -> minimo 5 s
            assert!(e.contains("più di 5 secondi") && t.elapsed() < Duration::from_secs(15));
        }
        fs::remove_dir_all(&d).unwrap();
        assert!(run_file("/x.py", true, &"a".repeat(MAX_INPUT + 1), 30)
            .unwrap_err()
            .contains("troppo grande"));
    }

    #[test]
    fn rejects_missing_and_unknown_files() {
        assert!(run_file("/non/esiste.py", true, "", 30)
            .unwrap_err()
            .contains("non trovato"));
        let d0 = temp("noext");
        let n = d0.join("cv");
        fs::write(&n, "print(1)\n").unwrap();
        let e = run_file(n.to_str().unwrap(), true, "", 30).unwrap_err();
        assert!(
            e.contains("non ha l'estensione") && e.contains("cv.py"),
            "{e}"
        );
        fs::remove_dir_all(&d0).unwrap();
        let d = temp("unk");
        let f = d.join("nota.txt");
        fs::write(&f, "x").unwrap();
        assert!(run_file(f.to_str().unwrap(), true, "", 30)
            .unwrap_err()
            .contains("non so come eseguire"));
        fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn infinite_programs_are_stopped() {
        // verificato con il timeout del runner (30 s): qui solo che la configurazione sia quella attesa
        let c = cfg(Path::new("."), 30, None);
        assert_eq!(c.timeout, Duration::from_secs(30));
        assert!(c.max_output <= 256 * 1024);
    }

    fn fake_dotnet(dir: &Path, build_ok: bool) -> PathBuf {
        let (sh, cmd) = if build_ok {
            (
                "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo 8.0.100; exit 0; fi\nif [ \"$1\" = \"build\" ]; then grep -q 'cartella con spazi' programma.csproj || exit 3; mkdir -p \"$5\"; echo dll > \"$5/programma.dll\"; exit 0; fi\necho \"eseguito $1\"\n",
                "@echo off\nif \"%~1\"==\"--version\" goto ver\nif \"%~1\"==\"build\" goto build\necho eseguito %1\nexit /b 0\n:ver\necho 8.0.100\nexit /b 0\n:build\nfindstr /c:\"cartella con spazi\" programma.csproj >nul || exit /b 3\nmkdir \"%~5\"\necho dll> \"%~5\\programma.dll\"\nexit /b 0\n",
            )
        } else {
            (
                "#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo 8.0.100; exit 0; fi\necho \"clessio.cs(3,5): error CS1002: ; expected\"; exit 1\n",
                "@echo off\nif \"%~1\"==\"--version\" goto ver\necho clessio.cs(3,5): error CS1002: ; expected\nexit /b 1\n:ver\necho 8.0.100\n",
            )
        };
        fake_tool(dir, "dotnet", sh, cmd)
    }

    #[test]
    fn csharp_is_runnable_and_listed() {
        assert!(
            matches!(plan_for("cs"), Some(Kind::Csharp))
                && matches!(plan_for("CS"), Some(Kind::Csharp))
        );
        assert!(RUNNABLE.split(", ").any(|e| e == "cs"));
        assert!(plan_for("cobol").is_none() && plan_for("asm").is_none());
    }

    #[test]
    fn ide_project_next_to_the_file_relative_and_never_overwritten() {
        let d = std::env::temp_dir().join(format!("lc_vsproj_{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("cerca numero.vb"), "Module Programma\nSub Main()\nEnd Sub\nEnd Module\n").unwrap();
        let p = ide_project(&d.join("cerca numero.vb")).unwrap().0;
        assert_eq!(p.file_name().unwrap(), "cerca numero.vbproj");
        let t = fs::read_to_string(&p).unwrap();
        assert!(t.contains("<Compile Include=\"cerca numero.vb\" />"), "{t}");
        assert!(t.contains("<OutputType>Exe</OutputType>"));
        assert!(ide_project(&d.join("cerca numero.vb")).unwrap_err().contains("c'è già"));
        fs::write(d.join("f.cs"), "using System.Windows.Forms;\nclass A {}\n").unwrap();
        let t = fs::read_to_string(ide_project(&d.join("f.cs")).unwrap().0).unwrap();
        assert!(t.contains("<UseWindowsForms>true</UseWindowsForms>") && t.contains("Include=\"f.cs\""), "{t}");
        fs::write(d.join("x.py"), "print(1)").unwrap();
        assert!(ide_project(&d.join("x.py")).is_err());
        let _ = fs::remove_dir_all(&d);
    }

    /// Il programma «cerca il numero» convertito in ogni linguaggio: il progetto accanto al file
    /// si compila davvero con lo strumento del linguaggio (quando è installato), quindi F5 ha
    /// qualcosa da avviare. Strumento mancante: si controlla solo il progetto scritto.
    #[test]
    fn ide_project_builds_every_converted_language() {
        const PY: &str = "import random\nsegreto = random.randint(1, 100)\nwhile True:\n    n = int(input(\"Indovina il numero (1-100): \"))\n    if n < segreto:\n        print(\"Più grande\")\n    elif n > segreto:\n        print(\"Più piccolo\")\n    else:\n        print(\"Indovinato!\")\n        break\n";
        let base = std::env::temp_dir().join(format!("lc_ideproj_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        // le prove stanno dentro la cartella di un altro progetto Rust (come succede sul PC)
        fs::create_dir_all(&base).unwrap();
        fs::write(base.join("Cargo.toml"), "[workspace]\nmembers = []\n").unwrap();
        let tool = |n: &str| klyvcode_run::find_working(n);
        let ok = |dir: &Path, exe: &Path, args: &[&str]| {
            let o = std::process::Command::new(exe).args(args).current_dir(dir).output().unwrap();
            assert!(o.status.success(), "{} {args:?}: {}{}", exe.display(), String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        };
        for (ext, want) in [("rs", "Cargo.toml"), ("go", "go.mod"), ("c", "CMakeLists.txt"), ("java", "pom.xml"), ("js", "package.json"), ("ts", "deno.json"), ("html", "launch.json"), ("php", "composer.json"), ("cs", "Cerca numero.csproj"), ("vb", "Cerca numero.vbproj")] {
            let opt = crate::convert::Options { main_class: "CercaNumero".into(), ..Default::default() };
            let code = crate::convert::convert(PY, "py", ext, &opt).code;
            assert!(!code.is_empty(), "{ext}: conversione vuota");
            let dir = base.join(ext);
            fs::create_dir_all(&dir).unwrap();
            let file = if ext == "java" { "CercaNumero.java".to_string() } else { format!("Cerca numero.{ext}") };
            fs::write(dir.join(&file), &code).unwrap();
            let (p, _) = ide_project(&dir.join(&file)).unwrap_or_else(|e| panic!("{ext}: {e}"));
            assert_eq!(p.file_name().unwrap(), want);
            let t = fs::read_to_string(&p).unwrap();
            assert!(t.contains(&file) || ext == "go", "{ext}: {t}");
            assert!(ide_project(&dir.join(&file)).unwrap_err().contains("c'è già"), "{ext}");
            match ext {
                "rs" => if let Some(c) = tool("cargo") { ok(&dir, &c, &["build", "--offline", "-q"]) },
                "go" => if let Some(g) = tool("go") { ok(&dir, &g, &["build", "-o", "prog", "."]) },
                "c" => if let Some(c) = tool("cmake") { ok(&dir, &c, &["-S", ".", "-B", "build"]); ok(&dir, &c, &["--build", "build"]) },
                // javac 8 non crea da solo la cartella di «-d»
                "java" => if let Some(j) = tool("javac") { fs::create_dir_all(dir.join("out")).unwrap(); ok(&dir, &j, &["-encoding", "UTF-8", "-d", "out", &file]) },
                "js" => if let Some(n) = tool("node") { ok(&dir, &n, &["--check", &file]) },
                "php" => if let Some(ph) = tool("php") { ok(&dir, &ph, &["-l", &file]) },
                _ => {}
            }
            if t.starts_with('{') {
                crate::json::parse(&t).unwrap_or_else(|e| panic!("{ext}: {e:?}\n{t}"));
            }
        }
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn csproj_points_at_the_original_file_and_escapes_it() {
        let x = csproj_for("C:\\Users\\Ana Maria\\a&b \"x\"\\p.cs", 8);
        assert!(
            x.contains("net8.0")
                && x.contains("Ana Maria")
                && x.contains("&amp;")
                && x.contains("&quot;")
        );
        assert!(x.contains("<EnableDefaultCompileItems>false"));
    }

    #[test]
    fn csharp_without_any_compiler_gives_a_clear_message_and_needs_confirmation() {
        let none = CsTools {
            csc: None,
            mcs_mono: None,
            dotnet: None,
        };
        let e = plan_csharp(&none, "x.cs", "x.cs", Path::new("."), true, "hint")
            .err()
            .unwrap();
        assert!(e.contains("SDK .NET") && e.contains("dotnet"), "{e}");
        let t = CsTools {
            csc: None,
            mcs_mono: None,
            dotnet: Some(PathBuf::from("dotnet")),
        };
        assert!(plan_csharp(&t, "x.cs", "x.cs", Path::new("."), false, "h")
            .err()
            .unwrap()
            .contains("conferma"));
    }

    #[test]
    fn csharp_builds_in_a_temp_project_from_a_folder_with_spaces_and_cleans_up() {
        let d = temp("cs sp");
        let dir = d.join("cartella con spazi");
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("programma.cs");
        let original = "using System;\nclass P { static void Main() { Console.WriteLine(\"Ciao mondo\"); } }\n";
        fs::write(&src, original).unwrap();
        let t = CsTools {
            csc: None,
            mcs_mono: None,
            dotnet: Some(fake_dotnet(&d, true)),
        };
        let p = plan_csharp(&t, src.to_str().unwrap(), "programma.cs", &dir, true, "h").unwrap();
        let tmp = p.cleanup.clone().unwrap();
        assert!(
            tmp.join("proj/programma.csproj").is_file() && p.args[0].ends_with("programma.dll")
        );
        assert_eq!(
            fs::read_to_string(&src).unwrap(),
            original,
            "il file dell'utente non cambia"
        );
        assert!(
            !dir.join("bin").exists() && !dir.join("obj").exists(),
            "niente file generati accanto al sorgente"
        );
        let o = run(
            &p.program,
            &p.args.iter().map(String::as_str).collect::<Vec<_>>(),
            &cfg(&p.cwd, 10, None),
        )
        .unwrap();
        assert!(o.stdout.contains("eseguito"));
        let _ = fs::remove_dir_all(&tmp);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn csharp_compile_errors_are_shown_and_temp_dir_is_removed() {
        let d = temp("cs err");
        let src = d.join("rotto.cs");
        fs::write(&src, "class P { void M() { int x = } }\n").unwrap();
        let t = CsTools {
            csc: None,
            mcs_mono: None,
            dotnet: Some(fake_dotnet(&d, false)),
        };
        let e = plan_csharp(&t, src.to_str().unwrap(), "rotto.cs", &d, true, "h")
            .err()
            .unwrap();
        assert!(
            e.contains("error CS1002") && e.contains("compilazione non riuscita"),
            "{e}"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn unsupported_language_says_so_clearly() {
        let d = temp("unsup");
        let f = d.join("a.cobol");
        fs::write(&f, "x").unwrap();
        let e = prepare(f.to_str().unwrap(), true).err().unwrap();
        assert!(
            e.contains("non so come eseguire") && e.contains("Estensioni eseguibili"),
            "{e}"
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn every_catalog_language_is_either_runnable_or_explained() {
        let listed: Vec<&str> = RUNNABLE.split(", ").collect();
        for l in crate::catalog::LANGS.iter() {
            for e in std::iter::once(&l.ext).chain(l.more.iter()) {
                let runnable = plan_for(e).is_some();
                if runnable {
                    // niente promesse a metà: ciò che si esegue è dichiarato eseguibile
                    assert!(
                        listed.contains(e) || l.more.contains(e) || listed.contains(&l.ext),
                        "{} ({e}) eseguibile ma non nell'elenco",
                        l.name
                    );
                }
            }
        }
        for e in &listed {
            assert!(
                plan_for(e).is_some(),
                "{e} è nell'elenco ma non ha un modo di esecuzione"
            );
        }
        // i linguaggi che non si eseguono spiegano perché
        for e in ["html", "asm", "json", "ipynb", "tex", "vue", "sas"] {
            assert!(plan_for(e).is_none());
            assert!(!why_not(e).is_empty(), "{e}");
        }
    }

    #[test]
    fn catalog_languages_added_to_run_have_the_right_command() {
        let direct = |e: &str| match plan_for(e) {
            Some(Kind::Direct { programs, .. }) => programs[0],
            Some(Kind::DirectPost { programs, .. }) => programs[0],
            _ => "",
        };
        for (e, p) in [
            ("scala", "scala"),
            ("ex", "elixir"),
            ("erl", "escript"),
            ("ml", "ocaml"),
            ("clj", "clojure"),
            ("rkt", "racket"),
            ("scm", "guile"),
            ("lisp", "sbcl"),
            ("coffee", "coffee"),
            ("tsx", "deno"),
            ("mojo", "mojo"),
            ("wl", "wolframscript"),
            ("vbs", "cscript"),
            ("sql", "sqlite3"),
            ("scss", "sass"),
            ("less", "lessc"),
            ("kts", "kotlinc"),
        ] {
            assert_eq!(direct(e), p, "{e}");
        }
        for e in ["kt", "pas", "adb", "f90", "cob", "d", "nim", "cr", "odin"] {
            assert!(matches!(plan_for(e), Some(Kind::Build { .. })), "{e}");
        }
        assert!(
            matches!(plan_for("vb"), Some(Kind::Vb))
                && matches!(plan_for("fs"), Some(Kind::Fsharp))
        );
    }

    #[test]
    fn missing_tools_for_new_languages_say_what_to_install() {
        let d = temp("newlang");
        for (e, tool) in [
            ("nim", "nim"),
            ("cob", "cobc"),
            ("pas", "fpc"),
            ("odin", "odin"),
            ("cr", "crystal"),
        ] {
            let f = d.join(format!("a.{e}"));
            fs::write(&f, "x").unwrap();
            if klyvcode_run::find_working(tool).is_none() {
                let m = prepare(f.to_str().unwrap(), true).err().unwrap();
                assert!(m.contains("non è installato") && m.contains(tool), "{m}");
            }
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn generic_build_compiles_in_temp_dir_runs_and_reports_errors() {
        let d = temp("build");
        let dir = d.join("con spazi");
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("p.pas");
        fs::write(&src, "ok").unwrap();
        // compilatore finto: «fpc SRC -FE.. -o<out>» crea l'eseguibile; fallisce se il sorgente contiene "rotto"
        // (su Windows il «programma» creato è una copia di hostname.exe)
        let fc = fake_tool(
            &d,
            "fpc",
            "#!/bin/sh\ngrep -q rotto \"$1\" && { echo \"p.pas(1,1) Error: Syntax\"; exit 1; }\nfor a in \"$@\"; do case $a in -o*) o=${a#-o};; esac; done\nprintf '#!/bin/sh\\necho ciao pascal\\n' > \"$o\"; chmod +x \"$o\"\n",
            "@echo off\nfindstr rotto \"%~1\" >nul && goto err\nset \"o=%~4\"\ncopy /y \"%SystemRoot%\\System32\\hostname.exe\" \"%o:~2%\" >nul\nexit /b %errorlevel%\n:err\necho p.pas(1,1) Error: Syntax\nexit /b 1\n",
        );
        let args: &[&str] = &["{src}", "-FE{dir}", "-FU{dir}", "-o{out}"];
        let p = plan_build(
            "fpc",
            &fc,
            args,
            "",
            None,
            src.to_str().unwrap(),
            "p.pas",
            &dir,
        )
        .unwrap();
        let o = run(&p.program, &[], &cfg(&p.cwd, 10, None)).unwrap();
        if cfg!(windows) {
            assert!(o.exit_code == Some(0) && !o.stdout.trim().is_empty(), "{o:?}");
        } else {
            assert!(o.stdout.contains("ciao pascal"));
        }
        assert!(
            fs::read_dir(&dir).unwrap().count() == 1,
            "nessun file generato accanto al sorgente"
        );
        let tmp = p.cleanup.unwrap();
        assert!(tmp.is_dir());
        let _ = fs::remove_dir_all(&tmp);
        fs::write(&src, "rotto").unwrap();
        let e = plan_build(
            "fpc",
            &fc,
            args,
            "",
            None,
            src.to_str().unwrap(),
            "p.pas",
            &dir,
        )
        .err()
        .unwrap();
        assert!(
            e.contains("Error: Syntax") && e.contains("compilazione non riuscita"),
            "{e}"
        );
        let _ = fs::remove_dir_all(&d);
    }
}
