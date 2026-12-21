//! Intelligenza artificiale FACOLTATIVA (multi-provider).
//!
//! Principi (Prompt Master, punti 4, 5, 17, 50):
//! - spenta per impostazione predefinita: finché l'utente non la accende nelle
//!   Impostazioni, ogni azione `ai_*` che parlerebbe con un servizio risponde con un
//!   errore PRIMA di aprire qualunque connessione (il controllo sta qui, nel server,
//!   non solo nell'interfaccia);
//! - nessuna funzione di KlyvCode dipende da questo modulo;
//! - le chiavi non sono mai scritte in chiaro: (a) variabile d'ambiente (KlyvCode la
//!   legge e basta), (b) salvata cifrata con DPAPI legata all'account di Windows
//!   (solo Windows), (c) solo per la sessione, in memoria. Le chiavi non tornano mai
//!   all'interfaccia e non compaiono nella riga di comando: a `curl` arrivano
//!   dall'input (`--config -`);
//! - ogni invio richiede `confirm=1` (l'interfaccia mostra prima cosa parte) e viene
//!   annotato nel registro `ai-registro.txt` SENZA il contenuto (data, provider,
//!   modello, numero di caratteri);
//! - il codice generato non viene mai eseguito: la risposta è solo testo.
//!
//! Provider: Anthropic Claude, OpenAI (modelli GPT e Codex via API), Google Gemini,
//! Mistral AI, DeepSeek, qualunque servizio compatibile con l'API OpenAI (indirizzo
//! scelto dall'utente) e modelli locali con Ollama. Gli agenti completi (Claude Code,
//! OpenAI Codex CLI, Gemini CLI, GitHub Copilot CLI) sono programmi a parte: KlyvCode
//! li riconosce se installati e li apre nel terminale integrato; non ne imita le funzioni.

use crate::actions::{Params, Reply};
use crate::json::{self, Json};
use crate::server::json_str;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

type Res = Result<Reply, String>;

/// Formato delle richieste di un provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wire {
    Anthropic,
    OpenAi,
    Gemini,
    Ollama,
}

pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub wire: Wire,
    /// Indirizzo base fisso; vuoto = lo sceglie l'utente (compatibile OpenAI).
    pub base: &'static str,
    /// Nome della variabile d'ambiente con la chiave (vuoto = nessuna chiave).
    pub env: &'static str,
    /// Modello suggerito all'inizio (l'elenco vero si chiede al servizio).
    pub model: &'static str,
    pub site: &'static str,
}

pub const PROVIDERS: &[Provider] = &[
    Provider { id: "anthropic", name: "Anthropic Claude", wire: Wire::Anthropic, base: "https://api.anthropic.com", env: "ANTHROPIC_API_KEY", model: "claude-sonnet-5-5", site: "https://console.anthropic.com/settings/keys" },
    Provider { id: "openai", name: "OpenAI (ChatGPT, Codex)", wire: Wire::OpenAi, base: "https://api.openai.com/v1", env: "OPENAI_API_KEY", model: "gpt-4.1-mini", site: "https://platform.openai.com/api-keys" },
    Provider { id: "gemini", name: "Google Gemini", wire: Wire::Gemini, base: "https://generativelanguage.googleapis.com/v1beta", env: "GEMINI_API_KEY", model: "gemini-2.5-flash", site: "https://aistudio.google.com/apikey" },
    Provider { id: "mistral", name: "Mistral AI", wire: Wire::OpenAi, base: "https://api.mistral.ai/v1", env: "MISTRAL_API_KEY", model: "mistral-small-latest", site: "https://console.mistral.ai/api-keys" },
    Provider { id: "deepseek", name: "DeepSeek", wire: Wire::OpenAi, base: "https://api.deepseek.com", env: "DEEPSEEK_API_KEY", model: "deepseek-chat", site: "https://platform.deepseek.com/api_keys" },
    Provider { id: "custom", name: "Altro servizio compatibile con OpenAI", wire: Wire::OpenAi, base: "", env: "KLYVCODE_AI_KEY", model: "", site: "" },
    Provider { id: "ollama", name: "Ollama (modelli locali)", wire: Wire::Ollama, base: "http://127.0.0.1:11434", env: "", model: "", site: "https://ollama.com/download" },
];

pub fn provider(id: &str) -> Result<&'static Provider, String> {
    PROVIDERS.iter().find(|p| p.id == id).ok_or_else(|| format!("provider sconosciuto: {id}"))
}

/// Agenti completi riconosciuti (programmi da riga di comando ufficiali).
pub const AGENTS: &[(&str, &str, &str)] = &[
    ("claude", "Claude Code (Anthropic)", "https://docs.anthropic.com/en/docs/claude-code"),
    ("codex", "OpenAI Codex CLI", "https://github.com/openai/codex"),
    ("gemini", "Gemini CLI (Google)", "https://github.com/google-gemini/gemini-cli"),
    ("copilot", "GitHub Copilot CLI", "https://docs.github.com/copilot/how-tos/set-up/install-copilot-cli"),
];

