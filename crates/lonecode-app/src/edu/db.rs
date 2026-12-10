//! Dati di Education: docenti, studenti, classi, compiti, consegne, correzioni,
//! comunicazioni, attività e registro. Un solo file JSON (`edu.json`) nella cartella
//! dei dati del server, scritto in modo atomico, con copie di sicurezza e numero di
//! versione dello schema (le migrazioni partono da una copia).
//!
//! Tutte le autorizzazioni si controllano qui (backend): l'interfaccia non decide nulla.

use super::crypto::{self, PBKDF2_ITER};
use crate::json::{self, Json};
use crate::server::json_str;
use std::path::{Path, PathBuf};

pub const SCHEMA: u32 = 1;
const SESSION_DAYS: u64 = 30;
const MAX_FAILED: u32 = 5;
const LOCK_MS: u64 = 60_000;
const ONLINE_MS: u64 = 60_000;
const MAX_CODE: usize = 200 * 1024;
const MAX_TEXT: usize = 4000;
const MAX_BACKUPS: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Teacher,
    Student,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Role::Admin => "admin",
            Role::Teacher => "teacher",
            Role::Student => "student",
        }
    }
    fn parse(s: &str) -> Role {
        match s {
            "admin" => Role::Admin,
            "teacher" => Role::Teacher,
            _ => Role::Student,
        }
    }
    pub fn is_teacher(self) -> bool {
        matches!(self, Role::Admin | Role::Teacher)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct User {
    pub id: u64,
    pub user: String,
    pub name: String,
    pub role: Role,
    /// "active", "pending" (docente in attesa di autorizzazione), "disabled"
    pub status: String,
    pub salt: String,
    pub hash: String,
    pub iter: u32,
    pub rsalt: String,
    pub rhash: String,
    pub must_change: bool,
    pub created: u64,
    pub failed: u32,
    pub locked_until: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub th: String,
    pub user: u64,
    pub created: u64,
    pub last: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Class {
    pub id: u64,
    pub name: String,
    pub teachers: Vec<u64>,
    pub students: Vec<u64>,
    pub archived: bool,
    pub created: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assignment {
    pub id: u64,
    pub class: u64,
    pub title: String,
    /// raccolta del Laboratorio (`.lclab.json`), soluzioni comprese: allo studente arriva senza
    pub lab: String,
    pub due: u64,
    pub created: u64,
    pub by: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Submission {
    pub id: u64,
    pub assignment: u64,
    pub exercise: u64,
    pub student: u64,
    pub code: String,
    pub ext: String,
    pub time: u64,
    pub passed: u64,
    pub total: u64,
    pub grade: Option<f64>,
    pub comment: String,
    pub graded_by: u64,
    pub graded_at: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub id: u64,
    pub class: u64,
    pub from: u64,
    /// 0 = tutta la classe (dal docente) o tutti i docenti della classe (dallo studente)
    pub to: u64,
    pub text: String,
    pub time: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Activity {
    pub user: u64,
    pub last_seen: u64,
    pub state: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LogEntry {
    pub time: u64,
    pub user: u64,
    pub class: u64,
    pub action: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Db {
    pub schema: u32,
    pub next_id: u64,
    pub users: Vec<User>,
    pub sessions: Vec<Session>,
    pub classes: Vec<Class>,
    pub assignments: Vec<Assignment>,
    pub submissions: Vec<Submission>,
    pub messages: Vec<Message>,
    pub activity: Vec<Activity>,
    pub log: Vec<LogEntry>,
    /// identificativi delle richieste già eseguite (una consegna rimandata non si duplica)
    pub done_req: Vec<String>,
    /// iterazioni PBKDF2 (più basse solo nei test)
    pub iter: u32,
}

pub fn now() -> u64 {
    crate::store::now_ms() as u64
}

// ------------------------------------------------------------ JSON

fn s(j: &Json, k: &str) -> String {
    j.get(k).and_then(Json::as_str).unwrap_or("").to_string()
}
fn n(j: &Json, k: &str) -> u64 {
    j.get(k)
        .and_then(Json::as_f64)
        .filter(|x| *x >= 0.0)
        .unwrap_or(0.0) as u64
}
fn b(j: &Json, k: &str) -> bool {
    j.get(k).and_then(Json::as_bool).unwrap_or(false)
}
fn ids(j: &Json, k: &str) -> Vec<u64> {
    j.get(k)
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .filter_map(Json::as_f64)
        .map(|x| x as u64)
        .collect()
}
fn arr<'a>(j: &'a Json, k: &str) -> &'a [Json] {
    j.get(k).and_then(Json::as_array).unwrap_or(&[])
}
fn ids_json(v: &[u64]) -> String {
    format!(
        "[{}]",
        v.iter().map(u64::to_string).collect::<Vec<_>>().join(",")
    )
}

impl Db {
    pub fn new() -> Db {
        Db {
            schema: SCHEMA,
            next_id: 1,
            iter: PBKDF2_ITER,
            ..Default::default()
        }
    }

    pub fn from_json(text: &str) -> Result<Db, String> {
        let j = json::parse(text)?;
        let schema = n(&j, "schema") as u32;
        if schema == 0 || schema > SCHEMA {
            return Err(format!(
                "dati di Education di una versione più nuova o sconosciuta (schema {schema})"
            ));
        }
        let mut d = Db::new();
        d.schema = schema;
        d.next_id = n(&j, "next_id").max(1);
        d.users = arr(&j, "users")
            .iter()
            .map(|u| User {
                id: n(u, "id"),
                user: s(u, "user"),
                name: s(u, "name"),
                role: Role::parse(&s(u, "role")),
                status: s(u, "status"),
                salt: s(u, "salt"),
                hash: s(u, "hash"),
                iter: (n(u, "iter") as u32).max(1),
                rsalt: s(u, "rsalt"),
                rhash: s(u, "rhash"),
                must_change: b(u, "must_change"),
                created: n(u, "created"),
                failed: n(u, "failed") as u32,
                locked_until: n(u, "locked_until"),
            })
            .collect();
        d.sessions = arr(&j, "sessions")
            .iter()
            .map(|x| Session {
                th: s(x, "th"),
                user: n(x, "user"),
                created: n(x, "created"),
                last: n(x, "last"),
            })
            .collect();
        d.classes = arr(&j, "classes")
            .iter()
            .map(|x| Class {
                id: n(x, "id"),
                name: s(x, "name"),
                teachers: ids(x, "teachers"),
                students: ids(x, "students"),
                archived: b(x, "archived"),
                created: n(x, "created"),
            })
            .collect();
        d.assignments = arr(&j, "assignments")
            .iter()
            .map(|x| Assignment {
                id: n(x, "id"),
                class: n(x, "class"),
                title: s(x, "title"),
                lab: s(x, "lab"),
                due: n(x, "due"),
                created: n(x, "created"),
                by: n(x, "by"),
            })
            .collect();
        d.submissions = arr(&j, "submissions")
            .iter()
            .map(|x| Submission {
                id: n(x, "id"),
                assignment: n(x, "assignment"),
                exercise: n(x, "exercise"),
                student: n(x, "student"),
                code: s(x, "code"),
                ext: s(x, "ext"),
                time: n(x, "time"),
                passed: n(x, "passed"),
                total: n(x, "total"),
                grade: x.get("grade").and_then(Json::as_f64),
                comment: s(x, "comment"),
                graded_by: n(x, "graded_by"),
                graded_at: n(x, "graded_at"),
            })
            .collect();
        d.messages = arr(&j, "messages")
            .iter()
            .map(|x| Message {
                id: n(x, "id"),
                class: n(x, "class"),
                from: n(x, "from"),
                to: n(x, "to"),
                text: s(x, "text"),
                time: n(x, "time"),
            })
            .collect();
        d.activity = arr(&j, "activity")
            .iter()
            .map(|x| Activity {
                user: n(x, "user"),
                last_seen: n(x, "last_seen"),
                state: s(x, "state"),
                detail: s(x, "detail"),
            })
            .collect();
        d.log = arr(&j, "log")
            .iter()
            .map(|x| LogEntry {
                time: n(x, "time"),
                user: n(x, "user"),
                class: n(x, "class"),
                action: s(x, "action"),
                detail: s(x, "detail"),
            })
            .collect();
        d.done_req = arr(&j, "done_req")
            .iter()
            .filter_map(|x| x.as_str().map(String::from))
            .collect();
        // migrazioni future: if d.schema < 2 { … } (dopo una copia di sicurezza, vedi `load`)
        d.schema = SCHEMA;
        Ok(d)
    }

    pub fn to_json(&self) -> String {
        let users: Vec<String> = self.users.iter().map(|u| format!(
            r#"{{"id":{},"user":{},"name":{},"role":"{}","status":{},"salt":"{}","hash":"{}","iter":{},"rsalt":"{}","rhash":"{}","must_change":{},"created":{},"failed":{},"locked_until":{}}}"#,
            u.id, json_str(&u.user), json_str(&u.name), u.role.as_str(), json_str(&u.status), u.salt, u.hash, u.iter, u.rsalt, u.rhash, u.must_change, u.created, u.failed, u.locked_until)).collect();
        let sessions: Vec<String> = self
            .sessions
            .iter()
            .map(|x| {
                format!(
                    r#"{{"th":"{}","user":{},"created":{},"last":{}}}"#,
                    x.th, x.user, x.created, x.last
                )
            })
            .collect();
        let classes: Vec<String> = self.classes.iter().map(|c| format!(
            r#"{{"id":{},"name":{},"teachers":{},"students":{},"archived":{},"created":{}}}"#,
            c.id, json_str(&c.name), ids_json(&c.teachers), ids_json(&c.students), c.archived, c.created)).collect();
        let assignments: Vec<String> = self
            .assignments
            .iter()
            .map(|a| {
                format!(
                    r#"{{"id":{},"class":{},"title":{},"lab":{},"due":{},"created":{},"by":{}}}"#,
                    a.id,
                    a.class,
                    json_str(&a.title),
                    json_str(&a.lab),
                    a.due,
                    a.created,
                    a.by
                )
            })
            .collect();
        let subs: Vec<String> = self.submissions.iter().map(|x| format!(
            r#"{{"id":{},"assignment":{},"exercise":{},"student":{},"code":{},"ext":{},"time":{},"passed":{},"total":{},"grade":{},"comment":{},"graded_by":{},"graded_at":{}}}"#,
            x.id, x.assignment, x.exercise, x.student, json_str(&x.code), json_str(&x.ext), x.time, x.passed, x.total,
            x.grade.map(|g| g.to_string()).unwrap_or_else(|| "null".into()), json_str(&x.comment), x.graded_by, x.graded_at)).collect();
        let msgs: Vec<String> = self
            .messages
            .iter()
            .map(|m| {
                format!(
                    r#"{{"id":{},"class":{},"from":{},"to":{},"text":{},"time":{}}}"#,
                    m.id,
                    m.class,
                    m.from,
                    m.to,
                    json_str(&m.text),
                    m.time
                )
            })
            .collect();
        let act: Vec<String> = self
            .activity
            .iter()
            .map(|a| {
                format!(
                    r#"{{"user":{},"last_seen":{},"state":{},"detail":{}}}"#,
                    a.user,
                    a.last_seen,
                    json_str(&a.state),
                    json_str(&a.detail)
                )
            })
            .collect();
        let log: Vec<String> = self
            .log
            .iter()
            .map(|l| {
                format!(
                    r#"{{"time":{},"user":{},"class":{},"action":{},"detail":{}}}"#,
                    l.time,
                    l.user,
                    l.class,
                    json_str(&l.action),
                    json_str(&l.detail)
                )
            })
            .collect();
        let done: Vec<String> = self.done_req.iter().map(|x| json_str(x)).collect();
        format!(
            "{{\"schema\":{},\"next_id\":{},\n\"users\":[{}],\n\"sessions\":[{}],\n\"classes\":[{}],\n\"assignments\":[{}],\n\"submissions\":[{}],\n\"messages\":[{}],\n\"activity\":[{}],\n\"log\":[{}],\n\"done_req\":[{}]}}\n",
            self.schema, self.next_id, users.join(",\n"), sessions.join(",\n"), classes.join(",\n"), assignments.join(",\n"),
            subs.join(",\n"), msgs.join(",\n"), act.join(",\n"), log.join(",\n"), done.join(",")
        )
    }

    fn id(&mut self) -> u64 {
        let i = self.next_id;
        self.next_id += 1;
        i
    }
}

// ------------------------------------------------------------ file, copie, recupero

pub fn db_file(dir: &Path) -> PathBuf {
    dir.join("edu.json")
}

/// Rende il file leggibile solo dal proprietario (su Windows la cartella dei dati è già privata).
fn protect(p: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = p;
}

fn backups(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir.join("copie"))
        .map(|r| {
            r.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|e| e == "json"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// Copia di sicurezza del file attuale (una al giorno, più una prima di ogni migrazione).
pub fn backup(dir: &Path, reason: &str) -> Result<(), String> {
    let f = db_file(dir);
    if !f.is_file() {
        return Ok(());
    }
    let d = dir.join("copie");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let name = format!("edu-{:013}-{reason}.json", now());
    let t = d.join(name);
    std::fs::copy(&f, &t).map_err(|e| e.to_string())?;
    protect(&t);
    let all = backups(dir);
    if all.len() > MAX_BACKUPS {
        for p in &all[..all.len() - MAX_BACKUPS] {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(())
}

/// Carica i dati. Se il file è danneggiato lo mette da parte e riparte dall'ultima copia buona:
/// gli account e i dati didattici non si perdono per un'interruzione durante il salvataggio.
pub fn load(dir: &Path) -> Result<(Db, Vec<String>), String> {
    let f = db_file(dir);
    let mut notes = Vec::new();
    if !f.is_file() {
        return Ok((Db::new(), notes));
    }
    let text = std::fs::read_to_string(&f).map_err(|e| e.to_string())?;
    match Db::from_json(&text) {
        Ok(d) => {
            let j = json::parse(&text).ok();
            let old = j.as_ref().map(|j| n(j, "schema") as u32).unwrap_or(SCHEMA);
            if old < SCHEMA {
                backup(dir, &format!("prima-della-migrazione-{old}"))?;
                notes.push(format!("dati aggiornati dallo schema {old} allo schema {SCHEMA} (copia di sicurezza salvata)"));
            }
            Ok((d, notes))
        }
        Err(e) if e.contains("versione più nuova") => Err(e),
        Err(e) => {
            let bad = dir.join(format!("edu-danneggiato-{}.json", now()));
            let _ = std::fs::rename(&f, &bad);
            for p in backups(dir).iter().rev() {
                if let Ok(t) = std::fs::read_to_string(p) {
                    if let Ok(d) = Db::from_json(&t) {
                        notes.push(format!(
                            "il file dei dati era danneggiato ({e}): ripristinata la copia {}",
                            p.display()
                        ));
                        return Ok((d, notes));
                    }
                }
            }
            Err(format!("il file dei dati di Education è danneggiato ({e}) e non c'è una copia valida; il file è stato messo da parte in {}", bad.display()))
        }
    }
}

pub fn save(dir: &Path, d: &Db) -> Result<(), String> {
    let f = db_file(dir);
    // una copia al giorno
    let today = now() / 86_400_000;
    let last = backups(dir)
        .last()
        .and_then(|p| p.file_name()?.to_str()?.get(4..17)?.parse::<u64>().ok())
        .map(|t| t / 86_400_000);
    if f.is_file() && last != Some(today) {
        backup(dir, "giornaliera")?;
    }
    crate::store::write_atomic(&f, d.to_json().as_bytes())?;
    protect(&f);
    Ok(())
}

// ------------------------------------------------------------ autorizzazioni e azioni

pub type P = std::collections::HashMap<String, String>;

fn arg<'a>(p: &'a P, k: &str) -> Result<&'a str, String> {
    p.get(k)
        .map(|v| v.trim())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| format!("manca il campo «{k}»"))
}
fn num(p: &P, k: &str) -> Result<u64, String> {
    arg(p, k)?.parse().map_err(|_| format!("«{k}» non valido"))
}
fn opt<'a>(p: &'a P, k: &str) -> &'a str {
    p.get(k).map(String::as_str).unwrap_or("")
}

fn valid_user(u: &str) -> Result<String, String> {
    let u = u.trim().to_lowercase();
    if u.len() < 3
        || u.len() > 40
        || !u
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    {
        return Err("nome utente: da 3 a 40 caratteri tra lettere, numeri, punto, trattino e trattino basso".into());
    }
    Ok(u)
}

fn valid_password(pw: &str) -> Result<(), String> {
    if pw.chars().count() < 8 {
        return Err("la password deve avere almeno 8 caratteri".into());
    }
    if pw.chars().count() > 200 {
        return Err("password troppo lunga".into());
    }
    if !pw.chars().any(|c| c.is_alphabetic()) || !pw.chars().any(|c| !c.is_alphabetic()) {
        return Err("la password deve contenere lettere e almeno un numero o un simbolo".into());
    }
    Ok(())
}

fn clean_text(t: &str, max: usize, what: &str) -> Result<String, String> {
    let t = t.trim();
    if t.is_empty() {
        return Err(format!("{what} vuoto"));
    }
    if t.chars().count() > max {
        return Err(format!("{what} troppo lungo (al massimo {max} caratteri)"));
    }
    Ok(t.to_string())
}

/// Chi fa la richiesta (dal token di sessione).
#[derive(Debug, Clone)]
pub struct Who {
    pub id: u64,
    pub role: Role,
    pub name: String,
}

impl Db {
    fn user(&self, id: u64) -> Option<&User> {
        self.users.iter().find(|u| u.id == id)
    }
    fn user_mut(&mut self, id: u64) -> Option<&mut User> {
        self.users.iter_mut().find(|u| u.id == id)
    }
    fn name_of(&self, id: u64) -> String {
        self.user(id)
            .map(|u| u.name.clone())
            .unwrap_or_else(|| format!("#{id}"))
    }
    fn logit(&mut self, who: u64, class: u64, action: &str, detail: String) {
        self.log.push(LogEntry {
            time: now(),
            user: who,
            class,
            action: action.into(),
            detail,
        });
        if self.log.len() > 20_000 {
            self.log.drain(..self.log.len() - 20_000);
        }
    }

    fn new_session(&mut self, user: u64) -> Result<String, String> {
        let token = crypto::random_hex(32)?;
        let t = now();
        self.sessions.push(Session {
            th: crypto::token_hash(&token),
            user,
            created: t,
            last: t,
        });
        Ok(token)
    }

    /// Controlla il token: sessione esistente, non scaduta, account attivo.
    pub fn who(&mut self, token: &str) -> Result<Who, String> {
        let th = crypto::token_hash(token);
        let t = now();
        self.sessions
            .retain(|s| t.saturating_sub(s.last) < SESSION_DAYS * 86_400_000);
        let s = self
            .sessions
            .iter_mut()
            .find(|s| crypto::ct_eq(s.th.as_bytes(), th.as_bytes()))
            .ok_or("sessione scaduta o non valida: accedi di nuovo")?;
        s.last = t;
        let uid = s.user;
        let u = self.user(uid).ok_or("account inesistente")?;
        if u.status != "active" {
            return Err(if u.status == "pending" {
                "account in attesa di autorizzazione da parte dell'amministratore".into()
            } else {
                "account disattivato".into()
            });
        }
        Ok(Who {
            id: uid,
            role: u.role,
            name: u.name.clone(),
        })
    }

    fn class_of_teacher(&self, w: &Who, cid: u64) -> Result<usize, String> {
        let i = self
            .classes
            .iter()
            .position(|c| c.id == cid)
            .ok_or("classe inesistente")?;
        if w.role == Role::Admin || self.classes[i].teachers.contains(&w.id) {
            Ok(i)
        } else {
            Err("non sei un docente di questa classe".into())
        }
    }
    fn class_of_student(&self, w: &Who, cid: u64) -> Result<usize, String> {
        let i = self
            .classes
            .iter()
            .position(|c| c.id == cid && !c.archived)
            .ok_or("classe inesistente")?;
        if self.classes[i].students.contains(&w.id) {
            Ok(i)
        } else {
            Err("non fai parte di questa classe".into())
        }
    }
    fn teacher(w: &Who) -> Result<(), String> {
        if w.role.is_teacher() {
            Ok(())
        } else {
            Err("operazione riservata ai docenti".into())
        }
    }
    fn admin(w: &Who) -> Result<(), String> {
        if w.role == Role::Admin {
            Ok(())
        } else {
            Err("operazione riservata all'amministratore".into())
        }
    }

    fn user_json(&self, u: &User) -> String {
        let act = self.activity.iter().find(|a| a.user == u.id);
        format!(
            r#"{{"id":{},"user":{},"name":{},"role":"{}","status":{},"must_change":{},"online":{},"state":{},"detail":{},"last_seen":{}}}"#,
            u.id,
            json_str(&u.user),
            json_str(&u.name),
            u.role.as_str(),
            json_str(&u.status),
            u.must_change,
            act.is_some_and(|a| now().saturating_sub(a.last_seen) < ONLINE_MS),
            json_str(act.map(|a| a.state.as_str()).unwrap_or("")),
            json_str(act.map(|a| a.detail.as_str()).unwrap_or("")),
            act.map(|a| a.last_seen).unwrap_or(0)
        )
    }

    fn class_json(&self, c: &Class, w: &Who) -> String {
        let names = |v: &[u64]| -> String {
            format!(
                "[{}]",
                v.iter()
                    .filter_map(|i| self.user(*i))
                    .map(|u| self.user_json(u))
                    .collect::<Vec<_>>()
                    .join(",")
            )
        };
        let students = if w.role.is_teacher() {
            names(&c.students)
        } else {
            "[]".into()
        };
        format!(
            r#"{{"id":{},"name":{},"archived":{},"teachers":{},"students":{},"n_students":{}}}"#,
            c.id,
            json_str(&c.name),
            c.archived,
            names(&c.teachers),
            students,
            c.students.len()
        )
    }

    fn temp_password() -> Result<String, String> {
        // facile da dettare: gruppi di lettere e numeri
        crypto::readable_code(3)
    }

    fn set_password(&mut self, id: u64, pw: &str, must_change: bool) -> Result<(), String> {
        let iter = self.iter;
        let (salt, hash) = crypto::hash_password(pw, iter)?;
        let u = self.user_mut(id).ok_or("account inesistente")?;
        u.salt = salt;
        u.hash = hash;
        u.iter = iter;
        u.must_change = must_change;
        u.failed = 0;
        u.locked_until = 0;
        Ok(())
    }

    fn new_recovery(&mut self, id: u64) -> Result<String, String> {
        let code = crypto::readable_code(4)?;
        let iter = self.iter;
        let (rs, rh) = crypto::hash_password(&code, iter)?;
        let u = self.user_mut(id).ok_or("account inesistente")?;
        u.rsalt = rs;
        u.rhash = rh;
        Ok(code)
    }

    fn add_user(
        &mut self,
        user: &str,
        name: &str,
        role: Role,
        status: &str,
    ) -> Result<u64, String> {
        let user = valid_user(user)?;
        if self.users.iter().any(|u| u.user == user) {
            return Err(format!("il nome utente «{user}» esiste già"));
        }
        let name = clean_text(name, 80, "nome")?;
        let id = self.id();
        self.users.push(User {
            id,
            user,
            name,
            role,
            status: status.into(),
            salt: String::new(),
            hash: String::new(),
            iter: self.iter,
            rsalt: String::new(),
            rhash: String::new(),
            must_change: false,
            created: now(),
            failed: 0,
            locked_until: 0,
        });
        Ok(id)
    }

    /// Esegue un'azione. `token` vuoto solo per le azioni senza accesso (stato, registrazione, login, recupero).
    /// `req` = identificativo della richiesta: se è già stata eseguita non la ripete.
    pub fn action(&mut self, name: &str, token: &str, p: &P) -> Result<String, String> {
        if let Some(r) = p.get("req").filter(|r| !r.is_empty()) {
            if self.done_req.contains(r) {
                return Ok(r#"{"ok":true,"repeated":true}"#.into());
            }
        }
        let r = self.action_inner(name, token, p);
        if r.is_ok() {
            if let Some(req) = p.get("req").filter(|r| !r.is_empty() && r.len() <= 64) {
                self.done_req.push(req.clone());
                if self.done_req.len() > 5000 {
                    self.done_req.drain(..1000);
                }
            }
        }
        r
    }

    fn action_inner(&mut self, name: &str, token: &str, p: &P) -> Result<String, String> {
        match name {
            "status" => {
                let has_admin = self.users.iter().any(|u| u.role == Role::Admin);
                return Ok(format!(
                    r#"{{"ok":true,"service":"LoneCode Education","version":{},"initialized":{}}}"#,
                    json_str(crate::VERSION),
                    has_admin
                ));
            }
            "register_teacher" => {
                let pw = arg(p, "password")?;
                valid_password(pw)?;
                let first = !self.users.iter().any(|u| u.role == Role::Admin);
                let (role, status) = if first {
                    (Role::Admin, "active")
                } else {
                    (Role::Teacher, "pending")
                };
                let id = self.add_user(arg(p, "user")?, arg(p, "name")?, role, status)?;
                self.set_password(id, pw, false)?;
                let code = self.new_recovery(id)?;
                self.logit(
                    id,
                    0,
                    "registrazione docente",
                    if first {
                        "primo docente: amministratore".into()
                    } else {
                        "in attesa di autorizzazione".into()
                    },
                );
                return Ok(format!(
                    r#"{{"ok":true,"role":"{}","status":"{}","recovery":{}}}"#,
                    role.as_str(),
                    status,
                    json_str(&code)
                ));
            }
            "login" => {
                let user = arg(p, "user")?.to_lowercase();
                let pw = arg(p, "password")?;
                let t = now();
                let i = self.users.iter().position(|u| u.user == user);
                let Some(i) = i else {
                    // stesso tempo di un account esistente: non si scopre quali nomi esistono
                    let _ = crypto::verify_password(pw, "00", "00", self.iter);
                    return Err("nome utente o password errati".into());
                };
                if self.users[i].locked_until > t {
                    return Err(format!(
                        "troppi tentativi sbagliati: riprova tra {} secondi",
                        (self.users[i].locked_until - t) / 1000 + 1
                    ));
                }
                let u = &self.users[i];
                if !crypto::verify_password(pw, &u.salt, &u.hash, u.iter) {
                    let u = &mut self.users[i];
                    u.failed += 1;
                    if u.failed >= MAX_FAILED {
                        u.failed = 0;
                        u.locked_until = t + LOCK_MS;
                    }
                    return Err("nome utente o password errati".into());
                }
                self.users[i].failed = 0;
                let u = self.users[i].clone();
                if u.status == "pending" {
                    return Err("account in attesa: l'amministratore deve autorizzarlo".into());
                }
                if u.status != "active" {
                    return Err("account disattivato".into());
                }
                // impronta aggiornata se le iterazioni sono cambiate
                if u.iter != self.iter {
                    self.set_password(u.id, pw, u.must_change)?;
                }
                let token = self.new_session(u.id)?;
                self.logit(u.id, 0, "accesso", String::new());
                return Ok(format!(
                    r#"{{"ok":true,"token":"{token}","user":{}}}"#,
                    self.user_json(&u)
                ));
            }
            "recover" => {
                let user = arg(p, "user")?.to_lowercase();
                let code = arg(p, "code")?.to_uppercase();
                let new = arg(p, "new")?;
                valid_password(new)?;
                let u = self
                    .users
                    .iter()
                    .find(|u| u.user == user && u.role.is_teacher())
                    .cloned()
                    .ok_or("nome utente o codice di recupero errati")?;
                if u.locked_until > now() {
                    return Err("troppi tentativi sbagliati: riprova tra un minuto".into());
                }
                if u.rhash.is_empty() || !crypto::verify_password(&code, &u.rsalt, &u.rhash, u.iter)
                {
                    if let Some(x) = self.user_mut(u.id) {
                        x.failed += 1;
                        if x.failed >= MAX_FAILED {
                            x.failed = 0;
                            x.locked_until = now() + LOCK_MS;
                        }
                    }
                    return Err("nome utente o codice di recupero errati".into());
                }
                self.set_password(u.id, new, false)?;
                let code = self.new_recovery(u.id)?;
                self.sessions.retain(|s| s.user != u.id);
                self.logit(
                    u.id,
                    0,
                    "recupero accesso",
                    "password reimpostata con il codice di recupero".into(),
                );
                return Ok(format!(r#"{{"ok":true,"recovery":{}}}"#, json_str(&code)));
            }
            _ => {}
        }
        let w = self.who(token)?;
        match name {
            "me" => {
                let u = self.user(w.id).cloned().ok_or("account inesistente")?;
                Ok(format!(r#"{{"ok":true,"user":{}}}"#, self.user_json(&u)))
            }
            "logout" => {
                let th = crypto::token_hash(token);
                self.sessions.retain(|s| s.th != th);
                Ok(r#"{"ok":true}"#.into())
            }
            "change_password" => {
                let old = arg(p, "old")?;
                let new = arg(p, "new")?;
                valid_password(new)?;
                let u = self.user(w.id).cloned().ok_or("account inesistente")?;
                if !crypto::verify_password(old, &u.salt, &u.hash, u.iter) {
                    return Err("la password attuale non è corretta".into());
                }
                if old == new {
                    return Err("la nuova password deve essere diversa".into());
                }
                self.set_password(w.id, new, false)?;
                // le altre sessioni dell'account si chiudono
                let th = crypto::token_hash(token);
                self.sessions.retain(|s| s.user != w.id || s.th == th);
                self.logit(w.id, 0, "cambio password", String::new());
                Ok(r#"{"ok":true}"#.into())
            }
            "new_recovery" => {
                Self::teacher(&w)?;
                let code = self.new_recovery(w.id)?;
                Ok(format!(r#"{{"ok":true,"recovery":{}}}"#, json_str(&code)))
            }
            // ---- amministratore
            "users_list" => {
                Self::admin(&w)?;
                let v: Vec<String> = self
                    .users
                    .iter()
                    .filter(|u| u.role.is_teacher() || opt(p, "all") == "1")
                    .map(|u| self.user_json(u))
                    .collect();
                Ok(format!(r#"{{"ok":true,"users":[{}]}}"#, v.join(",")))
            }
            "teacher_approve" | "user_disable" | "user_enable" => {
                Self::admin(&w)?;
                let id = num(p, "id")?;
                if id == w.id {
                    return Err("non puoi cambiare lo stato del tuo account".into());
                }
                let st = if name == "user_disable" {
                    "disabled"
                } else {
                    "active"
                };
                let u = self.user_mut(id).ok_or("account inesistente")?;
                if name == "teacher_approve" && u.status != "pending" {
                    return Err("questo account non è in attesa".into());
                }
                u.status = st.into();
                let who = u.name.clone();
                if st == "disabled" {
                    self.sessions.retain(|s| s.user != id);
                }
                self.logit(w.id, 0, name, who);
                Ok(r#"{"ok":true}"#.into())
            }
            "teacher_role" => {
                Self::admin(&w)?;
                let id = num(p, "id")?;
                if id == w.id {
                    return Err("non puoi cambiare il tuo ruolo".into());
                }
                let role = if opt(p, "admin") == "1" {
                    Role::Admin
                } else {
                    Role::Teacher
                };
                let u = self.user_mut(id).ok_or("account inesistente")?;
                if !u.role.is_teacher() {
                    return Err("solo i docenti possono diventare amministratori".into());
                }
                u.role = role;
                Ok(r#"{"ok":true}"#.into())
            }
            "reset_password" => {
                Self::teacher(&w)?;
                let id = num(p, "id")?;
                let target = self.user(id).cloned().ok_or("account inesistente")?;
                let allowed = match target.role {
                    Role::Student => {
                        w.role == Role::Admin
                            || self
                                .classes
                                .iter()
                                .any(|c| c.teachers.contains(&w.id) && c.students.contains(&id))
                    }
                    _ => w.role == Role::Admin && id != w.id,
                };
                if !allowed {
                    return Err("non puoi reimpostare la password di questo account".into());
                }
                let tmp = Self::temp_password()?;
                self.set_password(id, &tmp, true)?;
                self.sessions.retain(|s| s.user != id);
                self.logit(w.id, 0, "password reimpostata", target.name);
                Ok(format!(r#"{{"ok":true,"password":{}}}"#, json_str(&tmp)))
            }
            // ---- classi
            "class_create" => {
                Self::teacher(&w)?;
                let nm = clean_text(arg(p, "name")?, 80, "nome della classe")?;
                let id = self.id();
                self.classes.push(Class {
                    id,
                    name: nm.clone(),
                    teachers: vec![w.id],
                    students: vec![],
                    archived: false,
                    created: now(),
                });
                self.logit(w.id, id, "classe creata", nm);
                Ok(format!(r#"{{"ok":true,"id":{id}}}"#))
            }
            "class_list" => {
                let v: Vec<String> = self
                    .classes
                    .iter()
                    .filter(|c| match w.role {
                        Role::Admin => true,
                        Role::Teacher => c.teachers.contains(&w.id),
                        Role::Student => c.students.contains(&w.id) && !c.archived,
                    })
                    .map(|c| self.class_json(c, &w))
                    .collect();
                Ok(format!(r#"{{"ok":true,"classes":[{}]}}"#, v.join(",")))
            }
            "class_update" => {
                Self::teacher(&w)?;
                let i = self.class_of_teacher(&w, num(p, "class")?)?;
                if let Some(nm) = p.get("name").filter(|x| !x.trim().is_empty()) {
                    self.classes[i].name = clean_text(nm, 80, "nome della classe")?;
                }
                if let Some(a) = p.get("archived") {
                    self.classes[i].archived = a == "1";
                }
                Ok(r#"{"ok":true}"#.into())
            }
            "class_add_teacher" => {
                Self::teacher(&w)?;
                let i = self.class_of_teacher(&w, num(p, "class")?)?;
                let user = arg(p, "user")?.to_lowercase();
                let t = self
                    .users
                    .iter()
                    .find(|u| u.user == user && u.role.is_teacher() && u.status == "active")
                    .ok_or("nessun docente attivo con questo nome utente")?
                    .id;
                if !self.classes[i].teachers.contains(&t) {
                    self.classes[i].teachers.push(t);
                }
                Ok(r#"{"ok":true}"#.into())
            }
            "student_create" => {
                Self::teacher(&w)?;
                let i = self.class_of_teacher(&w, num(p, "class")?)?;
                let id =
                    self.add_user(arg(p, "user")?, arg(p, "name")?, Role::Student, "active")?;
                let tmp = Self::temp_password()?;
                self.set_password(id, &tmp, true)?;
                self.classes[i].students.push(id);
                let cid = self.classes[i].id;
                let nm = self.name_of(id);
                self.logit(w.id, cid, "studente aggiunto", nm);
                Ok(format!(
                    r#"{{"ok":true,"id":{id},"password":{}}}"#,
                    json_str(&tmp)
                ))
            }
            "student_add" => {
                Self::teacher(&w)?;
                let i = self.class_of_teacher(&w, num(p, "class")?)?;
                let user = arg(p, "user")?.to_lowercase();
                let id = self
                    .users
                    .iter()
                    .find(|u| u.user == user && u.role == Role::Student)
                    .ok_or("nessuno studente con questo nome utente")?
                    .id;
                if !self.classes[i].students.contains(&id) {
                    self.classes[i].students.push(id);
                }
                Ok(r#"{"ok":true}"#.into())
            }
            "student_remove" => {
                Self::teacher(&w)?;
                let i = self.class_of_teacher(&w, num(p, "class")?)?;
                let id = num(p, "id")?;
                self.classes[i].students.retain(|x| *x != id);
                let cid = self.classes[i].id;
                let nm = self.name_of(id);
                self.logit(w.id, cid, "studente tolto dalla classe", nm);
                Ok(r#"{"ok":true}"#.into())
            }
            // ---- compiti (raccolte del Laboratorio)
            "assign_create" => {
                Self::teacher(&w)?;
                let i = self.class_of_teacher(&w, num(p, "class")?)?;
                let lab = arg(p, "lab")?;
                if lab.len() as u64 > crate::lab::MAX_LAB_FILE {
                    return Err("raccolta troppo grande (al massimo 2 MB)".into());
                }
                let c = crate::lab::parse(lab)?;
                let title = match p.get("title").map(|t| t.trim()).filter(|t| !t.is_empty()) {
                    Some(t) => clean_text(t, 120, "titolo")?,
                    None if !c.title.trim().is_empty() => c.title.clone(),
                    None => "Compito".into(),
                };
                let id = self.id();
                let cid = self.classes[i].id;
                self.assignments.push(Assignment {
                    id,
                    class: cid,
                    title: title.clone(),
                    lab: lab.to_string(),
                    due: p.get("due").and_then(|d| d.parse().ok()).unwrap_or(0),
                    created: now(),
                    by: w.id,
                });
                self.logit(w.id, cid, "compito assegnato", title);
                Ok(format!(r#"{{"ok":true,"id":{id}}}"#))
            }
            "assign_delete" => {
                Self::teacher(&w)?;
                let aid = num(p, "id")?;
                let a = self
                    .assignments
                    .iter()
                    .find(|a| a.id == aid)
                    .cloned()
                    .ok_or("compito inesistente")?;
                self.class_of_teacher(&w, a.class)?;
                if self.submissions.iter().any(|s| s.assignment == aid) && opt(p, "confirm") != "1"
                {
                    return Err("ci sono già consegne per questo compito: conferma per eliminarlo comunque (le consegne restano nel registro)".into());
                }
                self.assignments.retain(|x| x.id != aid);
                self.logit(w.id, a.class, "compito eliminato", a.title);
                Ok(r#"{"ok":true}"#.into())
            }
            "assign_list" => {
                let cid = num(p, "class")?;
                let teacher = w.role.is_teacher();
                if teacher {
                    self.class_of_teacher(&w, cid)?;
                } else {
                    self.class_of_student(&w, cid)?;
                }
                let v: Vec<String> = self
                    .assignments
                    .iter()
                    .filter(|a| a.class == cid)
                    .map(|a| {
                        let lab = crate::lab::parse(&a.lab)
                            .map(|c| crate::lab::collection_json(&c, teacher))
                            .unwrap_or_else(|_| "null".into());
                        let mine: Vec<String> = self
                            .submissions
                            .iter()
                            .filter(|s| s.assignment == a.id && (teacher || s.student == w.id))
                            .map(|s| self.sub_json(s, teacher))
                            .collect();
                        format!(
                            r#"{{"id":{},"class":{},"title":{},"due":{},"created":{},"lab":{},"submissions":[{}]}}"#,
                            a.id, a.class, json_str(&a.title), a.due, a.created, lab, mine.join(",")
                        )
                    })
                    .collect();
                Ok(format!(r#"{{"ok":true,"assignments":[{}]}}"#, v.join(",")))
            }
            // ---- consegne e correzioni
            "submit" => {
                if w.role != Role::Student {
                    return Err("solo gli studenti consegnano".into());
                }
                let aid = num(p, "assignment")?;
                let a = self
                    .assignments
                    .iter()
                    .find(|a| a.id == aid)
                    .cloned()
                    .ok_or("compito inesistente")?;
                self.class_of_student(&w, a.class)?;
                let ex = num(p, "exercise")?;
                let c = crate::lab::parse(&a.lab)?;
                let e = c
                    .exercises
                    .get(ex as usize)
                    .ok_or("esercizio inesistente")?;
                let code = p.get("code").cloned().unwrap_or_default();
                if code.len() > MAX_CODE {
                    return Err("codice troppo lungo (al massimo 200 KB)".into());
                }
                let id = self.id();
                let total = (e.tests.len() as u64).min(num(p, "total").unwrap_or(0));
                self.submissions.push(Submission {
                    id,
                    assignment: aid,
                    exercise: ex,
                    student: w.id,
                    code,
                    ext: e.ext.clone(),
                    time: p
                        .get("time")
                        .and_then(|t| t.parse().ok())
                        .filter(|t| *t > 0 && *t <= now())
                        .unwrap_or_else(now),
                    passed: num(p, "passed").unwrap_or(0).min(total),
                    total,
                    grade: None,
                    comment: String::new(),
                    graded_by: 0,
                    graded_at: 0,
                });
                self.logit(
                    w.id,
                    a.class,
                    "consegna",
                    format!("{} · {}", a.title, e.title),
                );
                Ok(format!(r#"{{"ok":true,"id":{id}}}"#))
            }
            "grade" => {
                Self::teacher(&w)?;
                let sid = num(p, "id")?;
                let si = self
                    .submissions
                    .iter()
                    .position(|s| s.id == sid)
                    .ok_or("consegna inesistente")?;
                let a = self
                    .assignments
                    .iter()
                    .find(|a| a.id == self.submissions[si].assignment)
                    .cloned();
                let cid = match &a {
                    Some(a) => a.class,
                    None => return Err("il compito di questa consegna è stato eliminato".into()),
                };
                self.class_of_teacher(&w, cid)?;
                let g = match p.get("grade").map(|g| g.trim().replace(',', ".")) {
                    Some(g) if g.is_empty() => None,
                    Some(g) => Some(
                        g.parse::<f64>()
                            .ok()
                            .filter(|x| x.is_finite() && (0.0..=1000.0).contains(x))
                            .ok_or("voto non valido")?,
                    ),
                    None => None,
                };
                let comment = opt(p, "comment").trim().to_string();
                if comment.chars().count() > MAX_TEXT {
                    return Err("commento troppo lungo".into());
                }
                let s = &mut self.submissions[si];
                s.grade = g;
                s.comment = comment;
                s.graded_by = w.id;
                s.graded_at = now();
                let student = s.student;
                let nm = self.name_of(student);
                self.logit(
                    w.id,
                    cid,
                    "correzione",
                    format!(
                        "{} · {nm} · {}",
                        a.map(|a| a.title).unwrap_or_default(),
                        g.map(|g| g.to_string())
                            .unwrap_or_else(|| "senza voto".into())
                    ),
                );
                Ok(r#"{"ok":true}"#.into())
            }
            "my_results" => {
                let v: Vec<String> = self
                    .submissions
                    .iter()
                    .filter(|s| s.student == w.id)
                    .map(|s| self.sub_json(s, false))
                    .collect();
                Ok(format!(r#"{{"ok":true,"submissions":[{}]}}"#, v.join(",")))
            }
            // ---- registro, statistiche, monitoraggio
            "register" | "stats" => {
                Self::teacher(&w)?;
                let i = self.class_of_teacher(&w, num(p, "class")?)?;
                let c = self.classes[i].clone();
                let asg: Vec<&Assignment> = self
                    .assignments
                    .iter()
                    .filter(|a| a.class == c.id)
                    .collect();
                let mut rows = Vec::new();
                let mut all_grades = Vec::new();
                for sid in &c.students {
                    let Some(u) = self.user(*sid) else { continue };
                    let mut cells = Vec::new();
                    let mut gs = Vec::new();
                    for a in &asg {
                        let subs: Vec<&Submission> = self
                            .submissions
                            .iter()
                            .filter(|s| s.assignment == a.id && s.student == *sid)
                            .collect();
                        let last = subs.iter().max_by_key(|s| s.time);
                        let graded: Vec<f64> = subs.iter().filter_map(|s| s.grade).collect();
                        let g = graded.last().copied();
                        if let Some(g) = g {
                            gs.push(g);
                            all_grades.push(g);
                        }
                        cells.push(format!(
                            r#"{{"assignment":{},"submissions":{},"last":{},"passed":{},"total":{},"grade":{},"late":{}}}"#,
                            a.id,
                            subs.len(),
                            last.map(|s| s.time).unwrap_or(0),
                            last.map(|s| s.passed).unwrap_or(0),
                            last.map(|s| s.total).unwrap_or(0),
                            g.map(|g| g.to_string()).unwrap_or_else(|| "null".into()),
                            a.due > 0 && last.is_some_and(|s| s.time > a.due)
                        ));
                    }
                    let avg = if gs.is_empty() {
                        "null".to_string()
                    } else {
                        format!("{:.2}", gs.iter().sum::<f64>() / gs.len() as f64)
                    };
                    rows.push(format!(
                        r#"{{"student":{},"cells":[{}],"average":{}}}"#,
                        self.user_json(u),
                        cells.join(","),
                        avg
                    ));
                }
                let heads: Vec<String> = asg
                    .iter()
                    .map(|a| {
                        let subs: Vec<&Submission> = self.submissions.iter().filter(|s| s.assignment == a.id).collect();
                        let who: std::collections::BTreeSet<u64> = subs.iter().map(|s| s.student).collect();
                        let gs: Vec<f64> = subs.iter().filter_map(|s| s.grade).collect();
                        let ok: u64 = subs.iter().filter(|s| s.total > 0 && s.passed == s.total).count() as u64;
                        format!(
                            r#"{{"id":{},"title":{},"due":{},"students_submitted":{},"submissions":{},"all_tests_passed":{},"graded":{},"average":{}}}"#,
                            a.id, json_str(&a.title), a.due, who.len(), subs.len(), ok, gs.len(),
                            if gs.is_empty() { "null".into() } else { format!("{:.2}", gs.iter().sum::<f64>() / gs.len() as f64) }
                        )
                    })
                    .collect();
                let avg = if all_grades.is_empty() {
                    "null".to_string()
                } else {
                    format!(
                        "{:.2}",
                        all_grades.iter().sum::<f64>() / all_grades.len() as f64
                    )
                };
                let log: Vec<String> = self
                    .log
                    .iter()
                    .rev()
                    .filter(|l| l.class == c.id)
                    .take(300)
                    .map(|l| {
                        format!(
                            r#"{{"time":{},"who":{},"action":{},"detail":{}}}"#,
                            l.time,
                            json_str(&self.name_of(l.user)),
                            json_str(&l.action),
                            json_str(&l.detail)
                        )
                    })
                    .collect();
                Ok(format!(
                    r#"{{"ok":true,"class":{},"assignments":[{}],"rows":[{}],"average":{},"log":[{}]}}"#,
                    json_str(&c.name),
                    heads.join(","),
                    rows.join(","),
                    avg,
                    log.join(",")
                ))
            }
            "submissions_list" => {
                Self::teacher(&w)?;
                let aid = num(p, "assignment")?;
                let a = self
                    .assignments
                    .iter()
                    .find(|a| a.id == aid)
                    .cloned()
                    .ok_or("compito inesistente")?;
                self.class_of_teacher(&w, a.class)?;
                let v: Vec<String> = self
                    .submissions
                    .iter()
                    .filter(|s| s.assignment == aid)
                    .map(|s| self.sub_json(s, true))
                    .collect();
                Ok(format!(r#"{{"ok":true,"submissions":[{}]}}"#, v.join(",")))
            }
            "monitor" => {
                Self::teacher(&w)?;
                let i = self.class_of_teacher(&w, num(p, "class")?)?;
                let c = self.classes[i].clone();
                let v: Vec<String> = c
                    .students
                    .iter()
                    .filter_map(|id| self.user(*id))
                    .map(|u| {
                        let last = self
                            .submissions
                            .iter()
                            .filter(|s| s.student == u.id)
                            .max_by_key(|s| s.time);
                        format!(
                            r#"{{"student":{},"last_submission":{}}}"#,
                            self.user_json(u),
                            last.map(|s| self.sub_json(s, false))
                                .unwrap_or_else(|| "null".into())
                        )
                    })
                    .collect();
                Ok(format!(r#"{{"ok":true,"students":[{}]}}"#, v.join(",")))
            }
            "heartbeat" => {
                // solo l'attività didattica dentro LoneCode, che lo studente vede (niente schermo, niente file)
                let state = opt(p, "state").chars().take(40).collect::<String>();
                let detail = opt(p, "detail").chars().take(200).collect::<String>();
                let t = now();
                match self.activity.iter_mut().find(|a| a.user == w.id) {
                    Some(a) => {
                        a.last_seen = t;
                        a.state = state;
                        a.detail = detail;
                    }
                    None => self.activity.push(Activity {
                        user: w.id,
                        last_seen: t,
                        state,
                        detail,
                    }),
                }
                Ok(r#"{"ok":true}"#.into())
            }
            // ---- comunicazioni
            "msg_send" => {
                let cid = num(p, "class")?;
                let to = p.get("to").and_then(|t| t.parse().ok()).unwrap_or(0u64);
                if w.role.is_teacher() {
                    let i = self.class_of_teacher(&w, cid)?;
                    if to != 0 && !self.classes[i].students.contains(&to) {
                        return Err("lo studente non è in questa classe".into());
                    }
                } else {
                    let i = self.class_of_student(&w, cid)?;
                    if to != 0 && !self.classes[i].teachers.contains(&to) {
                        return Err("puoi scrivere solo ai docenti della classe".into());
                    }
                }
                let text = clean_text(arg(p, "text")?, MAX_TEXT, "messaggio")?;
                let id = self.id();
                self.messages.push(Message {
                    id,
                    class: cid,
                    from: w.id,
                    to,
                    text,
                    time: now(),
                });
                Ok(format!(r#"{{"ok":true,"id":{id}}}"#))
            }
            "msg_list" => {
                let cid = num(p, "class")?;
                let teacher = w.role.is_teacher();
                let teachers = if teacher {
                    self.class_of_teacher(&w, cid)?;
                    vec![]
                } else {
                    let i = self.class_of_student(&w, cid)?;
                    self.classes[i].teachers.clone()
                };
                let v: Vec<String> = self
                    .messages
                    .iter()
                    .filter(|m| m.class == cid)
                    .filter(|m| {
                        if teacher {
                            // ai docenti: avvisi, messaggi degli studenti ai docenti, risposte private
                            true
                        } else {
                            // allo studente: avvisi a tutta la classe, i suoi messaggi, le risposte a lui
                            (m.to == 0 && teachers.contains(&m.from)) || m.from == w.id || m.to == w.id
                        }
                    })
                    .map(|m| {
                        format!(
                            r#"{{"id":{},"from":{},"from_name":{},"to":{},"to_name":{},"text":{},"time":{},"from_teacher":{}}}"#,
                            m.id,
                            m.from,
                            json_str(&self.name_of(m.from)),
                            m.to,
                            json_str(&if m.to == 0 { String::new() } else { self.name_of(m.to) }),
                            json_str(&m.text),
                            m.time,
                            self.user(m.from).is_some_and(|u| u.role.is_teacher())
                        )
                    })
                    .collect();
                Ok(format!(r#"{{"ok":true,"messages":[{}]}}"#, v.join(",")))
            }
            _ => Err(format!("azione sconosciuta: {name}")),
        }
    }

    fn sub_json(&self, s: &Submission, with_code: bool) -> String {
        format!(
            r#"{{"id":{},"assignment":{},"exercise":{},"student":{},"student_name":{},"ext":{},"time":{},"passed":{},"total":{},"grade":{},"comment":{},"graded_by":{},"graded_at":{},"code":{}}}"#,
            s.id,
            s.assignment,
            s.exercise,
            s.student,
            json_str(&self.name_of(s.student)),
            json_str(&s.ext),
            s.time,
            s.passed,
            s.total,
            s.grade
                .map(|g| g.to_string())
                .unwrap_or_else(|| "null".into()),
            json_str(&s.comment),
            json_str(&if s.graded_by > 0 {
                self.name_of(s.graded_by)
            } else {
                String::new()
            }),
            s.graded_at,
            // il codice: al docente sempre, allo studente il suo
            json_str(if with_code || !s.code.is_empty() {
                &s.code
            } else {
                ""
            })
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn p(kv: &[(&str, &str)]) -> P {
        kv.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }
    fn ok(r: Result<String, String>) -> Json {
        let t = r.unwrap();
        json::parse(&t).unwrap()
    }
    fn token(d: &mut Db, user: &str, pw: &str) -> String {
        let j = ok(d.action("login", "", &p(&[("user", user), ("password", pw)])));
        j.get("token").unwrap().as_str().unwrap().to_string()
    }
    const LAB: &str = r#"{"title":"Somme","exercises":[{"title":"Somma","ext":"py","text":"Somma due numeri","solution":"print(int(input())+int(input()))","tests":[{"input":"1\n2\n","expected":"3"}]}]}"#;

    pub fn school() -> (Db, String, String, String, u64, u64) {
        let mut d = Db::new();
        d.iter = 1000;
        let r = ok(d.action(
            "register_teacher",
            "",
            &p(&[
                ("user", "Rossi"),
                ("name", "Prof. Rossi"),
                ("password", "Docente-1"),
            ]),
        ));
        assert_eq!(
            r.get("role").unwrap().as_str(),
            Some("admin"),
            "il primo docente è amministratore"
        );
        let admin = token(&mut d, "rossi", "Docente-1");
        let r = ok(d.action(
            "register_teacher",
            "",
            &p(&[
                ("user", "bianchi"),
                ("name", "Prof.ssa Bianchi"),
                ("password", "Docente-2"),
            ]),
        ));
        assert_eq!(r.get("status").unwrap().as_str(), Some("pending"));
        assert!(d
            .action(
                "login",
                "",
                &p(&[("user", "bianchi"), ("password", "Docente-2")])
            )
            .unwrap_err()
            .contains("attesa"));
        let bid = d.users.iter().find(|u| u.user == "bianchi").unwrap().id;
        ok(d.action("teacher_approve", &admin, &p(&[("id", &bid.to_string())])));
        let t2 = token(&mut d, "bianchi", "Docente-2");
        let c = ok(d.action("class_create", &admin, &p(&[("name", "3A")])));
        let cid = c.get("id").unwrap().as_f64().unwrap() as u64;
        let r = ok(d.action(
            "student_create",
            &admin,
            &p(&[
                ("class", &cid.to_string()),
                ("user", "luca.verdi"),
                ("name", "Luca Verdi"),
            ]),
        ));
        let tmp = r.get("password").unwrap().as_str().unwrap().to_string();
        let st = token(&mut d, "luca.verdi", &tmp);
        let a = ok(d.action(
            "assign_create",
            &admin,
            &p(&[("class", &cid.to_string()), ("lab", LAB)]),
        ));
        let aid = a.get("id").unwrap().as_f64().unwrap() as u64;
        (d, admin, t2, st, cid, aid)
    }

    #[test]
    fn accounts_roles_and_permissions_are_checked_in_the_backend() {
        let (mut d, admin, t2, st, cid, aid) = school();
        let c = cid.to_string();
        // la docente non autorizzata alla classe 3A non la vede e non può agire
        let j = ok(d.action("class_list", &t2, &p(&[])));
        assert_eq!(j.get("classes").unwrap().as_array().unwrap().len(), 0);
        assert!(d
            .action("monitor", &t2, &p(&[("class", &c)]))
            .unwrap_err()
            .contains("non sei un docente"));
        assert!(d.action("register", &t2, &p(&[("class", &c)])).is_err());
        // lo studente non entra nell'area docente
        for a in [
            "users_list",
            "class_create",
            "register",
            "monitor",
            "stats",
            "student_create",
            "reset_password",
        ] {
            assert!(
                d.action(a, &st, &p(&[("class", &c), ("name", "x"), ("id", "1")]))
                    .is_err(),
                "{a}"
            );
        }
        // allo studente il compito arriva senza soluzione
        let j = ok(d.action("assign_list", &st, &p(&[("class", &c)])));
        let ex = j
            .get("assignments")
            .unwrap()
            .idx(0)
            .unwrap()
            .get("lab")
            .unwrap()
            .get("exercises")
            .unwrap()
            .idx(0)
            .unwrap();
        assert_eq!(ex.get("solution").unwrap().as_str(), Some(""));
        let j = ok(d.action("assign_list", &admin, &p(&[("class", &c)])));
        let ex = j
            .get("assignments")
            .unwrap()
            .idx(0)
            .unwrap()
            .get("lab")
            .unwrap()
            .get("exercises")
            .unwrap()
            .idx(0)
            .unwrap();
        assert!(ex
            .get("solution")
            .unwrap()
            .as_str()
            .unwrap()
            .contains("print"));
        // password: mai in chiaro nel file
        let text = d.to_json();
        assert!(!text.contains("Docente-1") && !text.contains("Docente-2"));
        assert!(d
            .users
            .iter()
            .all(|u| u.hash.len() == 64 && u.salt.len() == 32));
        // il token non è salvato, solo la sua impronta
        assert!(!text.contains(&admin));
        let _ = aid;
    }

    #[test]
    fn submissions_grades_register_messages_and_monitoring() {
        let (mut d, admin, _t2, st, cid, aid) = school();
        let c = cid.to_string();
        let a = aid.to_string();
        ok(d.action(
            "heartbeat",
            &st,
            &p(&[("state", "esercizio"), ("detail", "Somme · Somma")]),
        ));
        let m = ok(d.action("monitor", &admin, &p(&[("class", &c)])));
        let s0 = m
            .get("students")
            .unwrap()
            .idx(0)
            .unwrap()
            .get("student")
            .unwrap();
        assert_eq!(s0.get("online").unwrap().as_bool(), Some(true));
        assert_eq!(s0.get("detail").unwrap().as_str(), Some("Somme · Somma"));
        // consegna (rimandata due volte con lo stesso identificativo: una sola consegna)
        let sub = p(&[
            ("assignment", &a),
            ("exercise", "0"),
            ("code", "print(3)"),
            ("passed", "1"),
            ("total", "1"),
            ("req", "abc123"),
        ]);
        ok(d.action("submit", &st, &sub));
        let j = ok(d.action("submit", &st, &sub));
        assert_eq!(j.get("repeated").unwrap().as_bool(), Some(true));
        assert_eq!(d.submissions.len(), 1);
        // il compito di un'altra classe non si consegna; l'esercizio inesistente neanche
        assert!(d
            .action(
                "submit",
                &st,
                &p(&[("assignment", &a), ("exercise", "7"), ("code", "x")])
            )
            .is_err());
        let sid = d.submissions[0].id.to_string();
        assert!(d
            .action("grade", &st, &p(&[("id", &sid), ("grade", "10")]))
            .is_err());
        ok(d.action(
            "grade",
            &admin,
            &p(&[
                ("id", &sid),
                ("grade", "8,5"),
                ("comment", "Bene, ma usa nomi chiari"),
            ]),
        ));
        let r = ok(d.action("my_results", &st, &p(&[])));
        let s = r.get("submissions").unwrap().idx(0).unwrap();
        assert_eq!(s.get("grade").unwrap().as_f64(), Some(8.5));
        assert_eq!(
            s.get("comment").unwrap().as_str(),
            Some("Bene, ma usa nomi chiari")
        );
        let reg = ok(d.action("register", &admin, &p(&[("class", &c)])));
        assert_eq!(reg.get("average").unwrap().as_f64(), Some(8.5));
        let cell = reg
            .get("rows")
            .unwrap()
            .idx(0)
            .unwrap()
            .get("cells")
            .unwrap()
            .idx(0)
            .unwrap();
        assert_eq!(cell.get("passed").unwrap().as_f64(), Some(1.0));
        assert!(reg.get("log").unwrap().as_array().unwrap().iter().any(|l| l
            .get("action")
            .unwrap()
            .as_str()
            == Some("correzione")));
        // comunicazioni: avviso alla classe e messaggio dello studente al docente
        ok(d.action(
            "msg_send",
            &admin,
            &p(&[("class", &c), ("text", "Verifica giovedì")]),
        ));
        let tid = d.users[0].id.to_string();
        ok(d.action(
            "msg_send",
            &st,
            &p(&[
                ("class", &c),
                ("to", &tid),
                ("text", "Posso consegnare domani?"),
            ]),
        ));
        let ml = ok(d.action("msg_list", &st, &p(&[("class", &c)])));
        assert_eq!(ml.get("messages").unwrap().as_array().unwrap().len(), 2);
        assert!(d
            .action(
                "msg_send",
                &st,
                &p(&[("class", &c), ("to", "999"), ("text", "x")])
            )
            .is_err());
    }

    #[test]
    fn password_change_recovery_lockout_and_reset() {
        let (mut d, admin, _t2, st, _cid, _aid) = school();
        // lo studente con password temporanea deve cambiarla
        let me = ok(d.action("me", &st, &p(&[])));
        assert_eq!(
            me.get("user")
                .unwrap()
                .get("must_change")
                .unwrap()
                .as_bool(),
            Some(true)
        );
        assert!(d
            .action(
                "change_password",
                &st,
                &p(&[("old", "sbagliata"), ("new", "Nuova-pass1")])
            )
            .is_err());
        // blocco dopo 5 tentativi
        for _ in 0..5 {
            assert!(d
                .action("login", "", &p(&[("user", "bianchi"), ("password", "no")]))
                .is_err());
        }
        assert!(d
            .action(
                "login",
                "",
                &p(&[("user", "bianchi"), ("password", "Docente-2")])
            )
            .unwrap_err()
            .contains("troppi tentativi"));
        // recupero con il codice (mostrato una sola volta alla registrazione)
        let mut d2 = Db::new();
        d2.iter = 1000;
        let r = ok(d2.action(
            "register_teacher",
            "",
            &p(&[
                ("user", "neri"),
                ("name", "Neri"),
                ("password", "Prima-pass1"),
            ]),
        ));
        let code = r.get("recovery").unwrap().as_str().unwrap().to_string();
        assert!(d2
            .action(
                "recover",
                "",
                &p(&[
                    ("user", "neri"),
                    ("code", "AAAA-BBBB-CCCC-DDDD"),
                    ("new", "Nuova-pass1")
                ])
            )
            .is_err());
        let r = ok(d2.action(
            "recover",
            "",
            &p(&[
                ("user", "neri"),
                ("code", &code.to_lowercase()),
                ("new", "Nuova-pass1"),
            ]),
        ));
        assert_ne!(
            r.get("recovery").unwrap().as_str().unwrap(),
            code,
            "nuovo codice, il vecchio non vale più"
        );
        token(&mut d2, "neri", "Nuova-pass1");
        assert!(d2
            .action(
                "recover",
                "",
                &p(&[("user", "neri"), ("code", &code), ("new", "Altra-pass1")])
            )
            .is_err());
        // reset da parte dell'amministratore: password temporanea, sessioni chiuse
        let sid = d
            .users
            .iter()
            .find(|u| u.user == "luca.verdi")
            .unwrap()
            .id
            .to_string();
        let r = ok(d.action("reset_password", &admin, &p(&[("id", &sid)])));
        assert!(r.get("password").is_some());
        assert!(
            d.action("me", &st, &p(&[])).is_err(),
            "la vecchia sessione non vale più"
        );
        // l'account disattivato non entra più
        ok(d.action("user_disable", &admin, &p(&[("id", &sid)])));
        let tmp = r.get("password").unwrap().as_str().unwrap();
        assert!(d
            .action(
                "login",
                "",
                &p(&[("user", "luca.verdi"), ("password", tmp)])
            )
            .unwrap_err()
            .contains("disattivato"));
    }

    #[test]
    fn data_survive_save_load_damage_and_newer_schema() {
        let (d, admin, _t2, _st, _cid, _aid) = school();
        let dir = std::env::temp_dir().join(format!("lc-edu-db-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        save(&dir, &d).unwrap();
        let (mut d2, _) = load(&dir).unwrap();
        assert_eq!(d2.users, d.users);
        assert_eq!(d2.assignments, d.assignments);
        // la sessione resta valida dopo il riavvio
        assert!(d2.who(&admin).is_ok());
        save(&dir, &d2).unwrap();
        backup(&dir, "prova").unwrap();
        // file danneggiato (interruzione durante la scrittura): si riparte dall'ultima copia
        std::fs::write(db_file(&dir), "{\"schema\":1,\"users\":[").unwrap();
        let (d3, notes) = load(&dir).unwrap();
        assert_eq!(d3.users.len(), d.users.len());
        assert!(notes[0].contains("danneggiato"));
        // dati di una versione più nuova: non si toccano
        std::fs::write(db_file(&dir), "{\"schema\":99}").unwrap();
        assert!(load(&dir).unwrap_err().contains("più nuova"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
