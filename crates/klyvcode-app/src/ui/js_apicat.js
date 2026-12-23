/* ===================== Catalogo API (modulo del Hub) =====================
   Elenco da public-apis (copia inclusa, aggiornabile con permesso). Le prove usano il Client HTTP
   (API Studio) già presente, le chiavi restano nel programma: nelle richieste si scrive
   {{chiave:NOME}} e la sostituzione avviene solo quando la richiesta parte.
   Impostazioni: apiFav [url], apiCustom [{name,cat,url,doc,auth,desc,method,path}], apiChecks {url:{d,s}}, apiSource. */
const APICAT_GROUPS = [
  ["Intelligenza artificiale", ["Machine Learning", "Text Analysis"]],
  ["Dati e statistiche", ["Open Data", "Government", "Test Data", "Data Validation", "Patent"]],
  ["Meteo e ambiente", ["Weather", "Environment"]],
  ["Mappe e geolocalizzazione", ["Geocoding", "Transportation", "Tracking", "Vehicle"]],
  ["Finanza e commercio", ["Finance", "Currency Exchange", "Cryptocurrency", "Blockchain", "Business", "Shopping", "Jobs"]],
  ["Sport", ["Sports & Fitness"]],
  ["Notizie", ["News"]],
  ["Immagini e video", ["Photography", "Video", "Art & Design", "Anime"]],
  ["Musica", ["Music"]],
  ["Social network", ["Social", "Personality"]],
  ["Sviluppo e programmazione", ["Development", "Programming", "Open Source Projects", "Continuous Integration", "URL Shorteners", "Email", "Phone", "Cloud Storage & File Sharing", "Documents & Productivity", "Calendar"]],
  ["Sicurezza", ["Security", "Anti-Malware", "Authentication & Authorization"]],
  ["Scienza e salute", ["Science & Math", "Health"]],
  ["Giochi", ["Games & Comics"]],
  ["Cultura e tempo libero", ["Animals", "Books", "Dictionaries", "Entertainment", "Events", "Food & Drink"]]
];
const apicatGroup = (cat) => (APICAT_GROUPS.find(([, subs]) => subs.includes(cat)) || ["Altro"])[0];
const APICAT = {data: null, meta: null};
const apicatKeyName = (name) => (name.toUpperCase().replace(/[^A-Z0-9]+/g, "_").replace(/^_|_$/g, "") || "API") + "_KEY";
const apicatToday = () => new Date().toISOString().slice(0, 10);

/* intestazione per l'autenticazione dichiarata; il nome esatto va controllato nella documentazione */
function apicatAuthHeader(auth) {
  if (/^oauth/i.test(auth)) return ["Authorization", "Bearer "];
  if (/mashape/i.test(auth)) return ["X-Mashape-Key", ""];
  if (/apikey/i.test(auth)) return ["X-Api-Key", ""];
  return null;
}