// ---------------------------------------------------------------- configurazione

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProvCfg {
    pub enabled: bool,
    pub model: String,
    /// Solo per «custom» e «ollama».
    pub base: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Config {
    /// Interruttore generale: spento finché l'utente non lo accende.
    pub enabled: bool,
    pub default: String,
    pub provs: HashMap<String, ProvCfg>,
}

fn cfg_dir() -> Result<PathBuf, String> {
    crate::store::dir().ok_or_else(|| "nessuna cartella delle impostazioni disponibile".into())
}

pub fn load(dir: &Path) -> Config {
    let Ok(t) = std::fs::read_to_string(dir.join("ai.json")) else {
        return Config::default();
    };
    let Ok(j) = json::parse(&t) else {
        return Config::default();
    };
    let mut c = Config {
        enabled: j.get("enabled").and_then(Json::as_bool).unwrap_or(false),
        default: j.get("default").and_then(Json::as_str).unwrap_or("").to_string(),
        provs: HashMap::new(),
    };
    if let Some(Json::Obj(v)) = j.get("providers") {
        for (k, p) in v {
            if provider(k).is_err() {
                continue;
            }
            c.provs.insert(
                k.clone(),
                ProvCfg {
                    enabled: p.get("enabled").and_then(Json::as_bool).unwrap_or(false),
                    model: p.get("model").and_then(Json::as_str).unwrap_or("").to_string(),
                    base: p.get("base").and_then(Json::as_str).unwrap_or("").to_string(),
                },
            );
        }
    }
    c
}

pub fn save(dir: &Path, c: &Config) -> Result<(), String> {
    let mut ids: Vec<&String> = c.provs.keys().collect();
    ids.sort();
    let provs: Vec<String> = ids
        .iter()
        .map(|k| {
            let p = &c.provs[*k];
            format!(
                r#"{}:{{"enabled":{},"model":{},"base":{}}}"#,
                json_str(k),
                p.enabled,
                json_str(&p.model),
                json_str(&p.base)
            )
        })
        .collect();
    let body = format!(
        r#"{{"enabled":{},"default":{},"providers":{{{}}}}}"#,
        c.enabled,
        json_str(&c.default),
        provs.join(",")
    );
    crate::store::write_atomic(&dir.join("ai.json"), body.as_bytes())
}

// ---------------------------------------------------------------- chiavi

static SESSION_KEYS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn key_file(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("ai-chiave-{id}.bin"))
}

/// Si può salvare una chiave cifrata solo dove c'è una cifratura legata all'account (DPAPI).
pub const CAN_SAVE: bool = cfg!(windows);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySrc {
    None,
    Env(String),
    Saved,
    Session,
}

impl KeySrc {
    fn label(&self) -> String {
        match self {
            KeySrc::None => "nessuna".into(),
            KeySrc::Env(v) => format!("variabile d'ambiente {v}"),
            KeySrc::Saved => "salvata cifrata (DPAPI, account di Windows)".into(),
            KeySrc::Session => "solo per questa sessione".into(),
        }
    }
    fn code(&self) -> &'static str {
        match self {
            KeySrc::None => "none",
            KeySrc::Env(_) => "env",
            KeySrc::Saved => "saved",
            KeySrc::Session => "session",
        }
    }
}

/// Dove si trova la chiave (in ordine: sessione, salvata, variabile d'ambiente) e il suo valore.
fn key_of(dir: &Path, p: &Provider) -> (KeySrc, String) {
    if let Some(k) = SESSION_KEYS.lock().unwrap().as_ref().and_then(|m| m.get(p.id)).cloned() {
        return (KeySrc::Session, k);
    }
    if CAN_SAVE {
        if let Ok(b) = std::fs::read(key_file(dir, p.id)) {
            if let Some(k) = crate::edu::net::protect::open(&b).ok().and_then(|v| String::from_utf8(v).ok()) {
                if !k.is_empty() {
                    return (KeySrc::Saved, k);
                }
            }
        }
    }
    if !p.env.is_empty() {
        if let Ok(k) = std::env::var(p.env) {
            if !k.trim().is_empty() {
                return (KeySrc::Env(p.env.into()), k.trim().to_string());
            }
        }
    }
    (KeySrc::None, String::new())
}

fn check_key(k: &str) -> Result<(), String> {
    if k.len() < 8 || k.len() > 400 || k.chars().any(|c| c.is_control() || c == ' ' || c == '"' || c == '\\') {
        return Err("la chiave non sembra valida (niente spazi, virgolette o a capo)".into());
    }
    Ok(())
}

