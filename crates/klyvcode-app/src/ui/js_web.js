"use strict";
/* ===================== Esegui per il web =====================
   Il pulsante Esegui (lo stesso di sempre, F5) chiede prima a KlyvCode che cosa è il file
   (web_detect, in webrun.rs): pagina HTML, CSS, JavaScript da browser, SVG/XML/JSON,
   pagina PHP, progetto npm (React, Vue, Angular, Svelte, Vite, server Node.js) o componente
   senza progetto. Le pagine si aprono nell'anteprima integrata (pannello a destra) servite
   da KlyvCode stesso, con i file collegati, le altre pagine e gli errori JavaScript;
   PHP e progetti npm avviano il loro server su 127.0.0.1 e compaiono nel terminale.
   Tutto il resto (Python, Node.js da riga di comando, C, …) segue la strada di sempre. */

const WEB = {mode: "", detect: null, path: "", log: [], pid: 0, abs: "", watch: 0};

/* chiamata da runPath: true se il file è web e se ne è occupato Esegui per il web */
async function webRunTry(path) {
  let d; try { d = await callJ("web_detect", {path, cwd: cwd || ""}); } catch (e) { return false; }
  if (d.kind === "program") return false;
  WEB.detect = d; WEB.path = path;
  if (d.kind === "static") { await webStatic(path, d, false); return true; }
  if (d.kind === "orphan_css") {
    const v = await dialog("Foglio di stile senza pagina HTML", [el("p", {textContent: d.message, style: "white-space:pre-wrap"})],
      [{label: "Chiudi", value: null}, {label: "Mostralo su una pagina di prova", cls: "primary", value: "prova"}]);
    if (v) await webStatic(path, d, false);
    return true;
  }
  if (d.kind === "needs_project") { await showMsg(d.message); return true; }
  if (d.kind === "php" || d.kind === "npm") { await webServer(path, d); return true; }
  return false;
}

/* pagine statiche: anteprima integrata servita da KlyvCode (cartella del progetto, file collegati, pagine) */
async function webStatic(path, d, net) {
  const t = tabs.find((x) => x.path === path);
  const params = {path, root: d.root, entry: d.entry, net: net ? "1" : ""};
  if (d.page_text) params.text = d.page_text;
  else if (t && d.entry && samePath(join(d.root, d.entry), path)) params.text = t.ta ? t.ta.value : t.text;
  let r; try { r = await callJ("preview_open", params); } catch (e) { showMsg(e.message); return; }
  PV.path = d.page_text ? "" : (samePath(join(d.root, d.entry), path) ? path : "");
  PV.url = r.url; PV.note = r.note; PV.n++; PV.ext = ""; PV.net = !!net;
  WEB.mode = "static"; WEB.log = []; WEB.pid = 0;
  showRight(true, "prev");
  setMsg((d.lang ? d.lang + ": " : "") + "anteprima di " + d.entry.split("/").pop() + ".");
}

