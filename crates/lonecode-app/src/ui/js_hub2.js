/* =====================================================================
   Hub (seconda parte): Database Explorer, WebSocket, Performance Analyzer,
   copertura dei test e motore delle estensioni.
   Tutto vero: i programmi ufficiali (python/sqlite3, psql, mysql, sqlcmd,
   node, go) fanno il lavoro; niente parte senza conferma.
   ===================================================================== */
HUB_CATS.push("Database e prestazioni");

/* ---------- tabella dei risultati (con NULL visibile) ---------- */
function dataTable(t, onRow) {
  const wrap = el("div", {style: "max-height:42vh;overflow:auto;border:1px solid var(--line);border-radius:6px"});
  const tb = el("table", {className: "kvt dtab", style: "width:100%;font-size:12px"});
  tb.appendChild(el("tr", {}, t.cols.map((c) => el("th", {textContent: c, style: "position:sticky;top:0;background:var(--bg2)"}))));
  t.rows.forEach((r) => tb.appendChild(el("tr", {style: onRow ? "cursor:pointer" : "", onclick: onRow ? () => onRow(r) : null}, r.map((v) => el("td", {className: "nt", style: v == null ? "opacity:.55;font-style:italic" : "", textContent: v == null ? "NULL" : (v.length > 300 ? v.slice(0, 299) + "…" : v), title: v || ""})))));
  wrap.appendChild(tb); return wrap;
}

