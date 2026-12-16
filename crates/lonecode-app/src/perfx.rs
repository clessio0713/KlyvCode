//! Performance Analyzer e copertura dei test: misure vere, mai simulate.
//!
//! - **Misura dei tempi** (`perf_bench`): esegue il programma N volte e legge dal sistema
//!   operativo il tempo reale, il tempo di CPU (utente e sistema) e la memoria massima
//!   del processo (Linux/macOS: `wait4`; Windows: `GetProcessTimes` e
//!   `K32GetProcessMemoryInfo`).
//! - **Profiler per funzione** (`perf_profile`): Python con cProfile (incluso in Python),
//!   JavaScript con il profiler di V8 (`node --cpu-prof`). Mostra dove va il tempo.
//! - **Copertura** (`cov_run`): Python con `coverage` se installato, altrimenti con il
//!   modulo `trace` incluso in Python; JavaScript con la copertura integrata di V8
//!   (`NODE_V8_COVERAGE`); Go con `go test -coverprofile`.
//!
//! Tutto parte solo con la conferma dell'utente e gira con i suoi permessi.

use crate::actions::{Params, Reply};
use crate::json::{self, Json};
use crate::server::json_str;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

type Res = Result<Reply, String>;

/// Una esecuzione misurata.
#[derive(Debug, Default, Clone)]
pub struct Sample {
    pub wall_ms: f64,
    pub user_ms: Option<f64>,
    pub sys_ms: Option<f64>,
    pub peak_kb: Option<u64>,
    pub exit: Option<i32>,
    pub timed_out: bool,
}

#[cfg(unix)]
mod os {
    #[repr(C)]
    pub struct Rusage {
        pub utime: [i64; 2],
        pub stime: [i64; 2],
        pub maxrss: i64,
        pub rest: [i64; 13],
    }
    extern "C" {
        fn wait4(pid: i32, status: *mut i32, options: i32, ru: *mut Rusage) -> i32;
        fn kill(pid: i32, sig: i32) -> i32;
    }
    fn tv_ms(t: [i64; 2]) -> f64 {
        // macOS: tv_usec è a 32 bit (il resto è riempimento)
        let us = if cfg!(target_os = "macos") { t[1] & 0xffff_ffff } else { t[1] };
        t[0] as f64 * 1000.0 + us as f64 / 1000.0
    }
    /// Aspetta il figlio (al massimo `limit`): (codice d'uscita, utente ms, sistema ms, memoria massima KB, scaduto).
    pub fn wait(pid: u32, limit: std::time::Duration) -> (Option<i32>, f64, f64, u64, bool) {
        let start = std::time::Instant::now();
        let mut st = 0i32;
        let mut ru = Rusage { utime: [0; 2], stime: [0; 2], maxrss: 0, rest: [0; 13] };
        let mut killed = false;
        loop {
            let r = unsafe { wait4(pid as i32, &mut st, 1 /* WNOHANG */, &mut ru) };
            if r == pid as i32 {
                break;
            }
            if r < 0 {
                return (None, 0.0, 0.0, 0, killed);
            }
            if !killed && start.elapsed() > limit {
                unsafe { kill(pid as i32, 9) };
                killed = true;
            }
            std::thread::sleep(std::time::Duration::from_micros(500));
        }
        let code = if st & 0x7f == 0 { Some((st >> 8) & 0xff) } else { None };
        let kb = if cfg!(target_os = "macos") { ru.maxrss as u64 / 1024 } else { ru.maxrss as u64 };
        (code, tv_ms(ru.utime), tv_ms(ru.stime), kb, killed)
    }
}

#[cfg(windows)]
mod os {
    use std::os::windows::io::AsRawHandle;
    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        lo: u32,
        hi: u32,
    }
    #[repr(C)]
    #[derive(Default)]
    struct Pmc {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetProcessTimes(h: *mut core::ffi::c_void, c: *mut FileTime, e: *mut FileTime, k: *mut FileTime, u: *mut FileTime) -> i32;
        fn K32GetProcessMemoryInfo(h: *mut core::ffi::c_void, p: *mut Pmc, cb: u32) -> i32;
    }
    fn ms(t: &FileTime) -> f64 {
        (((t.hi as u64) << 32) | t.lo as u64) as f64 / 10_000.0
    }
    pub fn wait(child: &mut std::process::Child, limit: std::time::Duration) -> (Option<i32>, f64, f64, u64, bool) {
        let start = std::time::Instant::now();
        let mut killed = false;
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Some(s),
                Ok(None) => {}
                Err(_) => break None,
            }
            if !killed && start.elapsed() > limit {
                let _ = child.kill();
                killed = true;
            }
            std::thread::sleep(std::time::Duration::from_micros(500));
        };
        let h = child.as_raw_handle() as *mut core::ffi::c_void;
        let (mut c, mut e, mut k, mut u) = (FileTime::default(), FileTime::default(), FileTime::default(), FileTime::default());
        let (mut user, mut sys) = (0.0, 0.0);
        if unsafe { GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u) } != 0 {
            user = ms(&u);
            sys = ms(&k);
        }
        let mut pmc = Pmc { cb: std::mem::size_of::<Pmc>() as u32, ..Default::default() };
        let kb = if unsafe { K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb) } != 0 { pmc.peak_working_set_size as u64 / 1024 } else { 0 };
        (status.and_then(|s| s.code()), user, sys, kb, killed)
    }
}

