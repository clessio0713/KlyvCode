//! Database Explorer: connessioni, tabelle, colonne, relazioni, query ed esportazione.
//!
//! Nessuna libreria di database dentro KlyvCode: si usano i programmi ufficiali, se ci
//! sono sul computer: SQLite con il modulo `sqlite3` di Python (incluso in Python) o con
//! la riga di comando `sqlite3`; PostgreSQL con `psql`; MySQL e MariaDB con `mysql` (o
//! `mariadb`); SQL Server con `sqlcmd`.
//!
//! Sicurezza:
//! - le query di sola lettura girano in modalità di sola lettura del database (SQLite
//!   aperto `mode=ro`, PostgreSQL e MySQL con la transazione READ ONLY);
//! - ogni comando che può modificare i dati chiede la conferma (`confirm=1`);
//! - la password non viene mai scritta nella riga di comando né nei file delle
//!   connessioni: passa al programma solo come variabile d'ambiente, e si tiene in
//!   memoria per la sessione oppure (solo Windows) cifrata con DPAPI.

use crate::actions::{Params, Reply};
use crate::json::{self, Json};
use crate::server::json_str;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

type Res = Result<Reply, String>;

pub const ENGINES: [(&str, &str); 5] = [
    ("sqlite", "SQLite (file .db / .sqlite)"),
    ("postgres", "PostgreSQL"),
    ("mysql", "MySQL"),
    ("mariadb", "MariaDB"),
    ("sqlserver", "SQL Server"),
];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Conn {
    pub id: String,
    pub name: String,
    pub engine: String,
    pub file: String,
    pub host: String,
    pub port: String,
    pub user: String,
    pub database: String,
}

#[derive(Debug, Default, PartialEq)]
pub struct Table {
    pub cols: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub truncated: bool,
    pub changed: Option<i64>,
}

fn cfg_dir() -> Result<PathBuf, String> {
    crate::store::dir().ok_or_else(|| "nessuna cartella delle impostazioni disponibile".into())
}

// ---------------------------------------------------------------- connessioni

pub fn load(dir: &Path) -> Vec<Conn> {
    let Ok(t) = std::fs::read_to_string(dir.join("db-connessioni.json")) else { return Vec::new() };
    let Ok(j) = json::parse(&t) else { return Vec::new() };
    let s = |x: &Json, k: &str| x.get(k).and_then(Json::as_str).unwrap_or("").to_string();
    j.as_array()
        .unwrap_or(&[])
        .iter()
        .map(|x| Conn { id: s(x, "id"), name: s(x, "name"), engine: s(x, "engine"), file: s(x, "file"), host: s(x, "host"), port: s(x, "port"), user: s(x, "user"), database: s(x, "database") })
        .filter(|c| !c.id.is_empty())
        .collect()
}

fn conn_json(c: &Conn) -> String {
    format!(
        r#"{{"id":{},"name":{},"engine":{},"file":{},"host":{},"port":{},"user":{},"database":{}}}"#,
        json_str(&c.id), json_str(&c.name), json_str(&c.engine), json_str(&c.file), json_str(&c.host), json_str(&c.port), json_str(&c.user), json_str(&c.database)
    )
}

fn save_all(dir: &Path, l: &[Conn]) -> Result<(), String> {
    let body = format!("[{}]", l.iter().map(conn_json).collect::<Vec<_>>().join(","));
    crate::store::write_atomic(&dir.join("db-connessioni.json"), body.as_bytes())
}