/* ===================== Database Explorer ===================== */
const DBX = {sel: "", info: null, sql: "SELECT 1;", last: null};
async function dbConnDialog(c, info) {
  c = c || {id: "c" + Date.now().toString(36), name: "", engine: "sqlite", file: "", host: "localhost", port: "", user: "", database: ""};
  const eng = el("select", {}, info.engines.map((e) => el("option", {value: e.id, textContent: e.name + (e.tool ? "" : "  (manca il programma)")})));
  eng.value = c.engine;
  const name = txt("es. Negozio locale", c.name), file = txt("Percorso del file .db / .sqlite", c.file || ((curTab() && /\.(db|sqlite3?)$/i.test(curTab().path)) ? curTab().path : ""));
  const host = txt("localhost", c.host), port = txt("predefinita", c.port), user = txt("utente", c.user), db = txt("nome del database", c.database);
  const pw = el("input", {type: "password", placeholder: "lascia vuoto per non cambiarla", autocomplete: "new-password"});
  const where = el("select", {}, [el("option", {value: "session", textContent: "Solo per questa sessione (in memoria)"})].concat(info.can_save ? [el("option", {value: "saved", textContent: "Salvata cifrata (DPAPI, account di Windows)"})] : []));
  const note = el("div", {className: "note"});
  const sqlite = el("div", {}, [labelOf("File del database", file), el("div", {className: "note", textContent: "Il file deve esistere: KlyvCode non crea database per sbaglio. Le query di lettura aprono il file in sola lettura."})]);
  const srv = el("div", {}, [labelOf("Server", host), labelOf("Porta", port), labelOf("Utente", user), labelOf("Database", db), labelOf("Password", pw), labelOf("Dove tenerla", where),
    el("div", {className: "note", textContent: "La password non finisce mai nella riga di comando né nel file delle connessioni: passa al programma ufficiale come variabile d'ambiente."})]);
  const upd = () => { const e = info.engines.find((x) => x.id === eng.value); sqlite.hidden = eng.value !== "sqlite"; srv.hidden = eng.value === "sqlite"; note.textContent = e && e.tool ? "Programma usato: " + e.tool : "Attenzione: " + (e ? e.missing : ""); };
  eng.onchange = upd; upd();
  const v = await dialog(c.name ? "Modifica la connessione" : "Nuova connessione", [labelOf("Tipo", eng), labelOf("Nome", name), sqlite, srv, note],
    [{label: "Annulla", value: null}, {label: "Salva", cls: "primary", value: true}], {wide: true});
  if (!v) return null;
  const nc = {id: c.id, name: name.value.trim() || baseName(file.value) || host.value, engine: eng.value, file: file.value.trim(), host: host.value.trim(), port: port.value.trim(), user: user.value.trim(), database: db.value.trim()};
  await callJ("db_save", nc);
  if (pw.value && eng.value !== "sqlite") await callJ("db_pw_set", {conn: nc.id, password: pw.value, where: where.value});
  return nc;
}
async function dbUI(b) {
  const head = el("div", {className: "row", style: "gap:4px;flex-wrap:wrap"}), side = el("div", {style: "min-width:200px;max-width:260px;flex:0 0 230px"}), mainp = el("div", {style: "flex:1;min-width:0"});
  const n = errNote(), res = el("div"); const sql = mono("Scrivi una query SQL (Ctrl+Invio per eseguire)", DBX.sql, 90);
  b.append(head, n, el("div", {className: "row", style: "align-items:flex-start;gap:10px;margin-top:6px"}, [side, mainp]));
  const conn = () => (DBX.info ? DBX.info.conns.find((x) => x.conn.id === DBX.sel) : null);
  async function load() {
    try { DBX.info = await callJ("db_list"); } catch (e) { n.set(e.message, true); return; }
    if (!DBX.info.conns.some((x) => x.conn.id === DBX.sel)) DBX.sel = DBX.info.conns.length ? DBX.info.conns[0].conn.id : "";
    drawHead(); drawSide();
  }
  function drawHead() {
    head.textContent = "";
    const s = el("select", {"aria-label": "Connessione"}, DBX.info.conns.map((x) => el("option", {value: x.conn.id, textContent: x.conn.name + " · " + x.conn.engine})));
    s.value = DBX.sel; s.onchange = () => { DBX.sel = s.value; drawSide(); res.textContent = ""; };
    const c = conn();
    head.append(DBX.info.conns.length ? s : el("span", {className: "note", textContent: "Nessuna connessione: creane una."}),
      el("button", {className: "btn sm primary", textContent: "+ Nuova connessione", onclick: async () => { try { const nc = await dbConnDialog(null, DBX.info); if (nc) { DBX.sel = nc.id; await load(); } } catch (e) { n.set(e.message, true); } }}));
    if (c) head.append(el("button", {className: "btn sm", textContent: "Modifica", onclick: async () => { try { if (await dbConnDialog(c.conn, DBX.info)) await load(); } catch (e) { n.set(e.message, true); } }}),
      c.conn.engine !== "sqlite" ? el("button", {className: "btn sm", textContent: c.password === "none" ? "Imposta la password" : "Togli la password (" + (c.password === "saved" ? "salvata" : "sessione") + ")", onclick: async () => {
        try { if (c.password === "none") { if (await dbConnDialog(c.conn, DBX.info)) await load(); } else { await callJ("db_pw_clear", {conn: c.conn.id}); toast("Password tolta."); await load(); } } catch (e) { n.set(e.message, true); } }}) : el("span"),
      el("button", {className: "btn sm danger", textContent: "Togli la connessione", onclick: async () => {
        if (!(await confirmBox("Togliere la connessione?", "Si toglie solo la voce «" + c.conn.name + "» da KlyvCode (e la sua password). Il database non viene toccato.", "Togli", true))) return;
        try { await callJ("db_delete", {conn: c.conn.id, confirm: "1"}); DBX.sel = ""; await load(); } catch (e) { n.set(e.message, true); } }}));
    n.set(c ? (c.tool ? "Programma: " + c.tool : "Manca il programma per questo tipo di database (vedi «Modifica»).") : "");
  }
  async function drawSide() {
    side.textContent = ""; const c = conn(); if (!c) return;
    side.appendChild(el("div", {className: "grp", textContent: "Tabelle e viste"}));
    const box = el("div", {style: "max-height:46vh;overflow:auto"}); side.appendChild(box); box.textContent = "…";
    try {
      const t = await callJ("db_tables", {conn: c.conn.id}); box.textContent = "";
      if (!t.rows.length) box.appendChild(el("div", {className: "note", textContent: "Nessuna tabella."}));
      t.rows.forEach((r) => box.appendChild(el("div", {className: "item", style: "cursor:pointer", title: "Colonne e prime 200 righe", onclick: () => showTable(r[0])}, [el("span", {textContent: r[0]}), el("small", {textContent: /view/i.test(r[1] || "") ? "vista" : ""})])));
    } catch (e) { box.textContent = ""; box.appendChild(el("div", {className: "note", style: "color:var(--err2)", textContent: e.message})); }
    side.appendChild(el("button", {className: "btn sm", style: "margin-top:6px", textContent: "Relazioni (chiavi esterne)", onclick: async () => {
      res.textContent = "…"; try { const t = await callJ("db_relations", {conn: c.conn.id}); res.textContent = ""; res.append(el("div", {className: "grp", textContent: "Relazioni: " + t.rows.length}), t.rows.length ? dataTable(t) : el("div", {className: "note", textContent: "Nessuna chiave esterna dichiarata."})); } catch (e) { res.textContent = e.message; } }}));
  }
  async function showTable(name) {
    const c = conn(); res.textContent = "…";
    try {
      const [cols, rows] = await Promise.all([callJ("db_columns", {conn: c.conn.id, table: name}), callJ("db_preview", {conn: c.conn.id, table: name})]);
      res.textContent = "";
      res.append(el("div", {className: "grp", textContent: name + " · colonne"}), dataTable(cols), el("div", {className: "grp", textContent: "Prime righe (" + rows.rows.length + (rows.truncated ? "+" : "") + ")"}), dataTable(rows));
    } catch (e) { res.textContent = ""; res.appendChild(el("div", {className: "note", style: "color:var(--err2)", textContent: e.message})); }
  }
  async function runQ() {
    const c = conn(); if (!c) { n.set("Scegli o crea una connessione.", true); return; }
    DBX.sql = sql.value; res.textContent = "…";
    let r = await api("db_query", {conn: c.conn.id, sql: sql.value, limit: "1000"});
    if (!r.ok && /^CONFERMA/.test(r.error)) {
      res.textContent = "";
      if (!(await confirmBox("Modificare il database?", "Questa query può modificare dati o struttura di «" + c.conn.name + "»:\n\n" + sql.value.slice(0, 600) + "\n\nNon si può annullare da KlyvCode.", "Esegui", true))) return;
      r = await api("db_query", {conn: c.conn.id, sql: sql.value, limit: "1000", confirm: "1"});
    }
    res.textContent = "";
    if (!r.ok) { res.appendChild(el("div", {className: "note", style: "color:var(--err2);white-space:pre-wrap", textContent: r.error})); return; }
    const j = JSON.parse(r.text), t = j.table; DBX.last = t;
    res.append(el("div", {className: "grp", textContent: (t.cols.length ? t.rows.length + (t.truncated ? "+ righe (mostrate le prime 1000)" : " righe") : "Fatto") + (j.readonly ? " · sola lettura" : (t.changed != null ? " · righe modificate: " + t.changed : " · comando di modifica eseguito"))}));
    if (t.cols.length) res.appendChild(dataTable(t));
    if (!j.readonly) drawSide();
  }
  sql.onkeydown = (e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); runQ(); } };
  const exp = (fmt) => async () => {
    const c = conn(); if (!c) return; if (!cwd) { toast("Scegli prima una cartella di lavoro."); return; }
    const name = await askText("Esporta i risultati", "Nome del file (nella cartella di lavoro)", "risultato." + fmt, "Si esportano tutte le righe della query (fino a un milione). Un file esistente non viene sovrascritto.");
    if (!name) return;
    try { const r = await callJ("db_export", {conn: c.conn.id, sql: sql.value, format: fmt, dir: cwd, name}); toast(r.rows + " righe esportate in «" + baseName(r.path) + "»."); openFile(r.path); } catch (e) { showMsg(e.message); }
  };
  mainp.append(sql, el("div", {className: "row", style: "gap:4px;flex-wrap:wrap"}, [el("button", {className: "btn sm primary", textContent: "Esegui la query", onclick: runQ}), fromEditorBtn(sql),
    el("button", {className: "btn sm", textContent: "Esporta CSV", onclick: exp("csv")}), el("button", {className: "btn sm", textContent: "Esporta JSON", onclick: exp("json")}),
    el("button", {className: "btn sm", textContent: "Query in un file nuovo", onclick: () => hubNewFile(sql.value, "sql")})]),
    el("div", {className: "note", textContent: "Le query di sola lettura (SELECT, WITH, EXPLAIN, SHOW…) girano in modalità di sola lettura del database. Tutto il resto chiede conferma prima di partire."}), res);
  load();
}
hubModule({id: "db", name: "Database Explorer", cat: "Database e prestazioni", version: "1.0",
  desc: "SQLite, PostgreSQL, MySQL, MariaDB e SQL Server: connessioni, tabelle, colonne, relazioni, query ed esportazione CSV/JSON",
  deps: ["Python (sqlite3) o sqlite3", "psql", "mysql/mariadb", "sqlcmd"], perms: ["rete: solo verso il server scelto", "file: database SQLite scelto (scrittura solo con conferma)"],
  ui: (b) => dbUI(b),
  test: async () => { const r = await api("db_query", {conn: "nessuna", sql: "SELECT 1"}); if (r.ok) throw new Error("doveva chiedere una connessione valida"); const l = await callJ("db_list"); return eqT(l.engines.length, 5, "tipi di database"); }});

