//! KlyvCode Computer Vision Studio (modulo facoltativo, si spegne dalle impostazioni).
//!
//! Le operazioni girano con OpenCV per Python (`cvstudio/ops.py`), che KlyvCode non installa da
//! solo: `cv_check` dice cosa manca e l'interfaccia propone il comando ufficiale di pip, che
//! parte solo dopo la conferma. I file di origine non vengono mai modificati: ogni risultato è
//! un file nuovo. Niente riconoscimento di persone, volti o targhe.

use crate::actions::{Params, Reply};
use crate::json::{self, Json};
use crate::server::json_str;
use std::path::{Path, PathBuf};
use std::time::Duration;

type Res = Result<Reply, String>;

const OPS: &str = include_str!("cvstudio/ops.py");

/// Un esempio del catalogo.
pub struct Example {
    pub id: &'static str,
    pub file: &'static str,
    pub title: &'static str,
    pub category: &'static str,
    pub language: &'static str,
    pub deps: &'static str,
    pub desc: &'static str,
    pub expected: &'static str,
    pub code: &'static str,
}

macro_rules! ex {
    ($id:expr, $file:expr, $title:expr, $cat:expr, $lang:expr, $deps:expr, $desc:expr, $exp:expr) => {
        Example {
            id: $id,
            file: $file,
            title: $title,
            category: $cat,
            language: $lang,
            deps: $deps,
            desc: $desc,
            expected: $exp,
            code: include_str!(concat!("cvstudio/examples/", $file)),
        }
    };
}

const PY: &str = "opencv-python, numpy";
const PY_ARUCO: &str = "opencv-contrib-python (modulo aruco), numpy";

pub const EXAMPLES: &[Example] = &[
    ex!("filtri", "immagini_filtri.py", "Filtri di base", "Immagini", "Python", PY,
        "Grigi, sfocatura, bordi (Canny) e soglia automatica (Otsu) su un'immagine.",
        "Cinque immagini in «risultati» e la soglia scelta da Otsu."),
    ex!("istogramma", "istogramma.py", "Istogramma ed equalizzazione", "Immagini", "Python", PY,
        "Disegna l'istogramma dei colori e migliora il contrasto di un'immagine scura.",
        "istogramma.png ed equalizzata.png; la luminosità media sale."),
    ex!("filtri-cpp", "filtri.cpp", "Filtri di base in C++", "Immagini", "C++",
        "OpenCV per C++ (vcpkg install opencv4 oppure pacchetto di sistema)",
        "Gli stessi filtri con le API C++ di OpenCV.",
        "grigi.png, sfocata.png e bordi.png accanto al programma."),
    ex!("forme", "contorni_forme.py", "Contorni e forme geometriche", "Computer Vision", "Python", PY,
        "Trova i contorni e riconosce triangoli, quadrilateri e cerchi.",
        "forme.png con il nome di ogni forma e il conteggio stampato."),
    ex!("matching", "feature_matching.py", "Feature matching (ORB) e omografia", "Computer Vision", "Python", PY,
        "Trova la stessa scena in due immagini e stima la trasformazione tra le due.",
        "corrispondenze.png e il numero di corrispondenze coerenti (RANSAC)."),
    ex!("segmentazione", "segmentazione.py", "Segmentazione per colore (k-means)", "Computer Vision", "Python", PY,
        "Divide l'immagine in K zone di colore simile.",
        "segmentata.png (originale e zone affiancate) e i colori trovati."),
    ex!("tracciamento", "tracciamento.py", "Tracciamento di un oggetto generico", "Rilevamento oggetti", "Python", PY,
        "Segue un oggetto colorato in un video con MeanShift (solo su contenuti autorizzati).",
        "tracciamento.mp4 con il riquadro che segue l'oggetto."),
    ex!("movimento", "video_movimento.py", "Rilevamento del movimento", "Video", "Python", PY,
        "Confronta i fotogrammi e riquadra le zone che si muovono.",
        "movimento.mp4 e l'intervallo di tempo con movimento."),
    ex!("webcam", "webcam.py", "Webcam in tempo reale", "Webcam", "Python",
        "opencv-python, una webcam, uno schermo",
        "Anteprima della webcam con i bordi; Q per uscire.",
        "Due finestre: immagine della webcam e bordi."),
    ex!("marker", "ar_genera_marker.py", "Genera marker ArUco", "Realtà aumentata", "Python", PY_ARUCO,
        "Crea i marker da stampare per gli esempi di realtà aumentata.",
        "marker_0.png … marker_3.png."),
    ex!("ar-cubo", "ar_cubo.py", "Cubo virtuale su un marker", "Realtà aumentata", "Python", PY_ARUCO,
        "Trova il marker, calcola posizione e orientamento (solvePnP) e disegna un cubo 3D sopra.",
        "ar_cubo.png con il cubo appoggiato sul marker e la distanza stimata."),
    ex!("sfm", "sfm_due_viste.py", "Ricostruzione 3D da due viste", "Visione 3D", "Python", PY,
        "Structure from Motion: movimento della camera e punti 3D da due immagini; esporta una nuvola di punti.",
        "nuvola.ply (MeshLab, Blender) e, con la scena di prova, l'errore rispetto alla verità."),
    ex!("stereo", "profondita_stereo.py", "Profondità da una coppia stereo", "Visione 3D", "Python", PY,
        "Mappa di disparità con StereoSGBM: più chiaro = più vicino.",
        "disparita.png e la disparità misurata al centro."),
];

