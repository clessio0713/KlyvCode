/* ===================== Universal Developer Hub («il VLC della programmazione») =====================
   Un solo posto per tutti gli strumenti: ricerca globale, categorie, preferiti, recenti, cronologia,
   apertura rapida e comandi nella palette. Ogni strumento è un modulo con nome, categoria, descrizione,
   versione, dipendenze, permessi e una prova automatica (hubSelfTest); si può disattivare dal Hub.
   Gli strumenti lavorano sul file aperto: «Prendi dall'editor» (selezione o tutto il file), poi il
   risultato si inserisce al posto del testo preso oppure diventa un file nuovo. L'originale non cambia
   finché l'utente non sceglie. Le richieste di rete partono solo con il permesso esplicito. */

const HUB_CATS = ["Formattare e validare", "Dati e conversioni", "Testo e confronto", "Web e API", "Sicurezza", "Generatori", "Git", "Colori e design", "File e progetto", "Calcolo e riferimenti"];
const HUB_MODULES = [];
let HUB_SEL = null;
function hubModule(m) { HUB_MODULES.push(Object.assign({version: "1.0", deps: [], perms: ["nessuno (calcolo locale)"]}, m)); }
const hubState = () => { const s = SET(); return {fav: s.hubFav || [], recent: s.hubRecent || [], hist: s.hubHist || [], off: s.hubOff || []}; };
const hubOn = (id) => !hubState().off.includes(id);
function hubUse(id) {
  const st = hubState();
  setSetting("hubRecent", [id].concat(st.recent.filter((x) => x !== id)).slice(0, 10));
  setSetting("hubHist", [{id, t: Date.now()}].concat(st.hist).slice(0, 100));
}
function hubToggleFav(id) { const f = hubState().fav; setSetting("hubFav", f.includes(id) ? f.filter((x) => x !== id) : f.concat(id)); }

/* ---------- risultato in un file nuovo (mai sovrascrivere) ---------- */
async function hubNewFile(text, ext) {
  if (!cwd) { toast("Scegli prima una cartella di lavoro (campo in alto a sinistra)."); return; }
  const name = await askText("Nuovo file con il risultato", "Nome del file", "risultato." + (ext || "txt"), "Il file viene creato nella cartella di lavoro; un file esistente non viene mai sovrascritto.");
  if (!name) return;
  let path; try { path = await call("create", {dir: cwd, name: name.trim(), kind: "file"}); } catch (e) { toast(e.message); return; }
  const r = await api("save", {path, content: text}); if (!r.ok) { toast(r.error); return; }
  await openFile(path); toast("Creato «" + baseName(path) + "».");
}

/* ---------- permesso per la rete (per indirizzo, solo per questa sessione) ---------- */
const NET_OK = new Set();
async function netPermit(url) {
  let host; try { host = new URL(url).host; } catch (e) { throw new Error("Indirizzo non valido"); }
  if (NET_OK.has(host)) return true;
  const v = await dialog("Permesso di rete", [el("p", {textContent: "Questo strumento vuole collegarsi a:"}), el("pre", {textContent: url}),
    el("div", {className: "note", textContent: "KlyvCode non si collega a internet senza il tuo permesso. La richiesta parte dal tuo computer (con curl) e la risposta resta qui. Il permesso vale fino alla chiusura di KlyvCode e si può revocare dal Hub (Moduli)."})],
    [{label: "Annulla", value: null}, {label: "Solo questa volta", value: "once"}, {label: "Permetti " + host + " in questa sessione", cls: "primary", value: "session"}], {wide: true});
  if (!v) return false;
  if (v === "session") NET_OK.add(host);
  return true;
}

/* ---------- piccoli aiuti per le interfacce degli strumenti ---------- */
const mono = (ph, v, h) => el("textarea", {placeholder: ph || "", spellcheck: false, value: v || "", className: "mono-area", style: h ? "min-height:" + h + "px" : ""});
const outArea = (h) => el("textarea", {readOnly: true, spellcheck: false, className: "mono-area", style: h ? "min-height:" + h + "px" : ""});
function errNote() { const n = el("div", {className: "note"}); n.set = (t, bad) => { n.textContent = t || ""; n.style.color = bad ? "var(--err2)" : ""; }; return n; }
function resultBtns(getText, ext) {
  return el("div", {className: "row", style: "flex-wrap:wrap;gap:4px"}, [
    el("button", {className: "btn sm", textContent: "Copia", onclick: async () => { try { await navigator.clipboard.writeText(getText()); toast("Copiato."); } catch (e) { toast("Seleziona il testo e premi Ctrl+C."); } }}),
    el("button", {className: "btn sm", textContent: "Inserisci nell'editor", title: "Sostituisce il testo preso dall'editor, altrimenti inserisce al cursore", onclick: () => { const t = getText(); if (t) toEditor(t); }}),
    el("button", {className: "btn sm", textContent: "Nuovo file con il risultato", onclick: () => { const t = getText(); if (t) hubNewFile(t, ext); }})]);
}
const fromEditorBtn = (target) => el("button", {className: "btn sm", textContent: "Prendi dall'editor", title: "Il testo selezionato, o tutto il file aperto", onclick: () => { target.value = editorText(); target.dispatchEvent(new Event("input")); }});
const kvTable = (rows) => el("table", {className: "kvt"}, rows.map(([k, v]) => el("tr", {}, [el("td", {textContent: k}), el("td", {className: "nt", textContent: v})])));
function copyable(text) { return el("span", {className: "nt", style: "cursor:pointer;text-decoration:underline dotted", title: "Clic per copiare", textContent: text, onclick: async () => { try { await navigator.clipboard.writeText(text); toast("Copiato: " + text); } catch (e) { /* niente appunti */ } }}); }
async function mustThrow(fn) { try { await fn(); } catch (e) { return true; } throw new Error("doveva segnalare un errore"); }
function eqT(a, b, what) { const A = JSON.stringify(a), B = JSON.stringify(b); if (A !== B) throw new Error((what || "risultato") + ": " + A + " invece di " + B); return true; }

/* ===================== moduli già presenti (Strumenti) ===================== */
hubModule({id: "calc", name: "Calcolatrice", cat: "Calcolo e riferimenti", desc: "Espressioni con funzioni, costanti, esadecimale/binario e fattoriale", ui: (b) => TOOL_UI["Calcolatrice"](b), test: () => eqT(calcEval("(3 + 4) * 2^3"), 56)});
hubModule({id: "units", name: "Convertitore di unità", cat: "Dati e conversioni", desc: "Lunghezze, masse, temperature, dati, tempi…", ui: (b) => TOOL_UI["Unità"](b), test: () => eqT(Math.round(unitConvert("Temperatura", "°C", "°F", 100)), 212)});
hubModule({id: "json", name: "JSON: formatta e valida", cat: "Formattare e validare", desc: "Controllo con riga e colonna, formatta, compatta, ordina le chiavi, JSON ↔ CSV", ui: (b) => TOOL_UI["JSON"](b), test: () => eqT(JSON.stringify(sortKeys(jsonParse('{"b":1,"a":2}'))), '{"a":2,"b":1}')});
hubModule({id: "xml", name: "XML: formatta e valida", cat: "Formattare e validare", desc: "Controlla che l'XML sia ben formato, formatta o compatta", ui: (b) => TOOL_UI["XML"](b), test: () => eqT(xmlFormat("<a><b>x</b></a>", "  ").trim(), "<a>\n  <b>x</b>\n</a>")});
hubModule({id: "sqlfmt", name: "SQL: formatta e controlla", cat: "Formattare e validare", desc: "Formatta, compatta, parole chiave maiuscole e controllo di base (parentesi, stringhe, istruzioni pericolose)", ui: (b) => {
  TOOL_UI["SQL"](b);
  const n = errNote(); b.appendChild(el("div", {className: "row"}, [el("button", {className: "btn sm", textContent: "Controlla la sintassi di base", onclick: () => { const ta = b.querySelector("textarea"); const r = sqlCheck(ta.value); n.set(r.ok ? "Nessun problema trovato in " + r.statements + " istruzioni (controllo di base: non sostituisce il database)." : r.issues.join("\n"), !r.ok); }})]));
  b.appendChild(n);
}, test: () => eqT([sqlCheck("select * from t where (a='x'").ok, sqlCheck("select a from t;").ok], [false, true])});
hubModule({id: "enc", name: "Testo e codifiche", cat: "Testo e confronto", desc: "Base64, URL, HTML, SHA, conteggi, maiuscole/minuscole e stili di nome (camelCase, snake_case…)", ui: (b) => TOOL_UI["Testo e codifiche"](b), test: () => eqT(b64dec(b64enc("città")), "città")});
hubModule({id: "gen", name: "Generatore di classi e strutture", cat: "Generatori", desc: "Da un elenco di campi a classe/struct in 7 linguaggi", ui: (b) => TOOL_UI["Generatore di codice"](b), test: () => { if (!/class Persona/.test(genClass("java", "Persona", "nome: testo"))) throw new Error("classe non generata"); return true; }});
hubModule({id: "ref", name: "Riferimenti rapidi", cat: "Calcolo e riferimenti", desc: "Promemoria di Python, JavaScript, C, Rust, Git, SQL, regex", ui: (b) => TOOL_UI["Riferimenti rapidi"](b), test: () => { if (!Object.keys(QUICKREF).length) throw new Error("vuoto"); return true; }});