/* PHP e progetti npm: server locale (127.0.0.1) avviato come gli altri programmi, poi anteprima */
async function webServer(path, d) {
  if (d.status === "no_tool") {
    const v = await dialog("Ambiente non installato", [el("p", {textContent: d.message})], [{label: "Chiudi", value: null}, {label: "Compilatori e interpreti…", value: "comp"}]);
    if (v === "comp") compilersDialog();
    return;
  }
  if (d.status === "project_error") { await showMsg("Errore del progetto. " + d.message); return; }
  if (d.status === "missing_deps") {
    const v = await dialog("Dipendenze mancanti", [el("p", {textContent: d.message}),
      el("div", {className: "note", textContent: "«npm install» scarica da internet i pacchetti elencati in package.json e li mette in node_modules, nella cartella del progetto: " + d.root + ". Gli script di installazione dei pacchetti girano con i tuoi permessi."})],
    [{label: "Annulla", value: null}, {label: "Esegui npm install", cls: "primary", value: "install"}]);
    if (v !== "install") return;
    try {
      const info = await callJ("web_start", {path, cwd: cwd || "", mode: "install", confirm: "1"});
      const p = addProc(info); p.file = path; renderPTabs(); showTerm(true);
      setMsg("npm install in corso: quando finisce premi di nuovo Esegui.");
    } catch (e) { showMsg(e.message); }
    return;
  }
  const what = d.kind === "php" ? "il server PHP locale (php -S)" : "il server di sviluppo («npm run " + d.script + "»)";
  const key = "web\n" + path + "\n" + d.kind + d.script;
  if (!PR.okRun.has(key)) {
    const [rem, remL] = chk("Non chiedermelo più per questo progetto (finché non chiudi KlyvCode)");
    const v = await dialog("Avviare " + (d.kind === "php" ? "il server PHP?" : "il progetto?"), [
      el("p", {textContent: (d.lang ? d.lang + ". " : "") + "Esegui avvia " + what + " nella cartella " + d.root + "."}),
      el("p", {textContent: "Il codice del progetto gira con i tuoi permessi, come se lo lanciassi tu da un terminale. Il server ascolta solo su questo PC (127.0.0.1), non sulla rete."}), remL],
    [{label: "Annulla", value: null}, {label: "Avvia", cls: "primary", value: true}]);
    if (!v) return;
    if (rem.checked) PR.okRun.add(key);
  }
  const old = PR.list.find((p) => p.kind === "run" && p.running && p.file === path && p.web);
  if (old) await stopProc(old);
  let info; try { info = await callJ("web_start", {path, cwd: cwd || "", confirm: "1"}); }
  catch (e) { showMsg(e.message); return; }
  const p = addProc(info); p.file = path; p.web = true; renderPTabs(); showTerm(true);
  WEB.mode = "server"; WEB.pid = info.id; WEB.log = []; WEB.detect = info.web;
  PV.path = ""; PV.n++;
  if (d.kind === "php") { await webShowUrl(info.url, p); return; }
  /* npm: si aspetta l'indirizzo che il server scrive nel terminale (Vite, Angular, CRA, Next, Express…) */
  setMsg("Avvio del server di sviluppo («npm run " + d.script + "»)… l'anteprima si apre quando è pronto.");
  clearTimeout(WEB.watch);
  const t0 = Date.now();
  const look = () => {
    const out = (p.chunks || []).map((c) => c[1]).join("").replace(/\x1b\[[0-9;]*[A-Za-z]/g, "");
    const m = /(https?:\/\/(?:localhost|127\.0\.0\.1|\[::1\]):\d+[^\s'"]*)/.exec(out);
    if (m) { webShowUrl(m[1].replace("https://", "http://").replace("[::1]", "127.0.0.1"), p); return; }
    if (!p.running) { setMsg("Errore di avvio: il server si è fermato" + (p.exit != null ? " (codice " + p.exit + ")" : "") + ". Leggi il terminale."); return; }
    if (Date.now() - t0 > 120000) { setMsg("Il server non ha ancora scritto un indirizzo: controlla il terminale. Puoi aprire " + info.url + " dal pannello Anteprima."); PV.ext = info.url; PV.url = info.url; showRight(true, "prev"); return; }
    WEB.watch = setTimeout(look, 500);
  };
  look();
}
async function webShowUrl(url, p) {
  PV.ext = url; PV.url = url; PV.note = "Servita da " + (p && p.label ? p.label : "un server locale") + " su questo PC. Gli errori del server compaiono nel terminale.";
  showRight(true, "prev");
  setMsg("In esecuzione: " + url);
}

/* errori JavaScript, risorse mancanti e console delle pagine servite da KlyvCode (script iniettato) */
window.addEventListener("message", (e) => {
  const f = $("pvframe"), m = e.data;
  if (!f || e.source !== f.contentWindow || !m || m.lcpv !== 1) return;
  if (m.k === "load") { WEB.page = m.u; const s = $("pvpage"); if (s) { const rel = decodeURIComponent(m.u.split("/").slice(3).join("/")); if ([...s.options].some((o) => o.value === rel)) s.value = rel; } return; }
  WEB.log.push({k: m.k, m: m.m});
  if (WEB.log.length > 200) WEB.log.shift();
  webDrawLog();
});
function webDrawLog() {
  const box = $("pvlog"); if (!box) return;
  box.textContent = "";
  const errs = WEB.log.filter((x) => x.k === "err" || x.k === "error").length;
  box.appendChild(el("div", {className: "grp", textContent: errs ? "⚠ Errori della pagina: " + errs : "Console della pagina", style: errs ? "color:var(--err2)" : ""}));
  WEB.log.slice(-60).forEach((x) => box.appendChild(el("div", {className: "mono", style: "white-space:pre-wrap;font-size:12px;" + (x.k === "err" || x.k === "error" ? "color:var(--err2)" : x.k === "warn" ? "color:#e5c07b" : ""), textContent: (x.k === "err" ? "✖ " : x.k === "error" ? "console.error: " : x.k === "warn" ? "⚠ " : "› ") + x.m})));
}
function webSaved(t) {
  // CSS, JS o immagini salvati: l'anteprima statica si ricarica con i file nuovi
  if (WEB.mode === "static" && PV.url && !PV.ext) PV.n++;
}
function webAbsUrl() { return PV.ext ? PV.url : location.origin + PV.url; }

/* pannello Anteprima: pagina del sito, ricarica, browser esterno, internet, ferma il server, console */
function rPrev(b) {
  $("rside").classList.add("wide");
  if (!PV.url) {
    b.appendChild(el("div", {className: "note", textContent: "Premi Esegui (F5) su una pagina .html, un file .css o .js da browser, una pagina .php o un file di un progetto React/Vue/Angular/Svelte: l'anteprima si apre qui."}));
    b.appendChild(el("button", {className: "btn primary", textContent: "Anteprima del file aperto", onclick: () => { const t = curTab(); if (t) runPath(t.path); else previewOpen(); }}));
    return;
  }
  const d = WEB.detect, bar = el("div", {className: "row", style: "flex-wrap:wrap;gap:6px"});
  if (WEB.mode === "static" && d && d.pages && d.pages.length > 1) {
    const sel = el("select", {id: "pvpage", title: "Pagine del progetto"}, d.pages.map((p) => el("option", {value: p, textContent: p})));
    sel.value = d.pages.includes(d.entry) ? d.entry : d.pages[0];
    sel.onchange = async () => { await webStatic(join(d.root, sel.value), Object.assign({}, d, {entry: sel.value, page_text: null}), PV.net); };
    bar.appendChild(sel);
  } else bar.appendChild(el("span", {className: "note", textContent: PV.ext ? PV.url : baseName(PV.path || (d ? d.entry : ""))}));
  bar.appendChild(el("button", {className: "btn sm", textContent: "↻ Ricarica", title: "Ricarica la pagina", onclick: () => {
    const t = tabs.find((x) => x.path === PV.path);
    if (t && !PV.ext) previewEdited(t);
    else { const f = $("pvframe"); if (f) f.src = PV.ext ? PV.url : PV.url + "?v=" + (++PV.n); }
  }}));
  bar.appendChild(el("button", {className: "btn sm", textContent: "Apri nel browser", title: "Apre la pagina nel browser predefinito (indirizzo di questo PC)", onclick: async () => {
    try { await call("web_open_external", {url: webAbsUrl()}); } catch (e) { showMsg(e.message); }
  }}));
  if (WEB.mode === "static" && d && d.external && !PV.net) bar.appendChild(el("button", {className: "btn sm", textContent: "Consenti risorse da internet", title: "La pagina usa CDN (" + (d.frameworks.join(", ") || "risorse esterne") + "): sono bloccate finché non le consenti", onclick: () => webStatic(WEB.path, d, true)}));
  const pr = WEB.pid ? PR.list.find((p) => p.id === WEB.pid) : null;
  if (pr && pr.running) bar.appendChild(el("button", {className: "btn sm danger", textContent: "■ Ferma il server", onclick: async () => { await stopProc(pr); renderRight(); }}));
  bar.appendChild(el("button", {className: "btn sm", textContent: "Chiudi anteprima", onclick: async () => { await call("preview_close").catch(() => {}); PV.url = ""; PV.path = ""; PV.ext = ""; WEB.mode = ""; renderRight(); }}));
  b.appendChild(bar);
  const sandbox = PV.ext ? "allow-scripts allow-forms allow-modals allow-same-origin allow-popups" : "allow-scripts allow-forms allow-modals";
  b.appendChild(el("iframe", {sandbox, id: "pvframe", src: PV.ext ? PV.url : PV.url + "?v=" + PV.n, title: "Anteprima", style: "width:100%;flex:1 1 auto;min-height:30vh;border:1px solid var(--line);border-radius:6px;background:#fff"}));
  if (!PV.ext) b.appendChild(el("div", {id: "pvlog", style: "flex:0 0 auto;max-height:22vh;overflow:auto;margin-top:6px"}));
  b.appendChild(el("div", {className: "note", textContent: PV.note + (PV.ext ? " La pagina gira in un riquadro isolato: non può leggere KlyvCode." : " Gli script della pagina girano isolati: non possono leggere KlyvCode né i tuoi file.")}));
  if (!PV.ext) webDrawLog();
}