pub fn key_set(dir: &Path, id: &str, key: &str, where_: &str) -> Result<String, String> {
    let p = provider(id)?;
    if p.env.is_empty() {
        return Err(format!("{} non usa chiavi", p.name));
    }
    let key = key.trim();
    check_key(key)?;
    match where_ {
        "session" => {
            SESSION_KEYS.lock().unwrap().get_or_insert_with(HashMap::new).insert(id.into(), key.into());
            Ok("Chiave tenuta solo in memoria fino alla chiusura di KlyvCode.".into())
        }
        "saved" => {
            if !CAN_SAVE {
                return Err("salvare la chiave cifrata è possibile solo su Windows (DPAPI): su questo sistema usa la variabile d'ambiente o la chiave solo per la sessione".into());
            }
            let sealed = crate::edu::net::protect::seal(key.as_bytes())?;
            crate::store::write_atomic(&key_file(dir, id), &sealed)?;
            Ok("Chiave salvata cifrata con l'account di Windows.".into())
        }
        _ => Err("dove salvare la chiave: «saved» o «session»".into()),
    }
}

/// Scollega: toglie la chiave salvata e quella della sessione (la variabile d'ambiente resta: è dell'utente).
pub fn key_clear(dir: &Path, id: &str) -> Result<String, String> {
    provider(id)?;
    if let Some(m) = SESSION_KEYS.lock().unwrap().as_mut() {
        m.remove(id);
    }
    let f = key_file(dir, id);
    if f.exists() {
        std::fs::remove_file(&f).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    Ok("Chiave tolta da KlyvCode.".into())
}

// ---------------------------------------------------------------- trasporto (curl)

fn conf_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Indirizzo consentito: HTTPS, oppure HTTP solo verso questo computer.
pub fn url_allowed(u: &str) -> Result<bool, String> {
    let lower = u.to_ascii_lowercase();
    if lower.starts_with("https://") {
        return Ok(false);
    }
    if let Some(rest) = lower.strip_prefix("http://") {
        let host = rest.split(['/', '?']).next().unwrap_or("");
        let host = host.rsplit_once(':').map(|(h, port)| if port.chars().all(|c| c.is_ascii_digit()) { h } else { host }).unwrap_or(host);
        if matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
            return Ok(true);
        }
        return Err("HTTP senza cifratura è consentito solo verso questo computer (localhost): usa https://".into());
    }
    Err("l'indirizzo deve cominciare con https:// (o http://localhost per i modelli locali)".into())
}