/* ===================== nuovi moduli ===================== */
hubModule({id: "regex", name: "Tester di espressioni regolari", cat: "Testo e confronto", desc: "Corrispondenze con posizione e gruppi, sostituzione di prova (sintassi JavaScript)", ui: (b) => {
  const pat = txt("Espressione, es. (\\d+)-(\\w+)", "\\b\\w+@\\w+\\.\\w+\\b"), flags = txt("flag", "g"), text = mono("Testo su cui provare", "Scrivi a ada@esempio.it o luca@scuola.it"), repl = txt("Sostituzione (es. $1, $<nome>)", ""), out = outArea(140), n = errNote();
  flags.style.width = "70px";
  const go = () => { try { const ms = rxTest(pat.value, flags.value.replace(/[^dgimsuyv]/g, ""), text.value); out.value = ms.length ? ms.map((m, i) => (i + 1) + ". riga " + m.line + ", pos " + m.index + ": «" + m.text + "»" + (m.groups.length ? "  gruppi: " + m.groups.map((g) => JSON.stringify(g)).join(", ") : "") + (m.named ? "  nomi: " + JSON.stringify(m.named) : "")).join("\n") + (repl.value ? "\n\n— Sostituito —\n" + rxReplace(pat.value, flags.value.replace(/[^dgimsuyv]/g, ""), text.value, repl.value) : "") : "Nessuna corrispondenza."; n.set(ms.length + " corrispondenze"); } catch (e) { out.value = ""; n.set(e.message, true); } };
  [pat, flags, text, repl].forEach((x) => { x.oninput = go; });
  b.append(el("div", {className: "row"}, [labelOf("Espressione ", pat), labelOf("Flag ", flags)]), el("div", {className: "row"}, [fromEditorBtn(text)]), text, labelOf("Sostituisci con ", repl), out, n,
    el("div", {className: "note", textContent: "Flag: g = tutte, i = ignora maiuscole, m = ^ e $ per ogni riga, s = il punto prende anche l'a capo, u = Unicode. Python, Java e altri linguaggi hanno piccole differenze di sintassi."}), resultBtns(() => out.value, "txt"));
  go();
}, test: () => eqT(rxTest("(\\d)", "g", "a1b2").map((m) => m.groups[0]), ["1", "2"])});

hubModule({id: "textdiff", name: "Confronta due testi", cat: "Testo e confronto", desc: "Differenze riga per riga tra due testi incollati (per i file c'è Confronta nel pannello in basso)", ui: (b) => {
  const a = mono("Testo originale"), c = mono("Testo modificato"), n = errNote(), view = el("div");
  const go = () => { try { const r = textDiff(a.value, c.value); view.textContent = ""; view.appendChild(diffNode(r.text)); n.set(r.same ? "I due testi sono uguali." : r.del + " righe tolte, " + r.add + " righe aggiunte."); } catch (e) { n.set(e.message, true); } };
  b.append(el("div", {className: "row"}, [fromEditorBtn(a), el("span", {className: "note", textContent: "→ originale"})]), a, el("div", {className: "row"}, [fromEditorBtn(c), el("span", {className: "note", textContent: "→ modificato"})]), c,
    el("div", {className: "row"}, [el("button", {className: "btn sm primary", textContent: "Confronta", onclick: go}), el("button", {className: "btn sm", textContent: "Apri in Confronta (pannello)", onclick: () => { closeModal && closeModal(null); openTool("diff"); }})]), n, view);
}, test: () => eqT(textDiff("a\nb", "a\nc").text, "  a\n- b\n+ c")});

hubModule({id: "yaml", name: "YAML: formatta, valida e converti", cat: "Formattare e validare", desc: "Controllo con numero di riga, formattazione, YAML ↔ JSON", ui: (b) => ioBlock(b, "Incolla qui lo YAML (o il JSON per «JSON → YAML»)", [
  ["Controlla", (t) => { yamlParse(t); return "YAML valido ✓"; }], ["Formatta", (t) => yamlDump(yamlParse(t)) + "\n"], ["YAML → JSON", (t) => JSON.stringify(yamlParse(t), null, 2)], ["JSON → YAML", (t) => yamlDump(jsonParse(t)) + "\n"]
], "Sottoinsieme comune di YAML 1.2: mappe, liste, testi tra virgolette, blocchi | e >, liste e mappe tra parentesi. Non supportati (lo dice con un errore): ancore e alias (&, *), tag (!), più documenti nello stesso file.", "yaml"),
test: () => eqT(yamlParse("a: 1\nb:\n  - x\n  - y: [1, 2]\n"), {a: 1, b: ["x", {y: [1, 2]}]})});

hubModule({id: "jsonschema", name: "JSON Schema: genera", cat: "Dati e conversioni", desc: "Ricava uno schema (draft 2020-12) da un esempio di JSON", ui: (b) => ioBlock(b, "Incolla un esempio di JSON", [["Genera lo schema", (t) => JSON.stringify(jsonSchema(jsonParse(t)), null, 2)]], "Lo schema descrive tipi e campi obbligatori dell'esempio: controllalo e aggiungi a mano vincoli come minimi, formati o valori ammessi.", "json"),
  test: () => eqT(jsonSchema({a: 1}).properties.a.type, "integer")});

hubModule({id: "jsondiff", name: "JSON: differenze", cat: "Dati e conversioni", desc: "Confronta due JSON per struttura: campi aggiunti, tolti e cambiati con il percorso", ui: (b) => {
  const a = mono("JSON originale"), c = mono("JSON modificato"), out = outArea(140), n = errNote();
  b.append(el("div", {className: "row"}, [fromEditorBtn(a)]), a, el("div", {className: "row"}, [fromEditorBtn(c)]), c,
    el("button", {className: "btn sm primary", textContent: "Confronta", onclick: () => { try { const d = jsonDiff(jsonParse(a.value), jsonParse(c.value)); out.value = d.length ? d.join("\n") : "Nessuna differenza: i due JSON hanno lo stesso contenuto (l'ordine delle chiavi non conta)."; n.set(d.length + " differenze  (+ aggiunto, - tolto, ~ cambiato)"); } catch (e) { out.value = ""; n.set(e.message, true); } }}), out, n, resultBtns(() => out.value, "txt"));
}, test: () => eqT(jsonDiff({a: 1}, {a: 2, b: 1}), ["~ $.a: 1 → 2", "+ $.b: 1"])});

hubModule({id: "jsonpath", name: "JSONPath: prova", cat: "Dati e conversioni", desc: "Interroga un JSON con un'espressione JSONPath e vedi cosa restituisce", ui: (b) => {
  const data = mono("JSON", '{"negozio":{"libri":[{"titolo":"A","prezzo":8},{"titolo":"B","prezzo":15}]}}'), ex = txt("Espressione", "$.negozio.libri[?(@.prezzo < 10)].titolo"), out = outArea(120), n = errNote();
  const go = () => { try { const r = jsonPath(jsonParse(data.value), ex.value); out.value = JSON.stringify(r, null, 2); n.set(r.length + " risultati"); } catch (e) { out.value = ""; n.set(e.message, true); } };
  data.oninput = go; ex.oninput = go;
  b.append(el("div", {className: "row"}, [fromEditorBtn(data)]), data, labelOf("JSONPath ", ex), out, n, el("div", {className: "note", textContent: "Supportati: $  .nome  ['nome']  [n]  [-1]  [a,b]  [inizio:fine:passo]  *  ..nome (ricerca in profondità)  [?(@.campo op valore)] con == != < > <= >=, e [?(@.campo)] per «esiste»."}), resultBtns(() => out.value, "json"));
  go();
}, test: () => eqT(jsonPath({a: [{b: 1}, {b: 2}]}, "$.a[*].b"), [1, 2])});

hubModule({id: "tosql", name: "CSV / JSON → SQL", cat: "Dati e conversioni", desc: "CREATE TABLE con i tipi ricavati dai dati e un INSERT per ogni riga", ui: (b) => {
  const tbl = txt("Nome della tabella", "dati"), inp = mono("CSV con intestazioni, oppure un elenco JSON di oggetti", "id,nome,prezzo\n1,Penna,1.5\n2,Quaderno,3"), out = outArea(160), n = errNote();
  const go = (k) => { try { out.value = k === "csv" ? csvToSql(inp.value, tbl.value) : jsonToSql(inp.value, tbl.value); n.set(""); } catch (e) { out.value = ""; n.set(e.message, true); } };
  b.append(labelOf("Tabella ", tbl), el("div", {className: "row"}, [fromEditorBtn(inp)]), inp, el("div", {className: "row"}, [el("button", {className: "btn sm primary", textContent: "CSV → SQL", onclick: () => go("csv")}), el("button", {className: "btn sm", textContent: "JSON → SQL", onclick: () => go("json")})]), out, n,
    el("div", {className: "note", textContent: "Tipi: INTEGER, REAL, BOOLEAN o TEXT secondo i valori. I testi sono messi tra apici con gli apici raddoppiati (nessuna iniezione SQL). Non esegue niente sul database."}), resultBtns(() => out.value, "sql"));
}, test: () => { if (!/INSERT INTO t \(a\) VALUES \(1\);/.test(csvToSql("a\n1", "t"))) throw new Error("INSERT mancante"); return true; }});

hubModule({id: "bases", name: "Basi numeriche", cat: "Dati e conversioni", desc: "Decimale, esadecimale, binario e ottale (anche numeri enormi)", ui: (b) => {
  const inp = txt("Numero: 255, 0xff, 0b1010, 0o17", "255"), box = el("div"), n = errNote();
  const go = () => { box.textContent = ""; try { const r = baseConvert(inp.value); box.appendChild(kvTable([["Decimale", r.dec], ["Esadecimale", r.hex], ["Binario", r.bin], ["Ottale", r.oct]])); n.set(""); } catch (e) { n.set(e.message, true); } };
  inp.oninput = go; b.append(inp, box, n); go();
}, test: () => eqT(baseConvert("0b1010").dec, "10")});