/// Esegue una volta il programma preparato e misura tempo, CPU e memoria.
pub fn measure(prog: &str, args: &[String], cwd: &Path, input: &str, limit: Duration) -> Result<(Sample, String), String> {
    let mut cmd = Command::new(prog);
    cmd.args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    cmd.env_clear().envs(crate::runner::host_env());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let t0 = Instant::now();
    let mut child = cmd.spawn().map_err(|e| format!("{prog}: non si avvia: {e}"))?;
    let mut inp = child.stdin.take();
    let data = input.as_bytes().to_vec();
    let wt = std::thread::spawn(move || {
        if let Some(i) = inp.as_mut() {
            let _ = i.write_all(&data);
        }
        drop(inp);
    });
    let read = |r: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            if let Some(mut r) = r {
                let mut b = [0u8; 8192];
                while let Ok(n) = r.read(&mut b) {
                    if n == 0 {
                        break;
                    }
                    if v.len() < 64 * 1024 {
                        v.extend_from_slice(&b[..n]);
                    }
                }
            }
            v
        })
    };
    let ot = read(child.stdout.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    let et = read(child.stderr.take().map(|x| Box::new(x) as Box<dyn Read + Send>));
    #[cfg(unix)]
    let (code, user, sys, kb, killed) = os::wait(child.id(), limit);
    #[cfg(windows)]
    let (code, user, sys, kb, killed) = os::wait(&mut child, limit);
    let wall = t0.elapsed().as_secs_f64() * 1000.0;
    let _ = wt.join();
    let mut out = ot.join().unwrap_or_default();
    out.extend(et.join().unwrap_or_default());
    Ok((
        Sample { wall_ms: wall, user_ms: Some(user), sys_ms: Some(sys), peak_kb: (kb > 0).then_some(kb), exit: code, timed_out: killed },
        String::from_utf8_lossy(&out).into_owned(),
    ))
}

fn stats(v: &[f64]) -> (f64, f64, f64, f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0, 0.0, 0.0, 0.0);
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = s.len() as f64;
    let mean = s.iter().sum::<f64>() / n;
    let med = if s.len() % 2 == 1 { s[s.len() / 2] } else { (s[s.len() / 2 - 1] + s[s.len() / 2]) / 2.0 };
    let sd = (s.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
    (s[0], mean, med, s[s.len() - 1], sd)
}