/* ===================== WebSocket ===================== */
const WSX = {frame: null, log: [], state: "chiuso", url: "ws://localhost:8080", proto: ""};
function wsFrame() {
  if (WSX.frame && document.body.contains(WSX.frame)) return WSX.frame;
  const f = el("iframe", {src: "/tool/ws", sandbox: "allow-scripts", title: "WebSocket (isolato)", style: "display:none"});
  document.body.appendChild(f); WSX.frame = f; WSX.ready = new Promise((res) => { WSX.onReady = res; }); return f;
}
addEventListener("message", (e) => {
  if (!WSX.frame || e.source !== WSX.frame.contentWindow) return;
  const m = e.data || {}, t = new Date().toLocaleTimeString();
  if (m.ev === "ready") { if (WSX.onReady) WSX.onReady(); return; }
  if (m.ev === "open") { WSX.state = "collegato"; WSX.log.push([t, "•", "Collegato" + (m.proto ? " (protocollo " + m.proto + ")" : "")]); }
  else if (m.ev === "msg") WSX.log.push([t, "←", m.data != null ? m.data : "[binario, " + m.size + " byte] " + m.bin.slice(0, 64).map((x) => x.toString(16).padStart(2, "0")).join(" ")]);
  else if (m.ev === "sent") WSX.log.push([t, "→", m.data]);
  else if (m.ev === "error") WSX.log.push([t, "⚠", m.msg || "Errore di connessione (indirizzo, server o certificato)"]);
  else if (m.ev === "close") { WSX.state = "chiuso"; WSX.log.push([t, "•", "Chiuso (codice " + m.code + (m.reason ? ", " + m.reason : "") + ")"]); }
  WSX.log = WSX.log.slice(-500); if (WSX.draw) WSX.draw();
});
function wsUI(b) {
  const url = txt("ws://localhost:8080 oppure wss://…", WSX.url), proto = txt("Sottoprotocolli (facoltativi, separati da virgola)", WSX.proto), msg = mono("Messaggio da inviare (testo o JSON)", "", 60);
  const st = el("span", {className: "note"}), log = el("pre", {className: "nt", style: "max-height:40vh;overflow:auto;font-size:12px;white-space:pre-wrap"});
  WSX.draw = () => { st.textContent = "Stato: " + WSX.state; log.textContent = WSX.log.map((x) => x[0] + "  " + x[1] + "  " + x[2]).join("\n") || "(nessun messaggio)"; log.scrollTop = log.scrollHeight; };
  const open = async () => {
    const u = url.value.trim(); let p; try { p = new URL(u); } catch (e) { toast("Indirizzo non valido"); return; }
    if (!/^wss?:$/.test(p.protocol)) { toast("L'indirizzo deve cominciare con ws:// o wss://"); return; }
    if (!(await netPermit(u))) return;
    WSX.url = u; WSX.proto = proto.value; const f = wsFrame(); await WSX.ready;
    WSX.state = "collegamento…"; WSX.draw();
    f.contentWindow.postMessage({cmd: "open", url: u, protocols: proto.value.split(",").map((x) => x.trim()).filter(Boolean)}, "*");
  };
  const send = () => { if (!WSX.frame || WSX.state !== "collegato") { toast("Collegati prima."); return; } WSX.frame.contentWindow.postMessage({cmd: "send", data: msg.value}, "*"); };
  msg.onkeydown = (e) => { if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) { e.preventDefault(); send(); } };
  b.append(labelOf("Indirizzo ", url), labelOf("Protocolli ", proto), el("div", {className: "row", style: "gap:4px"}, [el("button", {className: "btn sm primary", textContent: "Collega", onclick: open}),
    el("button", {className: "btn sm", textContent: "Chiudi", onclick: () => { if (WSX.frame) WSX.frame.contentWindow.postMessage({cmd: "close"}, "*"); }}), el("button", {className: "btn sm", textContent: "Svuota", onclick: () => { WSX.log = []; WSX.draw(); }}), st]),
    msg, el("div", {className: "row", style: "gap:4px"}, [el("button", {className: "btn sm primary", textContent: "Invia (Ctrl+Invio)", onclick: send}), fromEditorBtn(msg)]), log,
    el("div", {className: "note", textContent: "La connessione parte da un riquadro isolato che può solo aprire connessioni WebSocket: la pagina di KlyvCode resta senza accesso alla rete. Chiede il permesso per ogni server. → inviato, ← ricevuto."}));
  WSX.draw();
}
hubModule({id: "ws", name: "Client WebSocket", cat: "Web e API", version: "1.0", desc: "Collegati a un server WebSocket (ws:// o wss://), invia messaggi e guarda le risposte in tempo reale",
  perms: ["rete: solo verso il server che autorizzi"], ui: wsUI,
  test: async () => { wsFrame(); await Promise.race([WSX.ready, new Promise((res, rej) => setTimeout(() => rej(new Error("il riquadro isolato non risponde")), 5000))]); return true; }});