hubModule({id: "time", name: "Convertitore di timestamp", cat: "Testo e confronto", desc: "Unix (secondi e millisecondi) ↔ data locale, UTC e ISO 8601, con altri fusi orari", ui: (b) => {
  const inp = txt("Timestamp o data (vuoto = adesso)", ""), tz = el("select", {}, ["UTC", "Europe/Rome", "Europe/London", "America/New_York", "America/Los_Angeles", "Asia/Tokyo", "Asia/Shanghai", "Australia/Sydney"].map((z) => el("option", {value: z, textContent: z}))), box = el("div"), n = errNote();
  tz.value = "Europe/Rome";
  const go = () => {
    box.textContent = ""; const v = inp.value.trim(); let d;
    if (!v) d = new Date(); else if (/^-?\d{1,13}$/.test(v)) d = new Date(v.replace("-", "").length > 11 ? +v : +v * 1000); else d = new Date(v);
    if (isNaN(d)) { n.set("Data non riconosciuta (es. 2026-12-11 18:30, 2026-12-11T17:30:00Z oppure 1765474200)", true); return; }
    n.set(""); const rel = Math.round((d - Date.now()) / 60000);
    box.appendChild(kvTable([["Timestamp Unix (s)", String(Math.floor(d / 1000))], ["Millisecondi", String(d.getTime())], ["ISO 8601 (UTC)", d.toISOString()], ["Locale", d.toLocaleString()], [tz.value, d.toLocaleString("it-IT", {timeZone: tz.value, dateStyle: "full", timeStyle: "long"})],
      ["Rispetto ad adesso", rel === 0 ? "adesso" : Math.abs(rel) < 120 ? (rel > 0 ? "tra " : "") + Math.abs(rel) + " minuti" + (rel < 0 ? " fa" : "") : Math.abs(rel) < 2880 ? (rel > 0 ? "tra " : "") + Math.round(Math.abs(rel) / 60) + " ore" + (rel < 0 ? " fa" : "") : (rel > 0 ? "tra " : "") + Math.round(Math.abs(rel) / 1440) + " giorni" + (rel < 0 ? " fa" : "")]]));
  };
  inp.oninput = go; tz.onchange = go; b.append(inp, labelOf("Fuso orario ", tz), box, n); go();
}, test: () => eqT(new Date(1700000000 * 1000).toISOString(), "2023-11-14T22:13:20.000Z")});

hubModule({id: "cron", name: "Espressioni cron", cat: "Testo e confronto", desc: "Spiegazione in italiano e prossime esecuzioni di un'espressione cron a 5 campi", ui: (b) => {
  const inp = txt("minuto ora giorno mese giorno-settimana", "*/15 9-17 * * 1-5"), box = el("div"), n = errNote();
  const go = () => { box.textContent = ""; try { box.append(el("p", {textContent: cronDescribe(inp.value)}), el("div", {className: "grp", textContent: "Prossime esecuzioni (ora locale)"}), el("pre", {textContent: cronNext(inp.value, Date.now(), 8).map((d) => d.toLocaleString()).join("\n")})); n.set(""); } catch (e) { n.set(e.message, true); } };
  inp.oninput = go; b.append(inp, box, n, el("div", {className: "note", textContent: "Campi: minuto (0-59), ora (0-23), giorno del mese (1-31), mese (1-12 o jan…dec), giorno della settimana (0-6 o sun…sat; 0 e 7 = domenica). Simboli: * tutti, a-b intervallo, a,b elenco, */n ogni n. Scorciatoie: @hourly @daily @weekly @monthly @yearly."}));
  go();
}, test: () => eqT(cronDescribe("0 8 * * 1"), "Alle 08:00, di lunedì.")});

hubModule({id: "http", name: "Client HTTP (API Studio)", cat: "Web e API", desc: "REST, GraphQL e HTTP: metodo, parametri, intestazioni, autenticazione, corpo, cronologia, raccolte e OpenAPI", version: "1.0", deps: ["curl (incluso in Windows 10/11)"], perms: ["rete: solo con il tuo permesso per ogni indirizzo"], ui: (b) => httpUI(b),
  test: async () => { const r = await api("http_request", {method: "GET", url: "http://127.0.0.1:1/"}); if (r.ok || !/permesso/.test(r.error)) throw new Error("la richiesta senza permesso doveva essere rifiutata"); return true; }});

hubModule({id: "curl", name: "cURL ↔ codice", cat: "Web e API", desc: "Trasforma un comando curl in fetch, axios, Python requests (e viceversa dal Client HTTP)", ui: (b) => {
  const inp = mono("Incolla un comando curl", "curl -X POST https://api.esempio.it/utenti -H 'Content-Type: application/json' -d '{\"nome\":\"Ada\"}'"), lang = el("select", {}, [["fetch", "JavaScript (fetch)"], ["axios", "JavaScript (axios)"], ["python", "Python (requests)"], ["curl", "curl (riscritto)"]].map(([v, l]) => el("option", {value: v, textContent: l}))), out = outArea(170), n = errNote();
  const go = () => { try { out.value = reqToCode(curlParse(inp.value), lang.value); n.set(""); } catch (e) { out.value = ""; n.set(e.message, true); } };
  inp.oninput = go; lang.onchange = go;
  b.append(el("div", {className: "row"}, [fromEditorBtn(inp)]), inp, labelOf("Codice ", lang), out, n, el("div", {className: "row"}, [el("button", {className: "btn sm", textContent: "Apri nel Client HTTP", onclick: () => { try { HTTPST.load = curlParse(inp.value); hubOpen("http"); } catch (e) { n.set(e.message, true); } }})]),
    resultBtns(() => out.value, lang.value === "python" ? "py" : lang.value === "curl" ? "sh" : "js"));
  go();
}, test: () => eqT(curlParse("curl -d a=1 https://x.it").method, "POST")});

hubModule({id: "url", name: "URL: analizza e codifica", cat: "Web e API", desc: "Parti di un indirizzo, parametri della query, codifica e decodifica", ui: (b) => {
  const inp = txt("Indirizzo completo", "https://esempio.it:8080/cartella/pagina%20uno?nome=Ada%20L&eta=36#sezione"), box = el("div"), n = errNote();
  const go = () => { box.textContent = ""; try { const p = urlParts(inp.value); box.appendChild(kvTable([["Protocollo", p.protocollo], ["Host", p.host], ["Porta", p.porta || "(predefinita)"], ["Percorso", p.percorso], ["Frammento", p.frammento], ["Origine", p.origine]].concat(p.query.map(([k, v]) => ["?" + k, v])))); n.set(p.utente ? "Attenzione: l'indirizzo contiene un nome utente" : ""); } catch (e) { n.set(e.message, true); } };
  inp.oninput = go; b.append(inp, box, n);
  const r = ioBlock(b, "Testo da codificare o decodificare", [["Codifica componente", (t) => encodeURIComponent(t)], ["Decodifica", (t) => { try { return decodeURIComponent(t.replace(/\+/g, " ")); } catch (e) { throw new Error("Codifica non valida"); } }], ["Codifica indirizzo intero", (t) => encodeURI(t)]], "", "txt");
  void r; go();
}, test: () => eqT(urlParts("https://a.it/x?k=v").query, [["k", "v"]])});

hubModule({id: "play", name: "Playground HTML, CSS e JavaScript", cat: "Web e API", desc: "Prova al volo pagina, stile e script in un riquadro isolato, con la console", perms: ["esegue il tuo JavaScript in un riquadro isolato (senza accesso a KlyvCode e ai file)"], ui: (b) => {
  const h = mono("HTML", "<h1>Ciao!</h1>\n<button id=\"b\">Clic</button>", 90), c = mono("CSS", "h1 { color: #e85d04; font-family: sans-serif; }", 70), j = mono("JavaScript", "document.getElementById('b').onclick = () => console.log('cliccato', 1 + 1);", 80);
  const fr = el("iframe", {sandbox: "allow-scripts", style: "width:100%;height:240px;border:1px solid var(--line);border-radius:8px;background:#fff"}), con = el("pre", {className: "nt", style: "max-height:120px;overflow:auto;font-size:12px"});
  const run = () => {
    con.textContent = "";
    const hook = "<scr" + "ipt>(function(){var s=function(k){return function(){try{parent.postMessage({lcPlay:1,k:k,a:[].map.call(arguments,function(x){try{return typeof x==='object'?JSON.stringify(x):String(x)}catch(e){return String(x)}})},'*')}catch(e){}}};console.log=s('log');console.info=s('info');console.warn=s('warn');console.error=s('error');window.onerror=function(m,u,l){s('error')(m+' (riga '+l+')')};})();<\/script>";
    fr.srcdoc = "<!doctype html><html><head><meta charset='utf-8'><style>" + c.value.replace(/<\/style/gi, "<\\/style") + "</style>" + hook + "</head><body>" + h.value + "<scr" + "ipt>" + j.value.replace(/<\/script/gi, "<\\/script") + "<\/script></body></html>";
  };
  const onMsg = (e) => { if (e.source !== fr.contentWindow || !e.data || !e.data.lcPlay) return; con.textContent += (e.data.k === "log" ? "" : e.data.k.toUpperCase() + ": ") + e.data.a.join(" ") + "\n"; };
  window.addEventListener("message", onMsg); const stop = setInterval(() => { if (!document.contains(fr)) { window.removeEventListener("message", onMsg); clearInterval(stop); } }, 2000);
  b.append(labelOf("HTML", h), labelOf("CSS", c), labelOf("JavaScript", j), el("div", {className: "row"}, [el("button", {className: "btn sm primary", textContent: "▶ Aggiorna l'anteprima", onclick: run}), el("button", {className: "btn sm", textContent: "Salva come pagina nel progetto", onclick: () => hubNewFile("<!doctype html>\n<html lang=\"it\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>Pagina</title>\n  <style>\n" + c.value + "\n  </style>\n</head>\n<body>\n" + h.value + "\n<scr" + "ipt>\n" + j.value + "\n<\/script>\n</body>\n</html>\n", "html")})]), fr, el("div", {className: "grp", textContent: "Console"}), con,
    el("div", {className: "note", textContent: "Il riquadro è isolato (sandbox): lo script non vede KlyvCode, il token, i tuoi file o i cookie. Per un progetto vero usa Esegui sulla pagina HTML: anteprima integrata."}));
  run();
}, test: () => { if (!document.createElement("iframe").sandbox) throw new Error("iframe sandbox non disponibile"); return true; }});