fn python() -> Result<PathBuf, String> {
    ["python3", "python", "py"]
        .iter()
        .find_map(|n| klyvcode_run::find_working(n))
        .ok_or_else(|| {
            "Python non è installato: installalo da «Compilatori e interpreti» (Ctrl+Shift+P), poi installa OpenCV".to_string()
        })
}

/// Lo script delle operazioni nella cartella temporanea (riscritto se cambia).
fn ops_script() -> Result<PathBuf, String> {
    let p = std::env::temp_dir().join(format!("klyvcode-cv-ops-{}.py", crate::VERSION));
    if std::fs::read_to_string(&p).ok().as_deref() != Some(OPS) {
        std::fs::write(&p, OPS)
            .map_err(|e| format!("non riesco a preparare lo script OpenCV: {e}"))?;
    }
    Ok(p)
}

/// Esegue una richiesta (JSON) con OpenCV; restituisce la risposta JSON dello script.
fn run_ops(request: &str, secs: u64) -> Result<String, String> {
    let py = python()?;
    let script = ops_script()?;
    let cfg = klyvcode_run::RunConfig {
        timeout: Duration::from_secs(secs),
        max_output: 16 << 20,
        cwd: None,
        // Python trova i pacchetti installati per l'utente (pip --user) tramite APPDATA/HOME
        env: std::env::vars().collect(),
        stdin: Some(request.as_bytes().to_vec()),
    };
    let out = klyvcode_run::run(&py.to_string_lossy(), &[&script.to_string_lossy()], &cfg)
        .map_err(|e| format!("Python non parte: {e:?}"))?;
    if out.timed_out {
        return Err(format!("OpenCV non ha finito entro {secs} secondi"));
    }
    let j = json::parse(out.stdout.trim()).map_err(|_| {
        format!(
            "risposta non valida da Python{}",
            out.stderr
                .lines()
                .last()
                .map_or(String::new(), |l| format!(": {l}"))
        )
    })?;
    if j.get("ok").and_then(Json::as_bool) != Some(true) {
        return Err(j
            .get("error")
            .and_then(Json::as_str)
            .unwrap_or("errore di OpenCV")
            .to_string());
    }
    Ok(out.stdout.trim().to_string())
}

const IMAGE_OPS: &[&str] = &[
    "info", "resize", "crop", "gray", "bright", "blur", "sharpen", "edges", "threshold",
    "contours", "shapes", "rotate", "flip", "histogram", "compare", "convert", "markers",
];
const VIDEO_OPS: &[&str] = &["video_info", "video_motion", "video_export"];

