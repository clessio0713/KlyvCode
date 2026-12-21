//! API dell'interfaccia grafica: analisi (`gui_analyze`), anteprima (`gui_preview`) e
//! creazione dei file (`gui_build`). I file vanno sempre in una cartella nuova accanto al
//! programma: l'originale e i file che esistono già non vengono mai sovrascritti.

use super::gui::{self, Spec};
use super::{gui_dotnet, gui_java, gui_py, gui_web, verify};
use crate::actions::{Params, Reply};
use crate::server::json_str;
use std::path::{Path, PathBuf};

/// Interfacce che KlyvCode sa generare: (id, nome, framework).
pub const KINDS: &[(&str, &str, &str)] = &[
    ("web", "Pagina web", "HTML, CSS e JavaScript (si apre nel browser)"),
    ("py", "Python", "tkinter (incluso in Python)"),
    ("java", "Java", "Swing (incluso nel JDK)"),
    ("cs", "C#", "Windows Forms (incluso in .NET, solo Windows)"),
    ("vb", "Visual Basic", "Windows Forms (incluso in .NET, solo Windows)"),
];

/// Linguaggi del Catalogo per cui l'interfaccia non si genera ancora in modo affidabile, con il motivo.
pub fn not_available(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "go" => "Go non ha una libreria grafica inclusa: servirebbe una libreria esterna (per esempio Fyne) da installare e configurare a mano",
        "rs" => "Rust non ha una libreria grafica inclusa: servirebbe una libreria esterna (per esempio egui o iced) da aggiungere al progetto con Cargo",
        "c" | "cpp" => "C e C++ non hanno una libreria grafica inclusa: servirebbe una libreria esterna (per esempio GTK o Qt) da installare e configurare a mano",
        "php" => "PHP gira sul server web: per un programma PHP usa l'interfaccia «Pagina web»",
        _ => return None,
    })
}