/* ===================== Performance Analyzer ===================== */
function perfFile() { const t = curTab(); if (!t) { toast("Apri il file del programma."); return null; } return t; }
const fmtMs = (x) => (x == null ? "—" : x >= 1000 ? (x / 1000).toFixed(2) + " s" : x.toFixed(1) + " ms");
function perfUI(b) {
  const runs = el("input", {type: "number", min: "1", max: "50", value: "5", style: "width:70px"}), secs = el("input", {type: "number", min: "1", max: "600", value: "60", style: "width:70px"});
  const input = mono("Input da tastiera per il programma (facoltativo)", "", 50), out = el("div"), n = errNote(), [warm, warmL] = chk("Esecuzione di riscaldamento (non conta)"); warm.checked = true;
  const run = async (kind) => {
    const t = perfFile(); if (!t) return; if (isDirty(t) && !(await saveTab(t))) return;
    if (!(await confirmBox("Eseguire il programma?", "«" + baseName(t.path) + "» verrà eseguito" + (kind === "bench" ? " " + runs.value + " volte" : " una volta con il profiler") + " con i tuoi permessi.", "Esegui"))) return;
    out.textContent = ""; n.set("Misura in corso…");
    try {
      if (kind === "bench") {
        const r = await callJ("perf_bench", {path: t.path, runs: runs.value, secs: secs.value, input: input.value, warmup: warm.checked ? "1" : "0", confirm: "1"});
        n.set(r.label);
        out.append(kvTable([["Esecuzioni", String(r.runs.length)], ["Tempo reale: minimo / medio / mediano / massimo", fmtMs(r.min) + " / " + fmtMs(r.mean) + " / " + fmtMs(r.median) + " / " + fmtMs(r.max)], ["Variabilità (deviazione standard)", fmtMs(r.stddev)],
          ["CPU media (utente + sistema)", fmtMs(r.cpu_mean) + (r.mean > 0 ? "  (" + Math.round(r.cpu_mean / r.mean * 100) + "% del tempo reale)" : "")], ["Memoria massima", r.peak_kb == null ? "—" : fmtSize(r.peak_kb * 1024)]]),
          dataTable({cols: ["#", "tempo reale", "CPU utente", "CPU sistema", "memoria", "uscita"], rows: r.runs.map((x, i) => [String(i + 1), fmtMs(x.wall), fmtMs(x.user), fmtMs(x.sys), x.peak_kb == null ? "—" : fmtSize(x.peak_kb * 1024), x.timed_out ? "fermato (tempo massimo)" : String(x.exit)])}));
        if (r.output) out.append(el("div", {className: "grp", textContent: "Output della prima esecuzione"}), el("pre", {className: "nt", style: "max-height:20vh;overflow:auto;font-size:12px", textContent: r.output}));
        out.appendChild(resultBtns(() => "# Misura dei tempi: " + r.label + "\n\n| Esecuzione | Tempo reale (ms) | CPU utente (ms) | CPU sistema (ms) | Memoria (KB) |\n|---|---|---|---|---|\n" + r.runs.map((x, i) => "| " + (i + 1) + " | " + x.wall.toFixed(2) + " | " + (x.user == null ? "" : x.user.toFixed(2)) + " | " + (x.sys == null ? "" : x.sys.toFixed(2)) + " | " + (x.peak_kb == null ? "" : x.peak_kb) + " |").join("\n") + "\n\nMedia " + r.mean.toFixed(2) + " ms, mediana " + r.median.toFixed(2) + " ms, deviazione standard " + r.stddev.toFixed(2) + " ms.\n", "md"));
      } else {
        const r = await callJ("perf_profile", {path: t.path, input: input.value, confirm: "1"});
        n.set("Profiler: " + r.tool + " · tempo totale " + fmtMs(r.total));
        const mine = (f) => samePath(f, t.path);
        out.append(el("div", {className: "note", textContent: "Le funzioni in alto sono i colli di bottiglia: il loro tempo «proprio» è quello speso dentro la funzione stessa. Clic su una riga del tuo file per andarci."}),
          dataTable({cols: ["funzione", "file", "riga", r.tool.startsWith("V8") ? "campioni" : "chiamate", "tempo proprio", "tempo totale", "%"], rows: r.rows.map((x) => [x.func, mine(x.file) ? baseName(x.file) + " (tuo)" : baseName(x.file), String(x.line), String(x.calls), fmtMs(x.self), fmtMs(x.total), r.total > 0 ? (x.self / r.total * 100).toFixed(1) : ""])},
          (row) => { const x = r.rows.find((y) => y.func === row[0] && String(y.line) === row[2]); if (x && x.file && x.line && !/^[<~(]/.test(x.file)) openFile(x.file, x.line); }));
        if (r.output) out.append(el("div", {className: "grp", textContent: "Output del programma"}), el("pre", {className: "nt", style: "max-height:20vh;overflow:auto;font-size:12px", textContent: r.output}));
      }
    } catch (e) { n.set(e.message, true); }
  };
  b.append(el("div", {className: "note", textContent: "Misure vere del file aperto: tempo reale, CPU e memoria letti dal sistema operativo; per Python e JavaScript anche il tempo di ogni funzione."}),
    el("div", {className: "row", style: "gap:8px;flex-wrap:wrap;align-items:center"}, [labelOf("Esecuzioni ", runs), labelOf("Tempo massimo (s) ", secs), warmL]), input,
    el("div", {className: "row", style: "gap:4px"}, [el("button", {className: "btn sm primary", textContent: "⏱ Misura i tempi", onclick: () => run("bench")}), el("button", {className: "btn sm", textContent: "Profiler per funzione (Python, JavaScript)", onclick: () => run("prof")})]), n, out);
}
hubModule({id: "perf", name: "Performance Analyzer", cat: "Database e prestazioni", version: "1.0",
  desc: "Tempo reale, CPU e memoria massima misurati su più esecuzioni; tempo per funzione (Python con cProfile, JavaScript con il profiler di V8)",
  deps: ["il compilatore o l'interprete del linguaggio"], perms: ["esegue il file aperto, con conferma"], ui: perfUI,
  test: async () => { const r = await api("perf_bench", {path: "", confirm: ""}); if (r.ok) throw new Error("doveva chiedere la conferma"); return true; }});

/* ===================== Copertura dei test ===================== */
function covUI(b) {
  const input = mono("Input da tastiera per il programma (facoltativo)", "", 40), out = el("div"), n = errNote();
  const run = async () => {
    const t = curTab(); if (!t) { toast("Apri il file da misurare (Python o JavaScript) o un file del modulo Go."); return; }
    if (isDirty(t) && !(await saveTab(t))) return;
    const go = t.ext === "go";
    if (!(await confirmBox("Misurare la copertura?", go ? "Verrà eseguito «go test ./...» nella cartella di lavoro, con i tuoi permessi." : "«" + baseName(t.path) + "» verrà eseguito una volta, con i tuoi permessi, contando le righe eseguite.", "Esegui"))) return;
    out.textContent = ""; n.set("Misura in corso…");
    try {
      const r = await callJ("cov_run", {path: t.path, dir: go ? (cwd || "") : "", input: input.value, confirm: "1"});
      n.set("Strumento: " + r.tool + " · copertura totale " + r.percent + "%");
      r.files.forEach((f) => {
        const bar = el("div", {className: "lcg-prog", title: f.percent + "%"}, [el("span", {style: "width:" + f.percent + "%"})]);
        out.append(el("div", {className: "grp", textContent: baseName(f.file) + " · " + f.percent + "% (" + f.covered + " di " + f.lines + " righe)"}), bar);
        if (f.missed.length) {
          const box = el("div", {className: "row", style: "flex-wrap:wrap;gap:3px;margin:4px 0 8px"});
          box.appendChild(el("span", {className: "note", textContent: "Righe mai eseguite:"}));
          f.missed.slice(0, 300).forEach((l) => box.appendChild(el("button", {className: "btn sm", textContent: String(l), title: "Vai alla riga " + l, onclick: () => openFile(f.file, l)})));
          out.appendChild(box);
        }
      });
      if (r.output) out.append(el("div", {className: "grp", textContent: "Output"}), el("pre", {className: "nt", style: "max-height:20vh;overflow:auto;font-size:12px", textContent: r.output}));
    } catch (e) { n.set(e.message, true); }
  };
  b.append(el("div", {className: "note", textContent: "Quali righe del codice vengono davvero eseguite. Python: coverage.py se installato, altrimenti il modulo trace incluso in Python. JavaScript: la copertura integrata di V8 (Node.js). Go: go test -cover sul modulo della cartella di lavoro. Nessun file viene modificato."}),
    input, el("div", {className: "row"}, [el("button", {className: "btn sm primary", textContent: "Misura la copertura del file aperto", onclick: run})]), n, out);
}
hubModule({id: "cov", name: "Copertura del codice", cat: "Database e prestazioni", version: "1.0",
  desc: "Percentuale di righe eseguite e righe mai eseguite (Python, JavaScript, Go), con salto alla riga",
  deps: ["Python, Node.js o Go"], perms: ["esegue il file o i test, con conferma"], ui: covUI,
  test: async () => { const r = await api("cov_run", {path: "", confirm: ""}); if (r.ok) throw new Error("doveva chiedere la conferma"); return true; }});

/* ===================== Estensioni: motore isolato ===================== */
const EXT = {frames: new Map(), errors: {}, cmds: []};
const EXT_NEED = {"editor.getText": "editor.read", "editor.getSelection": "editor.read", "editor.replaceSelection": "editor.write", "commands.register": "commands", "notify": "notify"};
function extStopAll() {
  EXT.frames.forEach((x) => x.frame.remove()); EXT.frames.clear();
  EXT.cmds.forEach((id) => { const i = CMDS.findIndex((c) => c[0] === id); if (i >= 0) CMDS.splice(i, 1); }); EXT.cmds = [];
}
async function extStartAll() {
  extStopAll();
  let list = []; try { list = await callJ("ext_code"); } catch (e) { return; }
  list.forEach((x) => {
    const f = el("iframe", {src: "/tool/ext", sandbox: "allow-scripts", title: "Estensione " + x.name, style: "display:none"});
    EXT.frames.set(x.id, {frame: f, ext: x}); EXT.errors[x.id] = ""; document.body.appendChild(f);
  });
}
addEventListener("message", (e) => {
  let rec = null; EXT.frames.forEach((v) => { if (e.source === v.frame.contentWindow) rec = v; });
  if (!rec) return;
  const m = e.data || {}, x = rec.ext, reply = (value, error) => rec.frame.contentWindow.postMessage({reply: m.id, value, error}, "*");
  if (m.ready) { rec.frame.contentWindow.postMessage({load: x.code}, "*"); return; }
  if (m.error) { EXT.errors[x.id] = m.error; toast("Estensione «" + x.name + "»: " + m.error); return; }
  if (!m.rpc) return;
  const need = EXT_NEED[m.rpc];
  if (!need || !x.api.includes(need)) { reply(null, "permesso non approvato: " + (need || m.rpc)); return; }
  const a = edTa(), args = Array.isArray(m.args) ? m.args : [];
  try {
    if (m.rpc === "editor.getText") reply(a ? a.value : "");
    else if (m.rpc === "editor.getSelection") reply(a ? a.value.slice(a.selectionStart, a.selectionEnd) : "");
    else if (m.rpc === "editor.replaceSelection") {
      if (!a) { reply(null, "nessun file aperto"); return; }
      if (curTab() && curTab().vmap) { reply(null, "apri le parti piegate del file prima di modificarlo"); return; }
      replaceRange(a, a.selectionStart, a.selectionEnd, String(args[0] || "").slice(0, 5000000)); reply(true);
    } else if (m.rpc === "commands.register") {
      const id = "ext_" + x.id + "_" + String(args[0]).replace(/[^\w-]/g, "").slice(0, 40), title = String(args[1] || args[0]).slice(0, 80);
      const i = CMDS.findIndex((c) => c[0] === id); if (i >= 0) CMDS.splice(i, 1);
      CMDS.push([id, "Estensione " + x.name + ": " + title, "", () => rec.frame.contentWindow.postMessage({run: String(args[0])}, "*")]); EXT.cmds.push(id); reply(true);
    } else if (m.rpc === "notify") { toast(x.name + ": " + String(args[0] || "").slice(0, 300)); reply(true); }
  } catch (err) { reply(null, String(err.message || err)); }
});
/* gestione: installa, aggiorna, attiva (con approvazione), spegni, disinstalla */
async function extManager(b) {
  b.textContent = ""; b.style.padding = b.style.padding || "8px 12px"; const n = errNote(); b.appendChild(n);
  let r; try { r = await callJ("ext_list"); } catch (e) { n.set(e.message, true); return; }
  const api = Object.fromEntries(r.apis);
  b.appendChild(el("div", {className: "note", textContent: "Le estensioni JavaScript girano in un riquadro isolato: niente rete, niente file, niente accesso alle impostazioni. Possono usare solo le funzioni dell'editor che approvi. Se il loro codice cambia, tornano spente finché non le riapprovi. Cartella: " + r.dir}));
  const act = async (what, x) => {
    try {
      if (what === "on") {
        const ok = await dialog("Attivare «" + x.name + "»?", [el("p", {textContent: x.description || ""}), el("div", {className: "grp", textContent: "Potrà:"}),
          el("ul", {}, (x.api.length ? x.api : ["(nessuna funzione: non potrà fare nulla)"]).map((k) => el("li", {textContent: api[k] || k}))),
          x.unsupported.length ? el("div", {className: "note", style: "color:var(--err2)", textContent: "Chiede anche " + x.unsupported.join(", ") + ": il motore isolato NON li concede (niente rete, file o processi)."}) : el("span"),
          el("div", {className: "note", textContent: "L'approvazione vale per il codice di questa versione."})], [{label: "Annulla", value: false}, {label: "Attiva", cls: "primary", value: true}], {wide: true});
        if (!ok) return;
        await callJ("ext_enable", {id: x.id, on: "1", confirm: "1"});
      } else if (what === "off") await callJ("ext_enable", {id: x.id, on: "0"});
      else if (what === "del") { if (!(await confirmBox("Disinstallare «" + x.name + "»?", "Si cancella la copia installata in KlyvCode (cartella " + x.folder + "). La cartella da cui l'hai installata non viene toccata.", "Disinstalla", true))) return; await callJ("ext_uninstall", {id: x.id, confirm: "1"}); }
      await extStartAll(); extManager(b);
    } catch (e) { n.set(e.message, true); }
  };
  const install = async (update) => {
    const src = await askText(update ? "Aggiorna un'estensione" : "Installa un'estensione", "Cartella dell'estensione (con manifest.toml)", cwd || "", "Viene copiata nella cartella delle estensioni di KlyvCode e resta spenta finché non la attivi.");
    if (!src) return;
    try { toast(await callJ("ext_install", {src: src.trim(), update: update ? "1" : "", confirm: "1"})); await extStartAll(); extManager(b); } catch (e) { n.set(e.message, true); }
  };
  b.appendChild(el("div", {className: "row", style: "gap:4px;flex-wrap:wrap"}, [el("button", {className: "btn sm primary", textContent: "Installa da una cartella…", onclick: () => install(false)}),
    el("button", {className: "btn sm", textContent: "Aggiorna da una cartella…", onclick: () => install(true)}),
    el("button", {className: "btn sm", textContent: "Crea un'estensione di esempio", title: "Scrive la cartella «estensione-esempio» nella cartella di lavoro (solo se non esiste)", onclick: async () => {
      try { const d = await callJ("ext_example", {dir: cwd || ""}); toast("Creata: " + d); openFile(d + (d.includes("\\") ? "\\" : "/") + "main.js"); } catch (e) { n.set(e.message, true); } }})]));
  if (!r.items.length) b.appendChild(el("div", {className: "note", textContent: "Nessuna estensione installata. Non c'è un catalogo online: si installano da una cartella."}));
  r.items.forEach((x) => {
    if (!x.valid) { b.appendChild(el("div", {className: "item"}, [el("span", {textContent: x.folder}), el("small", {style: "color:var(--err2)", textContent: "manifesto non valido: " + x.error})])); return; }
    const state = x.on ? "attiva" : x.changed ? "spenta: codice cambiato, da riapprovare" : x.runnable ? "spenta" : "solo manifesto (niente codice)";
    b.appendChild(el("div", {style: "display:flex;align-items:center;gap:8px;padding:7px 0;border-top:1px solid var(--line)"}, [
      el("div", {style: "flex:1;min-width:0"}, [el("b", {textContent: x.name + " " + x.version}), el("div", {className: "note", textContent: (x.description ? x.description + " · " : "") + "stato: " + state + (EXT.errors[x.id] ? " · errore: " + EXT.errors[x.id] : "")})]),
      x.runnable ? el("button", {className: "btn sm" + (x.on ? "" : " primary"), textContent: x.on ? "Spegni" : "Attiva…", onclick: () => act(x.on ? "off" : "on", x)}) : el("span"),
      el("button", {className: "btn sm danger", textContent: "Disinstalla", onclick: () => act("del", x)})]));
  });
}
setTimeout(() => { extStartAll(); }, 1500);