static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Richiesta HTTP con curl. Le intestazioni (con le chiavi) arrivano a curl dall'input,
/// non dalla riga di comando; il corpo da un file temporaneo cancellato subito dopo.
pub fn http(url: &str, headers: &[(String, String)], body: Option<&str>, timeout: Duration) -> Result<(u16, String), String> {
    let local = url_allowed(url)?;
    let mut conf = format!("url = {}\n", conf_quote(url));
    for (k, v) in headers {
        conf.push_str(&format!("header = {}\n", conf_quote(&format!("{k}: {v}"))));
    }
    let tmp = if let Some(b) = body {
        let f = std::env::temp_dir().join(format!(
            "klyvcode-ai-{}-{}.json",
            std::process::id(),
            TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::write(&f, b).map_err(|e| format!("file temporaneo: {e}"))?;
        conf.push_str(&format!("data-binary = {}\n", conf_quote(&format!("@{}", f.display()))));
        conf.push_str("header = \"Content-Type: application/json\"\n");
        Some(f)
    } else {
        None
    };
    let mut c = Command::new("curl");
    c.args(["-sS", "--config", "-", "-w", "\n%{http_code}", "--max-time"]).arg(timeout.as_secs().max(5).to_string());
    if !local {
        c.args(["--proto", "=https", "--proto-redir", "=https"]);
    }
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = (|| {
        let mut ch = c.spawn().map_err(|e| format!("curl non disponibile ({e}): serve Windows 10 versione 1803 o successiva"))?;
        ch.stdin.take().unwrap().write_all(conf.as_bytes()).map_err(|e| e.to_string())?;
        ch.wait_with_output().map_err(|e| e.to_string())
    })();
    if let Some(f) = tmp {
        let _ = std::fs::remove_file(f);
    }
    let out = out?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
    let code: u16 = code.trim().parse().unwrap_or(0);
    if code == 0 {
        let e = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if e.is_empty() { "nessuna risposta dal servizio".into() } else { format!("connessione non riuscita: {e}") });
    }
    Ok((code, body.to_string()))
}

// ---------------------------------------------------------------- richieste dei provider

fn base_of(p: &Provider, pc: &ProvCfg) -> Result<String, String> {
    let b = if p.base.is_empty() || (p.wire == Wire::Ollama && !pc.base.trim().is_empty()) { pc.base.trim() } else { p.base };
    if b.is_empty() {
        return Err(format!("{}: manca l'indirizzo del servizio", p.name));
    }
    url_allowed(b)?;
    Ok(b.trim_end_matches('/').to_string())
}

fn auth(p: &Provider, key: &str) -> Vec<(String, String)> {
    match p.wire {
        Wire::Anthropic => vec![("x-api-key".into(), key.into()), ("anthropic-version".into(), "2023-06-01".into())],
        Wire::OpenAi if !key.is_empty() => vec![("Authorization".into(), format!("Bearer {key}"))],
        Wire::Gemini => vec![("x-goog-api-key".into(), key.into())],
        _ => vec![],
    }
}

/// Corpo della richiesta di conversazione (un solo messaggio dell'utente più le istruzioni).
pub fn chat_body(wire: Wire, model: &str, system: &str, prompt: &str) -> String {
    match wire {
        Wire::Anthropic => format!(
            r#"{{"model":{},"max_tokens":4096,"system":{},"messages":[{{"role":"user","content":{}}}]}}"#,
            json_str(model),
            json_str(system),
            json_str(prompt)
        ),
        Wire::OpenAi => format!(
            r#"{{"model":{},"messages":[{{"role":"system","content":{}}},{{"role":"user","content":{}}}]}}"#,
            json_str(model),
            json_str(system),
            json_str(prompt)
        ),
        Wire::Gemini => format!(
            r#"{{"systemInstruction":{{"parts":[{{"text":{}}}]}},"contents":[{{"role":"user","parts":[{{"text":{}}}]}}]}}"#,
            json_str(system),
            json_str(prompt)
        ),
        Wire::Ollama => format!(
            r#"{{"model":{},"stream":false,"messages":[{{"role":"system","content":{}}},{{"role":"user","content":{}}}]}}"#,
            json_str(model),
            json_str(system),
            json_str(prompt)
        ),
    }
}

fn err_message(j: &Json) -> Option<String> {
    let e = j.get("error")?;
    Some(
        e.get("message")
            .and_then(Json::as_str)
            .map(str::to_string)
            .or_else(|| e.as_str().map(str::to_string))
            .unwrap_or_else(|| e.dump()),
    )
}

/// Testo della risposta.
pub fn chat_text(wire: Wire, body: &str) -> Result<String, String> {
    let j = json::parse(body).map_err(|e| format!("risposta non leggibile: {e}"))?;
    if let Some(m) = err_message(&j) {
        return Err(m);
    }
    let t = match wire {
        Wire::Anthropic => j.get("content").and_then(Json::as_array).map(|a| {
            a.iter().filter_map(|b| b.get("text").and_then(Json::as_str)).collect::<Vec<_>>().join("")
        }),
        Wire::OpenAi => j.get("choices").and_then(|c| c.idx(0)).and_then(|c| c.get("message")).and_then(|m| m.get("content")).and_then(Json::as_str).map(str::to_string),
        Wire::Gemini => j
            .get("candidates")
            .and_then(|c| c.idx(0))
            .and_then(|c| c.get("content"))
            .and_then(|c| c.get("parts"))
            .and_then(Json::as_array)
            .map(|a| a.iter().filter_map(|p| p.get("text").and_then(Json::as_str)).collect::<Vec<_>>().join("")),
        Wire::Ollama => j.get("message").and_then(|m| m.get("content")).and_then(Json::as_str).map(str::to_string),
    };
    t.filter(|s| !s.is_empty()).ok_or_else(|| "il servizio non ha restituito testo".into())
}

/// Nomi dei modelli dall'elenco del servizio.
pub fn models_list(wire: Wire, body: &str) -> Result<Vec<String>, String> {
    let j = json::parse(body).map_err(|e| format!("risposta non leggibile: {e}"))?;
    if let Some(m) = err_message(&j) {
        return Err(m);
    }
    let (arr, field) = match wire {
        Wire::Ollama => (j.get("models"), "name"),
        Wire::Gemini => (j.get("models"), "name"),
        _ => (j.get("data"), "id"),
    };
    let mut v: Vec<String> = arr
        .and_then(Json::as_array)
        .map(|a| {
            a.iter()
                .filter(|m| wire != Wire::Gemini || m.get("supportedGenerationMethods").and_then(Json::as_array).is_none_or(|s| s.iter().any(|x| x.as_str() == Some("generateContent"))))
                .filter_map(|m| m.get(field).and_then(Json::as_str))
                .map(|s| s.trim_start_matches("models/").to_string())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.dedup();
    Ok(v)
}

struct Ready {
    p: &'static Provider,
    base: String,
    key: String,
    model: String,
}

/// Controlli comuni prima di qualunque connessione: AI accesa, provider attivo, chiave presente.
fn ready(dir: &Path, id: &str, model: &str) -> Result<Ready, String> {
    let c = load(dir);
    if !c.enabled {
        return Err("L'intelligenza artificiale è spenta (Impostazioni → Intelligenza artificiale). Nessun dato è stato inviato.".into());
    }
    let p = provider(id)?;
    let pc = c.provs.get(id).cloned().unwrap_or_default();
    if !pc.enabled {
        return Err(format!("{} non è attivo nelle impostazioni dell'AI. Nessun dato è stato inviato.", p.name));
    }
    let base = base_of(p, &pc)?;
    let (src, key) = key_of(dir, p);
    if !p.env.is_empty() && src == KeySrc::None && p.id != "custom" {
        return Err(format!("{}: manca la chiave API (salvala nelle impostazioni o usa la variabile {}).", p.name, p.env));
    }
    let model = if model.trim().is_empty() { pc.model.clone() } else { model.trim().to_string() };
    Ok(Ready { p, base, key, model })
}

fn log(dir: &Path, line: &str) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let f = dir.join("ai-registro.txt");
    if let Ok(mut h) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
        let _ = writeln!(h, "{now}\t{line}");
    }
}

pub fn models(dir: &Path, id: &str) -> Result<Vec<String>, String> {
    let r = ready(dir, id, "")?;
    let url = match r.p.wire {
        Wire::Ollama => format!("{}/api/tags", r.base),
        Wire::Anthropic => format!("{}/v1/models", r.base),
        _ => format!("{}/models", r.base),
    };
    log(dir, &format!("elenco modelli\t{}", r.p.id));
    let (code, body) = http(&url, &auth(r.p, &r.key), None, Duration::from_secs(30))?;
    let list = models_list(r.p.wire, &body).map_err(|e| format!("{} (HTTP {code}): {e}", r.p.name))?;
    if !(200..300).contains(&code) {
        return Err(format!("{} ha risposto HTTP {code}", r.p.name));
    }
    Ok(list)
}

pub fn chat(dir: &Path, id: &str, model: &str, system: &str, prompt: &str) -> Result<String, String> {
    let r = ready(dir, id, model)?;
    if r.model.is_empty() {
        return Err(format!("{}: scegli un modello", r.p.name));
    }
    if prompt.trim().is_empty() {
        return Err("niente da inviare".into());
    }
    if prompt.len() > 400_000 {
        return Err("testo troppo lungo da inviare (massimo circa 400 000 caratteri)".into());
    }
    let url = match r.p.wire {
        Wire::Anthropic => format!("{}/v1/messages", r.base),
        Wire::OpenAi => format!("{}/chat/completions", r.base),
        Wire::Gemini => format!("{}/models/{}:generateContent", r.base, r.model),
        Wire::Ollama => format!("{}/api/chat", r.base),
    };
    log(dir, &format!("richiesta\t{}\t{}\t{} caratteri", r.p.id, r.model, prompt.chars().count() + system.chars().count()));
    let (code, body) = http(&url, &auth(r.p, &r.key), Some(&chat_body(r.p.wire, &r.model, system, prompt)), Duration::from_secs(180))?;
    match chat_text(r.p.wire, &body) {
        Ok(t) if (200..300).contains(&code) => Ok(t),
        Ok(_) => Err(format!("{} ha risposto HTTP {code}", r.p.name)),
        Err(e) => Err(format!("{} (HTTP {code}): {e}", r.p.name)),
    }
}

// ---------------------------------------------------------------- API per l'interfaccia

fn status_json(dir: &Path) -> String {
    let c = load(dir);
    let provs: Vec<String> = PROVIDERS
        .iter()
        .map(|p| {
            let pc = c.provs.get(p.id).cloned().unwrap_or_default();
            let (src, _) = key_of(dir, p);
            format!(
                r#"{{"id":{},"name":{},"enabled":{},"model":{},"suggested":{},"base":{},"fixedBase":{},"needsKey":{},"env":{},"keySource":{},"keyLabel":{},"site":{}}}"#,
                json_str(p.id),
                json_str(p.name),
                pc.enabled,
                json_str(&pc.model),
                json_str(p.model),
                json_str(&pc.base),
                json_str(p.base),
                !p.env.is_empty(),
                json_str(p.env),
                json_str(src.code()),
                json_str(&src.label()),
                json_str(p.site)
            )
        })
        .collect();
    format!(
        r#"{{"enabled":{},"default":{},"canSave":{},"providers":[{}]}}"#,
        c.enabled,
        json_str(&c.default),
        CAN_SAVE,
        provs.join(",")
    )
}

fn agents_json() -> String {
    let v: Vec<String> = AGENTS
        .iter()
        .map(|(cmd, name, site)| {
            let found = klyvcode_run::find_working(cmd);
            format!(
                r#"{{"cmd":{},"name":{},"site":{},"installed":{},"path":{}}}"#,
                json_str(cmd),
                json_str(name),
                json_str(site),
                found.is_some(),
                json_str(&found.map(|p| p.display().to_string()).unwrap_or_default())
            )
        })
        .collect();
    format!("[{}]", v.join(","))
}

/// Apre un agente (programma ufficiale da riga di comando) in una finestra di terminale del
/// sistema, nella cartella del progetto: questi programmi ridisegnano lo schermo e nel terminale
/// integrato di KlyvCode non funzionerebbero. Solo i comandi dell'elenco AGENTS.
pub fn agent_open(cmd: &str, dir: &Path) -> Result<String, String> {
    let (c, name, _) = AGENTS.iter().find(|(c, _, _)| *c == cmd).ok_or("agente sconosciuto")?;
    if !dir.is_dir() {
        return Err(format!("la cartella non esiste: {}", dir.display()));
    }
    let exe = klyvcode_run::find_working(c).ok_or_else(|| format!("{name} non è installato su questo computer"))?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut k = Command::new("cmd");
        k.raw_arg(format!("/c start \"{name}\" /D \"{}\" cmd /k \"\"{}\"\"", dir.display(), exe.display()));
        k.creation_flags(0x0800_0000);
        k.spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!("tell application \"Terminal\" to do script \"cd '{}' && '{}'\"", dir.display().to_string().replace('\'', ""), exe.display().to_string().replace('\'', ""));
        Command::new("osascript").args(["-e", &script]).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let term = ["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "xterm"].iter().find_map(|t| klyvcode_run::find_working(t).map(|p| (t.to_string(), p))).ok_or("nessun programma di terminale trovato (es. gnome-terminal, konsole, xterm)")?;
        let mut k = Command::new(&term.1);
        k.current_dir(dir);
        if term.0 == "gnome-terminal" {
            k.arg("--").arg(&exe);
        } else {
            k.arg("-e").arg(&exe);
        }
        k.spawn().map_err(|e| e.to_string())?;
    }
    Ok(format!("{name} si è aperto in una finestra di terminale nella cartella del progetto."))
}

fn arg<'a>(p: &'a Params, k: &str) -> &'a str {
    p.get(k).map(String::as_str).unwrap_or("")
}