pub fn bench_json(samples: &[Sample], label: &str, output: &str) -> String {
    let wall: Vec<f64> = samples.iter().map(|s| s.wall_ms).collect();
    let cpu: Vec<f64> = samples.iter().filter_map(|s| Some(s.user_ms? + s.sys_ms?)).collect();
    let (mn, mean, med, mx, sd) = stats(&wall);
    let (_, cpu_mean, _, _, _) = stats(&cpu);
    let peak = samples.iter().filter_map(|s| s.peak_kb).max();
    let runs: Vec<String> = samples
        .iter()
        .map(|s| format!(r#"{{"wall":{:.3},"user":{},"sys":{},"peak_kb":{},"exit":{},"timed_out":{}}}"#, s.wall_ms, s.user_ms.map_or("null".into(), |x| format!("{x:.3}")), s.sys_ms.map_or("null".into(), |x| format!("{x:.3}")), s.peak_kb.map_or("null".into(), |x| x.to_string()), s.exit.map_or("null".into(), |x| x.to_string()), s.timed_out))
        .collect();
    format!(
        r#"{{"label":{},"min":{mn:.3},"mean":{mean:.3},"median":{med:.3},"max":{mx:.3},"stddev":{sd:.3},"cpu_mean":{cpu_mean:.3},"peak_kb":{},"runs":[{}],"output":{}}}"#,
        json_str(label),
        peak.map_or("null".into(), |x| x.to_string()),
        runs.join(","),
        json_str(output)
    )
}

// ---------------------------------------------------------------- profiler per funzione

const PY_PROF: &str = r#"
import cProfile, pstats, sys, json, runpy, os
f, out = sys.argv[1], sys.argv[2]
sys.argv = [f]
sys.path.insert(0, os.path.dirname(os.path.abspath(f)))
pr = cProfile.Profile()
try:
    pr.runcall(runpy.run_path, f, run_name='__main__')
except SystemExit:
    pass
finally:
    st = pstats.Stats(pr)
    rows = [[fn, ln, name, nc, tt, ct] for (fn, ln, name), (cc, nc, tt, ct, callers) in st.stats.items()]
    rows.sort(key=lambda r: -r[4])
    me = os.path.abspath(f)
    keep = rows[:40] + [r for r in rows[40:] if os.path.abspath(r[0]) == me]
    with open(out, 'w', encoding='utf-8') as o:
        json.dump({'total': st.total_tt, 'rows': keep}, o)
"#;

#[derive(Debug, Clone, PartialEq)]
pub struct ProfRow {
    pub func: String,
    pub file: String,
    pub line: u32,
    pub calls: u64,
    pub self_ms: f64,
    pub total_ms: Option<f64>,
}

fn python() -> Option<PathBuf> {
    ["python3", "python", "py"].iter().find_map(|n| lonecode_run::find_working(n))
}

fn run_cfg(cwd: &Path, input: &str, env: Vec<(String, String)>) -> lonecode_run::RunConfig {
    let mut e = crate::runner::host_env();
    e.extend(env);
    lonecode_run::RunConfig { timeout: Duration::from_secs(300), max_output: 4 << 20, cwd: Some(cwd.to_path_buf()), env: e, stdin: Some(input.as_bytes().to_vec()) }
}

pub fn profile_python(file: &Path, input: &str) -> Result<(f64, Vec<ProfRow>, String), String> {
    let py = python().ok_or("serve Python")?;
    let tmp = crate::selfcheck::private_temp_dir("lonecode-prof")?;
    let out = tmp.join("prof.json");
    let dir = file.parent().unwrap_or(Path::new("."));
    let r = lonecode_run::run(&py.to_string_lossy(), &["-c", PY_PROF, &file.to_string_lossy(), &out.to_string_lossy()], &run_cfg(dir, input, vec![("PYTHONIOENCODING".into(), "utf-8".into())]));
    let text = std::fs::read_to_string(&out);
    let _ = std::fs::remove_dir_all(&tmp);
    let o = r.map_err(|e| format!("python: {e:?}"))?;
    let j = json::parse(&text.map_err(|_| format!("il profiler non ha prodotto risultati\n{}", o.stderr.trim()))?).map_err(|e| e.to_string())?;
    let rows = j
        .get("rows")
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .filter_map(|r| {
            let a = r.as_array()?;
            Some(ProfRow { file: a.first()?.as_str()?.to_string(), line: a.get(1)?.as_f64()? as u32, func: a.get(2)?.as_str()?.to_string(), calls: a.get(3)?.as_f64()? as u64, self_ms: a.get(4)?.as_f64()? * 1000.0, total_ms: Some(a.get(5)?.as_f64()? * 1000.0) })
        })
        .collect();
    let total = j.get("total").and_then(Json::as_f64).unwrap_or(0.0) * 1000.0;
    Ok((total, rows, format!("{}{}", o.stdout, o.stderr)))
}

/// Tempo «proprio» di ogni funzione da un profilo `.cpuprofile` di V8.
pub fn parse_cpuprofile(text: &str) -> Result<(f64, Vec<ProfRow>), String> {
    let j = json::parse(text).map_err(|e| format!("profilo non valido: {e}"))?;
    let nodes = j.get("nodes").and_then(Json::as_array).ok_or("profilo senza nodi")?;
    let samples = j.get("samples").and_then(Json::as_array).map_or(0, <[Json]>::len);
    let span = (j.get("endTime").and_then(Json::as_f64).unwrap_or(0.0) - j.get("startTime").and_then(Json::as_f64).unwrap_or(0.0)) / 1000.0;
    let per = if samples > 0 { span / samples as f64 } else { 0.0 };
    let mut agg: BTreeMap<(String, String, u32), (u64, f64)> = BTreeMap::new();
    for n in nodes {
        let cf = n.get("callFrame");
        let name = cf.and_then(|c| c.get("functionName")).and_then(Json::as_str).unwrap_or("");
        let url = cf.and_then(|c| c.get("url")).and_then(Json::as_str).unwrap_or("");
        let line = cf.and_then(|c| c.get("lineNumber")).and_then(Json::as_f64).unwrap_or(-1.0) + 1.0;
        let hits = n.get("hitCount").and_then(Json::as_f64).unwrap_or(0.0) as u64;
        if hits == 0 {
            continue;
        }
        let name = if name.is_empty() { if url.is_empty() { "(programma)" } else { "(codice del modulo)" } } else { name };
        let e = agg.entry((name.to_string(), url.trim_start_matches("file://").to_string(), line.max(0.0) as u32)).or_insert((0, 0.0));
        e.0 += hits;
        e.1 += hits as f64 * per;
    }
    let mut rows: Vec<ProfRow> = agg.into_iter().map(|((f, u, l), (h, ms))| ProfRow { func: f, file: u, line: l, calls: h, self_ms: ms, total_ms: None }).collect();
    rows.sort_by(|a, b| b.self_ms.partial_cmp(&a.self_ms).unwrap_or(std::cmp::Ordering::Equal));
    rows.truncate(60);
    Ok((span, rows))
}

pub fn profile_node(file: &Path, input: &str) -> Result<(f64, Vec<ProfRow>, String), String> {
    let node = lonecode_run::find_working("node").ok_or("serve Node.js")?;
    let tmp = crate::selfcheck::private_temp_dir("lonecode-prof")?;
    let dir = file.parent().unwrap_or(Path::new("."));
    let r = lonecode_run::run(&node.to_string_lossy(), &["--cpu-prof", &format!("--cpu-prof-dir={}", tmp.display()), "--cpu-prof-interval=200", &file.to_string_lossy()], &run_cfg(dir, input, vec![]));
    let prof = std::fs::read_dir(&tmp).ok().and_then(|d| d.flatten().find(|e| e.path().extension().is_some_and(|x| x == "cpuprofile"))).and_then(|e| std::fs::read_to_string(e.path()).ok());
    let _ = std::fs::remove_dir_all(&tmp);
    let o = r.map_err(|e| format!("node: {e:?}"))?;
    let (total, rows) = parse_cpuprofile(&prof.ok_or_else(|| format!("il profiler non ha prodotto risultati\n{}", o.stderr.trim()))?)?;
    Ok((total, rows, format!("{}{}", o.stdout, o.stderr)))
}

// ---------------------------------------------------------------- copertura

/// Copertura di un file: righe eseguibili e righe eseguite.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Cov {
    pub file: String,
    pub executable: BTreeSet<u32>,
    pub hit: BTreeSet<u32>,
}

impl Cov {
    pub fn percent(&self) -> f64 {
        if self.executable.is_empty() {
            return 100.0;
        }
        self.hit.intersection(&self.executable).count() as f64 * 100.0 / self.executable.len() as f64
    }
    pub fn missed(&self) -> Vec<u32> {
        self.executable.difference(&self.hit).copied().collect()
    }
}

const PY_TRACE: &str = r#"
import sys, json, os, runpy, trace
f, out, root = sys.argv[1], sys.argv[2], os.path.abspath(sys.argv[3])
sys.argv = [f]
sys.path.insert(0, os.path.dirname(os.path.abspath(f)))
mode = 'trace'
try:
    import coverage
    cov = coverage.Coverage(data_file=None, source=[root])
    mode = 'coverage'
except Exception:
    cov = None
res = {}
def run():
    try:
        runpy.run_path(f, run_name='__main__')
    except SystemExit:
        pass
if cov:
    cov.start()
    try:
        run()
    finally:
        cov.stop()
    data = cov.get_data()
    for fn in data.measured_files():
        a = cov.analysis2(fn)
        res[fn] = {'exe': sorted(a[1]), 'hit': sorted(set(a[1]) - set(a[3]))}
else:
    t = trace.Trace(count=1, trace=0, ignoredirs=[sys.prefix, sys.exec_prefix])
    try:
        t.runfunc(run)
    finally:
        counts = t.results().counts
        files = {}
        for (fn, ln), c in counts.items():
            files.setdefault(fn, set()).add(ln)
        for fn, hit in files.items():
            if not os.path.abspath(fn).startswith(root) or not fn.endswith('.py'):
                continue
            exe = trace._find_executable_linenos(fn)
            res[fn] = {'exe': sorted(x for x in exe if isinstance(x, int) and x > 0), 'hit': sorted(x for x in hit if isinstance(x, int) and x > 0)}
with open(out, 'w', encoding='utf-8') as o:
    json.dump({'mode': mode, 'files': res}, o)
"#;

pub fn cov_python(file: &Path, root: &Path, input: &str) -> Result<(String, Vec<Cov>, String), String> {
    let py = python().ok_or("serve Python")?;
    let tmp = crate::selfcheck::private_temp_dir("lonecode-cov")?;
    let out = tmp.join("cov.json");
    let dir = file.parent().unwrap_or(Path::new("."));
    let r = lonecode_run::run(&py.to_string_lossy(), &["-c", PY_TRACE, &file.to_string_lossy(), &out.to_string_lossy(), &root.to_string_lossy()], &run_cfg(dir, input, vec![("PYTHONIOENCODING".into(), "utf-8".into())]));
    let text = std::fs::read_to_string(&out);
    let _ = std::fs::remove_dir_all(&tmp);
    let o = r.map_err(|e| format!("python: {e:?}"))?;
    let j = json::parse(&text.map_err(|_| format!("nessun dato di copertura\n{}", o.stderr.trim()))?).map_err(|e| e.to_string())?;
    let mode = j.get("mode").and_then(Json::as_str).unwrap_or("").to_string();
    let mut v = Vec::new();
    if let Some(Json::Obj(files)) = j.get("files") {
        for (f, x) in files {
            let set = |k: &str| -> BTreeSet<u32> { x.get(k).and_then(Json::as_array).unwrap_or(&[]).iter().filter_map(|n| n.as_f64().map(|n| n as u32)).collect() };
            v.push(Cov { file: f.clone(), executable: set("exe"), hit: set("hit") });
        }
    }
    v.sort_by(|a, b| a.file.cmp(&b.file));
    Ok((if mode == "coverage" { "coverage.py".into() } else { "trace (incluso in Python)".into() }, v, format!("{}{}", o.stdout, o.stderr)))
}

/// Righe con codice in un file JavaScript (non vuote, non solo commenti o parentesi).
fn js_code_lines(src: &str) -> Vec<(u32, usize)> {
    let mut v = Vec::new();
    let mut off = 0usize;
    let mut in_block = false;
    for (i, l) in src.split('\n').enumerate() {
        let t = l.trim();
        let mut code = !t.is_empty();
        if in_block {
            code = false;
            if t.contains("*/") {
                in_block = false;
            }
        } else if t.starts_with("/*") {
            code = false;
            in_block = !t.contains("*/");
        } else if t.starts_with("//") || t.chars().all(|c| matches!(c, '{' | '}' | '(' | ')' | '[' | ']' | ';' | ',')) {
            code = false;
        }
        if code {
            let lead = l.len() - l.trim_start().len();
            v.push((i as u32 + 1, off + lead));
        }
        off += l.len() + 1;
    }
    v
}

/// Righe coperte dalla copertura a blocchi di V8: vale il blocco più interno che contiene la riga.
pub fn v8_line_cov(src: &str, functions: &[Json]) -> Cov {
    let mut ranges: Vec<(usize, usize, u64)> = Vec::new();
    for f in functions {
        for r in f.get("ranges").and_then(Json::as_array).unwrap_or(&[]) {
            let g = |k: &str| r.get(k).and_then(Json::as_f64).unwrap_or(0.0);
            ranges.push((g("startOffset") as usize, g("endOffset") as usize, g("count") as u64));
        }
    }
    // gli offset di V8 sono in unità UTF-16: si converte la posizione in byte
    let utf16_at: Vec<usize> = {
        let mut m = vec![0usize; src.len() + 1];
        let mut u = 0usize;
        for (b, ch) in src.char_indices() {
            m[b..b + ch.len_utf8()].fill(u);
            u += ch.len_utf16();
        }
        m[src.len()] = u;
        m
    };
    let mut c = Cov::default();
    for (line, boff) in js_code_lines(src) {
        let o = utf16_at[boff.min(src.len())];
        let inner = ranges.iter().filter(|r| r.0 <= o && o < r.1).min_by_key(|r| r.1 - r.0);
        if let Some(r) = inner {
            c.executable.insert(line);
            if r.2 > 0 {
                c.hit.insert(line);
            }
        }
    }
    c
}

pub fn cov_node(file: &Path, input: &str) -> Result<(String, Vec<Cov>, String), String> {
    let node = lonecode_run::find_working("node").ok_or("serve Node.js")?;
    let tmp = crate::selfcheck::private_temp_dir("lonecode-cov")?;
    let dir = file.parent().unwrap_or(Path::new("."));
    let r = lonecode_run::run(&node.to_string_lossy(), &[&file.to_string_lossy()], &run_cfg(dir, input, vec![("NODE_V8_COVERAGE".into(), tmp.display().to_string())]));
    let mut found: Vec<Json> = Vec::new();
    for e in std::fs::read_dir(&tmp).into_iter().flatten().flatten() {
        if let Some(j) = std::fs::read_to_string(e.path()).ok().and_then(|t| json::parse(&t).ok()) {
            for s in j.get("result").and_then(Json::as_array).unwrap_or(&[]) {
                found.push(s.clone());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    let o = r.map_err(|e| format!("node: {e:?}"))?;
    let abs = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let want = abs.display().to_string().replace('\\', "/");
    let want = want.trim_start_matches("//?/");
    let mut v = Vec::new();
    for s in &found {
        let url = s.get("url").and_then(Json::as_str).unwrap_or("");
        let path = percent_decode(url.trim_start_matches("file://"));
        let path_n = path.trim_start_matches('/').to_lowercase();
        if !path_n.ends_with(&want.trim_start_matches('/').to_lowercase()) {
            continue;
        }
        let src = std::fs::read_to_string(file).unwrap_or_default();
        let mut c = v8_line_cov(&src, s.get("functions").and_then(Json::as_array).unwrap_or(&[]));
        c.file = file.display().to_string();
        v.push(c);
    }
    if v.is_empty() {
        return Err(format!("nessun dato di copertura per il file\n{}", o.stderr.trim()));
    }
    Ok(("V8 (incluso in Node.js)".into(), v, format!("{}{}", o.stdout, o.stderr)))
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                o.push(v);
                i += 3;
                continue;
            }
        }
        o.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

/// Profilo di `go test -coverprofile`: «file:r1.c1,r2.c2 istruzioni conteggio».
pub fn parse_go_cover(text: &str, root: &Path, module: &str) -> Vec<Cov> {
    let mut m: BTreeMap<String, Cov> = BTreeMap::new();
    for l in text.lines().skip_while(|l| l.starts_with("mode:")) {
        let Some((f, rest)) = l.rsplit_once(':') else { continue };
        let p: Vec<&str> = rest.split([',', ' ']).collect();
        if p.len() < 4 {
            continue;
        }
        let (Some(a), Some(b)) = (p[0].split('.').next().and_then(|x| x.parse::<u32>().ok()), p[1].split('.').next().and_then(|x| x.parse::<u32>().ok())) else { continue };
        let count: u64 = p[3].parse().unwrap_or(0);
        let rel = f.strip_prefix(module).map(|r| r.trim_start_matches('/')).unwrap_or(f);
        let file = root.join(rel).display().to_string();
        let c = m.entry(file.clone()).or_insert_with(|| Cov { file, ..Default::default() });
        for line in a..=b {
            c.executable.insert(line);
            if count > 0 {
                c.hit.insert(line);
            }
        }
    }
    m.into_values().collect()
}

pub fn cov_go(root: &Path) -> Result<(String, Vec<Cov>, String), String> {
    let go = lonecode_run::find_working("go").ok_or("serve Go")?;
    let tmp = crate::selfcheck::private_temp_dir("lonecode-cov")?;
    let prof = tmp.join("cover.out");
    let r = lonecode_run::run(&go.to_string_lossy(), &["test", &format!("-coverprofile={}", prof.display()), "./..."], &run_cfg(root, "", vec![]));
    let text = std::fs::read_to_string(&prof);
    let _ = std::fs::remove_dir_all(&tmp);
    let o = r.map_err(|e| format!("go: {e:?}"))?;
    let module = std::fs::read_to_string(root.join("go.mod")).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("module ").map(|m| m.trim().to_string()))).unwrap_or_default();
    let text = text.map_err(|_| format!("go test non ha prodotto la copertura\n{}{}", o.stdout.trim(), o.stderr.trim()))?;
    Ok(("go test -cover".into(), parse_go_cover(&text, root, &module), format!("{}{}", o.stdout, o.stderr)))
}

fn cov_json(tool: &str, v: &[Cov], output: &str) -> String {
    let (mut exe, mut hit) = (0usize, 0usize);
    let files: Vec<String> = v
        .iter()
        .map(|c| {
            exe += c.executable.len();
            hit += c.hit.intersection(&c.executable).count();
            format!(r#"{{"file":{},"percent":{:.1},"lines":{},"covered":{},"missed":[{}]}}"#, json_str(&c.file), c.percent(), c.executable.len(), c.hit.intersection(&c.executable).count(), c.missed().iter().map(u32::to_string).collect::<Vec<_>>().join(","))
        })
        .collect();
    let tot = if exe == 0 { 100.0 } else { hit as f64 * 100.0 / exe as f64 };
    format!(r#"{{"tool":{},"percent":{tot:.1},"files":[{}],"output":{}}}"#, json_str(tool), files.join(","), json_str(output))
}

fn prof_json(tool: &str, total: f64, rows: &[ProfRow], output: &str) -> String {
    let r: Vec<String> = rows
        .iter()
        .map(|r| format!(r#"{{"func":{},"file":{},"line":{},"calls":{},"self":{:.3},"total":{}}}"#, json_str(&r.func), json_str(&r.file), r.line, r.calls, r.self_ms, r.total_ms.map_or("null".into(), |t| format!("{t:.3}"))))
        .collect();
    format!(r#"{{"tool":{},"total":{total:.3},"rows":[{}],"output":{}}}"#, json_str(tool), r.join(","), json_str(output))
}

pub fn api(name: &str, p: &Params) -> Option<Res> {
    if !matches!(name, "perf_bench" | "perf_profile" | "cov_run") {
        return None;
    }
    let arg = |k: &str| p.get(k).map(String::as_str).unwrap_or("");
    let r: Result<String, String> = (|| {
        if arg("confirm") != "1" {
            return Err("serve la tua conferma: il programma viene eseguito con i tuoi permessi".into());
        }
        let file = PathBuf::from(arg("path"));
        let input = arg("input");
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        match name {
            "perf_bench" => {
                let runs: usize = arg("runs").parse().unwrap_or(5).clamp(1, 50);
                let limit = Duration::from_secs(arg("secs").parse().unwrap_or(60).clamp(1, 600));
                let prep = crate::runner::prepare(&file.to_string_lossy(), true)?;
                let mut samples = Vec::new();
                let mut first = String::new();
                // una esecuzione di riscaldamento (cache del disco, JIT): non conta
                let warm = arg("warmup") != "0";
                for i in 0..runs + usize::from(warm) {
                    let (s, out) = measure(&prep.program, &prep.args, &prep.cwd, input, limit)?;
                    if i == 0 {
                        first = out;
                    }
                    if warm && i == 0 {
                        continue;
                    }
                    let stop = s.timed_out;
                    samples.push(s);
                    if stop {
                        break;
                    }
                }
                if let Some(d) = prep.cleanup {
                    let _ = std::fs::remove_dir_all(d);
                }
                Ok(bench_json(&samples, &prep.label, &first))
            }
            "perf_profile" => {
                let (tool, (t, rows, out)) = match ext.as_str() {
                    "py" => ("cProfile (Python)", profile_python(&file, input)?),
                    "js" | "mjs" | "cjs" => ("V8 --cpu-prof (Node.js)", profile_node(&file, input)?),
                    _ => return Err("il profiler per funzione c'è per Python e JavaScript; per gli altri linguaggi usa «Misura i tempi» (tempo, CPU e memoria valgono per tutti)".into()),
                };
                Ok(prof_json(tool, t, &rows, &out))
            }
            _ => {
                let root = PathBuf::from(if arg("dir").is_empty() { file.parent().map(|d| d.display().to_string()).unwrap_or_default() } else { arg("dir").to_string() });
                let (tool, v, out) = match ext.as_str() {
                    "py" => cov_python(&file, &root, input)?,
                    "js" | "mjs" | "cjs" => cov_node(&file, input)?,
                    "go" => cov_go(&root)?,
                    _ => return Err("copertura disponibile per Python (coverage.py o trace), JavaScript (V8) e Go (go test -cover)".into()),
                };
                Ok(cov_json(&tool, &v, &out))
            }
        }
    })();
    Some(r.map(|text| Reply { text }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lc_perfx_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn stats_and_parsers() {
        let (mn, mean, med, mx, sd) = stats(&[1.0, 3.0, 2.0, 6.0]);
        assert_eq!((mn, mean, med, mx), (1.0, 3.0, 2.5, 6.0));
        assert!((sd - 1.870_828_693).abs() < 1e-6);
        let g = parse_go_cover("mode: set\nex.com/m/a.go:3.10,5.2 2 1\nex.com/m/a.go:7.2,8.3 1 0\n", Path::new("/r"), "ex.com/m");
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].missed(), vec![7, 8]);
        assert!((g[0].percent() - 60.0).abs() < 1e-9);
        let p = parse_cpuprofile(r#"{"nodes":[{"id":1,"callFrame":{"functionName":"","url":"","lineNumber":-1},"hitCount":0},{"id":2,"callFrame":{"functionName":"lento","url":"file:///a.js","lineNumber":4},"hitCount":3},{"id":3,"callFrame":{"functionName":"veloce","url":"file:///a.js","lineNumber":9},"hitCount":1}],"startTime":0,"endTime":4000,"samples":[2,2,2,3],"timeDeltas":[1000,1000,1000,1000]}"#).unwrap();
        assert_eq!(p.1[0].func, "lento");
        assert_eq!(p.1[0].line, 5);
        assert!((p.1[0].self_ms - 3.0).abs() < 1e-9);
        assert_eq!(js_code_lines("let a = 1;\n\n// c\n}\n  f();\n/* x\ny */\nz();").iter().map(|x| x.0).collect::<Vec<_>>(), vec![1, 5, 8]);
    }

    #[test]
    fn real_measurement_of_a_program() {
        if python().is_none() {
            return;
        }
        let d = tmp("bench");
        let f = d.join("lavoro.py");
        std::fs::write(&f, "n = int(input())\nx = bytearray(30 * 1024 * 1024)\ns = 0\nfor i in range(n):\n    s += i * i\nprint(s)\n").unwrap();
        let prep = crate::runner::prepare(&f.to_string_lossy(), true).unwrap();
        let (s, out) = measure(&prep.program, &prep.args, &prep.cwd, "2000000\n", Duration::from_secs(60)).unwrap();
        assert!(out.contains("2666664666667000000"), "{out}");
        assert_eq!(s.exit, Some(0));
        assert!(s.wall_ms > 10.0 && s.user_ms.unwrap() > 10.0, "{s:?}");
        assert!(s.peak_kb.unwrap() > 30 * 1024, "memoria massima reale: {s:?}");
        // tempo massimo: il programma viene fermato
        std::fs::write(&f, "import time\ntime.sleep(30)\n").unwrap();
        let (s, _) = measure(&prep.program, &prep.args, &prep.cwd, "", Duration::from_millis(500)).unwrap();
        assert!(s.timed_out && s.wall_ms < 5000.0, "{s:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn real_profilers_and_coverage() {
        let d = tmp("prof");
        if python().is_some() {
            let f = d.join("calcoli.py");
            std::fs::write(&f, "def lento(n):\n    return sum(i * i for i in range(n))\n\ndef mai():\n    return 1\n\ndef veloce():\n    return 2\n\nx = int(input())\nprint(lento(x) + veloce())\nif x < 0:\n    mai()\n").unwrap();
            let (total, rows, out) = profile_python(&f, "300000\n").unwrap();
            assert!(out.contains("8999955000050002") && total > 0.0, "{out}");
            assert!(rows.iter().any(|r| r.func == "lento" && r.line == 1 && r.calls == 1), "{rows:?}");
            let (tool, cov, _) = cov_python(&f, &d, "5\n").unwrap();
            assert!(!tool.is_empty());
            let c = cov.iter().find(|c| c.file.ends_with("calcoli.py")).unwrap();
            assert!(c.missed().contains(&5) && c.missed().contains(&13), "riga mai eseguita: {c:?}");
            assert!(c.hit.contains(&10) && !c.hit.contains(&5));
            assert!(!c.executable.contains(&0), "nessuna riga 0: {c:?}");
        }
        if lonecode_run::find_working("node").is_some() {
            let f = d.join("calcoli è.js");
            std::fs::write(&f, "function lento(n) {\n  let s = 0;\n  for (let i = 0; i < n; i++) s += Math.sqrt(i);\n  return s;\n}\nfunction mai() {\n  return 1;\n}\nconsole.log(lento(3e7) > 0);\nif (process.argv.length > 99) {\n  mai();\n}\n").unwrap();
            let (_, rows, out) = profile_node(&f, "").unwrap();
            assert!(out.contains("true"), "{out}");
            assert!(rows.iter().take(3).any(|r| r.func == "lento" && r.line == 1), "{rows:?}");
            let (_, cov, _) = cov_node(&f, "").unwrap();
            let c = &cov[0];
            assert!(c.hit.contains(&2) && c.hit.contains(&9), "{c:?}");
            assert!(c.missed().contains(&7) && c.missed().contains(&11), "{c:?}");
        }
        if lonecode_run::find_working("go").is_some() {
            let g = d.join("gomod");
            std::fs::create_dir_all(&g).unwrap();
            std::fs::write(g.join("go.mod"), "module esempio.it/calc\n\ngo 1.20\n").unwrap();
            std::fs::write(g.join("calc.go"), "package calc\n\nfunc Somma(a, b int) int {\n\treturn a + b\n}\n\nfunc Mai() int {\n\treturn 1\n}\n").unwrap();
            std::fs::write(g.join("calc_test.go"), "package calc\n\nimport \"testing\"\n\nfunc TestSomma(t *testing.T) {\n\tif Somma(2, 3) != 5 {\n\t\tt.Fatal(\"no\")\n\t}\n}\n").unwrap();
            let (_, cov, out) = cov_go(&g).unwrap();
            let c = cov.iter().find(|c| c.file.ends_with("calc.go")).unwrap_or_else(|| panic!("{out} {cov:?}"));
            assert!(c.hit.contains(&4) && c.missed().contains(&8), "{c:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