fn src_info(p: &Params) -> Result<(String, String, String), String> {
    let path = p.get("path").map(String::as_str).unwrap_or("");
    let text = p.get("text").ok_or("manca il testo del programma")?.clone();
    if text.trim().is_empty() {
        return Err("il documento è vuoto: scrivi o apri un programma".into());
    }
    if text.len() > 2_000_000 {
        return Err("programma troppo grande (oltre 2 MB)".into());
    }
    let name = Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("programma.py")
        .to_string();
    let ext = Path::new(&name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "py" {
        return Err(format!(
            "l'interfaccia grafica si genera dai programmi Python (.py), anche dopo averli convertiti; «{name}» è un file .{ext}"
        ));
    }
    Ok((path.to_string(), text, name))
}

fn title_of(name: &str) -> String {
    gui::label_of_name(
        Path::new(name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Programma"),
    )
}

/// scelte salvate con un'interfaccia già creata (cartella …/originale/programma.py)
fn saved_project(path: &str) -> Option<String> {
    let p = Path::new(path);
    let dir = p.parent()?;
    if dir.file_name()?.to_str()? != "originale" {
        return None;
    }
    let j = std::fs::read_to_string(dir.parent()?.join("collegamenti.json")).ok()?;
    let v = crate::json::parse(&j).ok()?;
    Some(v.get("progetto")?.dump())
}

fn spec_from(p: &Params) -> Result<(Spec, super::ir::Module, super::infer::Info, String, String), String> {
    let (path, text, name) = src_info(p)?;
    let (mut sp, m, info) = gui::analyze(&text, &title_of(&name))?;
    if let Some(u) = p.get("spec").filter(|s| !s.trim().is_empty()) {
        gui::apply_user(&mut sp, u)?;
    } else if let Some(saved) = saved_project(&path) {
        let _ = gui::apply_user(&mut sp, &saved);
    }
    Ok((sp, m, info, text, name))
}

fn class_of(name: &str) -> String {
    super::new_file_name(name, "java").1
}

/// API `gui_analyze`: proposta dell'interfaccia e tipi di interfaccia disponibili.
pub fn api_analyze(p: &Params) -> Result<Reply, String> {
    let (sp, m, info, _, name) = spec_from(p)?;
    let mut kinds = Vec::new();
    for (id, n, fw) in KINDS {
        let why = match *id {
            "web" => gui_web::logica(&sp, &m, &info, &name).err(),
            "java" => gui_java::file(&sp, &m, &info, &class_of(&name), &name)
                .err()
                .or_else(|| klyvcode_run::find_working("javac").is_none().then(|| "il JDK (javac) non è installato: l'interfaccia si crea ma non si può provare qui; installalo da CodeFlow → Installa compilatori".to_string())),
            "cs" | "vb" => gui_dotnet::file(&sp, &m, &info, &name, id)
                .err()
                .or_else(|| klyvcode_run::find_working("dotnet").is_none().then(|| "l'SDK .NET (dotnet) non è installato: l'interfaccia si crea ma non si può provare qui; installalo da CodeFlow → Installa compilatori".to_string())),
            _ => None,
        };
        let usable = match *id {
            "java" => why.as_deref().is_none_or(|w| w.starts_with("il JDK")),
            "cs" | "vb" => why.as_deref().is_none_or(|w| w.starts_with("l'SDK .NET")),
            _ => why.is_none(),
        };
        kinds.push(format!(
            r#"{{"id":"{id}","name":{},"framework":{},"ok":{usable},"note":{}}}"#,
            json_str(n),
            json_str(fw),
            json_str(why.as_deref().unwrap_or(""))
        ));
    }
    let to = p.get("to").map(String::as_str).unwrap_or("");
    let suggested = match to {
        "java" => "java",
        "cs" => "cs",
        "vb" => "vb",
        "js" | "ts" | "html" | "php" => "web",
        _ => "py",
    };
    Ok(Reply {
        text: format!(
            r#"{{"spec":{},"kinds":[{}],"others":[{}],"suggested":"{suggested}","src_name":{}}}"#,
            gui::spec_json(&sp),
            kinds.join(","),
            ["go", "rs", "c", "cpp", "php"]
                .iter()
                .filter_map(|e| {
                    let l = crate::catalog::by_ext(e)?;
                    Some(format!(r#"{{"lang":{},"why":{}}}"#, json_str(l.name), json_str(not_available(e)?)))
                })
                .collect::<Vec<_>>()
                .join(","),
            json_str(&name)
        ),
    })
}

/// API `gui_preview`: pagina dell'anteprima (stile e script dentro).
pub fn api_preview(p: &Params) -> Result<Reply, String> {
    let (sp, m, info, _, name) = spec_from(p)?;
    let html = gui_web::preview(&sp, &m, &info, &name)?;
    Ok(Reply {
        text: format!(
            r#"{{"html":{},"spec":{}}}"#,
            json_str(&html),
            gui::spec_json(&sp)
        ),
    })
}

/// File dell'interfaccia: (percorso relativo alla cartella nuova, contenuto) e file principale.
pub fn build_files(sp: &Spec, m: &super::ir::Module, info: &super::infer::Info, text: &str, name: &str, kind: &str) -> Result<(Vec<(String, String)>, String), String> {
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("programma")
        .to_string();
    let mut files: Vec<(String, String)> = vec![(format!("originale/{name}"), text.to_string())];
    let (main, framework, avvio, dip) = match kind {
        "web" => {
            let c = super::convert(
                text,
                "py",
                "js",
                &super::Options {
                    adapt_names: false,
                    ..super::Options::default()
                },
            );
            if !c.code.is_empty() {
                files.push((format!("convertito/{stem}.js"), c.code));
            }
            for (n, t) in gui_web::files(sp, m, info, name)? {
                files.push((format!("interfaccia/{n}"), t));
            }
            (
                "interfaccia/index.html".to_string(),
                "HTML, CSS e JavaScript",
                "Apri interfaccia/index.html con Esegui (anteprima nel browser) o con doppio clic.".to_string(),
                "un browser moderno (Edge, Chrome, Firefox)",
            )
        }
        "py" => {
            let g = gui_py::gui_name(name);
            files.push((format!("interfaccia/{g}"), gui_py::file(sp, name)));
            (
                format!("interfaccia/{g}"),
                "Python con tkinter",
                format!("Apri interfaccia/{g} e premi Esegui (oppure: python {g})."),
                "Python 3 con tkinter (incluso nell'installazione standard di Python per Windows)",
            )
        }
        "java" => {
            let class = class_of(name);
            let c = super::convert(
                text,
                "py",
                "java",
                &super::Options {
                    adapt_names: false,
                    main_class: class.clone(),
                    ..super::Options::default()
                },
            );
            if !c.code.is_empty() {
                files.push((format!("convertito/{class}.java"), c.code));
            }
            files.push((
                format!("interfaccia/{class}Gui.java"),
                gui_java::file(sp, m, info, &class, name)?,
            ));
            (
                format!("interfaccia/{class}Gui.java"),
                "Java con Swing",
                format!("Apri interfaccia/{class}Gui.java e premi Esegui (oppure: java {class}Gui.java)."),
                "Java (JDK) 17 o più recente",
            )
        }
        "cs" | "vb" => {
            let (lang, ext) = if kind == "cs" { ("C#", "cs") } else { ("Visual Basic", "vb") };
            let c = super::convert(text, "py", ext, &super::Options::default());
            if !c.code.is_empty() {
                files.push((format!("convertito/{stem}.{ext}"), c.code));
            }
            let g = format!("{stem}Gui.{ext}");
            files.push((format!("interfaccia/{g}"), gui_dotnet::file(sp, m, info, name, kind)?));
            (
                format!("interfaccia/{g}"),
                if kind == "cs" { "C# con Windows Forms" } else { "Visual Basic con Windows Forms" },
                format!("Apri interfaccia/{g} e premi Esegui: KlyvCode crea il progetto Windows Forms e avvia la finestra ({lang}). In Visual Studio: apri interfaccia/{g}proj e premi F5."),
                "Windows con l'SDK .NET 8 o più recente",
            )
        }
        _ => return Err(format!("tipo di interfaccia sconosciuto: «{kind}»")),
    };
    // collegamenti tra componenti e programma
    let mut links = Vec::new();
    if sp.run_show {
        for f in &sp.fields {
            links.push(format!(
                r#"{{"componente":{},"tipo":{},"collegato_a":{}}}"#,
                json_str(&format!("campo «{}» ({})", f.label, f.id)),
                json_str(if f.repeat { "lines" } else { &f.kind }),
                json_str(&format!(
                    "input({}) alla riga {} ({}){}",
                    f.prompt.as_deref().map(json_str).unwrap_or("…".into()),
                    f.line,
                    f.scope,
                    match f.conv {
                        "int" => ", convertito con int()",
                        "float" => ", convertito con float()",
                        _ => "",
                    }
                ))
            ));
        }
        links.push(format!(
            r#"{{"componente":{},"tipo":"button","collegato_a":"tutto il programma (riquadro {})"}}"#,
            json_str(&format!("pulsante «{}»", sp.run_label)),
            sp.out_label.replace('"', "'")
        ));
    }
    for f in sp.funcs.iter().filter(|f| f.show) {
        for prm in &f.params {
            links.push(format!(
                r#"{{"componente":{},"tipo":{},"collegato_a":{}}}"#,
                json_str(&format!("campo «{}»", prm.label)),
                json_str(&prm.kind),
                json_str(&format!("parametro «{}» ({}) di {}()", prm.name, prm.ty.name(), f.name))
            ));
        }
        links.push(format!(
            r#"{{"componente":{},"tipo":"button","collegato_a":{}}}"#,
            json_str(&format!("pulsante «{}» ({})", f.button, f.label)),
            json_str(&format!(
                "funzione {}({}) alla riga {}, risultato di tipo {}",
                f.name,
                f.params.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "),
                f.line,
                f.ret.name()
            ))
        ));
    }
    files.push((
        "collegamenti.json".into(),
        format!(
            "{{\n  \"interfaccia\": {},\n  \"programma\": {},\n  \"componenti\": [\n    {}\n  ],\n  \"progetto\": {}\n}}\n",
            json_str(kind),
            json_str(name),
            links.join(",\n    "),
            gui::spec_json(sp)
        ),
    ));
    files.push((
        "risorse/tema.json".into(),
        format!(
            "{{\n  \"titolo\": {},\n  \"larghezza\": {},\n  \"altezza\": {},\n  \"sfondo\": {},\n  \"testo\": {},\n  \"accento\": {},\n  \"disposizione\": {}\n}}\n",
            json_str(&sp.title),
            sp.width,
            sp.height,
            json_str(&sp.bg),
            json_str(&sp.fg),
            json_str(&sp.accent),
            json_str(&sp.layout)
        ),
    ));
    files.push((
        "config.json".into(),
        format!(
            "{{\n  \"creato_con\": {},\n  \"interfaccia\": {},\n  \"framework\": {},\n  \"file_principale\": {},\n  \"dipendenze\": {},\n  \"avvio\": {}\n}}\n",
            json_str(&format!("KlyvCode {}", crate::VERSION)),
            json_str(kind),
            json_str(framework),
            json_str(&main),
            json_str(dip),
            json_str(&avvio)
        ),
    ));
    files.push((
        "LEGGIMI.txt".into(),
        format!(
            "Interfaccia grafica di «{name}» creata da KlyvCode {}.\r\n\r\nAvvio: {avvio}\r\nServe: {dip}.\r\n\r\nCartelle:\r\n  originale\\     il programma com'era (non modificato)\r\n  convertito\\    il programma convertito, se l'interfaccia usa un altro linguaggio\r\n  interfaccia\\   il codice dell'interfaccia\r\n  risorse\\       colori, dimensioni e disposizione scelti\r\n  collegamenti.json  quale controllo è collegato a quale input() o funzione\r\n  config.json        framework, dipendenze e file da avviare\r\n\r\nPer cambiare l'interfaccia: apri originale\\{name} in KlyvCode e usa di nuovo\r\n«Crea interfaccia grafica»: le scelte fatte qui vengono riproposte e i file nuovi\r\nvanno in una cartella nuova (questa non viene toccata).\r\n",
            crate::VERSION
        ),
    ));
    Ok((files, main))
}

fn free_dir(base: &Path, stem: &str) -> Option<PathBuf> {
    (1..100).map(|i| {
        if i == 1 {
            base.join(format!("{stem}-interfaccia"))
        } else {
            base.join(format!("{stem}-interfaccia-{i}"))
        }
    })
    .find(|d| !d.exists())
}

/// Controllo dei file creati con gli strumenti veri.
pub fn check(dir: &Path, kind: &str, main: &str) -> verify::Check {
    let run = |prog: &str, args: &[&str], cwd: &Path| -> verify::Check {
        let Some(exe) = klyvcode_run::find_working(prog) else {
            return verify::Check {
                done: false,
                ok: false,
                tool: prog.into(),
                output: format!("{prog} non è installato: i file non sono stati controllati"),
            };
        };
        match klyvcode_run::run(&exe.to_string_lossy(), args, &crate::runner::cfg(cwd, 120, None)) {
            Ok(o) => verify::Check {
                done: !o.timed_out,
                ok: o.exit_code == Some(0),
                tool: format!("{prog} {}", args.join(" ")),
                output: format!("{}{}", o.stdout, o.stderr).trim().to_string(),
            },
            Err(e) => verify::Check {
                done: false,
                ok: false,
                tool: prog.into(),
                output: format!("{e:?}"),
            },
        }
    };
    let gdir = dir.join("interfaccia");
    match kind {
        "web" => {
            let a = run("node", &["--check", "logica.js"], &gdir);
            if a.done && !a.ok {
                return a;
            }
            let b = run("node", &["--check", "interfaccia.js"], &gdir);
            verify::Check {
                tool: "node --check logica.js interfaccia.js".into(),
                ..b
            }
        }
        "py" => {
            let g = Path::new(main).file_name().and_then(|s| s.to_str()).unwrap_or("");
            let casi = gdir.join("klyvcode-prova.json");
            let _ = std::fs::write(&casi, "{}");
            let py = ["python3", "python", "py"]
                .into_iter()
                .find(|p| klyvcode_run::find_working(p).is_some())
                .unwrap_or("python3");
            let c = run(py, &[g, "--prova", "klyvcode-prova.json"], &gdir);
            let _ = std::fs::remove_file(&casi);
            let _ = std::fs::remove_dir_all(gdir.join("__pycache__"));
            verify::Check {
                tool: format!("{py} {g} --prova (carica il programma e i collegamenti, senza finestra)"),
                ..c
            }
        }
        "java" => {
            let g = Path::new(main).file_name().and_then(|s| s.to_str()).unwrap_or("");
            let tmp = match verify::work_dir() {
                Ok(t) => t,
                Err(e) => return verify::Check { output: e, ..Default::default() },
            };
            let out = tmp.to_string_lossy().to_string();
            let c = run("javac", &["-encoding", "UTF-8", "-d", &out, g], &gdir);
            let _ = std::fs::remove_dir_all(&tmp);
            verify::Check {
                tool: format!("javac {g}"),
                ..c
            }
        }
        "cs" | "vb" => {
            // si compila con un progetto Windows Forms (su Linux e macOS con EnableWindowsTargeting)
            let g = Path::new(main).file_name().and_then(|s| s.to_str()).unwrap_or("");
            let tmp = match verify::work_dir() {
                Ok(t) => t,
                Err(e) => return verify::Check { output: e, ..Default::default() },
            };
            let major = klyvcode_run::find_working("dotnet")
                .and_then(|d| klyvcode_run::run(&d.to_string_lossy(), &["--version"], &crate::runner::cfg(&gdir, 60, None)).ok())
                .and_then(|o| o.stdout.trim().split('.').next().and_then(|m| m.parse::<u32>().ok()))
                .unwrap_or(8);
            let src = gdir.join(g).to_string_lossy().into_owned();
            let (pj, text) = if kind == "cs" { ("interfaccia.csproj", crate::runner::csproj_for(&src, major)) } else { ("interfaccia.vbproj", crate::runner::vbproj_for(&src, major)) };
            let _ = std::fs::write(tmp.join(pj), text);
            let out = tmp.join("bin").to_string_lossy().into_owned();
            let c = run("dotnet", &["build", &tmp.join(pj).to_string_lossy(), "-o", &out, "-v", "q"], &tmp);
            let _ = std::fs::remove_dir_all(&tmp);
            verify::Check {
                tool: format!("dotnet build ({g}, Windows Forms)"),
                ..c
            }
        }
        _ => verify::Check::default(),
    }
}

/// API `gui_build`: crea la cartella dell'interfaccia e controlla i file.
pub fn api_build(p: &Params) -> Result<Reply, String> {
    let kind = p.get("kind").map(String::as_str).unwrap_or("web").to_string();
    let (sp, m, info, text, name) = spec_from(p)?;
    let path = p.get("path").map(String::as_str).unwrap_or("");
    let base = match p.get("dir").filter(|d| !d.trim().is_empty()) {
        Some(d) => PathBuf::from(d),
        None => Path::new(path)
            .parent()
            .filter(|d| !d.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .ok_or("salva prima il programma in una cartella: l'interfaccia va accanto a lui")?,
    };
    if !base.is_dir() {
        return Err(format!("la cartella {} non esiste", base.display()));
    }
    if crate::guard::classify(&base) != crate::guard::Risk::Ok {
        return Err(crate::guard::system_refusal(&base, "la creazione dell'interfaccia"));
    }
    let stem = Path::new(&name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("programma")
        .to_string();
    let (files, main) = build_files(&sp, &m, &info, &text, &name, &kind)?;
    let dir = free_dir(&base, &stem).ok_or("non trovo un nome libero per la cartella dell'interfaccia")?;
    for (rel, content) in &files {
        let f = dir.join(rel);
        if let Some(par) = f.parent() {
            std::fs::create_dir_all(par).map_err(|e| format!("{}: {e}", par.display()))?;
        }
        // mai sovrascrivere: la cartella è nuova, ma si controlla lo stesso
        let mut h = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&f)
            .map_err(|e| format!("{}: {e}", f.display()))?;
        std::io::Write::write_all(&mut h, content.as_bytes()).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    let mut list: Vec<String> = files.iter().map(|(r, _)| json_str(r)).collect();
    if matches!(kind.as_str(), "cs" | "vb" | "java") {
        // Visual Studio e VS Code avviano con F5 solo un progetto: lo scrive accanto alla finestra
        let (proj, _) = crate::runner::ide_project(&dir.join(&main))?;
        let rel = std::path::Path::new(&main).with_file_name(proj.file_name().unwrap_or_default());
        list.push(json_str(&rel.to_string_lossy().replace('\\', "/")));
    }
    let c = check(&dir, &kind, &main);
    Ok(Reply {
        text: format!(
            r#"{{"dir":{},"main":{},"files":[{}],"check":{{"done":{},"ok":{},"tool":{},"output":{}}},"problems":{},"kind":{}}}"#,
            json_str(&dir.to_string_lossy()),
            json_str(&dir.join(&main).to_string_lossy()),
            list.join(","),
            c.done,
            c.ok,
            json_str(&c.tool),
            json_str(&c.output),
            format_args!("[{}]", sp.problems.iter().map(|x| json_str(x)).collect::<Vec<_>>().join(",")),
            json_str(&kind)
        ),
    })
}