fn examples_json() -> String {
    let items: Vec<String> = EXAMPLES
        .iter()
        .map(|e| {
            format!(
                r#"{{"id":{},"file":{},"title":{},"category":{},"language":{},"deps":{},"desc":{},"expected":{}}}"#,
                json_str(e.id),
                json_str(e.file),
                json_str(e.title),
                json_str(e.category),
                json_str(e.language),
                json_str(e.deps),
                json_str(e.desc),
                json_str(e.expected)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Scrive un esempio in `dir` (mai sopra un file esistente); restituisce il percorso.
pub fn write_example(id: &str, dir: &Path) -> Result<PathBuf, String> {
    let ex = EXAMPLES
        .iter()
        .find(|e| e.id == id)
        .ok_or("esempio sconosciuto")?;
    if !dir.is_dir() {
        return Err(format!("{}: cartella non trovata", dir.display()));
    }
    let path = dir.join(ex.file);
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                format!("{} esiste già: non lo sovrascrivo", path.display())
            }
            _ => format!("{}: {e}", path.display()),
        })?;
    std::io::Write::write_all(&mut f, ex.code.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn api(name: &str, p: &Params) -> Option<Res> {
    if !name.starts_with("cv_") {
        return None;
    }
    let arg = |k: &str| p.get(k).map(String::as_str).unwrap_or("");
    let r: Result<String, String> = (|| match name {
        "cv_check" => run_ops(r#"{"op":"check"}"#, 60),
        "cv_examples" => Ok(examples_json()),
        // comando ufficiale di pip per installare OpenCV (lo avvia l'interfaccia, dopo conferma)
        "cv_install_cmd" => python().map(|p| {
            let n = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "python".into());
            format!(r#"{{"cmd":{}}}"#, json_str(&format!("{n} -m pip install --user opencv-contrib-python")))
        }),
        "cv_example_write" => write_example(arg("id"), Path::new(arg("dir")))
            .map(|p| format!(r#"{{"path":{}}}"#, json_str(&p.to_string_lossy()))),
        "cv_op" => {
            let op = arg("op");
            let video = VIDEO_OPS.contains(&op);
            if !video && !IMAGE_OPS.contains(&op) {
                return Err(format!("operazione sconosciuta: {op}"));
            }
            let src = arg("path");
            if !Path::new(src).is_file() {
                return Err(format!("{src}: file non trovato"));
            }
            let out_dir = match arg("out_dir") {
                "" => Path::new(src)
                    .parent()
                    .map(Path::to_path_buf)
                    .unwrap_or_default(),
                d => PathBuf::from(d),
            };
            if !out_dir.is_dir() {
                return Err(format!(
                    "{}: cartella di destinazione non trovata",
                    out_dir.display()
                ));
            }
            // i parametri arrivano dall'interfaccia: devono essere un oggetto JSON
            let params = match arg("params") {
                "" => "{}".to_string(),
                s => match json::parse(s) {
                    Ok(Json::Obj(_)) => s.to_string(),
                    _ => return Err("parametri non validi".into()),
                },
            };
            let req = format!(
                r#"{{"op":{},"src":{},"src2":{},"out_dir":{},"params":{params}}}"#,
                json_str(op),
                json_str(src),
                json_str(arg("path2")),
                json_str(&out_dir.to_string_lossy())
            );
            run_ops(&req, if video { 600 } else { 120 })
        }
        _ => Err(format!("comando sconosciuto: {name}")),
    })();
    Some(r.map(|text| Reply { text }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(kv: &[(&str, &str)]) -> Params {
        kv.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }
    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kc_cv_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn num(j: &Json, path: &[&str]) -> Option<f64> {
        path.iter().try_fold(j, |j, k| j.get(k))?.as_f64()
    }

    #[test]
    fn examples_are_listed_written_once_and_never_overwritten() {
        let j = json::parse(&api("cv_examples", &params(&[])).unwrap().unwrap().text).unwrap();
        assert!(matches!(&j, Json::Arr(a) if a.len() == EXAMPLES.len()));
        let d = tmp("ex");
        let p = write_example("ar-cubo", &d).unwrap();
        assert!(std::fs::read_to_string(&p).unwrap().contains("solvePnP"));
        std::fs::write(&p, "mio").unwrap();
        assert!(write_example("ar-cubo", &d).unwrap_err().contains("esiste già"));
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "mio", "il file dell'utente resta");
        assert!(write_example("non-esiste", &d).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bad_requests_are_refused_before_python_runs() {
        let d = tmp("bad");
        let f = d.join("a.png");
        std::fs::write(&f, b"x").unwrap();
        let fp = f.to_str().unwrap();
        let call = |kv: &[(&str, &str)]| api("cv_op", &params(kv)).unwrap();
        assert!(call(&[("op", "rm"), ("path", fp)]).is_err());
        assert!(call(&[("op", "gray"), ("path", "/non/esiste.png")]).is_err());
        assert!(call(&[("op", "gray"), ("path", fp), ("params", "[1]")]).is_err());
        assert!(call(&[("op", "gray"), ("path", fp), ("out_dir", "/non/esiste")]).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Con OpenCV installato: operazioni vere su un'immagine e un video, e ogni esempio
    /// (tranne la webcam) eseguito davvero. Senza OpenCV il test lo dice e si salta.
    #[test]
    fn real_opencv_operations_and_examples_work() {
        if api("cv_check", &params(&[])).unwrap().is_err() {
            eprintln!("OpenCV per Python assente: test saltato");
            return;
        }
        let py = python().unwrap();
        let d = tmp("real");
        let run_example = |id: &str, dir: &Path| {
            let f = write_example(id, dir).unwrap();
            let o = std::process::Command::new(&py)
                .arg(&f)
                .current_dir(dir)
                .output()
                .unwrap();
            assert!(o.status.success(), "{id}: {}", String::from_utf8_lossy(&o.stderr));
        };
        // immagine di prova pulita: un triangolo, un rettangolo e un cerchio su fondo bianco
        let img = d.join("tre forme.png");
        let draw = "import sys,cv2,numpy as np\nimg=np.full((400,600,3),255,np.uint8)\ncv2.fillPoly(img,[np.array([[80,320],[180,120],[280,320]])],(200,80,40))\ncv2.rectangle(img,(330,120),(520,300),(40,160,40),-1)\ncv2.circle(img,(460,60),40,(40,40,200),-1)\ncv2.imencode('.png',img)[1].tofile(sys.argv[1])";
        let o = std::process::Command::new(&py).args(["-c", draw]).arg(&img).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let ip = img.to_str().unwrap();
        let call = |op: &str, extra: &[(&str, &str)]| {
            let mut kv = vec![("op", op), ("path", ip), ("out_dir", d.to_str().unwrap())];
            kv.extend_from_slice(extra);
            let r = api("cv_op", &params(&kv)).unwrap();
            json::parse(&r.unwrap_or_else(|e| panic!("{op}: {e}")).text).unwrap()
        };
        let before = std::fs::read(&img).unwrap();
        let j = call("shapes", &[]);
        assert_eq!(num(&j, &["extra", "oggetti"]), Some(3.0));
        let out = j.get("out").and_then(Json::as_str).unwrap().to_string();
        assert!(Path::new(&out).is_file() && out.ends_with("tre forme-forme.png"));
        assert!(!j.get("preview").and_then(Json::as_str).unwrap().is_empty());
        let j2 = call("shapes", &[]);
        assert_ne!(j2.get("out").and_then(Json::as_str).unwrap(), out, "mai sopra un risultato precedente");
        assert_eq!(num(&call("resize", &[("params", r#"{"scale":0.5}"#)]), &["w"]), Some(300.0));
        let bad = api("cv_op", &params(&[("op", "crop"), ("path", ip), ("params", r#"{"x":500,"w":500}"#)]));
        assert!(bad.unwrap().unwrap_err().contains("esce"));
        let c = call("compare", &[("path2", ip)]);
        assert_eq!(c.get("extra").and_then(|e| e.get("psnr")).and_then(Json::as_str), Some("identiche"));
        call("histogram", &[]);
        call("convert", &[("params", r#"{"format":"jpg"}"#)]);
        assert_eq!(std::fs::read(&img).unwrap(), before, "l'originale non cambia");
        // video: l'esempio crea un video di prova, poi informazioni, movimento ed esportazione
        run_example("movimento", &d);
        let vid = d.join("risultati").join("prova.mp4");
        let vcall = |op: &str, extra: &[(&str, &str)]| {
            let mut kv = vec![("op", op), ("path", vid.to_str().unwrap())];
            kv.extend_from_slice(extra);
            json::parse(&api("cv_op", &params(&kv)).unwrap().unwrap().text).unwrap()
        };
        assert_eq!(num(&vcall("video_info", &[]), &["frames"]), Some(60.0));
        assert!(matches!(vcall("video_motion", &[]).get("segments"), Some(Json::Arr(s)) if s.len() == 1));
        let e = vcall("video_export", &[("params", r#"{"filter":"edges"}"#)]);
        assert!(Path::new(e.get("out").and_then(Json::as_str).unwrap()).is_file());
        // tutti gli esempi Python tranne la webcam: girano senza errori e scrivono i risultati
        for e in EXAMPLES.iter().filter(|e| e.language == "Python" && e.id != "webcam") {
            let dd = tmp(&format!("ex_{}", e.id));
            run_example(e.id, &dd);
            assert!(std::fs::read_dir(dd.join("risultati")).unwrap().count() > 0, "{}", e.file);
            let _ = std::fs::remove_dir_all(&dd);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