hubModule({id: "svg", name: "Ispettore SVG", cat: "Web e API", desc: "Anteprima sicura, dimensioni, viewBox, elementi e controlli (script, link esterni)", ui: (b) => {
  const inp = mono("Incolla l'SVG", "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\" width=\"120\"><circle cx=\"50\" cy=\"50\" r=\"40\" fill=\"#e85d04\"/><text x=\"50\" y=\"58\" text-anchor=\"middle\" fill=\"#fff\">LC</text></svg>"), box = el("div"), n = errNote();
  const go = () => {
    box.textContent = ""; const doc = new DOMParser().parseFromString(inp.value, "image/svg+xml"), err = doc.querySelector("parsererror"), root = doc.documentElement;
    if (err || !root || root.nodeName.toLowerCase() !== "svg") { n.set("SVG non valido: " + (err ? err.textContent.split("\n")[0] : "manca l'elemento <svg>"), true); return; }
    const counts = {}; root.querySelectorAll("*").forEach((e) => { counts[e.nodeName] = (counts[e.nodeName] || 0) + 1; });
    const warn = []; if (root.querySelector("script")) warn.push("contiene <scr" + "ipt>"); if ([...root.querySelectorAll("*")].some((e) => [...e.attributes].some((a) => /^on/i.test(a.name)))) warn.push("contiene attributi on… (eventi JavaScript)");
    if ([...root.querySelectorAll("[href],[*|href]")].some((e) => /^(https?:|\/\/)/.test(e.getAttribute("href") || e.getAttribute("xlink:href") || ""))) warn.push("collega risorse esterne");
    const img = el("img", {src: "data:image/svg+xml;base64," + b64enc(inp.value), style: "max-width:260px;max-height:200px;background:repeating-conic-gradient(#ddd 0 25%,#fff 0 50%) 0/16px 16px;border-radius:6px"});
    box.append(img, kvTable([["Larghezza", root.getAttribute("width") || "(non indicata)"], ["Altezza", root.getAttribute("height") || "(non indicata)"], ["viewBox", root.getAttribute("viewBox") || "(nessuno)"], ["Elementi", Object.entries(counts).map(([k, v]) => k + " × " + v).join(", ") || "nessuno"], ["Byte", String(new TextEncoder().encode(inp.value).length)], ["Id", [...root.querySelectorAll("[id]")].map((e) => e.id).join(", ") || "nessuno"]]));
    n.set(warn.length ? "Attenzione: " + warn.join("; ") + " (l'anteprima come immagine non li esegue)" : "Nessun elemento attivo: SVG statico.", warn.length > 0);
  };
  inp.oninput = go; b.append(el("div", {className: "row"}, [fromEditorBtn(inp)]), inp, n, box); go();
}, test: () => { const d = new DOMParser().parseFromString("<svg xmlns='http://www.w3.org/2000/svg'><rect/></svg>", "image/svg+xml"); return eqT(d.documentElement.nodeName, "svg"); }});

hubModule({id: "mime", name: "Tipi MIME", cat: "Web e API", desc: "Da estensione a tipo MIME e viceversa", ui: (b) => {
  const inp = txt("Estensione (png) o tipo (image/)", "json"), box = el("div");
  const go = () => { box.textContent = ""; const r = mimeLookup(inp.value); box.appendChild(r.length ? kvTable(r.slice(0, 60).map(([e, m]) => ["." + e, m])) : el("div", {className: "note", textContent: "Nessun risultato."})); };
  inp.oninput = go; b.append(inp, box); go();
}, test: () => eqT(mimeLookup("svg")[0][1], "image/svg+xml")});

