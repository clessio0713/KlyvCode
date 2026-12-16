//! Pagine isolate (sandbox del browser, origine opaca) usate dall'interfaccia:
//! - `/tool/ws`: client WebSocket del Hub. La pagina principale non può aprire connessioni
//!   esterne (CSP `connect-src 'self'`); solo questa pagina, che contiene esclusivamente il
//!   codice qui sotto, può collegarsi a indirizzi `ws:`/`wss:`, e lo fa solo quando
//!   l'interfaccia glielo chiede dopo il permesso dell'utente.
//! - `/tool/ext`: motore delle estensioni JavaScript. Nessuna rete (`connect-src 'none'`),
//!   nessun accesso alla pagina principale, ai file o alle impostazioni: l'estensione può
//!   solo chiedere per messaggi le funzioni approvate.

pub const WS_CSP: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; connect-src ws: wss:; base-uri 'none'; form-action 'none'";
pub const EXT_CSP: &str = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; connect-src 'none'; base-uri 'none'; form-action 'none'";

pub const WS_HTML: &str = r#"<!doctype html><meta charset="utf-8"><title>ws</title><script>
"use strict";
let ws = null;
const P = parent, say = (m) => P.postMessage(m, "*");
addEventListener("message", (e) => {
  if (e.source !== P) return;
  const m = e.data || {};
  if (m.cmd === "open") {
    try {
      if (ws) ws.close(1000);
      ws = m.protocols && m.protocols.length ? new WebSocket(m.url, m.protocols) : new WebSocket(m.url);
      ws.binaryType = "arraybuffer";
      const me = ws;
      ws.onopen = () => { if (me === ws) say({ev: "open", proto: ws.protocol, ext: ws.extensions}); };
      ws.onmessage = (x) => { if (me !== ws) return; if (typeof x.data === "string") say({ev: "msg", data: x.data}); else say({ev: "msg", bin: Array.from(new Uint8Array(x.data).slice(0, 65536)), size: x.data.byteLength}); };
      ws.onerror = () => { if (me === ws) say({ev: "error"}); };
      ws.onclose = (x) => { if (me === ws) say({ev: "close", code: x.code, reason: x.reason, clean: x.wasClean}); };
    } catch (err) { say({ev: "error", msg: String(err && err.message || err)}); }
  } else if (m.cmd === "send") {
    if (ws && ws.readyState === 1) { ws.send(m.data); say({ev: "sent", data: m.data}); } else say({ev: "error", msg: "non collegato"});
  } else if (m.cmd === "close" && ws) ws.close(1000, "chiuso da KlyvCode");
});
say({ev: "ready"});
</script>"#;

pub const EXT_HTML: &str = r#"<!doctype html><meta charset="utf-8"><title>ext</title><body><script>
"use strict";
const P = parent, say = (m) => P.postMessage(m, "*"), wait = new Map(), cmds = {};
let seq = 0;
function call(fn, args) { return new Promise((res, rej) => { const id = ++seq; wait.set(id, [res, rej]); say({rpc: fn, args, id}); }); }
window.klyvcode = Object.freeze({
  editor: Object.freeze({getText: () => call("editor.getText", []), getSelection: () => call("editor.getSelection", []), replaceSelection: (t) => call("editor.replaceSelection", [String(t)])}),
  commands: Object.freeze({register: (id, title, fn) => { cmds[String(id)] = fn; return call("commands.register", [String(id), String(title)]); }}),
  notify: (t) => call("notify", [String(t)])
});
window.lonecode = window.klyvcode; // nome di prima: le estensioni scritte per LoneCode funzionano ancora
addEventListener("error", (e) => say({error: String(e.message || e)}));
addEventListener("unhandledrejection", (e) => say({error: String(e.reason && e.reason.message || e.reason)}));
addEventListener("message", (e) => {
  if (e.source !== P) return;
  const m = e.data || {};
  if (typeof m.load === "string") { const s = document.createElement("script"); s.textContent = m.load; document.body.appendChild(s); say({loaded: true}); }
  else if (m.reply) { const w = wait.get(m.reply); if (w) { wait.delete(m.reply); if (m.error) w[1](new Error(m.error)); else w[0](m.value); } }
  else if (m.run) { const f = cmds[m.run]; if (f) Promise.resolve().then(f).catch((err) => say({error: String(err && err.message || err)})); }
});
say({ready: true});
</script>"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_are_isolated() {
        assert!(WS_CSP.starts_with("sandbox allow-scripts;") && !WS_CSP.contains("allow-same-origin"));
        assert!(EXT_CSP.contains("connect-src 'none'") && !EXT_CSP.contains("allow-same-origin"));
        assert!(!WS_HTML.contains("fetch(") && !EXT_HTML.contains("fetch("));
    }
}