/* esempi locali (niente AI): richiesta GET con la chiave letta da una variabile d'ambiente, mai scritta nel codice */
const APICAT_LANGS = [["python", "Python", "py"], ["javascript", "JavaScript (Node 18+)", "js"], ["typescript", "TypeScript", "ts"], ["rust", "Rust (reqwest)", "rs"], ["go", "Go", "go"], ["java", "Java 11+", "java"], ["csharp", "C#", "cs"], ["php", "PHP", "php"], ["curl", "curl", "sh"]];
function apicatExample(lang, url, auth, env) {
  const h = apicatAuthHeader(auth), q = JSON.stringify(url), note = "la chiave arriva dalla variabile d'ambiente " + env + ": non scriverla nel codice";
  const hn = h ? JSON.stringify(h[0]) : "", pre = h ? JSON.stringify(h[1]) : "";
  switch (lang) {
    case "python": return ["import os", "import requests", "", "# Endpoint: controlla nella documentazione quello giusto per ciò che ti serve", "URL = " + q, "intestazioni = {\"Accept\": \"application/json\"}"]
      .concat(h ? ["# " + note + " (nome dell'intestazione: verificalo nella documentazione)", "chiave = os.environ.get(\"" + env + "\")", "if chiave:", "    intestazioni[" + hn + "] = " + pre + " + chiave"] : [])
      .concat(["", "risposta = requests.get(URL, headers=intestazioni, timeout=30)", "risposta.raise_for_status()", "print(risposta.status_code)", "print(risposta.text[:2000])", ""]).join("\n");
    case "javascript": case "typescript": {
      const t = lang === "typescript" ? ": Record<string, string>" : "";
      return ["// Endpoint: controlla nella documentazione quello giusto per ciò che ti serve", "const URL = " + q + ";", "const intestazioni" + t + " = { Accept: \"application/json\" };"]
        .concat(h ? ["// " + note, "const chiave = process.env." + env + ";", "if (chiave) intestazioni[" + hn + "] = " + pre + " + chiave;"] : [])
        .concat(["", "const risposta = await fetch(URL, { headers: intestazioni });", "if (!risposta.ok) throw new Error(\"HTTP \" + risposta.status);", "console.log((await risposta.text()).slice(0, 2000));", ""]).join("\n");
    }
    case "rust": return ["// Cargo.toml: reqwest = { version = \"0.12\", features = [\"blocking\"] }", "fn main() -> Result<(), Box<dyn std::error::Error>> {", "    // Endpoint: controlla nella documentazione quello giusto per ciò che ti serve", "    let url = " + q + ";", "    let mut richiesta = reqwest::blocking::Client::new().get(url).header(\"Accept\", \"application/json\");"]
      .concat(h ? ["    // " + note, "    if let Ok(chiave) = std::env::var(\"" + env + "\") {", "        richiesta = richiesta.header(" + hn + ", format!(\"{}{}\", " + pre + ", chiave));", "    }"] : [])
      .concat(["    let risposta = richiesta.send()?.error_for_status()?;", "    println!(\"{}\", risposta.text()?);", "    Ok(())", "}", ""]).join("\n");
    case "go": return ["package main", "", "import (", "\t\"fmt\"", "\t\"io\"", "\t\"net/http\"", "\t\"os\"", ")", "", "func main() {", "\t// Endpoint: controlla nella documentazione quello giusto per ciò che ti serve", "\treq, err := http.NewRequest(\"GET\", " + q + ", nil)", "\tif err != nil {", "\t\tpanic(err)", "\t}", "\treq.Header.Set(\"Accept\", \"application/json\")"]
      .concat(h ? ["\t// " + note, "\tif chiave := os.Getenv(\"" + env + "\"); chiave != \"\" {", "\t\treq.Header.Set(" + hn + ", " + pre + "+chiave)", "\t}"] : ["\t_ = os.Getenv"])
      .concat(["\trisposta, err := http.DefaultClient.Do(req)", "\tif err != nil {", "\t\tpanic(err)", "\t}", "\tdefer risposta.Body.Close()", "\tcorpo, _ := io.ReadAll(risposta.Body)", "\tfmt.Println(risposta.Status)", "\tfmt.Println(string(corpo))", "}", ""]).join("\n");
    case "java": return ["import java.net.URI;", "import java.net.http.*;", "", "public class EsempioApi {", "    public static void main(String[] args) throws Exception {", "        // Endpoint: controlla nella documentazione quello giusto per ciò che ti serve", "        var b = HttpRequest.newBuilder(URI.create(" + q + ")).header(\"Accept\", \"application/json\");"]
      .concat(h ? ["        // " + note, "        String chiave = System.getenv(\"" + env + "\");", "        if (chiave != null) b.header(" + hn + ", " + pre + " + chiave);"] : [])
      .concat(["        var risposta = HttpClient.newHttpClient().send(b.build(), HttpResponse.BodyHandlers.ofString());", "        System.out.println(risposta.statusCode());", "        System.out.println(risposta.body());", "    }", "}", ""]).join("\n");
    case "csharp": return ["using System;", "using System.Net.Http;", "", "using var client = new HttpClient();", "// Endpoint: controlla nella documentazione quello giusto per ciò che ti serve", "var richiesta = new HttpRequestMessage(HttpMethod.Get, " + q + ");", "richiesta.Headers.Add(\"Accept\", \"application/json\");"]
      .concat(h ? ["// " + note, "var chiave = Environment.GetEnvironmentVariable(\"" + env + "\");", "if (chiave != null) richiesta.Headers.TryAddWithoutValidation(" + hn + ", " + pre + " + chiave);"] : [])
      .concat(["var risposta = await client.SendAsync(richiesta);", "Console.WriteLine((int)risposta.StatusCode);", "Console.WriteLine(await risposta.Content.ReadAsStringAsync());", ""]).join("\n");
    case "php": return ["<?php", "// Endpoint: controlla nella documentazione quello giusto per ciò che ti serve", "$url = " + q + ";", "$intestazioni = ['Accept: application/json'];"]
      .concat(h ? ["// " + note, "$chiave = getenv('" + env + "');", "if ($chiave !== false) $intestazioni[] = " + hn + " . ': ' . " + pre + " . $chiave;"] : [])
      .concat(["$c = curl_init($url);", "curl_setopt_array($c, [CURLOPT_RETURNTRANSFER => true, CURLOPT_HTTPHEADER => $intestazioni, CURLOPT_TIMEOUT => 30]);", "$corpo = curl_exec($c);", "echo curl_getinfo($c, CURLINFO_HTTP_CODE), \"\\n\", $corpo, \"\\n\";", ""]).join("\n");
    default: return ["# " + (h ? note : "nessuna chiave richiesta dall'elenco"), "curl -sS -H 'Accept: application/json' " + (h ? "-H \"" + h[0] + ": " + h[1] + "$" + env + "\" " : "") + "'" + url.replace(/'/g, "'\\''") + "'", ""].join("\n");
  }
}
const apicatLangForTab = () => { const t = curTab(); const e = t ? t.ext : ""; const f = APICAT_LANGS.find(([, , x]) => x === e); return f ? f[0] : (e === "mjs" || e === "cjs" ? "javascript" : "python"); };

async function apicatLoad(force) {
  if (APICAT.data && !force) return;
  const r = await callJ("apicat_list", {});
  APICAT.meta = r;
  APICAT.data = r.tsv.split("\n").filter(Boolean).map((l) => { const [name, url, desc, auth, https, cors, cat] = l.split("\t"); return {name, url, desc, auth, https, cors, cat, group: apicatGroup(cat)}; });
}
const apicatAll = () => (SET().apiCustom || []).map((c) => Object.assign({custom: true, https: /^https:/i.test(c.url) ? "Yes" : "No", cors: "Unknown", group: c.cat || "Personalizzate"}, c)).concat(APICAT.data || []);

/* controllo del collegamento: HEAD reale (se il server non lo accetta, GET), solo con permesso */
async function apicatCheck(url) {
  if (!(await netPermit(url))) return null;
  let s;
  try {
    let x = await callJ("http_request", {method: "HEAD", url, headers: "", body: "", follow: "1", timeout: "20", confirm: "1"});
    if (x.status === 405 || x.status === 501) x = await callJ("http_request", {method: "GET", url, headers: "", body: "", follow: "1", timeout: "20", confirm: "1"});
    s = "HTTP " + x.status;
  } catch (e) { s = "errore: " + e.message.slice(0, 120); }
  const c = Object.assign({}, SET().apiChecks || {}); c[url] = {d: apicatToday(), s}; setSetting("apiChecks", c);
  return c[url];
}
const apicatCheckText = (url) => { const c = (SET().apiChecks || {})[url]; return c ? "ultima verifica " + c.d + ": " + c.s + (/^HTTP [23]/.test(c.s) ? "" : " (forse non più disponibile)") : "collegamento non ancora verificato"; };

/* apre la richiesta nel Client HTTP esistente; la chiave resta un segnaposto */
function apicatToTester(a, endpoint) {
  const h = apicatAuthHeader(a.auth || ""), keyName = apicatKeyName(a.name);
  HTTPST.load = {method: a.method || "GET", url: endpoint || (a.custom && a.path ? a.url.replace(/\/$/, "") + a.path : a.url), headers: [["Accept", "application/json"]].concat(h ? [[h[0], h[1] + "{{chiave:" + keyName + "}}"]] : [])};
  hubOpen("http");
}

function apicatCard(a, redraw) {
  const fav = (SET().apiFav || []).includes(a.url), insecure = a.https !== "Yes", n = errNote();
  const sub = el("div", {hidden: true});
  const openEx = () => {
    if (!sub.hidden) { sub.hidden = true; return; }
    sub.textContent = ""; sub.hidden = false;
    const lang = el("select", {}, APICAT_LANGS.map(([v, l]) => el("option", {value: v, textContent: l}))), ep = txt("Endpoint (dalla documentazione)", a.custom && a.path ? a.url.replace(/\/$/, "") + a.path : a.url), out = outArea(170);
    lang.value = apicatLangForTab();
    const env = apicatKeyName(a.name), gen = () => { out.value = apicatExample(lang.value, ep.value.trim() || a.url, a.auth || "No", env); };
    lang.onchange = gen; ep.oninput = gen; gen();
    sub.append(el("div", {className: "note", textContent: "L'indirizzo dell'elenco di solito è la pagina del servizio o della documentazione: per l'esempio scrivi l'endpoint vero indicato lì. Il codice si modifica liberamente dopo l'inserimento."}),
      labelOf("Endpoint ", ep), labelOf("Linguaggio ", lang), out, resultBtns(() => out.value, (APICAT_LANGS.find(([v]) => v === lang.value) || [0, 0, "txt"])[2]),
      el("div", {className: "row", style: "gap:4px;margin-top:4px"}, [el("button", {className: "btn sm primary", textContent: "Prova nell'API Tester", onclick: () => apicatToTester(a, ep.value.trim())})]));
  };
  return el("div", {className: "hubcard", style: "cursor:default"}, [
    el("div", {className: "row", style: "justify-content:space-between;gap:6px"}, [el("b", {textContent: a.name + (a.custom ? " (personalizzata)" : "")}),
      el("button", {className: "btn sm", textContent: fav ? "★ Salvata" : "☆ Salva", title: "API salvate", onclick: () => { const s = SET().apiFav || []; setSetting("apiFav", fav ? s.filter((u) => u !== a.url) : s.concat([a.url])); redraw(); }})]),
    el("small", {textContent: a.desc || ""}),
    el("div", {className: "note", textContent: a.group + (a.cat && a.cat !== a.group ? " › " + a.cat : "") + " · autenticazione: " + (a.auth === "No" ? "nessuna" : a.auth || "non indicata") + " · CORS: " + ({Yes: "sì", No: "no"}[a.cors] || "non noto") + " · costi e limiti: non indicati nell'elenco, vedi il sito"}),
    insecure ? el("div", {className: "note", style: "color:var(--err2)", textContent: "Indirizzo non cifrato (HTTP): non inviare chiavi o dati personali."}) : null,
    el("div", {className: "note", textContent: apicatCheckText(a.url)}),
    el("div", {className: "row", style: "flex-wrap:wrap;gap:4px"}, [
      el("a", {className: "btn sm", href: a.url, target: "_blank", rel: "noopener noreferrer", textContent: "Sito / documentazione ↗"}),
      a.doc ? el("a", {className: "btn sm", href: a.doc, target: "_blank", rel: "noopener noreferrer", textContent: "Documentazione ↗"}) : null,
      el("button", {className: "btn sm", textContent: "Controlla il collegamento", onclick: async () => { n.set("Controllo…"); const c = await apicatCheck(a.url); n.set(c ? c.s : "annullato"); if (c) redraw(); }}),
      el("button", {className: "btn sm", textContent: "Esempi di codice", onclick: openEx}),
      el("button", {className: "btn sm", textContent: "Prova nell'API Tester", onclick: () => apicatToTester(a)})].filter(Boolean)),
    n, sub].filter(Boolean));
}

function apicatUI(b) {
  const tabs = [["esplora", "Esplora API"], ["categorie", "Categorie"], ["salvate", "API salvate"], ["mie", "API personalizzate"], ["tester", "API Tester"], ["recenti", "Richieste recenti"], ["chiavi", "Chiavi"], ["impostazioni", "Impostazioni"]];
  const bar = el("div", {className: "row", style: "flex-wrap:wrap;gap:4px;margin-bottom:8px"}), box = el("div"), n = errNote();
  const F = {q: "", group: "", auth: "", https: false, cors: false, limit: 60};
  let view = "esplora";
  const go = (v) => { view = v; draw(); };
  const confirmDel = (msg) => confirmBox("Conferma", msg, "Elimina", true);
  function list(items, into) {
    const shown = items.slice(0, F.limit), wrap = el("div", {style: "display:grid;gap:8px"});
    shown.forEach((a) => wrap.appendChild(apicatCard(a, draw)));
    into.append(el("div", {className: "note", textContent: items.length + " API" + (items.length > shown.length ? " · ne vedi " + shown.length : "")}), wrap);
    if (items.length > shown.length) into.appendChild(el("button", {className: "btn sm", textContent: "Mostra altre 60", onclick: () => { F.limit += 60; draw(); }}));
  }
  function explore() {
    const q = txt("Cerca per nome o descrizione", F.q), grp = el("select", {}, [el("option", {value: "", textContent: "Tutte le categorie"})].concat(APICAT_GROUPS.map(([g]) => el("option", {value: g, textContent: g})), [el("option", {value: "Altro", textContent: "Altro"})]));
    const auth = el("select", {}, [["", "Qualsiasi autenticazione"], ["No", "Nessuna chiave"], ["apiKey", "Chiave API"], ["OAuth", "OAuth"], ["altro", "Altro"]].map(([v, l]) => el("option", {value: v, textContent: l})));
    const [hs, hsL] = chk("solo HTTPS"), [co, coL] = chk("solo con CORS (utilizzabili dal browser)");
    grp.value = F.group; auth.value = F.auth; hs.checked = F.https; co.checked = F.cors;
    const res = el("div");
    const apply = () => {
      F.q = q.value; F.group = grp.value; F.auth = auth.value; F.https = hs.checked; F.cors = co.checked;
      const w = F.q.toLowerCase().split(/\s+/).filter(Boolean);
      const items = apicatAll().filter((a) => w.every((x) => (a.name + " " + (a.desc || "") + " " + (a.cat || "")).toLowerCase().includes(x)) && (!F.group || a.group === F.group)
        && (!F.auth || (F.auth === "altro" ? !/^(No|apiKey|OAuth)$/i.test(a.auth || "") : (a.auth || "").toLowerCase() === F.auth.toLowerCase())) && (!F.https || a.https === "Yes") && (!F.cors || a.cors === "Yes"));
      res.textContent = ""; list(items, res);
    };
    [grp, auth, hs, co].forEach((x) => { x.onchange = () => { F.limit = 60; apply(); }; });
    let t = 0; q.oninput = () => { clearTimeout(t); t = setTimeout(() => { F.limit = 60; apply(); }, 200); };
    box.append(el("div", {style: "display:grid;gap:6px;margin-bottom:6px"}, [q, el("div", {className: "row", style: "flex-wrap:wrap;gap:6px"}, [grp, auth, hsL, coL])]), res);
    apply(); q.focus();
  }
  function categories() {
    const all = apicatAll(), wrap = el("div", {style: "display:grid;grid-template-columns:repeat(auto-fill,minmax(220px,1fr));gap:8px"});
    const groups = APICAT_GROUPS.concat([["Altro", []]]).concat([...new Set((SET().apiCustom || []).map((c) => c.cat || "Personalizzate"))].filter((g) => !APICAT_GROUPS.some(([x]) => x === g) && g !== "Altro").map((g) => [g, ["API personalizzate"]]));
    groups.forEach(([g, subs]) => { const c = all.filter((a) => a.group === g).length; if (!c) return;
      wrap.appendChild(el("div", {className: "hubcard", onclick: () => { F.group = g; F.limit = 60; go("esplora"); }}, [el("b", {textContent: g + " (" + c + ")"}), el("small", {textContent: subs.join(", ")})])); });
    box.append(wrap, el("div", {className: "note", textContent: "Le sottocategorie sono quelle dell'elenco public-apis. Nell'elenco non ci sono API di database o di automazione: le API che aggiungi tu possono avere qualsiasi categoria."}));
  }
  function saved() {
    const fav = SET().apiFav || [], items = apicatAll().filter((a) => fav.includes(a.url));
    if (!items.length) { box.appendChild(el("div", {className: "note", textContent: "Nessuna API salvata: usa «☆ Salva» su una scheda."})); return; }
    box.appendChild(el("button", {className: "btn sm", textContent: "Controlla tutti i collegamenti salvati", onclick: async () => { for (const a of items) { n.set("Controllo " + a.name + "…"); if (!(await apicatCheck(a.url))) break; } n.set("Controllo finito."); draw(); }}));
    list(items, box);
  }
  function custom() {
    const mine = SET().apiCustom || [];
    const f = {name: txt("Nome"), cat: txt("Categoria (es. Lavoro, Meteo)"), url: txt("Indirizzo base, es. https://api.esempio.it/v1"), path: txt("Percorso di esempio, es. /utenti?pagina=1"), doc: txt("Documentazione (indirizzo)"), desc: txt("Descrizione")};
    const method = el("select", {}, ["GET", "POST", "PUT", "PATCH", "DELETE"].map((m) => el("option", {value: m, textContent: m}))), auth = el("select", {}, [["No", "Nessuna"], ["apiKey", "Chiave API"], ["OAuth", "OAuth / Bearer"]].map(([v, l]) => el("option", {value: v, textContent: l})));
    let editing = -1;
    const fill = (c, i) => { editing = i; Object.keys(f).forEach((k) => { f[k].value = (c && c[k]) || ""; }); method.value = (c && c.method) || "GET"; auth.value = (c && c.auth) || "No"; };
    const save = () => {
      const c = {name: f.name.value.trim(), cat: f.cat.value.trim() || "Personalizzate", url: f.url.value.trim(), path: f.path.value.trim(), doc: f.doc.value.trim(), desc: f.desc.value.trim(), method: method.value, auth: auth.value};
      if (!c.name) return n.set("Serve un nome.", true);
      try { const u = new URL(c.url); if (!/^https?:$/.test(u.protocol)) throw new Error(); } catch (e) { return n.set("L'indirizzo deve iniziare con https:// (o http://).", true); }
      if (c.doc) { try { new URL(c.doc); } catch (e) { return n.set("L'indirizzo della documentazione non è valido.", true); } }
      if (/[?&](api_?key|key|token|access_token)=[^&{]/i.test(c.url + c.path)) return n.set("Togli la chiave dall'indirizzo: salvala in «Chiavi» e usala come {{chiave:NOME}}.", true);
      const all = mine.slice(); if (editing >= 0) all[editing] = c; else all.push(c);
      setSetting("apiCustom", all); n.set("Salvata."); draw();
    };
    box.append(el("div", {style: "display:grid;gap:6px;max-width:640px"}, [f.name, f.cat, f.url, f.path, el("div", {className: "row", style: "gap:6px"}, [labelOf("Metodo ", method), labelOf("Autenticazione ", auth)]), f.doc, f.desc,
      el("div", {className: "row", style: "gap:4px"}, [el("button", {className: "btn sm primary", textContent: "Salva", onclick: save}), el("button", {className: "btn sm", textContent: "Nuova", onclick: () => fill(null, -1)})])]));
    const lst = el("div", {className: "plist", style: "margin-top:8px"});
    mine.forEach((c, i) => lst.appendChild(el("div", {}, [el("span", {textContent: c.name + " · " + c.cat + " · " + c.method + " " + c.url + (c.path || ""), onclick: () => fill(c, i)}),
      el("small", {textContent: "✕", title: "Elimina", onclick: async (e) => { e.stopPropagation(); if (await confirmDel("Eliminare «" + c.name + "» dalle tue API?")) { setSetting("apiCustom", mine.filter((_, j) => j !== i)); draw(); } }})])));
    if (!mine.length) lst.appendChild(el("div", {className: "note", textContent: "Nessuna API personalizzata. Restano separate dal catalogo predefinito."}));
    const io = mono("Esporta / importa: JSON delle tue API", "", 80);
    box.append(lst, el("details", {}, [el("summary", {textContent: "Esporta e importa"}), io, el("div", {className: "row", style: "gap:4px;flex-wrap:wrap"}, [
      el("button", {className: "btn sm", textContent: "Esporta", onclick: () => { io.value = JSON.stringify({klyvcode_api: 1, api: mine}, null, 2); }}),
      el("button", {className: "btn sm", textContent: "Nuovo file con l'esportazione", onclick: () => hubNewFile(JSON.stringify({klyvcode_api: 1, api: mine}, null, 2), "json")}),
      fromEditorBtn(io),
      el("button", {className: "btn sm primary", textContent: "Importa", onclick: () => {
        try { const r = apicatImport(io.value, mine); setSetting("apiCustom", r.list); n.set(r.added + " API importate" + (r.skipped ? ", " + r.skipped + " scartate (senza nome o indirizzo valido)" : "") + "."); draw(); }
        catch (e) { n.set("Importazione non riuscita: " + e.message, true); }
      }})]), el("div", {className: "note", textContent: "L'esportazione non contiene chiavi: quelle restano solo in «Chiavi»."})]));
  }
  async function keys() {
    let r; try { r = await callJ("apikey_list", {}); } catch (e) { n.set(e.message, true); return; }
    const name = txt("Nome, es. OPENWEATHERMAP_KEY"), val = el("input", {type: "password", placeholder: "Chiave", autocomplete: "off", spellcheck: false}), [sv, svL] = chk(r.can_save ? "salva cifrata su questo PC (Windows DPAPI)" : "salvataggio cifrato disponibile solo su Windows: qui resta per questa sessione");
    sv.checked = r.can_save; sv.disabled = !r.can_save;
    const lst = el("div", {className: "plist"});
    r.keys.forEach((k) => lst.appendChild(el("div", {}, [el("span", {className: "nt", textContent: "{{chiave:" + k.name + "}}"}), el("small", {textContent: k.saved ? "cifrata · ✕" : "solo sessione · ✕", title: "Elimina", onclick: async () => { if (await confirmDel("Eliminare la chiave " + k.name + "?")) { await callJ("apikey_del", {name: k.name}); draw(); } }})])));
    if (!r.keys.length) lst.appendChild(el("div", {className: "note", textContent: "Nessuna chiave."}));
    box.append(el("div", {style: "display:grid;gap:6px;max-width:520px"}, [name, val, svL, el("button", {className: "btn sm primary", textContent: "Aggiungi", onclick: async () => {
      try { const x = await callJ("apikey_set", {name: name.value.trim(), key: val.value, save: sv.checked ? "1" : "0"}); val.value = ""; n.set(x.saved ? "Chiave salvata cifrata." : "Chiave tenuta solo per questa sessione."); draw(); } catch (e) { n.set(e.message, true); }
    }})]), lst, el("div", {className: "note", textContent: "Nell'API Tester scrivi {{chiave:NOME}} dove serve la chiave (intestazione): viene inserita solo quando la richiesta parte, non compare nel codice generato, nella cronologia o nei log. Negli esempi di codice la chiave si legge da una variabile d'ambiente."}));
  }
  function settings() {
    const m = APICAT.meta || {}, src = txt("Sorgente del catalogo", SET().apiSource || "https://raw.githubusercontent.com/public-apis/public-apis/master/README.md");
    box.append(el("div", {className: "note", textContent: "Catalogo in uso: " + (m.source || "?") + (m.date ? " · " + m.date : "") + " · " + (m.count || 0) + " API"}),
      labelOf("Sorgente ", src), el("div", {className: "row", style: "gap:4px;flex-wrap:wrap"}, [
        el("button", {className: "btn sm primary", textContent: "Aggiorna il catalogo", onclick: async () => {
          const u = src.value.trim(); setSetting("apiSource", u);
          try { if (!(await netPermit(u))) return n.set("Aggiornamento annullato."); } catch (e) { return n.set(e.message, true); }
          n.set("Scarico…");
          try { const x = await callJ("apicat_update", {url: u, confirm: "1", today: apicatToday()}); await apicatLoad(true); n.set("Catalogo aggiornato: " + x.count + " API."); draw(); } catch (e) { n.set(e.message, true); }
        }}),
        el("button", {className: "btn sm", textContent: "Torna alla copia inclusa", onclick: async () => { await callJ("apicat_reset", {}); await apicatLoad(true); n.set("In uso la copia inclusa in KlyvCode."); draw(); }})]),
      el("div", {className: "note", textContent: "Il catalogo resta in cache e si consulta anche senza rete. L'elenco viene da public-apis (licenza MIT, testo in apicat/LICENSE-public-apis.txt nei sorgenti): ogni servizio elencato ha le proprie condizioni d'uso e licenze, che vanno rispettate. Prezzi, limiti e disponibilità non sono nell'elenco: controllali sul sito del servizio."}));
  }
  function recent() {
    const h = SET().httpHist || [];
    if (!h.length) { box.appendChild(el("div", {className: "note", textContent: "Nessuna richiesta inviata dall'API Tester."})); return; }
    const lst = el("div", {className: "plist"});
    h.forEach((r) => lst.appendChild(el("div", {onclick: () => { HTTPST.load = r; hubOpen("http"); }}, [el("span", {className: "nt", textContent: r.method + " " + r.url}), el("small", {textContent: r.status ? "HTTP " + r.status : ""})])));
    box.append(lst, el("div", {className: "note", textContent: "Le richieste si salvano senza credenziali. Clic per riaprirne una nell'API Tester."}));
  }
  async function draw() {
    bar.textContent = ""; tabs.forEach(([v, l]) => bar.appendChild(el("button", {className: "btn sm" + (v === view ? " primary" : ""), textContent: l, onclick: () => v === "tester" ? hubOpen("http") : go(v)})));
    box.textContent = "";
    try { await apicatLoad(); } catch (e) { n.set("Catalogo non leggibile: " + e.message, true); return; }
    try { await ({esplora: explore, categorie: categories, salvate: saved, mie: custom, recenti: recent, chiavi: keys, impostazioni: settings})[view](); } catch (e) { n.set(e.message, true); }
  }
  b.append(bar, n, box);
  draw();
}

/* importazione: accetta solo voci con nome e indirizzo http(s); le voci con lo stesso nome vengono sostituite */
function apicatImport(text, mine) {
  const j = JSON.parse(text), arr = Array.isArray(j) ? j : j && j.api;
  if (!Array.isArray(arr)) throw new Error("serve un elenco «api»");
  const ok = arr.filter((c) => c && typeof c.name === "string" && c.name.trim() && /^https?:\/\//i.test(String(c.url || ""))).map((c) => ({name: String(c.name).trim(), cat: String(c.cat || "Personalizzate"), url: String(c.url), path: String(c.path || ""), doc: /^https?:\/\//i.test(String(c.doc || "")) ? String(c.doc) : "", desc: String(c.desc || ""), method: ["GET", "POST", "PUT", "PATCH", "DELETE"].includes(c.method) ? c.method : "GET", auth: ["No", "apiKey", "OAuth"].includes(c.auth) ? c.auth : "No"}));
  return {list: mine.filter((m) => !ok.some((c) => c.name === m.name)).concat(ok), added: ok.length, skipped: arr.length - ok.length};
}

hubModule({id: "apicat", name: "Catalogo API", cat: "Web e API", desc: "Cerca, prova e integra API pubbliche (elenco public-apis) e le tue: categorie, filtri, esempi di codice, chiavi cifrate, API Tester", version: "1.0",
  deps: ["curl (incluso in Windows 10/11) per verifiche e aggiornamenti"], perms: ["rete: solo con il tuo permesso per ogni indirizzo"], ui: (b) => apicatUI(b),
  test: async () => {
    await apicatLoad(true);
    if (APICAT.data.length < 1000) throw new Error("catalogo troppo piccolo: " + APICAT.data.length);
    const ex = apicatExample("python", "https://api.esempio.it/x", "apiKey", "ESEMPIO_KEY");
    if (!/os\.environ\.get\("ESEMPIO_KEY"\)/.test(ex)) throw new Error("esempio senza variabile d'ambiente");
    const imp = apicatImport('{"api":[{"name":"A","url":"https://a.it"},{"name":"","url":"x"},{"name":"B","url":"javascript:1"}]}', [{name: "A", url: "https://vecchio.it"}]);
    if (imp.added !== 1 || imp.skipped !== 2 || imp.list.length !== 1 || imp.list[0].url !== "https://a.it") throw new Error("importazione sbagliata");
    const r = await api("apicat_update", {url: "https://x.invalid/"}); if (r.ok) throw new Error("l'aggiornamento doveva chiedere il permesso");
    return true;
  }});