pub fn api(name: &str, p: &Params) -> Option<Res> {
    if !name.starts_with("ai_") {
        return None;
    }
    let ok = |t: String| Ok(Reply { text: t });
    let run = || -> Res {
        let dir = cfg_dir()?;
        match name {
            "ai_status" => ok(status_json(&dir)),
            "ai_set" => {
                let mut c = load(&dir);
                if let Some(v) = p.get("enabled") {
                    c.enabled = v == "1";
                }
                if let Some(v) = p.get("default") {
                    if !v.is_empty() {
                        provider(v)?;
                    }
                    c.default = v.clone();
                }
                let id = arg(p, "provider");
                if !id.is_empty() {
                    let pr = provider(id)?;
                    let e = c.provs.entry(id.to_string()).or_default();
                    if let Some(v) = p.get("pEnabled") {
                        e.enabled = v == "1";
                    }
                    if let Some(v) = p.get("model") {
                        e.model = v.trim().chars().take(200).collect();
                    }
                    if let Some(v) = p.get("base") {
                        let v = v.trim();
                        if !v.is_empty() {
                            if !pr.base.is_empty() && pr.wire != Wire::Ollama {
                                return Err(format!("l'indirizzo di {} è fisso", pr.name));
                            }
                            url_allowed(v)?;
                        }
                        e.base = v.to_string();
                    }
                }
                save(&dir, &c)?;
                ok(status_json(&dir))
            }
            "ai_key_set" => ok(json_str(&key_set(&dir, arg(p, "provider"), arg(p, "key"), arg(p, "where"))?)),
            "ai_key_clear" => ok(json_str(&key_clear(&dir, arg(p, "provider"))?)),
            "ai_models" => {
                let l = models(&dir, arg(p, "provider"))?;
                ok(format!("[{}]", l.iter().map(|s| json_str(s)).collect::<Vec<_>>().join(",")))
            }
            "ai_chat" => {
                if arg(p, "confirm") != "1" {
                    return Err("serve la conferma dell'utente prima di inviare".into());
                }
                ok(json_str(&chat(&dir, arg(p, "provider"), arg(p, "model"), arg(p, "system"), arg(p, "prompt"))?))
            }
            "ai_agents" => {
                if !load(&dir).enabled {
                    return Err("L'intelligenza artificiale è spenta (Impostazioni → Intelligenza artificiale).".into());
                }
                ok(agents_json())
            }
            "ai_agent_open" => {
                if !load(&dir).enabled {
                    return Err("L'intelligenza artificiale è spenta (Impostazioni → Intelligenza artificiale).".into());
                }
                if arg(p, "confirm") != "1" {
                    return Err("serve la conferma dell'utente".into());
                }
                ok(json_str(&agent_open(arg(p, "cmd"), Path::new(arg(p, "dir")))?))
            }
            "ai_log" => {
                let t = std::fs::read_to_string(dir.join("ai-registro.txt")).unwrap_or_default();
                let lines: Vec<&str> = t.lines().rev().take(200).collect();
                ok(json_str(&lines.join("\n")))
            }
            _ => Err(format!("azione AI sconosciuta: {name}")),
        }
    };
    Some(run())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex as M};

    fn tmpdir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lc_ai_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Server finto: risponde con `reply` e ricorda richiesta e intestazioni.
    fn mock(reply: &'static str) -> (u16, Arc<M<Vec<String>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let seen = Arc::new(M::new(Vec::new()));
        let s2 = Arc::clone(&seen);
        std::thread::spawn(move || {
            for c in l.incoming() {
                let Ok(mut c) = c else { break };
                let mut r = BufReader::new(c.try_clone().unwrap());
                let mut head = String::new();
                let mut len = 0usize;
                loop {
                    let mut line = String::new();
                    if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                    head.push_str(&line);
                }
                let mut body = vec![0; len];
                let _ = r.read_exact(&mut body);
                s2.lock().unwrap().push(format!("{head}\n{}", String::from_utf8_lossy(&body)));
                let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).as_bytes());
            }
        });
        (port, seen)
    }

    #[test]
    fn everything_is_off_by_default_and_nothing_is_sent() {
        let d = tmpdir("off");
        let c = load(&d);
        assert!(!c.enabled);
        let (port, seen) = mock(r#"{"message":{"content":"ciao"}}"#);
        // configurazione del provider senza accendere l'interruttore generale
        let mut c = Config::default();
        c.provs.insert("ollama".into(), ProvCfg { enabled: true, model: "m".into(), base: format!("http://127.0.0.1:{port}") });
        save(&d, &c).unwrap();
        let e = chat(&d, "ollama", "", "sys", "domanda").unwrap_err();
        assert!(e.contains("spenta"), "{e}");
        assert!(models(&d, "ollama").unwrap_err().contains("spenta"));
        std::thread::sleep(Duration::from_millis(100));
        assert!(seen.lock().unwrap().is_empty(), "con l'AI spenta non deve partire nessuna richiesta");
        // provider spento: niente
        c.enabled = true;
        c.provs.get_mut("ollama").unwrap().enabled = false;
        save(&d, &c).unwrap();
        assert!(chat(&d, "ollama", "", "sys", "domanda").unwrap_err().contains("non è attivo"));
        assert!(seen.lock().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn ollama_and_openai_compatible_requests_go_through_curl() {
        if klyvcode_run::find_working("curl").is_none() {
            return;
        }
        let d = tmpdir("on");
        let (op, oseen) = mock(r#"{"model":"llama3","message":{"role":"assistant","content":"Risposta locale"}}"#);
        let (cp, cseen) = mock(r#"{"choices":[{"message":{"role":"assistant","content":"Risposta compatibile"}}]}"#);
        let mut c = Config { enabled: true, ..Default::default() };
        c.provs.insert("ollama".into(), ProvCfg { enabled: true, model: "llama3".into(), base: format!("http://127.0.0.1:{op}") });
        c.provs.insert("custom".into(), ProvCfg { enabled: true, model: "modello-x".into(), base: format!("http://localhost:{cp}/v1") });
        save(&d, &c).unwrap();
        assert_eq!(chat(&d, "ollama", "", "Sei un aiuto", "Spiega x = 1").unwrap(), "Risposta locale");
        let req = oseen.lock().unwrap()[0].clone();
        assert!(req.starts_with("POST /api/chat"), "{req}");
        assert!(req.contains("\"stream\":false") && req.contains("Spiega x = 1"), "{req}");
        // chiave solo per la sessione: arriva come intestazione, non nella riga di comando
        key_set(&d, "custom", "sk-prova-12345", "session").unwrap();
        assert_eq!(chat(&d, "custom", "", "s", "domanda").unwrap(), "Risposta compatibile");
        let req = cseen.lock().unwrap()[0].clone();
        assert!(req.starts_with("POST /v1/chat/completions"), "{req}");
        assert!(req.to_ascii_lowercase().contains("authorization: bearer sk-prova-12345"), "{req}");
        assert!(req.contains("\"model\":\"modello-x\""), "{req}");
        // registro: senza contenuto
        let logt = std::fs::read_to_string(d.join("ai-registro.txt")).unwrap();
        assert!(logt.contains("ollama") && logt.contains("custom"), "{logt}");
        assert!(!logt.contains("Spiega") && !logt.contains("sk-prova"), "{logt}");
        // scollega: la chiave della sessione sparisce
        key_clear(&d, "custom").unwrap();
        assert_eq!(key_of(&d, provider("custom").unwrap()).0, KeySrc::None);
        // lo stato non contiene mai la chiave
        key_set(&d, "custom", "sk-segreta-999", "session").unwrap();
        let st = status_json(&d);
        assert!(!st.contains("sk-segreta") && st.contains("\"keySource\":\"session\""), "{st}");
        key_clear(&d, "custom").unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn request_bodies_and_answers_of_every_wire_format() {
        let b = chat_body(Wire::Anthropic, "claude-x", "sys", "ciao \"tu\"");
        let j = json::parse(&b).unwrap();
        assert_eq!(j.get("system").unwrap().as_str(), Some("sys"));
        assert_eq!(j.get("messages").unwrap().idx(0).unwrap().get("content").unwrap().as_str(), Some("ciao \"tu\""));
        let g = json::parse(&chat_body(Wire::Gemini, "g", "s", "p")).unwrap();
        assert!(g.get("contents").is_some() && g.get("systemInstruction").is_some());
        assert_eq!(chat_text(Wire::Anthropic, r#"{"content":[{"type":"text","text":"A"},{"type":"text","text":"B"}]}"#).unwrap(), "AB");
        assert_eq!(chat_text(Wire::Gemini, r#"{"candidates":[{"content":{"parts":[{"text":"G"}]}}]}"#).unwrap(), "G");
        assert_eq!(chat_text(Wire::OpenAi, r#"{"error":{"message":"Invalid API key"}}"#).unwrap_err(), "Invalid API key");
        assert_eq!(models_list(Wire::OpenAi, r#"{"data":[{"id":"b"},{"id":"a"}]}"#).unwrap(), vec!["a", "b"]);
        assert_eq!(models_list(Wire::Ollama, r#"{"models":[{"name":"llama3:8b"}]}"#).unwrap(), vec!["llama3:8b"]);
        assert_eq!(
            models_list(Wire::Gemini, r#"{"models":[{"name":"models/gemini-x","supportedGenerationMethods":["generateContent"]},{"name":"models/embed","supportedGenerationMethods":["embedContent"]}]}"#).unwrap(),
            vec!["gemini-x"]
        );
    }

    #[test]
    fn urls_keys_and_confirmation_are_checked() {
        assert_eq!(url_allowed("https://api.x.com/v1"), Ok(false));
        assert_eq!(url_allowed("http://127.0.0.1:11434"), Ok(true));
        assert_eq!(url_allowed("http://localhost/v1"), Ok(true));
        assert!(url_allowed("http://esempio.it").is_err());
        assert!(url_allowed("ftp://x").is_err());
        assert!(check_key("abc").is_err());
        assert!(check_key("sk-ok-12345678").is_ok());
        assert!(check_key("sk ok 12345678").is_err());
        let d = tmpdir("keys");
        if !CAN_SAVE {
            assert!(key_set(&d, "openai", "sk-ok-12345678", "saved").is_err(), "senza DPAPI la chiave non si salva in chiaro");
            assert!(!key_file(&d, "openai").exists());
        }
        assert!(key_set(&d, "ollama", "sk-ok-12345678", "session").is_err());
        let mut pm = Params::new();
        pm.insert("provider".into(), "ollama".into());
        pm.insert("prompt".into(), "x".into());
        let e = api("ai_chat", &pm).unwrap().unwrap_err();
        assert!(e.contains("conferma"), "{e}");
        assert!(api("open", &pm).is_none());
        assert!(agent_open("rm", &d).unwrap_err().contains("sconosciuto"), "solo gli agenti dell'elenco");
        assert!(agent_open("claude", &d.join("manca")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Prova con un Ollama vero, se è in esecuzione su questo computer (per esempio sul PC Windows).
    #[test]
    fn real_ollama_if_running() {
        if std::env::var("LC_TEST_OLLAMA").is_err() {
            return;
        }
        let Ok((code, body)) = http("http://127.0.0.1:11434/api/tags", &[], None, Duration::from_secs(5)) else {
            return;
        };
        if code != 200 {
            return;
        }
        let list = models_list(Wire::Ollama, &body).unwrap();
        let Some(m) = list.first() else { return };
        let d = tmpdir("ollama_real");
        let mut c = Config { enabled: true, ..Default::default() };
        c.provs.insert("ollama".into(), ProvCfg { enabled: true, model: m.clone(), base: String::new() });
        save(&d, &c).unwrap();
        let t = chat(&d, "ollama", "", "Rispondi con una sola parola.", "Di' «ciao».").unwrap();
        assert!(!t.trim().is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}