hubModule({id: "jwt", name: "Decodifica JWT", cat: "Sicurezza", desc: "Intestazione, contenuto, scadenze e verifica della firma HMAC (HS256/384/512)", perms: ["nessuno: il token resta sul computer"], ui: (b) => {
  const inp = mono("Incolla il token JWT", "", 70), sec = el("input", {type: "password", placeholder: "Segreto per verificare la firma (facoltativo)", spellcheck: false}), out = outArea(200), n = errNote();
  const go = async () => {
    try {
      const r = jwtDecode(inp.value);
      out.value = "INTESTAZIONE\n" + JSON.stringify(r.header, null, 2) + "\n\nCONTENUTO\n" + JSON.stringify(r.payload, null, 2) + (r.info.length ? "\n\n" + r.info.join("\n") : "");
      let msg = r.expired ? "SCADUTO. " : r.notYet ? "Non ancora valido (nbf nel futuro). " : typeof r.payload.exp === "number" ? "Non scaduto. " : "Nessuna scadenza (exp). ";
      if (sec.value) msg += (await jwtVerifyHmac(inp.value, sec.value)) ? "Firma VALIDA con questo segreto." : "Firma NON valida con questo segreto.";
      else msg += "Firma non verificata (scrivi il segreto per controllarla).";
      n.set(msg, r.expired);
    } catch (e) { out.value = ""; n.set(e.message, true); }
  };
  inp.oninput = go; sec.oninput = go;
  b.append(inp, sec, out, n, el("div", {className: "note", textContent: "La decodifica non verifica la firma: chiunque può leggere il contenuto di un JWT, quindi non metterci dati segreti. Il token e il segreto non escono da questo computer e non vengono salvati."}));
}, test: async () => { const t = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c"; return eqT(await jwtVerifyHmac(t, "your-256-bit-secret"), true); }});

hubModule({id: "hash", name: "Hash e HMAC", cat: "Sicurezza", desc: "MD5, SHA-1, SHA-256, SHA-384, SHA-512 e HMAC con una chiave", ui: (b) => {
  const inp = mono("Testo", "KlyvCode"), key = el("input", {type: "password", placeholder: "Chiave HMAC (facoltativa)", spellcheck: false}), box = el("div"), n = errNote();
  const go = async () => {
    box.textContent = ""; const rows = [["MD5", md5(inp.value)]];
    for (const a of ["SHA-1", "SHA-256", "SHA-384", "SHA-512"]) rows.push([a, await hashText(a, inp.value)]);
    if (key.value) for (const a of ["SHA-256", "SHA-512"]) rows.push(["HMAC-" + a, await hmacHex(a, key.value, inp.value)]);
    box.appendChild(el("table", {className: "kvt"}, rows.map(([k, v]) => el("tr", {}, [el("td", {textContent: k}), el("td", {}, [copyable(v)])]))));
  };
  inp.oninput = go; key.oninput = go; b.append(el("div", {className: "row"}, [fromEditorBtn(inp)]), inp, key, box, n, el("div", {className: "note", textContent: "MD5 e SHA-1 servono solo per confronti e compatibilità: per la sicurezza usa SHA-256 o superiore. Per le password servono algoritmi lenti (bcrypt, Argon2), non un hash semplice. Clic su un valore per copiarlo."}));
  go();
}, test: () => eqT(md5("abc"), "900150983cd24fb0d6963f7d28e17f72")});

hubModule({id: "ssh", name: "Chiavi SSH", cat: "Sicurezza", desc: "Crea una coppia di chiavi Ed25519 o RSA con lo ssh-keygen ufficiale (OpenSSH)", deps: ["ssh-keygen (client OpenSSH)"], perms: ["file: crea due file nuovi nella cartella scelta, mai sovrascrive"], ui: (b) => {
  const dir = txt("Cartella", cwd || ""), name = txt("Nome del file", "id_ed25519"), kind = el("select", {}, [["ed25519", "Ed25519 (consigliata)"], ["rsa", "RSA 4096"]].map(([v, l]) => el("option", {value: v, textContent: l}))), com = txt("Commento (di solito la tua email)", ""), out = outArea(70), n = errNote();
  kind.onchange = () => { if (/^id_(ed25519|rsa)$/.test(name.value)) name.value = "id_" + kind.value; };
  b.append(labelOf("Cartella ", dir), el("div", {className: "row"}, [labelOf("Nome ", name), labelOf("Tipo ", kind)]), labelOf("Commento ", com),
    el("button", {className: "btn sm primary", textContent: "Genera la coppia di chiavi", onclick: async () => {
      if (!dir.value.trim()) { n.set("Scegli la cartella", true); return; }
      if (!(await confirmBox("Chiavi SSH", "Verranno creati due file nuovi in " + dir.value + ":\n\n" + name.value + " (chiave PRIVATA: non darla a nessuno)\n" + name.value + ".pub (chiave pubblica: questa si copia su GitHub, sul server…)\n\nLa chiave privata è senza passphrase: per aggiungerne una, dal terminale: ssh-keygen -p -f " + name.value, "Genera"))) return;
      try { const r = await callJ("ssh_keygen", {dir: dir.value.trim(), name: name.value.trim(), kind: kind.value, comment: com.value.trim(), confirm: "1"}); out.value = r.pub; n.set("Creata. Chiave privata: " + r.key + " — la pubblica è qui sotto."); } catch (e) { n.set(e.message, true); }
    }}), out, n, resultBtns(() => out.value, "pub"),
    el("div", {className: "note", textContent: "La chiave privata non viene mai mostrata né copiata da KlyvCode. Un file con lo stesso nome non viene sovrascritto."}));
}, test: async () => { const r = await api("ssh_keygen", {dir: "x", name: "y"}); if (r.ok || !/conferma/.test(r.error)) throw new Error("senza conferma doveva essere rifiutato"); return true; }});

hubModule({id: "uuid", name: "Generatore di UUID", cat: "Generatori", desc: "UUID v4 (casuali) e v7 (ordinati nel tempo), anche in blocco", ui: (b) => {
  const cnt = el("input", {type: "number", min: 1, max: 1000, value: 5}), ver = el("select", {}, [["4", "v4 casuale"], ["7", "v7 ordinato nel tempo"]].map(([v, l]) => el("option", {value: v, textContent: l}))), [up] = chk("MAIUSCOLE"), [nh] = chk("senza trattini"), out = outArea(140);
  const go = () => { const n = Math.max(1, Math.min(1000, +cnt.value || 1)); out.value = Array.from({length: n}, () => { let u = ver.value === "7" ? uuid7() : uuid4(); if (nh.checked) u = u.replace(/-/g, ""); return up.checked ? u.toUpperCase() : u; }).join("\n"); };
  [cnt, ver, up, nh].forEach((x) => { x.onchange = go; });
  b.append(el("div", {className: "row"}, [labelOf("Quanti ", cnt), labelOf("Versione ", ver), up.parentNode, nh.parentNode]), el("button", {className: "btn sm primary", textContent: "Genera", onclick: go}), out, resultBtns(() => out.value, "txt"));
  go();
}, test: () => eqT(/^[0-9a-f]{8}-[0-9a-f]{4}-7/.test(uuid7()), true)});

hubModule({id: "mock", name: "Dati di prova", cat: "Generatori", desc: "Righe finte ma realistiche (nomi, email, date, numeri…) in JSON, CSV o SQL", ui: (b) => {
  const spec = mono("Un campo per riga: nome: tipo", "id: intero(1, 9999)\nnome: nomecompleto\nemail: email\ncitta: citta\nnato: data\nattivo: booleano", 120), cnt = el("input", {type: "number", min: 1, max: 10000, value: 10}), seed = txt("Seme (stesso seme = stessi dati)", "42"), fmt = el("select", {}, [["json", "JSON"], ["csv", "CSV"], ["sql", "SQL"]].map(([v, l]) => el("option", {value: v, textContent: l}))), out = outArea(180), n = errNote();
  const go = () => { try { const rows = mockData(spec.value, +cnt.value, seed.value.trim() ? (parseInt(seed.value, 10) || [...seed.value].reduce((a, c) => a * 31 + c.charCodeAt(0), 7)) : null); out.value = fmt.value === "json" ? JSON.stringify(rows, null, 2) : fmt.value === "csv" ? jsonToCsv(JSON.stringify(rows)) : jsonToSql(JSON.stringify(rows), "dati"); n.set(rows.length + " righe"); } catch (e) { out.value = ""; n.set(e.message, true); } };
  b.append(spec, el("div", {className: "row"}, [labelOf("Righe ", cnt), labelOf("Seme ", seed), labelOf("Formato ", fmt), el("button", {className: "btn sm primary", textContent: "Genera", onclick: go})]), out, n,
    el("div", {className: "note", textContent: "Tipi: nome, cognome, nomecompleto, email, telefono, citta, intero(min, max), decimale(min, max), booleano, data, uuid, parola, frase, ip, url, colore. Sono dati inventati: le email usano il dominio esempio.it."}), resultBtns(() => out.value, fmt.value));
  go();
}, test: () => eqT(mockData("x: intero(5, 5)", 2, 1), [{x: 5}, {x: 5}])});

hubModule({id: "gitref", name: "Comandi Git", cat: "Git", desc: "I comandi più usati con la spiegazione, cercabili; quelli pericolosi sono segnalati", ui: (b) => {
  const q = txt("Cerca (es. annulla, ramo, remoto)", ""), box = el("div");
  const go = () => { box.textContent = ""; const w = q.value.toLowerCase().split(/\s+/).filter(Boolean); GIT_REF.filter(([c, d]) => w.every((x) => (c + " " + d).toLowerCase().includes(x))).forEach(([c, d]) => box.appendChild(el("div", {style: "margin:4px 0"}, [copyable(c), el("span", {className: "note", textContent: "  " + d, style: /PERDE|perdute|riscrive/.test(d) ? "color:var(--err2)" : ""})]))); };
  q.oninput = go; b.append(q, box, el("div", {className: "note", textContent: "Clic su un comando per copiarlo. Le operazioni di Git più comuni si fanno anche con i pulsanti di CodeFlow, con conferma per quelle distruttive."})); go();
}, test: () => { if (GIT_REF.length < 30) throw new Error("elenco incompleto"); return true; }});

hubModule({id: "gitignore", name: "Generatore di .gitignore", cat: "Git", desc: "Regole pronte per linguaggi, editor e sistemi operativi", ui: (b) => {
  const box = el("div", {className: "row", style: "flex-wrap:wrap;gap:6px"}), out = outArea(180), checks = {};
  Object.keys(GITIGNORE).forEach((k) => { const [i, lab] = chk(k); checks[k] = i; i.onchange = go; box.appendChild(lab); });
  function go() { out.value = gitignoreFor(Object.keys(checks).filter((k) => checks[k].checked)); }
  const t = curTab(); const guess = t && {py: "Python", js: "Node.js", ts: "Node.js", rs: "Rust", java: "Java", c: "C / C++", cpp: "C / C++", cs: "C# / .NET", go: "Go", php: "PHP", rb: "Ruby"}[t.ext];
  ["Windows", "KlyvCode"].concat(guess ? [guess] : []).forEach((k) => { checks[k].checked = true; });
  b.append(box, out, el("div", {className: "row", style: "gap:4px"}, [el("button", {className: "btn sm primary", textContent: "Crea .gitignore nel progetto", onclick: async () => {
    if (!cwd) { toast("Scegli prima una cartella di lavoro."); return; }
    try { const p = await call("create", {dir: cwd, name: ".gitignore", kind: "file"}); const r = await api("save", {path: p, content: out.value}); if (!r.ok) throw new Error(r.error); await openFile(p); toast(".gitignore creato."); }
    catch (e) { toast(/esiste/i.test(e.message) ? "Esiste già un .gitignore: aprilo e usa «Inserisci nell'editor» per aggiungere le righe (niente viene sovrascritto)." : e.message); }
  }})]), resultBtns(() => out.value, "gitignore"));
  go();
}, test: () => { if (!/node_modules/.test(gitignoreFor(["Node.js"]))) throw new Error("modello mancante"); return true; }});

hubModule({id: "color", name: "Selettore di colori", cat: "Colori e design", desc: "HEX, RGB, HSL e CMYK, con le tonalità più chiare e più scure", ui: (b) => {
  const pick = el("input", {type: "color", value: "#e85d04"}), inp = txt("#rrggbb, rgb(…) o hsl(…)", "#e85d04"), box = el("div"), shades = el("div", {className: "row", style: "gap:3px;flex-wrap:wrap"}), n = errNote();
  const go = (fromPick) => {
    if (fromPick) inp.value = pick.value; box.textContent = ""; shades.textContent = "";
    try { const f = colorFormats(inp.value); pick.value = f.hex; box.appendChild(el("table", {className: "kvt"}, [["HEX", f.hex], ["RGB", f.rgb], ["HSL", f.hsl], ["CMYK", f.cmyk]].map(([k, v]) => el("tr", {}, [el("td", {textContent: k}), el("td", {}, [copyable(v)])]))));
      const [h, s] = rgbToHsl(...f.rgbArr); [10, 20, 30, 40, 50, 60, 70, 80, 90].forEach((l) => { const hex = colorFormats("hsl(" + h + ", " + s + "%, " + l + "%)").hex; shades.appendChild(el("span", {title: hex + " (clic per copiare)", style: "width:34px;height:26px;border-radius:4px;cursor:pointer;background:" + hex, onclick: async () => { try { await navigator.clipboard.writeText(hex); toast("Copiato: " + hex); } catch (e) { /* niente */ } }})); });
      n.set(""); } catch (e) { n.set(e.message, true); }
  };
  pick.oninput = () => go(true); inp.oninput = () => go(false);
  b.append(el("div", {className: "row"}, [pick, inp]), box, el("div", {className: "grp", textContent: "Tonalità (luminosità 10%–90%)"}), shades, n); go(false);
}, test: () => eqT(colorFormats("rgb(255, 136, 0)").hex, "#ff8800")});

hubModule({id: "contrast", name: "Controllo del contrasto", cat: "Colori e design", desc: "Rapporto di contrasto WCAG tra testo e sfondo, livelli AA e AAA", ui: (b) => {
  const fg = txt("Testo", "#ffffff"), bg = txt("Sfondo", "#e85d04"), box = el("div"), n = errNote();
  const go = () => { box.textContent = ""; try { const r = contrastRatio(fg.value, bg.value), g = contrastGrade(r), ok = (v) => (v ? "✓ sì" : "✗ no");
    box.append(el("div", {style: "padding:14px;border-radius:8px;margin:6px 0;background:" + colorFormats(bg.value).hex + ";color:" + colorFormats(fg.value).hex}, [el("div", {style: "font-size:15px", textContent: "Testo normale di prova (15px)"}), el("div", {style: "font-size:22px;font-weight:700", textContent: "Testo grande di prova"})]),
      kvTable([["Rapporto", r + " : 1"], ["AA testo normale (≥ 4.5)", ok(g.aaNormal)], ["AA testo grande (≥ 3)", ok(g.aaLarge)], ["AAA testo normale (≥ 7)", ok(g.aaaNormal)], ["AAA testo grande (≥ 4.5)", ok(g.aaaLarge)], ["Elementi grafici e controlli (≥ 3)", ok(g.ui)]]));
    n.set(""); } catch (e) { n.set(e.message, true); } };
  fg.oninput = go; bg.oninput = go; b.append(el("div", {className: "row"}, [labelOf("Testo ", fg), labelOf("Sfondo ", bg)]), box, n); go();
}, test: () => eqT(contrastRatio("#777", "#fff") >= 4.4 && contrastRatio("#777", "#fff") <= 4.5, true)});

hubModule({id: "codeimg", name: "Codice in immagine", cat: "Colori e design", desc: "Trasforma il codice (selezione o file) in un'immagine PNG con i colori della sintassi", perms: ["file: crea un'immagine nuova nella cartella di lavoro, mai sovrascrive"], ui: (b) => {
  const inp = mono("Codice", "def saluta(nome):\n    # stampa un saluto\n    return f\"Ciao {nome}!\"\n", 120), ext = txt("Estensione per i colori", (curTab() && curTab().ext) || "py"), size = el("input", {type: "number", min: 10, max: 32, value: 16}), [ln] = chk("numeri di riga"), cv = el("canvas", {style: "max-width:100%;border-radius:10px"}), n = errNote();
  ln.checked = true; ext.style.width = "80px";
  const colors = {k: "#c4a2ff", s: "#8ff0a4", c: "#8fa0b8", n: "#ffd166", f: "#63dbff", t: "#64e9c8", "": "#e8e8ee"};
  const draw = () => {
    const div = document.createElement("div"); div.innerHTML = highlight(inp.value.replace(/\t/g, "    "), ext.value.trim().toLowerCase());
    const lines = [[]]; const walk = (node, cls) => node.childNodes.forEach((ch) => { if (ch.nodeType === 3) ch.nodeValue.split("\n").forEach((part, i) => { if (i) lines.push([]); if (part) lines[lines.length - 1].push([part, cls]); }); else walk(ch, ch.className || cls); });
    walk(div, ""); while (lines.length > 1 && !lines[lines.length - 1].length) lines.pop();
    const fs = Math.max(10, Math.min(32, +size.value || 16)), lh = Math.round(fs * 1.5), pad = 28, font = fs + "px Consolas, 'Cascadia Code', monospace", ctx = cv.getContext("2d"); ctx.font = font;
    const gut = ln.checked ? ctx.measureText(String(lines.length)).width + 18 : 0;
    const w = Math.ceil(Math.max(240, ...lines.map((l) => ctx.measureText(l.map((x) => x[0]).join("")).width)) + gut + pad * 2), h = lines.length * lh + pad * 2 + 26;
    cv.width = w * 2; cv.height = h * 2; ctx.scale(2, 2); ctx.fillStyle = "#16161c"; ctx.beginPath(); ctx.roundRect ? ctx.roundRect(0, 0, w, h, 12) : ctx.rect(0, 0, w, h); ctx.fill();
    ["#ff5f57", "#febc2e", "#28c840"].forEach((c, i) => { ctx.fillStyle = c; ctx.beginPath(); ctx.arc(pad + i * 18, 18, 5.5, 0, 7); ctx.fill(); });
    ctx.font = font; ctx.textBaseline = "top";
    lines.forEach((l, i) => { let x = pad + gut; const y = pad + 18 + i * lh; if (gut) { ctx.fillStyle = "#555a66"; ctx.textAlign = "right"; ctx.fillText(String(i + 1), pad + gut - 12, y); ctx.textAlign = "left"; } l.forEach(([t, c]) => { ctx.fillStyle = colors[c] || colors[""]; ctx.fillText(t, x, y); x += ctx.measureText(t).width; }); });
    n.set(w + " × " + h + " pixel (salvata a doppia risoluzione)");
  };
  [inp, ext, size].forEach((x) => { x.oninput = draw; }); ln.onchange = draw;
  b.append(el("div", {className: "row"}, [fromEditorBtn(inp)]), inp, el("div", {className: "row"}, [labelOf("Colori come ", ext), labelOf("Carattere ", size), ln.parentNode]), cv, n,
    el("div", {className: "row", style: "gap:4px"}, [el("button", {className: "btn sm primary", textContent: "Salva PNG nel progetto", onclick: async () => {
      if (!cwd) { toast("Scegli prima una cartella di lavoro."); return; }
      const name = await askText("Salva immagine", "Nome del file", "codice.png", "Un file esistente non viene sovrascritto."); if (!name) return;
      try { const p = await callJ("save_new_bytes", {dir: cwd, name: name.trim().replace(/(\.png)?$/i, ".png"), data: cv.toDataURL("image/png")}); toast("Immagine salvata: " + p); } catch (e) { n.set(e.message, true); }
    }}), el("button", {className: "btn sm", textContent: "Copia l'immagine", onclick: () => cv.toBlob(async (bl) => { try { await navigator.clipboard.write([new ClipboardItem({"image/png": bl})]); toast("Immagine copiata."); } catch (e) { toast("Questo sistema non permette di copiare immagini: usa «Salva PNG»."); } })})]));
  draw();
}, test: () => { const c = document.createElement("canvas"); if (!c.getContext("2d") || !/^data:image\/png/.test(c.toDataURL("image/png"))) throw new Error("canvas non disponibile"); return true; }});

hubModule({id: "hex", name: "Visualizzatore esadecimale", cat: "File e progetto", desc: "I byte di qualunque file (anche binario) in esadecimale e testo, a blocchi di 4 KB", perms: ["file: solo lettura"], ui: (b) => {
  const path = txt("Percorso del file", (curTab() && curTab().path) || ""), out = el("pre", {className: "nt", style: "font-size:12px;max-height:46vh;overflow:auto"}), n = errNote(); let off = 0, size = 0; const LEN = 4096;
  const load = async () => { try { const r = await callJ("hex_dump", {path: path.value.trim(), offset: String(off), len: String(LEN)}); size = r.size; out.textContent = r.text || "(file vuoto)"; n.set("Byte " + off + "–" + Math.min(size, off + LEN) + " di " + size + " (" + fmtSize(size) + ")"); } catch (e) { out.textContent = ""; n.set(e.message, true); } };
  b.append(labelOf("File ", path), el("div", {className: "row", style: "gap:4px"}, [el("button", {className: "btn sm primary", textContent: "Mostra", onclick: () => { off = 0; load(); }}), el("button", {className: "btn sm", textContent: "◀ Precedenti", onclick: () => { off = Math.max(0, off - LEN); load(); }}), el("button", {className: "btn sm", textContent: "Successivi ▶", onclick: () => { if (off + LEN < size) { off += LEN; load(); } }}), el("button", {className: "btn sm", textContent: "File aperto", onclick: () => { const t = curTab(); if (t) { path.value = t.path; off = 0; load(); } }})]), n, out,
    el("div", {className: "note", textContent: "Sola lettura: il file non viene mai modificato. Colonne: posizione, 16 byte in esadecimale, gli stessi byte come testo (. = non stampabile)."}));
  if (path.value) load();
}, test: async () => { const r = await api("hex_dump", {path: ""}); if (r.ok) throw new Error("doveva chiedere il percorso"); return true; }});

hubModule({id: "detect", name: "KlyvCode Auto-Detect", cat: "File e progetto", desc: "Analisi del progetto: linguaggi, framework, librerie, gestori di pacchetti, file principali, comandi, test, build e debugger", perms: ["file: solo lettura della cartella di lavoro"], ui: (b) => detectUI(b),
  test: async () => { const r = await api("auto_detect", {dir: ""}); if (r.ok) throw new Error("doveva chiedere la cartella"); return true; }});

hubModule({id: "minify", name: "Formatta e minifica CSS, HTML, JavaScript", cat: "Formattare e validare", desc: "CSS formattato o compatto, HTML compatto, JavaScript senza commenti e righe vuote (sicuro)", ui: (b) => ioBlock(b, "Incolla il codice", [
  ["CSS → formattato", cssFormat], ["CSS → compatto", cssMinify], ["HTML → compatto", htmlMinify], ["JavaScript → senza commenti (sicuro)", jsSafeMinify]
], "Il JavaScript resta su più righe di proposito: togliere anche gli a capo potrebbe cambiare il significato del programma (inserimento automatico dei punti e virgola). Per una minificazione aggressiva servono strumenti come esbuild o terser. Per formattare un file aperto c'è «Formatta documento» (Alt+Maiusc+F), che usa il formatter reale del linguaggio.", "txt"),
  test: () => eqT([cssMinify("a { b : c ; }"), jsSafeMinify("a // x\n\n b")], ["a{b:c}", "a\nb\n"])});

/* ===================== Client HTTP / API Studio ===================== */
const HTTPST = {load: null, last: null};
function httpUI(b) {
  const method = el("select", {}, ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"].map((m) => el("option", {value: m, textContent: m}))), url = txt("https://api.esempio.it/risorsa", "https://httpbin.org/get");
  const params = mono("Parametri della query, uno per riga: nome=valore", "", 60), headers = mono("Intestazioni, una per riga: Nome: valore", "Accept: application/json", 60);
  const authT = el("select", {}, [["none", "Nessuna"], ["bearer", "Bearer token"], ["basic", "Basic (utente e password)"], ["apikey", "Chiave API in un'intestazione"]].map(([v, l]) => el("option", {value: v, textContent: l})));
  const authA = el("input", {type: "text", placeholder: "Utente / nome dell'intestazione (es. X-API-Key)", spellcheck: false}), authB = el("input", {type: "password", placeholder: "Token / password / chiave", spellcheck: false});
  const bodyT = el("select", {}, [["none", "Nessun corpo"], ["json", "JSON"], ["form", "Modulo (x-www-form-urlencoded)"], ["raw", "Testo"], ["graphql", "GraphQL"]].map(([v, l]) => el("option", {value: v, textContent: l})));
  const body = mono("Corpo della richiesta", "", 90), gqlVars = mono("Variabili GraphQL (JSON)", "{}", 50), [follow] = chk("segui i reindirizzamenti");
  const status = el("div", {className: "note"}), resHead = el("pre", {className: "nt", style: "max-height:120px;overflow:auto;font-size:12px"}), resBody = outArea(200), code = outArea(140), codeLang = el("select", {}, [["fetch", "fetch"], ["axios", "axios"], ["python", "Python"], ["curl", "curl"]].map(([v, l]) => el("option", {value: v, textContent: l})));
  const hist = el("div", {className: "plist", style: "max-height:150px"}), cols = el("div", {className: "plist", style: "max-height:150px"});
  follow.checked = true; gqlVars.hidden = true;
  const build = () => {
    let u = url.value.trim(); const ps = params.value.split("\n").map((l) => l.trim()).filter(Boolean).map((l) => { const k = l.indexOf("="); return k < 0 ? [l, ""] : [l.slice(0, k).trim(), l.slice(k + 1).trim()]; });
    if (ps.length) u += (u.includes("?") ? "&" : "?") + ps.map(([k, v]) => encodeURIComponent(k) + "=" + encodeURIComponent(v)).join("&");
    const hs = headers.value.split("\n").map((l) => l.trim()).filter(Boolean).map((l) => { const k = l.indexOf(":"); return k < 0 ? null : [l.slice(0, k).trim(), l.slice(k + 1).trim()]; }).filter(Boolean);
    if (authT.value === "bearer" && authB.value) hs.push(["Authorization", "Bearer " + authB.value]);
    if (authT.value === "basic" && (authA.value || authB.value)) hs.push(["Authorization", "Basic " + b64enc(authA.value + ":" + authB.value)]);
    if (authT.value === "apikey" && authA.value && authB.value) hs.push([authA.value, authB.value]);
    let bd = "", m = method.value;
    if (bodyT.value === "json") { bd = body.value; if (!hs.some(([k]) => /^content-type$/i.test(k))) hs.push(["Content-Type", "application/json"]); }
    else if (bodyT.value === "form") { bd = body.value.split("\n").map((l) => l.trim()).filter(Boolean).map((l) => { const k = l.indexOf("="); return k < 0 ? encodeURIComponent(l) : encodeURIComponent(l.slice(0, k)) + "=" + encodeURIComponent(l.slice(k + 1)); }).join("&"); if (!hs.some(([k]) => /^content-type$/i.test(k))) hs.push(["Content-Type", "application/x-www-form-urlencoded"]); }
    else if (bodyT.value === "raw") bd = body.value;
    else if (bodyT.value === "graphql") { let v = {}; try { v = gqlVars.value.trim() ? JSON.parse(gqlVars.value) : {}; } catch (e) { throw new Error("Variabili GraphQL: JSON non valido"); } bd = JSON.stringify({query: body.value, variables: v}); m = "POST"; if (!hs.some(([k]) => /^content-type$/i.test(k))) hs.push(["Content-Type", "application/json"]); }
    if (bodyT.value === "json" && bd.trim()) jsonParse(bd);
    return {method: m, url: u, headers: hs, body: bd};
  };
  const showCode = () => { try { code.value = reqToCode(build(), codeLang.value); } catch (e) { code.value = e.message; } };
  const fill = (r) => { method.value = r.method || "GET"; url.value = r.url || ""; params.value = ""; headers.value = (r.headers || []).filter(([k]) => !/^authorization$/i.test(k)).map(([k, v]) => k + ": " + v).join("\n"); const auth = (r.headers || []).find(([k]) => /^authorization$/i.test(k)); if (auth && /^Bearer /i.test(auth[1])) { authT.value = "bearer"; authB.value = auth[1].slice(7); } else authT.value = "none"; bodyT.value = r.body ? (/^\s*[{[]/.test(r.body) ? "json" : "raw") : "none"; body.value = r.body || ""; gqlVars.hidden = true; showCode(); };
  /* cronologia e raccolte: senza credenziali (Authorization e campi di autenticazione non vengono salvati) */
  const strip = (r) => ({method: r.method, url: r.url, headers: r.headers.filter(([k]) => !/^(authorization|cookie|x-api-key|api-key)$/i.test(k)), body: r.body});
  const drawLists = () => {
    hist.textContent = ""; (SET().httpHist || []).forEach((r) => hist.appendChild(el("div", {onclick: () => fill(r)}, [el("span", {className: "nt", textContent: r.method + " " + r.url}), el("small", {textContent: r.status ? "HTTP " + r.status : ""})])));
    if (!(SET().httpHist || []).length) hist.appendChild(el("div", {className: "note", textContent: "Nessuna richiesta inviata."}));
    cols.textContent = ""; Object.entries(SET().httpCol || {}).forEach(([n, r]) => cols.appendChild(el("div", {}, [el("span", {textContent: n, onclick: () => fill(r)}), el("small", {textContent: "✕", title: "Togli dalla raccolta", style: "cursor:pointer", onclick: (e) => { e.stopPropagation(); const c = Object.assign({}, SET().httpCol); delete c[n]; setSetting("httpCol", c); drawLists(); }})])));
    if (!Object.keys(SET().httpCol || {}).length) cols.appendChild(el("div", {className: "note", textContent: "Raccolta vuota: «Salva nella raccolta» aggiunge la richiesta attuale."}));
  };
  const send = async () => {
    let r; try { r = build(); } catch (e) { status.textContent = e.message; status.style.color = "var(--err2)"; return; }
    if (!(await netPermit(r.url))) { status.textContent = "Richiesta annullata: nessun dato è uscito dal computer."; status.style.color = ""; return; }
    const plain = /^http:\/\/(?!(127\.0\.0\.1|localhost|\[::1\])[:/])/i.test(r.url);
    status.textContent = plain ? "Invio in corso… Attenzione: indirizzo non cifrato (HTTP), chiavi e dati viaggiano in chiaro." : "Invio in corso…"; status.style.color = ""; resHead.textContent = ""; resBody.value = "";
    try {
      const x = await callJ("http_request", {method: r.method, url: r.url, headers: r.headers.map(([k, v]) => k + ": " + v).join("\n"), body: r.body, follow: follow.checked ? "1" : "0", timeout: "60", confirm: "1"});
      HTTPST.last = x; status.textContent = "HTTP " + x.status + " · " + x.ms + " ms · " + fmtSize(x.size) + (x.truncated ? " · TRONCATA a 5 MB" : ""); status.style.color = x.status >= 400 ? "var(--err2)" : "var(--ok, #4ade80)";
      resHead.textContent = x.headers.map(([k, v]) => k + ": " + v).join("\n");
      let t = x.body; if (!x.binary && x.headers.some(([k, v]) => /^content-type$/i.test(k) && /json/i.test(v))) { try { t = JSON.stringify(JSON.parse(t), null, 2); } catch (e) { /* lasciato com'è */ } }
      resBody.value = t;
      setSetting("httpHist", [Object.assign(strip(r), {status: x.status})].concat((SET().httpHist || []).filter((h) => h.url !== r.url || h.method !== r.method)).slice(0, 30)); drawLists();
    } catch (e) { status.textContent = e.message; status.style.color = "var(--err2)"; }
  };
  bodyT.onchange = () => { gqlVars.hidden = bodyT.value !== "graphql"; if (bodyT.value === "graphql" && !body.value.trim()) body.value = "query {\n  __typename\n}"; showCode(); };
  [method, url, params, headers, authT, authA, authB, body, gqlVars, codeLang].forEach((x) => { x.oninput = showCode; x.onchange = showCode; });
  const oaIn = mono("Incolla una specifica OpenAPI/Swagger (JSON o YAML)", "", 60), oaList = el("div", {className: "plist", style: "max-height:160px"});
  b.append(el("div", {className: "row"}, [method, url, el("button", {className: "btn primary", textContent: "Invia", onclick: send})]),
    el("details", {open: true}, [el("summary", {textContent: "Parametri e intestazioni"}), params, headers]),
    el("details", {}, [el("summary", {textContent: "Autenticazione"}), authT, authA, authB, el("div", {className: "note", textContent: "Le credenziali restano solo in questa finestra: non vengono salvate nella cronologia né nelle raccolte e arrivano a curl dall'input, non dalla riga di comando."})]),
    el("details", {open: true}, [el("summary", {textContent: "Corpo"}), bodyT, body, gqlVars]), follow.parentNode, status,
    el("details", {open: true}, [el("summary", {textContent: "Risposta"}), resHead, resBody, resultBtns(() => resBody.value, "json")]),
    el("details", {}, [el("summary", {textContent: "Codice della richiesta"}), labelOf("Linguaggio ", codeLang), code, resultBtns(() => code.value, codeLang.value === "python" ? "py" : codeLang.value === "curl" ? "sh" : "js")]),
    el("details", {}, [el("summary", {textContent: "Cronologia"}), hist]),
    el("details", {}, [el("summary", {textContent: "Raccolte"}), el("button", {className: "btn sm", textContent: "Salva nella raccolta…", onclick: async () => { let r; try { r = build(); } catch (e) { toast(e.message); return; } const n = await askText("Raccolta", "Nome della richiesta", r.method + " " + r.url.replace(/^https?:\/\//, "").slice(0, 40)); if (!n) return; setSetting("httpCol", Object.assign({}, SET().httpCol, {[n.trim()]: strip(r)})); drawLists(); }}), cols]),
    el("details", {}, [el("summary", {textContent: "OpenAPI / Swagger"}), el("div", {className: "row"}, [fromEditorBtn(oaIn), el("button", {className: "btn sm", textContent: "Leggi le operazioni", onclick: () => { oaList.textContent = ""; try { const s = openApiOps(oaIn.value); oaList.appendChild(el("div", {className: "note", textContent: s.title + " " + s.version + " · " + s.ops.length + " operazioni"})); s.ops.forEach((o) => oaList.appendChild(el("div", {onclick: () => fill({method: o.method, url: o.url, headers: [["Accept", "application/json"]]})}, [el("span", {className: "nt", textContent: o.method + " " + o.path}), el("small", {textContent: o.summary})]))); } catch (e) { oaList.appendChild(el("div", {className: "note", textContent: e.message})); } }})]), oaIn, oaList]),
    el("div", {className: "note", textContent: "Ogni indirizzo chiede il permesso la prima volta. WebSocket non è supportato da questo client (servirebbe una connessione persistente): per i WebSocket usa uno strumento dedicato."}));
  if (HTTPST.load) { fill(HTTPST.load); HTTPST.load = null; } else showCode();
  drawLists();
}

/* ===================== Auto-Detect ===================== */
async function detectUI(b) {
  const box = el("div"), n = errNote();
  const run = async () => {
    box.textContent = ""; if (!cwd) { n.set("Scegli prima una cartella di lavoro (campo in alto a sinistra).", true); return; }
    n.set("Analisi in corso…");
    try {
      const r = await callJ("auto_detect", {dir: cwd}); n.set(r.files + " file esaminati" + (r.truncated ? " (fermato a 20 000)" : "") + " · nessun file modificato, niente installato");
      const sec = (t, v) => { box.appendChild(el("div", {className: "grp", textContent: t, style: "margin-top:8px"})); box.appendChild(Array.isArray(v) ? el("div", {className: "nt", textContent: v.length ? v.join(", ") : "—"}) : v); };
      sec("Linguaggi", r.langs.map(([l, c]) => l + " (" + c + ")")); sec("Framework e librerie principali", r.frameworks); sec("Gestori di pacchetti", r.managers); sec("Build e distribuzione", r.build);
      sec("File principali", r.main); sec("Test", r.tests); sec("Debugger disponibili in KlyvCode", r.debug); sec("Cartelle", r.dirs); sec("Dipendenze dichiarate", r.libs.slice(0, 40));
      sec("Comandi del progetto", r.commands.length ? el("div", {}, r.commands.map(([what, c]) => el("div", {style: "margin:3px 0"}, [el("span", {className: "note", textContent: what + ": "}), copyable(c)]))) : ["—"]);
      box.appendChild(el("div", {className: "note", textContent: "I comandi si copiano con un clic e si eseguono nel terminale (non partono da soli). Le dipendenze si gestiscono da Progetto: dipendenze, sempre con conferma."}));
    } catch (e) { n.set(e.message, true); }
  };
  b.append(el("button", {className: "btn sm primary", textContent: "Analizza la cartella di lavoro", onclick: run}), n, box);
  if (cwd) run();
}

/* ===================== il Hub ===================== */
function hubOpen(id, query) {
  if (!id) HUB_SEL = null;
  if (id) { const m = HUB_MODULES.find((x) => x.id === id); if (m && !hubOn(m.id)) { toast("«" + m.name + "» è disattivato: riattivalo da Hub → Moduli."); id = null; } else HUB_SEL = id; }
  const nav = el("div", {className: "hubnav"}), main = el("div", {className: "hubmain"}), q = el("input", {type: "text", placeholder: "Cerca uno strumento (json, regex, http, colori…)", spellcheck: false, value: query || "", "aria-label": "Cerca uno strumento"});
  let view = HUB_SEL ? "tool" : "home";
  const card = (m) => el("div", {className: "hubcard", onclick: () => { HUB_SEL = m.id; view = "tool"; draw(); }}, [el("b", {textContent: m.name}), el("small", {textContent: m.desc})]);
  const match = (m, w) => w.every((x) => (m.name + " " + m.desc + " " + m.cat + " " + m.id).toLowerCase().includes(x));
  function drawNav() {
    nav.textContent = ""; nav.appendChild(q);
    const st = hubState(), item = (lab, v, cnt) => nav.appendChild(el("div", {className: "hc" + (view === v ? " on" : ""), onclick: () => { view = v; HUB_SEL = null; q.value = ""; draw(); }}, [el("span", {textContent: lab}), el("small", {textContent: cnt == null ? "" : String(cnt)})]));
    item("⌂ Tutti gli strumenti", "home", HUB_MODULES.filter((m) => hubOn(m.id)).length); item("★ Preferiti", "fav", st.fav.length); item("↺ Recenti", "recent", st.recent.length); item("☰ Cronologia", "hist", st.hist.length); item("⚙ Moduli", "mods");
    HUB_CATS.forEach((c) => {
      const ms = HUB_MODULES.filter((m) => m.cat === c && hubOn(m.id)); if (!ms.length) return;
      nav.appendChild(el("div", {className: "hc" + (view === "cat:" + c ? " on" : ""), onclick: () => { view = "cat:" + c; HUB_SEL = null; draw(); }}, [el("span", {textContent: c}), el("small", {textContent: String(ms.length)})]));
      ms.forEach((m) => nav.appendChild(el("div", {className: "ht" + (HUB_SEL === m.id ? " on" : ""), onclick: () => { HUB_SEL = m.id; view = "tool"; draw(); }}, [el("span", {textContent: m.name}), el("span", {className: "hubstar" + (st.fav.includes(m.id) ? " on" : ""), textContent: st.fav.includes(m.id) ? "★" : "☆", title: "Preferito", onclick: (e) => { e.stopPropagation(); hubToggleFav(m.id); drawNav(); }})])));
    });
  }
  function drawMain() {
    main.textContent = ""; const st = hubState(), on = HUB_MODULES.filter((m) => hubOn(m.id));
    const w = q.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
    if (w.length) { const hits = on.filter((m) => match(m, w)); main.append(el("h4", {textContent: hits.length + " strumenti per «" + q.value.trim() + "»"}), el("div", {className: "hubgrid"}, hits.map(card))); if (!hits.length) main.appendChild(el("div", {className: "note", textContent: "Nessuno strumento trovato. Prova con un'altra parola (es. «formatta», «converti», «chiave»)."})); return; }
    if (view === "tool" && HUB_SEL) {
      const m = HUB_MODULES.find((x) => x.id === HUB_SEL); if (!m) { view = "home"; drawMain(); return; }
      hubUse(m.id);
      main.append(el("div", {className: "hubhead"}, [el("h4", {textContent: m.name}), el("span", {className: "hubstar" + (st.fav.includes(m.id) ? " on" : ""), textContent: st.fav.includes(m.id) ? "★" : "☆", title: "Aggiungi ai preferiti", onclick: () => { hubToggleFav(m.id); drawNav(); drawMain(); }}), el("span", {className: "hubmeta", textContent: m.cat + " · v" + m.version + " · permessi: " + m.perms.join(", ") + (m.deps.length ? " · richiede: " + m.deps.join(", ") : "")})]), el("div", {className: "note", textContent: m.desc, style: "margin-bottom:8px"}));
      const body = el("div"); main.appendChild(body); try { m.ui(body); } catch (e) { body.appendChild(el("div", {className: "note", textContent: "Errore dello strumento: " + e.message})); }
      return;
    }
    if (view === "mods") { drawMods(); return; }
    let list, title;
    if (view === "fav") { list = st.fav.map((id) => on.find((m) => m.id === id)).filter(Boolean); title = "Preferiti"; }
    else if (view === "recent") { list = st.recent.map((id) => on.find((m) => m.id === id)).filter(Boolean); title = "Usati di recente"; }
    else if (view === "hist") {
      main.appendChild(el("h4", {textContent: "Cronologia"}));
      if (!st.hist.length) main.appendChild(el("div", {className: "note", textContent: "Nessuno strumento usato finora."}));
      st.hist.forEach((h) => { const m = HUB_MODULES.find((x) => x.id === h.id); if (m) main.appendChild(el("div", {className: "item", style: "cursor:pointer", onclick: () => { HUB_SEL = m.id; view = "tool"; draw(); }}, [el("span", {textContent: m.name}), el("small", {textContent: fmtTime(h.t)})])); });
      if (st.hist.length) main.appendChild(el("button", {className: "btn sm", textContent: "Svuota la cronologia", onclick: () => { setSetting("hubHist", []); drawMain(); drawNav(); }}));
      return;
    } else if (view.startsWith("cat:")) { title = view.slice(4); list = on.filter((m) => m.cat === title); }
    else { title = "Universal Developer Hub"; list = null; }
    main.appendChild(el("h4", {textContent: title}));
    if (list) { main.appendChild(list.length ? el("div", {className: "hubgrid"}, list.map(card)) : el("div", {className: "note", textContent: view === "fav" ? "Nessun preferito: clic sulla stella ☆ accanto a uno strumento." : "Ancora niente qui."})); return; }
    main.appendChild(el("div", {className: "note", textContent: on.length + " strumenti in un solo posto, come un lettore multimediale universale ma per il codice. Tutti funzionano senza internet e senza AI, tranne il Client HTTP (che chiede il permesso). Apri un file, prendi il testo dall'editor e scegli se sostituirlo o creare un file nuovo.", style: "margin-bottom:8px"}));
    if (st.recent.length) { main.appendChild(el("div", {className: "grp", textContent: "Recenti"})); main.appendChild(el("div", {className: "hubgrid"}, st.recent.map((id) => on.find((m) => m.id === id)).filter(Boolean).slice(0, 4).map(card))); }
    HUB_CATS.forEach((c) => { const ms = on.filter((m) => m.cat === c); if (ms.length) { main.appendChild(el("div", {className: "grp", textContent: c, style: "margin-top:10px"})); main.appendChild(el("div", {className: "hubgrid"}, ms.map(card))); } });
  }
  function drawMods() {
    const res = el("div", {className: "note"});
    main.append(el("h4", {textContent: "Moduli del Hub"}), el("div", {className: "note", textContent: "Ogni strumento è un modulo indipendente: puoi disattivarlo (sparisce dal Hub e dalla palette) e riattivarlo quando vuoi. «Prova» esegue il test automatico del modulo.", style: "margin-bottom:6px"}),
      el("div", {className: "row", style: "gap:4px"}, [el("button", {className: "btn sm primary", textContent: "Prova tutti i moduli", onclick: async () => { res.textContent = "Prove in corso…"; const r = await hubSelfTest(); res.textContent = r.ok + " moduli superati, " + r.fail.length + " non superati" + (r.fail.length ? ": " + r.fail.map(([id, e]) => id + " (" + e + ")").join("; ") : "."); res.style.color = r.fail.length ? "var(--err2)" : ""; }}),
        el("button", {className: "btn sm", textContent: "Revoca i permessi di rete della sessione (" + NET_OK.size + ")", onclick: () => { NET_OK.clear(); toast("Permessi di rete revocati."); drawMain(); }})]), res);
    const t = el("table", {className: "kvt hubmods"}); t.appendChild(el("tr", {}, ["Attivo", "Modulo", "Categoria", "Versione", "Dipendenze", "Permessi", ""].map((h) => el("th", {textContent: h}))));
    HUB_MODULES.forEach((m) => { const sw = el("input", {type: "checkbox", checked: hubOn(m.id), onchange: () => { const off = hubState().off.filter((x) => x !== m.id); setSetting("hubOff", sw.checked ? off : off.concat(m.id)); drawNav(); }}); const out = el("small", {});
      t.appendChild(el("tr", {}, [el("td", {}, [sw]), el("td", {textContent: m.name}), el("td", {textContent: m.cat}), el("td", {textContent: m.version}), el("td", {textContent: m.deps.join(", ") || "—"}), el("td", {textContent: m.perms.join(", ")}), el("td", {}, [el("button", {className: "btn sm", textContent: "Prova", onclick: async () => { try { await m.test(); out.textContent = " ✓"; out.style.color = "var(--ok, #4ade80)"; } catch (e) { out.textContent = " ✗ " + e.message; out.style.color = "var(--err2)"; } }}), out])])); });
    main.appendChild(t);
  }
  function draw() { drawNav(); drawMain(); }
  q.oninput = () => { drawMain(); };
  q.onkeydown = (e) => { if (e.key === "Enter") { const w = q.value.trim().toLowerCase().split(/\s+/).filter(Boolean), hit = HUB_MODULES.find((m) => hubOn(m.id) && match(m, w)); if (hit) { HUB_SEL = hit.id; view = "tool"; q.value = ""; draw(); } } };
  draw();
  const helpBtn = typeof guideOpen === "function" ? [{label: "? Guida", value: "guide"}] : [];
  dialog("Universal Developer Hub", [el("div", {className: "hub", id: "hubroot"}, [nav, main])], helpBtn.concat([{label: "Chiudi", value: null}]), {huge: true, noEnter: true}).then((v) => { if (v === "guide") guideOpen("dev-hub"); });
  setTimeout(() => q.focus(), 0);
}
async function hubSelfTest() {
  const fail = []; let ok = 0;
  for (const m of HUB_MODULES) { try { const r = await m.test(); if (r === false) throw new Error("falso"); ok++; } catch (e) { fail.push([m.id, e.message]); } }
  return {ok, fail};
}
/* comandi della palette: uno per strumento attivo */
function hubPaletteCmds() {
  return [["hub", "Universal Developer Hub (tutti gli strumenti)…", "Ctrl+Alt+U", () => hubOpen()]].concat(HUB_MODULES.map((m) => ["hub_" + m.id, "Strumento: " + m.name, "", () => hubOpen(m.id)]));
}