fn valid_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Controlla una connessione prima di salvarla o usarla.
pub fn check(c: &Conn) -> Result<(), String> {
    if !valid_id(&c.id) {
        return Err("identificativo della connessione non valido".into());
    }
    if c.name.trim().is_empty() || c.name.len() > 80 {
        return Err("dai un nome alla connessione".into());
    }
    if !ENGINES.iter().any(|e| e.0 == c.engine) {
        return Err(format!("tipo di database sconosciuto: {}", c.engine));
    }
    let bad = |s: &str| s.chars().any(|ch| ch.is_control() || ch == '"' || ch == '\'' || ch == ';' || ch == '`');
    if c.engine == "sqlite" {
        if c.file.trim().is_empty() {
            return Err("scegli il file del database SQLite".into());
        }
        return Ok(());
    }
    if c.host.trim().is_empty() || bad(&c.host) || c.host.contains(' ') {
        return Err("indirizzo del server non valido".into());
    }
    if !c.port.is_empty() && c.port.parse::<u16>().is_err() {
        return Err("porta non valida".into());
    }
    if bad(&c.user) || bad(&c.database) || c.user.starts_with('-') || c.database.starts_with('-') || c.host.starts_with('-') {
        return Err("utente o nome del database non validi".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- password

static SESSION_PW: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn pw_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("db-password-{id}.bin"))
}

fn password(dir: &Path, id: &str) -> Option<(String, &'static str)> {
    if let Some(p) = SESSION_PW.lock().unwrap().as_ref().and_then(|m| m.get(id)).cloned() {
        return Some((p, "session"));
    }
    if crate::ai::CAN_SAVE {
        if let Ok(b) = std::fs::read(pw_file(dir, id)) {
            if let Some(p) = crate::edu::net::protect::open(&b).ok().and_then(|v| String::from_utf8(v).ok()) {
                return Some((p, "saved"));
            }
        }
    }
    None
}

pub fn pw_set(dir: &Path, id: &str, pw: &str, where_: &str) -> Result<String, String> {
    if !valid_id(id) || pw.is_empty() || pw.len() > 500 || pw.contains(['\n', '\r', '\0']) {
        return Err("password non valida".into());
    }
    match where_ {
        "session" => {
            SESSION_PW.lock().unwrap().get_or_insert_with(HashMap::new).insert(id.into(), pw.into());
            Ok("Password tenuta solo in memoria fino alla chiusura di KlyvCode.".into())
        }
        "saved" => {
            if !crate::ai::CAN_SAVE {
                return Err("salvare la password cifrata è possibile solo su Windows (DPAPI): qui usala solo per la sessione".into());
            }
            let sealed = crate::edu::net::protect::seal(pw.as_bytes())?;
            crate::store::write_atomic(&pw_file(dir, id), &sealed)?;
            Ok("Password salvata cifrata con l'account di Windows.".into())
        }
        _ => Err("dove tenere la password: «saved» o «session»".into()),
    }
}

pub fn pw_clear(dir: &Path, id: &str) -> Result<(), String> {
    if let Some(m) = SESSION_PW.lock().unwrap().as_mut() {
        m.remove(id);
    }
    let f = pw_file(dir, id);
    if f.exists() {
        std::fs::remove_file(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    Ok(())
}

// ---------------------------------------------------------------- SQL

/// Toglie commenti e testi tra apici (per classificare il comando, non per eseguirlo).
fn strip_sql(sql: &str) -> String {
    let c: Vec<char> = sql.chars().collect();
    let mut o = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '-' && c.get(i + 1) == Some(&'-') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if c[i] == '/' && c.get(i + 1) == Some(&'*') {
            i += 2;
            while i < c.len() && !(c[i] == '*' && c.get(i + 1) == Some(&'/')) {
                i += 1;
            }
            i += 2;
        } else if c[i] == '\'' || c[i] == '"' || c[i] == '`' {
            let q = c[i];
            i += 1;
            while i < c.len() && c[i] != q {
                i += 1;
            }
            i += 1;
            o.push(' ');
        } else {
            o.push(c[i]);
            i += 1;
        }
    }
    o
}

/// Il comando legge soltanto (una sola istruzione di lettura)?
pub fn is_read_only(sql: &str) -> bool {
    let s = strip_sql(sql);
    let body = s.trim().trim_end_matches(';').trim();
    if body.is_empty() || body.contains(';') {
        return false;
    }
    let low = body.to_ascii_lowercase();
    let first = low.split(|c: char| !c.is_ascii_alphabetic()).find(|w| !w.is_empty()).unwrap_or("");
    let words: Vec<&str> = low.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
    let writes = ["insert", "update", "delete", "drop", "alter", "create", "truncate", "replace", "merge", "grant", "revoke", "attach", "detach", "vacuum", "reindex", "into", "call", "exec", "execute", "set", "lock", "copy", "load", "rename"];
    match first {
        "select" | "with" | "values" | "explain" | "show" | "describe" | "desc" | "table" => !words.iter().any(|w| writes.contains(w)),
        "pragma" => !body.contains('='),
        _ => false,
    }
}

fn q_ident(engine: &str, name: &str) -> String {
    let one = |n: &str| match engine {
        "mysql" | "mariadb" => format!("`{}`", n.replace('`', "``")),
        "sqlserver" => format!("[{}]", n.replace(']', "]]")),
        _ => format!("\"{}\"", n.replace('"', "\"\"")),
    };
    match (engine, name.split_once('.')) {
        ("postgres" | "sqlserver", Some((sch, t))) => format!("{}.{}", one(sch), one(t)),
        _ => one(name),
    }
}

fn q_lit(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn sql_tables(engine: &str) -> String {
    match engine {
        "sqlite" => "SELECT name, type FROM sqlite_master WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' ORDER BY name".into(),
        "postgres" => "SELECT table_schema || '.' || table_name AS name, table_type AS type FROM information_schema.tables WHERE table_schema NOT IN ('pg_catalog','information_schema') ORDER BY 1".into(),
        "sqlserver" => "SELECT TABLE_SCHEMA + '.' + TABLE_NAME AS name, TABLE_TYPE AS type FROM INFORMATION_SCHEMA.TABLES ORDER BY 1".into(),
        _ => "SELECT table_name AS name, table_type AS type FROM information_schema.tables WHERE table_schema = DATABASE() ORDER BY 1".into(),
    }
}

pub fn sql_columns(engine: &str, table: &str) -> String {
    let (sch, t) = table.split_once('.').unwrap_or(("", table));
    match engine {
        "sqlite" => format!("SELECT name, type, CASE \"notnull\" WHEN 1 THEN 'NO' ELSE 'SI' END AS nullable, dflt_value AS predefinito, CASE pk WHEN 0 THEN '' ELSE 'PK' END AS chiave FROM pragma_table_info({})", q_lit(table)),
        "postgres" => format!("SELECT column_name AS name, data_type AS type, is_nullable AS nullable, column_default AS predefinito, '' AS chiave FROM information_schema.columns WHERE table_schema = {} AND table_name = {} ORDER BY ordinal_position", q_lit(if sch.is_empty() { "public" } else { sch }), q_lit(t)),
        "sqlserver" => format!("SELECT COLUMN_NAME AS name, DATA_TYPE AS type, IS_NULLABLE AS nullable, COLUMN_DEFAULT AS predefinito, '' AS chiave FROM INFORMATION_SCHEMA.COLUMNS WHERE TABLE_SCHEMA = {} AND TABLE_NAME = {} ORDER BY ORDINAL_POSITION", q_lit(if sch.is_empty() { "dbo" } else { sch }), q_lit(t)),
        _ => format!("SELECT column_name AS name, column_type AS type, is_nullable AS nullable, column_default AS predefinito, column_key AS chiave FROM information_schema.columns WHERE table_schema = DATABASE() AND table_name = {} ORDER BY ordinal_position", q_lit(table)),
    }
}

pub fn sql_relations(engine: &str) -> String {
    match engine {
        "sqlite" => "SELECT m.name AS tabella, p.\"from\" AS colonna, p.\"table\" AS riferita, p.\"to\" AS colonna_riferita FROM sqlite_master m JOIN pragma_foreign_key_list(m.name) p WHERE m.type = 'table' ORDER BY 1".into(),
        "postgres" => "SELECT kcu.table_schema || '.' || kcu.table_name AS tabella, kcu.column_name AS colonna, ccu.table_schema || '.' || ccu.table_name AS riferita, ccu.column_name AS colonna_riferita FROM information_schema.table_constraints tc JOIN information_schema.key_column_usage kcu ON tc.constraint_name = kcu.constraint_name AND tc.table_schema = kcu.table_schema JOIN information_schema.constraint_column_usage ccu ON ccu.constraint_name = tc.constraint_name AND ccu.table_schema = tc.table_schema WHERE tc.constraint_type = 'FOREIGN KEY' ORDER BY 1".into(),
        "sqlserver" => "SELECT OBJECT_SCHEMA_NAME(f.parent_object_id) + '.' + OBJECT_NAME(f.parent_object_id) AS tabella, COL_NAME(fc.parent_object_id, fc.parent_column_id) AS colonna, OBJECT_SCHEMA_NAME(f.referenced_object_id) + '.' + OBJECT_NAME(f.referenced_object_id) AS riferita, COL_NAME(fc.referenced_object_id, fc.referenced_column_id) AS colonna_riferita FROM sys.foreign_keys f JOIN sys.foreign_key_columns fc ON f.object_id = fc.constraint_object_id ORDER BY 1".into(),
        _ => "SELECT table_name AS tabella, column_name AS colonna, referenced_table_name AS riferita, referenced_column_name AS colonna_riferita FROM information_schema.key_column_usage WHERE table_schema = DATABASE() AND referenced_table_name IS NOT NULL ORDER BY 1".into(),
    }
}

pub fn sql_preview(engine: &str, table: &str, n: usize) -> String {
    let t = q_ident(engine, table);
    if engine == "sqlserver" {
        format!("SELECT TOP {n} * FROM {t}")
    } else {
        format!("SELECT * FROM {t} LIMIT {n}")
    }
}

// ---------------------------------------------------------------- lettura dei risultati

/// CSV (RFC 4180) → righe di campi.
pub fn parse_csv(s: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let (mut row, mut field, mut inq, mut any) = (Vec::new(), String::new(), false, false);
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        any = true;
        if inq {
            if c == '"' {
                if it.peek() == Some(&'"') {
                    field.push('"');
                    it.next();
                } else {
                    inq = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' => inq = true,
                ',' => row.push(std::mem::take(&mut field)),
                '\r' => {}
                '\n' => {
                    row.push(std::mem::take(&mut field));
                    rows.push(std::mem::take(&mut row));
                    any = false;
                }
                _ => field.push(c),
            }
        }
    }
    if any {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Righe «--batch» di mysql: tabulazioni, escape \t \n \\ e NULL.
pub fn parse_mysql_batch(s: &str) -> Table {
    let unesc = |f: &str| -> Option<String> {
        if f == "NULL" {
            return None;
        }
        let mut o = String::new();
        let mut it = f.chars();
        while let Some(c) = it.next() {
            if c == '\\' {
                match it.next() {
                    Some('t') => o.push('\t'),
                    Some('n') => o.push('\n'),
                    Some('0') => o.push('\0'),
                    Some(x) => o.push(x),
                    None => o.push('\\'),
                }
            } else {
                o.push(c);
            }
        }
        Some(o)
    };
    let mut lines = s.lines();
    let cols: Vec<String> = lines.next().map(|h| h.split('\t').map(|x| unesc(x).unwrap_or_default()).collect()).unwrap_or_default();
    let rows = lines.map(|l| l.split('\t').map(unesc).collect()).collect();
    Table { cols, rows, ..Default::default() }
}

fn table_from_csv(s: &str) -> Table {
    let mut r = parse_csv(s);
    if r.is_empty() {
        return Table::default();
    }
    let cols = r.remove(0);
    Table { cols, rows: r.into_iter().map(|x| x.into_iter().map(Some).collect()).collect(), ..Default::default() }
}

/// `sqlcmd -s <US> -W`: intestazione, riga di trattini, righe; NULL scritto «NULL».
pub fn parse_sqlcmd(s: &str) -> Table {
    let mut lines = s.lines().filter(|l| !l.trim().is_empty());
    let Some(h) = lines.next() else { return Table::default() };
    let cols: Vec<String> = h.split('\u{1f}').map(|x| x.trim().to_string()).collect();
    let rows = lines
        .filter(|l| !l.chars().all(|c| c == '-' || c == '\u{1f}'))
        .map(|l| l.split('\u{1f}').map(|x| if x == "NULL" { None } else { Some(x.to_string()) }).collect())
        .collect();
    Table { cols, rows, ..Default::default() }
}

const PY_SQLITE: &str = r#"
import sys, json, sqlite3, urllib.request
db, mode, lim = sys.argv[1], sys.argv[2], int(sys.argv[3])
sql = sys.stdin.read()
con = sqlite3.connect('file:' + urllib.request.pathname2url(db) + '?mode=' + ('ro' if mode == 'ro' else 'rw'), uri=True)
def v(x):
    if x is None: return None
    if isinstance(x, bytes): return "x'" + x.hex() + "'"
    return str(x)
try:
    cur = con.execute(sql)
    cols = [d[0] for d in cur.description] if cur.description else []
    rows, more = [], False
    if cols:
        for i, r in enumerate(cur):
            if lim and i >= lim:
                more = True
                break
            rows.append([v(x) for x in r])
    if mode != 'ro': con.commit()
    print(json.dumps({"cols": cols, "rows": rows, "more": more, "changed": (con.total_changes if mode != 'ro' else None)}))
except Exception as e:
    sys.stderr.write(type(e).__name__ + ': ' + str(e)); sys.exit(2)
"#;

fn python() -> Option<PathBuf> {
    ["python3", "python", "py"].iter().find_map(|n| lonecode_run::find_working(n))
}

/// Il programma con cui si parla con questo tipo di database (se c'è sul computer).
pub fn tool_for(engine: &str) -> Option<(String, PathBuf)> {
    let names: &[&str] = match engine {
        "sqlite" => return python().map(|p| ("python (sqlite3)".to_string(), p)).or_else(|| lonecode_run::find_working("sqlite3").map(|p| ("sqlite3".to_string(), p))),
        "postgres" => &["psql"],
        "mysql" => &["mysql", "mariadb"],
        "mariadb" => &["mariadb", "mysql"],
        "sqlserver" => &["sqlcmd"],
        _ => &[],
    };
    names.iter().find_map(|n| lonecode_run::find_working(n).map(|p| (n.to_string(), p)))
}

fn missing(engine: &str) -> String {
    match engine {
        "sqlite" => "per SQLite serve Python (che contiene il modulo sqlite3) oppure il programma sqlite3".into(),
        "postgres" => "per PostgreSQL serve psql (incluso nell'installazione di PostgreSQL)".into(),
        "mysql" | "mariadb" => "per MySQL/MariaDB serve il programma mysql (o mariadb) del client ufficiale".into(),
        "sqlserver" => "per SQL Server serve sqlcmd (Microsoft)".into(),
        _ => "tipo di database sconosciuto".into(),
    }
}

/// Esegue `sql` sulla connessione. `write` = permesso di modificare (già confermato).
pub fn run_sql(dir: &Path, c: &Conn, sql: &str, write: bool, limit: usize) -> Result<Table, String> {
    check(c)?;
    if sql.trim().is_empty() {
        return Err("scrivi una query".into());
    }
    if sql.len() > 1_000_000 {
        return Err("query troppo lunga".into());
    }
    let (tool, exe) = tool_for(&c.engine).ok_or_else(|| missing(&c.engine))?;
    let mut env = crate::runner::host_env();
    let pw = password(dir, &c.id).map(|x| x.0);
    let mut args: Vec<String> = Vec::new();
    let mut input = sql.to_string();
    let body = sql.trim().trim_end_matches(';').trim();
    let port = |d: &str| if c.port.is_empty() { d.to_string() } else { c.port.clone() };
    match c.engine.as_str() {
        "sqlite" => {
            let f = Path::new(&c.file);
            if !f.is_file() {
                return Err(format!("{}: file del database non trovato", c.file));
            }
            if tool.starts_with("python") {
                args = vec!["-I".into(), "-c".into(), PY_SQLITE.into(), c.file.clone(), (if write { "rw" } else { "ro" }).into(), limit.to_string()];
            } else {
                if !write {
                    args.push("-readonly".into());
                }
                args.extend(["-csv".into(), "-header".into(), "-bail".into(), c.file.clone()]);
            }
        }
        "postgres" => {
            args = ["-X", "-q", "--csv", "-v", "ON_ERROR_STOP=1", "-w"].iter().map(|s| s.to_string()).collect();
            args.extend(["-h".into(), c.host.clone(), "-p".into(), port("5432"), "-U".into(), c.user.clone(), "-d".into(), c.database.clone()]);
            if let Some(p) = &pw {
                env.push(("PGPASSWORD".into(), p.clone()));
            }
            env.push(("PGCONNECT_TIMEOUT".into(), "10".into()));
            if !write {
                input = format!("SET default_transaction_read_only = on;\n{body};\n");
            }
        }
        "mysql" | "mariadb" => {
            args = vec!["--batch".into(), "--connect-timeout=10".into(), "-h".into(), c.host.clone(), "-P".into(), port("3306"), "-u".into(), c.user.clone()];
            if !c.database.is_empty() {
                args.extend(["-D".into(), c.database.clone()]);
            }
            if let Some(p) = &pw {
                env.push(("MYSQL_PWD".into(), p.clone()));
            }
            if !write {
                input = format!("SET SESSION TRANSACTION READ ONLY;\nSTART TRANSACTION READ ONLY;\n{body};\nROLLBACK;\n");
            }
        }
        "sqlserver" => {
            args = vec!["-S".into(), format!("{},{}", c.host, port("1433")), "-b".into(), "-W".into(), "-s".into(), "\u{1f}".into(), "-l".into(), "10".into()];
            if !c.user.is_empty() {
                args.extend(["-U".into(), c.user.clone()]);
            } else {
                args.push("-E".into());
            }
            if !c.database.is_empty() {
                args.extend(["-d".into(), c.database.clone()]);
            }
            if let Some(p) = &pw {
                env.push(("SQLCMDPASSWORD".into(), p.clone()));
            }
            input = format!("SET NOCOUNT ON;\n{}\nGO\n", if write { sql.to_string() } else { format!("BEGIN TRANSACTION;\n{sql}\nROLLBACK;") });
        }
        _ => return Err(missing(&c.engine)),
    }
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let o = lonecode_run::run(
        &exe.to_string_lossy(),
        &a,
        &lonecode_run::RunConfig { timeout: Duration::from_secs(120), max_output: 64 << 20, cwd: None, env, stdin: Some(input.into_bytes()) },
    )
    .map_err(|e| format!("{tool} non si avvia: {e:?}"))?;
    if o.timed_out {
        return Err("la query ha superato 2 minuti ed è stata fermata".into());
    }
    if o.exit_code != Some(0) {
        let e = o.stderr.trim();
        let e = if e.is_empty() { o.stdout.trim() } else { e };
        let e = e.replace("password authentication failed", "password errata").replace("no password supplied", "manca la password (impostala nella connessione)");
        return Err(format!("{tool}: {}", e.lines().take(6).collect::<Vec<_>>().join("\n")));
    }
    let mut t = match c.engine.as_str() {
        "sqlite" if tool.starts_with("python") => {
            let j = json::parse(o.stdout.trim()).map_err(|e| format!("risposta non valida: {e}"))?;
            let cols = j.get("cols").and_then(Json::as_array).unwrap_or(&[]).iter().map(|x| x.as_str().unwrap_or("").to_string()).collect();
            let rows = j.get("rows").and_then(Json::as_array).unwrap_or(&[]).iter().map(|r| r.as_array().unwrap_or(&[]).iter().map(|x| x.as_str().map(str::to_string)).collect()).collect();
            Table { cols, rows, truncated: j.get("more").and_then(Json::as_bool).unwrap_or(false), changed: j.get("changed").and_then(Json::as_f64).map(|n| n as i64) }
        }
        "sqlite" | "postgres" => table_from_csv(&o.stdout),
        "mysql" | "mariadb" => parse_mysql_batch(&o.stdout),
        _ => parse_sqlcmd(&o.stdout),
    };
    if limit > 0 && t.rows.len() > limit {
        t.rows.truncate(limit);
        t.truncated = true;
    }
    Ok(t)
}

pub fn table_json(t: &Table) -> String {
    let cell = |x: &Option<String>| x.as_deref().map_or("null".to_string(), json_str);
    format!(
        r#"{{"cols":[{}],"rows":[{}],"truncated":{},"changed":{}}}"#,
        t.cols.iter().map(|c| json_str(c)).collect::<Vec<_>>().join(","),
        t.rows.iter().map(|r| format!("[{}]", r.iter().map(cell).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(","),
        t.truncated,
        t.changed.map_or("null".to_string(), |n| n.to_string())
    )
}

pub fn to_csv(t: &Table) -> String {
    let f = |s: &str| if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
    let mut o = t.cols.iter().map(|c| f(c)).collect::<Vec<_>>().join(",") + "\r\n";
    for r in &t.rows {
        o += &(r.iter().map(|x| x.as_deref().map(f).unwrap_or_default()).collect::<Vec<_>>().join(",") + "\r\n");
    }
    o
}

pub fn to_json(t: &Table) -> String {
    let rows: Vec<String> = t
        .rows
        .iter()
        .map(|r| format!("  {{{}}}", t.cols.iter().zip(r).map(|(c, v)| format!("{}: {}", json_str(c), v.as_deref().map_or("null".into(), json_str))).collect::<Vec<_>>().join(", ")))
        .collect();
    format!("[\n{}\n]\n", rows.join(",\n"))
}

// ---------------------------------------------------------------- API

fn conn_of(dir: &Path, p: &Params) -> Result<Conn, String> {
    let id = p.get("conn").map(String::as_str).unwrap_or("");
    load(dir).into_iter().find(|c| c.id == id).ok_or_else(|| "connessione non trovata".to_string())
}

pub fn api(name: &str, p: &Params) -> Option<Res> {
    if !name.starts_with("db_") {
        return None;
    }
    let arg = |k: &str| p.get(k).map(String::as_str).unwrap_or("");
    let r: Result<String, String> = (|| {
        let dir = cfg_dir()?;
        match name {
            "db_list" => {
                let l: Vec<String> = load(&dir)
                    .iter()
                    .map(|c| {
                        let pw = password(&dir, &c.id).map_or("none", |x| x.1);
                        let tool = tool_for(&c.engine).map(|t| t.0).unwrap_or_default();
                        format!(r#"{{"conn":{},"password":{},"tool":{}}}"#, conn_json(c), json_str(pw), json_str(&tool))
                    })
                    .collect();
                let engines: Vec<String> = ENGINES.iter().map(|(id, n)| format!(r#"{{"id":{},"name":{},"tool":{},"missing":{}}}"#, json_str(id), json_str(n), json_str(&tool_for(id).map(|t| t.0).unwrap_or_default()), json_str(&missing(id)))).collect();
                Ok(format!(r#"{{"conns":[{}],"engines":[{}],"can_save":{}}}"#, l.join(","), engines.join(","), crate::ai::CAN_SAVE))
            }
            "db_save" => {
                let c = Conn { id: arg("id").into(), name: arg("name").trim().into(), engine: arg("engine").into(), file: arg("file").trim().into(), host: arg("host").trim().into(), port: arg("port").trim().into(), user: arg("user").trim().into(), database: arg("database").trim().into() };
                check(&c)?;
                let mut l = load(&dir);
                l.retain(|x| x.id != c.id);
                l.push(c);
                save_all(&dir, &l)?;
                Ok("\"salvata\"".into())
            }
            "db_delete" => {
                if arg("confirm") != "1" {
                    return Err("serve la conferma per togliere la connessione".into());
                }
                let id = arg("conn");
                let mut l = load(&dir);
                l.retain(|x| x.id != id);
                save_all(&dir, &l)?;
                pw_clear(&dir, id)?;
                Ok("\"tolta (il database non è stato toccato)\"".into())
            }
            "db_pw_set" => pw_set(&dir, arg("conn"), arg("password"), arg("where")).map(|t| json_str(&t)),
            "db_pw_clear" => pw_clear(&dir, arg("conn")).map(|_| "\"password tolta\"".into()),
            "db_tables" => {
                let c = conn_of(&dir, p)?;
                run_sql(&dir, &c, &sql_tables(&c.engine), false, 5000).map(|t| table_json(&t))
            }
            "db_columns" => {
                let c = conn_of(&dir, p)?;
                run_sql(&dir, &c, &sql_columns(&c.engine, arg("table")), false, 5000).map(|t| table_json(&t))
            }
            "db_relations" => {
                let c = conn_of(&dir, p)?;
                run_sql(&dir, &c, &sql_relations(&c.engine), false, 5000).map(|t| table_json(&t))
            }
            "db_preview" => {
                let c = conn_of(&dir, p)?;
                run_sql(&dir, &c, &sql_preview(&c.engine, arg("table"), 200), false, 200).map(|t| table_json(&t))
            }
            "db_query" => {
                let c = conn_of(&dir, p)?;
                let sql = arg("sql");
                let ro = is_read_only(sql);
                if !ro && arg("confirm") != "1" {
                    return Err("CONFERMA: questa query può modificare il database".into());
                }
                let lim = arg("limit").parse().unwrap_or(1000).clamp(1, 100_000);
                run_sql(&dir, &c, sql, !ro, lim).map(|t| format!(r#"{{"readonly":{ro},"table":{}}}"#, table_json(&t)))
            }
            "db_export" => {
                let c = conn_of(&dir, p)?;
                let sql = arg("sql");
                if !is_read_only(sql) {
                    return Err("si esportano solo i risultati di una query di lettura (SELECT)".into());
                }
                let t = run_sql(&dir, &c, sql, false, 1_000_000)?;
                let (data, ext) = if arg("format") == "json" { (to_json(&t), "json") } else { (to_csv(&t), "csv") };
                let name = format!("{}.{ext}", arg("name").trim().trim_end_matches(&format!(".{ext}")));
                let path = crate::devtools::save_new(Path::new(arg("dir")), &name, data.as_bytes())?;
                Ok(format!(r#"{{"path":{},"rows":{},"truncated":{}}}"#, json_str(&path.display().to_string()), t.rows.len(), t.truncated))
            }
            _ => Err(format!("{name}: sconosciuto")),
        }
    })();
    Some(r.map(|text| Reply { text }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_only_detection() {
        for s in ["SELECT * FROM t", "select a from t where b = 'drop table x';", "WITH x AS (SELECT 1) SELECT * FROM x", "pragma table_info('t')", "-- commento\nSELECT 1", "EXPLAIN SELECT 1", "show tables"] {
            assert!(is_read_only(s), "{s}");
        }
        for s in ["DELETE FROM t", "SELECT 1; DROP TABLE t", "WITH x AS (SELECT 1) DELETE FROM t", "update t set a=1", "pragma journal_mode = wal", "SELECT * INTO nuova FROM t", "", "CREATE TABLE t(a)", "select pg_sleep(1); select 1"] {
            assert!(!is_read_only(s), "{s}");
        }
    }

    #[test]
    fn quoting_parsing_and_checks() {
        assert_eq!(q_ident("postgres", "public.t\"x"), "\"public\".\"t\"\"x\"");
        assert_eq!(q_ident("mysql", "a`b"), "`a``b`");
        assert_eq!(q_ident("sqlserver", "dbo.a]b"), "[dbo].[a]]b]");
        assert_eq!(q_ident("sqlite", "a.b"), "\"a.b\"");
        assert!(sql_columns("sqlite", "x'); DROP TABLE t; --").contains("'x''); DROP TABLE t; --'"));
        assert_eq!(parse_csv("a,b\n1,\"x,\"\"y\"\"\nz\"\n"), vec![vec!["a", "b"], vec!["1", "x,\"y\"\nz"]]);
        let m = parse_mysql_batch("id\tnome\n1\tAda\\tB\n2\tNULL\n");
        assert_eq!(m.cols, vec!["id", "nome"]);
        assert_eq!(m.rows[0][1].as_deref(), Some("Ada\tB"));
        assert_eq!(m.rows[1][1], None);
        let s = parse_sqlcmd("id\u{1f}nome\n--\u{1f}----\n1\u{1f}Ada\n2\u{1f}NULL\n");
        assert_eq!((s.cols.len(), s.rows.len(), s.rows[1][1].clone()), (2, 2, None));
        let ok = Conn { id: "c1".into(), name: "Prova".into(), engine: "postgres".into(), host: "localhost".into(), port: "5432".into(), user: "u".into(), database: "d".into(), ..Default::default() };
        assert!(check(&ok).is_ok());
        assert!(check(&Conn { host: "-oProxyCommand=x".into(), ..ok.clone() }).is_err());
        assert!(check(&Conn { database: "d;drop".into(), ..ok.clone() }).is_err());
        assert!(check(&Conn { port: "99999".into(), ..ok.clone() }).is_err());
        assert!(check(&Conn { engine: "oracle".into(), ..ok }).is_err());
        let t = Table { cols: vec!["a".into(), "b".into()], rows: vec![vec![Some("1".into()), None], vec![Some("x,y".into()), Some("z".into())]], ..Default::default() };
        assert_eq!(to_csv(&t), "a,b\r\n1,\r\n\"x,y\",z\r\n");
        assert!(to_json(&t).contains("\"b\": null"));
    }

    fn conn(file: &Path) -> Conn {
        Conn { id: "t1".into(), name: "prova".into(), engine: "sqlite".into(), file: file.display().to_string(), ..Default::default() }
    }

    #[test]
    fn real_sqlite_tables_columns_relations_query_readonly_and_export() {
        if tool_for("sqlite").is_none() {
            return;
        }
        let d = std::env::temp_dir().join(format!("lc_dbx_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let db = d.join("negozio è.db");
        std::fs::write(&db, b"").unwrap();
        let c = conn(&db);
        // creazione dati: comando di scrittura
        for s in ["CREATE TABLE clienti(id INTEGER PRIMARY KEY, nome TEXT NOT NULL)", "CREATE TABLE ordini(id INTEGER PRIMARY KEY, cliente INTEGER REFERENCES clienti(id), totale REAL)", "INSERT INTO clienti(nome) VALUES ('Ada'), ('Bruno, \"B\"')", "INSERT INTO ordini(cliente, totale) VALUES (1, 9.5), (2, NULL)"] {
            run_sql(&d, &c, s, true, 0).unwrap();
        }
        let t = run_sql(&d, &c, &sql_tables("sqlite"), false, 100).unwrap();
        assert_eq!(t.rows.iter().map(|r| r[0].clone().unwrap()).collect::<Vec<_>>(), vec!["clienti", "ordini"]);
        let col = run_sql(&d, &c, &sql_columns("sqlite", "clienti"), false, 100).unwrap();
        assert_eq!(col.rows[0][4].as_deref(), Some("PK"));
        assert_eq!(col.rows[1][2].as_deref(), Some("NO"));
        let rel = run_sql(&d, &c, &sql_relations("sqlite"), false, 100).unwrap();
        assert_eq!(rel.rows[0].iter().map(|x| x.clone().unwrap()).collect::<Vec<_>>(), vec!["ordini", "cliente", "clienti", "id"]);
        let q = run_sql(&d, &c, "SELECT c.nome, o.totale FROM ordini o JOIN clienti c ON c.id = o.cliente ORDER BY o.id", false, 1).unwrap();
        assert_eq!((q.rows.len(), q.truncated), (1, true));
        let q = run_sql(&d, &c, &sql_preview("sqlite", "ordini", 10), false, 10).unwrap();
        assert_eq!(q.rows[1][2], None, "NULL resta NULL");
        // in sola lettura il database rifiuta le modifiche anche se la query le contiene
        assert!(run_sql(&d, &c, "DELETE FROM clienti", false, 0).is_err());
        assert_eq!(run_sql(&d, &c, "SELECT count(*) FROM clienti", false, 0).unwrap().rows[0][0].as_deref(), Some("2"));
        // errore SQL spiegato, file mancante
        assert!(run_sql(&d, &c, "SELECT * FROM nessuna", false, 0).unwrap_err().contains("no such table"));
        assert!(run_sql(&d, &conn(&d.join("manca.db")), "SELECT 1", false, 0).is_err());
        let all = run_sql(&d, &c, "SELECT * FROM clienti", false, 0).unwrap();
        assert!(to_csv(&all).contains("\"Bruno, \"\"B\"\"\""));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// PostgreSQL vero, se c'è un server di prova: LC_TEST_PG="host port utente database password".
    #[test]
    fn real_postgres_if_available() {
        let Ok(v) = std::env::var("LC_TEST_PG") else { return };
        let p: Vec<&str> = v.split_whitespace().collect();
        if p.len() < 5 || tool_for("postgres").is_none() {
            return;
        }
        let d = std::env::temp_dir().join(format!("lc_dbx_pg_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let c = Conn { id: "pg1".into(), name: "pg".into(), engine: "postgres".into(), host: p[0].into(), port: p[1].into(), user: p[2].into(), database: p[3].into(), ..Default::default() };
        pw_set(&d, "pg1", p[4], "session").unwrap();
        run_sql(&d, &c, "DROP TABLE IF EXISTS lc_prova_b; DROP TABLE IF EXISTS lc_prova_a; CREATE TABLE lc_prova_a(id int primary key, nome text); CREATE TABLE lc_prova_b(id int, a int references lc_prova_a(id)); INSERT INTO lc_prova_a VALUES (1, 'x,\"y\"'), (2, NULL);", true, 0).unwrap();
        let t = run_sql(&d, &c, &sql_tables("postgres"), false, 100).unwrap();
        assert!(t.rows.iter().any(|r| r[0].as_deref() == Some("public.lc_prova_a")), "{t:?}");
        let col = run_sql(&d, &c, &sql_columns("postgres", "public.lc_prova_a"), false, 100).unwrap();
        assert_eq!(col.rows.len(), 2);
        let rel = run_sql(&d, &c, &sql_relations("postgres"), false, 100).unwrap();
        assert!(rel.rows.iter().any(|r| r[0].as_deref() == Some("public.lc_prova_b")), "{rel:?}");
        let q = run_sql(&d, &c, "SELECT nome FROM lc_prova_a ORDER BY id", false, 0).unwrap();
        assert_eq!(q.rows[0][0].as_deref(), Some("x,\"y\""));
        assert!(run_sql(&d, &c, "DELETE FROM lc_prova_a", false, 0).unwrap_err().contains("read-only"), "sola lettura imposta dal server");
        run_sql(&d, &c, "DROP TABLE lc_prova_b; DROP TABLE lc_prova_a;", true, 0).unwrap();
        pw_clear(&d, "pg1").unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}
