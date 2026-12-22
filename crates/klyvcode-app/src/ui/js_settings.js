/* ===================== Centro Impostazioni =====================
   Una sola finestra con menu laterale, ricerca e categorie. Le preferenze
   stanno nel profilo attivo (file «profiles» della cartella di KlyvCode),
   quindi restano su disco e sopravvivono al riavvio.
   Le quattro aree dell'interfaccia (editor, pannello inferiore, sidebar
   sinistra, pannello destro) hanno colori indipendenti, salvati in
   settings.areas e applicati all'avvio da applyLookSettings(). */

const SC_AREA_DEF = {editor: "#000000", bottom: "#333333", side: "#222222", right: "#222222"};
const SC_AREAS = [
  {k: "editor", n: "AREA 1 · Editor centrale", d: "La grande area dove scrivi il codice"},
  {k: "bottom", n: "AREA 2 · Pannello inferiore", d: "Sicurezza, Cerca, Confronta, CodeFlow, Snapshot, Catalogo"},
  {k: "side", n: "AREA 3 · Sidebar sinistra", d: "Cartella, file nuovi, file aperti, cartelle recenti"},
  {k: "right", n: "AREA 4 · Pannello destro", d: "Funzioni, Cronologia, Problemi, Test, Debug…"}
];
const SC_MONO_DEF = '"Cascadia Code","Cascadia Mono",Consolas,"JetBrains Mono",monospace';
const SC_FONTS = [["", "Predefinito (Cascadia Code / Consolas)"], ["Consolas", "Consolas"], ["Cascadia Code", "Cascadia Code"], ["Cascadia Mono", "Cascadia Mono"], ["Courier New", "Courier New"], ["Lucida Console", "Lucida Console"]];
const SC_LANGS = window.LC_LANG ? LC_LANG.list() : [["it", "Italiano"]];

function scHex(v) {
  if (typeof v !== "string") return "";
  const t = v.trim();
  return /^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(t) ? scNormHex(t) : "";
}
function scNormHex(v) {
  let t = String(v).trim().toLowerCase();
  if (t.length === 4) t = "#" + t[1] + t[1] + t[2] + t[2] + t[3] + t[3];
  return t;
}
function scRgb(h) { const n = parseInt(scNormHex(h).slice(1), 16); return [(n >> 16) & 255, (n >> 8) & 255, n & 255]; }
function scLum(h) {
  const c = scRgb(h).map((x) => { x /= 255; return x <= 0.03928 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4); });
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
}
function scAreaMap(s) {
  const a = (s && s.areas && typeof s.areas === "object") ? s.areas : {};
  const th = (typeof THEMES !== "undefined" && s && THEMES[s.theme] && THEMES[s.theme].areas) || {}; // il tema decide le aree non scelte a mano
  const out = {};
  SC_AREAS.forEach((x) => { out[x.k] = scHex(a[x.k]) || th[x.k] || SC_AREA_DEF[x.k]; });
  return out;
}
/* scrive i colori delle quattro aree e sceglie testo chiaro o scuro per la leggibilità */
function scPaintAreas(map) {
  const r = document.documentElement.style;
  SC_AREAS.forEach((x) => {
    const c = map[x.k] || SC_AREA_DEF[x.k], light = scLum(c) > 0.5;
    r.setProperty("--area-" + x.k, c);
    r.setProperty("--area-" + x.k + "-text", light ? "#12151c" : "#f5f9ff");
    r.setProperty("--area-" + x.k + "-muted", light ? "#414a59" : "#b6bac6");
  });
  document.body.classList.toggle("editor-light", scLum(map.editor) > 0.5);
  document.body.classList.toggle("bottom-light", scLum(map.bottom) > 0.5);
}
/* applica tutte le preferenze visive del profilo attivo */
function applyLookSettings(s) {
  if (!s) return;
  const r = document.documentElement.style;
  scPaintAreas(scAreaMap(s));
  const acc = scHex(s.accent) || ((typeof THEMES !== "undefined" && THEMES[s.theme] && THEMES[s.theme].acc) || "");
  if (acc) {
    const [R, G, B] = scRgb(acc);
    r.setProperty("--acc", acc); r.setProperty("--red", acc);
    r.setProperty("--acc-soft", "rgba(" + R + "," + G + "," + B + ",.13)");
    r.setProperty("--acc-line", "rgba(" + R + "," + G + "," + B + ",.42)");
    r.setProperty("--acc-ink", scLum(acc) > 0.36 ? "#1a0e02" : "#ffffff"); // testo leggibile sui pulsanti primari con ogni accento
  } else {
    ["--acc", "--red", "--acc-soft", "--acc-line", "--acc-ink"].forEach((k) => r.removeProperty(k));
  }
  const fam = String(s.fontFamily || "").trim();
  r.setProperty("--mono", fam ? '"' + fam + '",' + SC_MONO_DEF : SC_MONO_DEF);
  const tf = String(s.termFontFamily || "").trim();
  r.setProperty("--termfont", tf ? '"' + tf + '",' + SC_MONO_DEF : (fam ? '"' + fam + '",' + SC_MONO_DEF : SC_MONO_DEF));
  const tfSize = parseFloat(s.termFontSize);
  r.setProperty("--tfs", (tfSize >= 8 && tfSize <= 32 ? tfSize : 14) + "px");
  document.body.dataset.icons = s.icons || "normale";
  document.body.dataset.density = s.density || (s.mode === "beginner" || s.mode === "education" ? "comoda" : "normale"); // chi impara: più respiro, se non scelto
  document.body.dataset.anim = s.anims === false ? "off" : "on";
  if (typeof measure === "function") measure();
  if (typeof schedulePaint === "function") schedulePaint();
  if (typeof mmSchedule === "function") mmSchedule();
}

/* ---------------------------------------------------------------- Cambia colori */
async function scColorsDialog() {
  const snapshot = scAreaMap(SET());
  const live = Object.assign({}, snapshot);
  const grid = el("div", {className: "clgrid"});
  const cards = {};
  const mapBox = el("div", {className: "clmap"});
  const mapCells = {};
  const inkOf = (c) => (scLum(c) > 0.5 ? "#12151c" : "#f5f9ff");

  const paintMap = () => {
    SC_AREAS.forEach((a) => {
      const c = live[a.k], cell = mapCells[a.k];
      cell.style.background = c; cell.style.color = inkOf(c);
      cell.textContent = a.n.split(" · ")[0] + "  " + c.toUpperCase();
    });
  };
  const paintCard = (a) => {
    const c = live[a.k], card = cards[a.k];
    card.prev.style.background = c; card.prev.style.color = inkOf(c);
    card.prev.textContent = a.n.split(" · ")[0] + " · " + c.toUpperCase();
    card.hex.value = c.toUpperCase();
    card.color.value = c;
  };
  const paint = () => { scPaintAreas(live); paintMap(); SC_AREAS.forEach(paintCard); };

  SC_AREAS.forEach((a) => {
    const color = el("input", {type: "color", value: live[a.k], title: "Scegli il colore di " + a.n});
    const hex = el("input", {type: "text", value: live[a.k].toUpperCase(), spellcheck: false, maxLength: 7, "aria-label": "Codice HEX di " + a.n});
    const prev = el("div", {className: "clprev"});
    const reset = el("button", {className: "btn sm", type: "button", textContent: "↺ Ripristina", title: "Torna al colore originale di questa area"});
    const set = (v) => { const c = scHex(v); if (!c) return false; live[a.k] = c; paint(); return true; };
    color.oninput = () => { live[a.k] = color.value; paint(); };
    hex.oninput = () => { if (set(hex.value)) hex.style.borderColor = ""; else hex.style.borderColor = "var(--err)"; };
    hex.onblur = () => { hex.value = live[a.k].toUpperCase(); hex.style.borderColor = ""; };
    reset.onclick = () => { live[a.k] = SC_AREA_DEF[a.k]; paint(); };
    cards[a.k] = {color, hex, prev};
    grid.appendChild(el("div", {className: "clcard"}, [
      el("h5", {textContent: a.n}), prev,
      el("div", {className: "clrow"}, [color, hex]),
      el("div", {className: "clrow"}, [reset, el("span", {className: "note", style: "font-size:12px", textContent: "colore iniziale " + SC_AREA_DEF[a.k].toUpperCase()})]),
      el("div", {className: "note", style: "font-size:12px", textContent: a.d})
    ]));
    mapCells[a.k] = el("div", {className: "m"});
    mapBox.appendChild(mapCells[a.k]);
  });

  const resetAll = el("button", {className: "btn", type: "button", textContent: "RIPRISTINA TUTTI I COLORI", onclick: () => {
    SC_AREAS.forEach((a) => { live[a.k] = SC_AREA_DEF[a.k]; }); paint();
  }});
  paint();
  const v = await dialog("Cambia colori — le quattro aree", [
    el("p", {className: "note", textContent: "Le quattro aree sono indipendenti: puoi dare a ciascuna il colore che vuoi. L'anteprima qui sotto e l'interfaccia di KlyvCode si aggiornano subito; i colori diventano permanenti solo con «Applica»."}),
    mapBox, grid,
    el("div", {className: "row"}, [resetAll, el("span", {className: "note", textContent: "«Annulla» riporta l'interfaccia ai colori di prima."})])
  ], [{label: "Annulla", value: null}, {label: "Applica", cls: "primary", value: "apply"}], {wide: true});
  if (v === "apply") {
    setSetting("areas", Object.assign({}, live));
    toast("Colori delle quattro aree applicati e salvati.");
  } else {
    scPaintAreas(snapshot);
  }
}

/* ---------------------------------------------------------------- helper dell'interfaccia */
function scSw(key) {
  const i = el("input", {type: "checkbox", className: "sw"});
  i.checked = SET()[key] !== false && SET()[key] !== undefined ? !!SET()[key] : false;
  i.onchange = () => setSetting(key, i.checked);
  return i;
}
function scNum(key, min, max, step) {
  const i = el("input", {type: "number", min: min, max: max, step: step || 1, value: SET()[key]});
  i.onchange = () => { const v = parseFloat(i.value); if (!isNaN(v) && v >= min && v <= max) setSetting(key, v); else i.value = SET()[key]; };
  return i;
}
function scTxt(key, ph) {
  const i = el("input", {type: "text", spellcheck: false, placeholder: ph || "", value: SET()[key] || ""});
  i.onchange = () => setSetting(key, i.value.trim());
  return i;
}
function scSel(key, pairs) {
  const s = el("select", {});
  pairs.forEach(([v, l]) => s.appendChild(el("option", {value: v, textContent: l})));
  const cur = SET()[key];
  s.value = cur === undefined || cur === null ? pairs[0][0] : String(cur);
  s.onchange = () => setSetting(key, s.value);
  return s;
}
function scBtn(label, fn, cls) {
  return el("button", {className: "btn" + (cls ? " " + cls : ""), type: "button", textContent: label, onclick: fn});
}
function scRow(label, ctl, desc) {
  const lab = el("div", {className: "lab"}, [label]);
  if (desc) lab.appendChild(el("small", {textContent: desc}));
  return el("div", {className: "scrow"}, [lab, el("div", {className: "ctl"}, [].concat(ctl || []))]);
}
function scSec(title, rows) {
  return el("section", {className: "scsec"}, [el("h4", {textContent: title})].concat(rows || []));
}
function scNear(fn) { return () => { if (closeModal) closeModal(null); setTimeout(fn, 0); }; }

/* ---------------------------------------------------------------- scorciatoie */
function scKeysSection() {
  const box = el("div", {className: "plist", style: "max-height:32vh"});
  const q = el("input", {type: "text", className: "scq", placeholder: "Cerca un comando o una combinazione…", spellcheck: false});
  const draw = () => {
    box.textContent = "";
    const n = q.value.trim().toLowerCase();
    const dup = {}; CMDS.forEach((c) => { const k = keyOf(c); if (k) dup[k] = (dup[k] || 0) + 1; });
    CMDS.filter((c) => !n || n.split(/\s+/).every((w) => (c[1] + " " + (keyOf(c) || "")).toLowerCase().includes(w))).forEach((c) => {
      const k = el("small", {textContent: keyOf(c) || "—", style: dup[keyOf(c)] > 1 ? "color:var(--err2)" : ""});
      const change = el("button", {className: "btn sm", type: "button", textContent: "Cambia", onclick: () => {
        k.textContent = "premi i tasti…";
        const h = (e) => {
          e.preventDefault(); e.stopPropagation();
          const s = keyStr(e); if (!s) return;
          document.removeEventListener("keydown", h, true);
          if (s === "Escape") { k.textContent = keyOf(c) || "—"; return; }
          const clash = CMDS.find((x) => x !== c && keyOf(x) === s);
          if (clash) { toast("«" + s + "» è già usato da «" + clash[1] + "»: scegline un'altra o cambia prima quella."); k.textContent = keyOf(c) || "—"; return; }
          PROF.list[PROF.active].keys[c[0]] = s; saveProfiles(); buildKeymap(); draw();
        };
        document.addEventListener("keydown", h, true);
      }});
      box.appendChild(el("div", {}, [el("span", {textContent: c[1]}), el("span", {}, [k, change,
        el("button", {className: "btn sm", type: "button", textContent: "↺", title: "Ripristina la scorciatoia originale", style: "margin-left:4px", onclick: () => {
          const orig = c[2] || ""; const clash = orig && CMDS.find((x) => x !== c && keyOf(x) === orig);
          if (clash) { toast("La combinazione originale «" + orig + "» ora è usata da «" + clash[1] + "»: cambia prima quella."); return; }
          delete PROF.list[PROF.active].keys[c[0]]; saveProfiles(); buildKeymap(); draw();
        }})])]));
    });
    if (!box.children.length) box.appendChild(el("div", {className: "note", textContent: "Nessun comando trovato.", style: "padding:10px"}));
  };
  q.oninput = draw; draw();
  const all = scBtn("Ripristina tutte le predefinite", async () => {
    if (!(await confirmBox("Ripristinare le scorciatoie?", "Tutte le combinazioni del profilo «" + PROF.active + "» tornano quelle originali di KlyvCode.", "Ripristina", true))) return;
    PROF.list[PROF.active].keys = {}; saveProfiles(); buildKeymap(); draw();
    toast("Scorciatoie ripristinate.");
  }, "danger");
  return [
    scSec("Cerca e cambia", [
      el("div", {className: "scrow", style: "display:block"}, [q]),
      el("div", {className: "scrow", style: "display:block"}, [box]),
      scRow("Ripristino", all, "Vale per il profilo attivo: «" + PROF.active + "»")
    ])
  ];
}

/* ---------------------------------------------------------------- aggiornamenti */
async function scUpdateCheck(status, btn) {
  btn.disabled = true;
  status.textContent = "Controllo in corso: contatto la repository GitHub ufficiale…";
  let s;
  try { s = await callJ("update_check", {confirm: "1"}); }
  catch (e) {
    btn.disabled = false;
    status.textContent = "Controllo non riuscito: " + e.message;
    status.className = "scnote err";
    return;
  }
  btn.disabled = false;
  status.className = "scnote";
  const cur = s.current || (APP_TITLE.split("v.")[1] || "");
  if (s.phase === "available" && s.release) {
    status.textContent = "Nuova versione disponibile: v." + s.release.version + " (installata v." + cur + ").";
    const v = await dialog("Aggiornamento disponibile", [
      el("p", {}, [el("b", {textContent: "Versione installata: "}), document.createTextNode("v." + cur)]),
      el("p", {}, [el("b", {textContent: "Nuova versione: "}), document.createTextNode("v." + s.release.version + (s.release.date ? " (" + s.release.date.slice(0, 10) + ")" : ""))]),
      el("p", {className: "note", textContent: "Vuoi aggiornare? Il pacchetto viene scaricato dalla repository GitHub ufficiale, controllato con SHA-256 e installato con una copia di sicurezza; se qualcosa va storto KlyvCode torna alla versione precedente. Progetti, file e impostazioni non vengono toccati."})
    ], [{label: "Annulla", value: null}, {label: "Sì, aggiorna", cls: "primary", value: "yes"}], {wide: true});
    if (v === "yes") scNear(updateDialog)();
    return;
  }
  if (s.phase === "uptodate") {
    status.textContent = "KlyvCode è aggiornato (v." + cur + ").";
    await dialog("Nessun aggiornamento", [
      el("p", {}, [el("b", {textContent: "Versione installata: "}), document.createTextNode("v." + cur)]),
      el("p", {textContent: s.release ? "Questa è già l'ultima versione pubblicata nella repository ufficiale." : s.message})
    ], [{label: "OK", cls: "primary", value: true}]);
    return;
  }
  status.textContent = "Stato del controllo: " + (UPD_LABEL[s.phase] || s.phase) + (s.message ? " — " + s.message : "");
  if (s.phase === "error") {
    const v = await dialog("Controllo non riuscito", [el("p", {textContent: s.message || "Non riesco a contattare la repository."}),
      el("p", {className: "note", textContent: "Il controllo usa la repository GitHub ufficiale di KlyvCode: controlla la connessione a internet e riprova."})],
      [{label: "Chiudi", value: null}, {label: "Apri le opzioni di aggiornamento…", cls: "primary", value: "open"}], {wide: true});
    if (v === "open") scNear(updateDialog)();
  }
}

/* ---------------------------------------------------------------- backup */
async function scDraftsDialog() {
  let ds = [];
  try { ds = await callJ("draft_list"); } catch (e) { showMsg(e.message); return; }
  const box = el("div", {className: "plist"});
  if (!ds.length) box.appendChild(el("div", {className: "note", style: "padding:10px", textContent: "Nessuna bozza di recupero: non ci sono modifiche non salvate in sospeso."}));
  ds.forEach((d) => box.appendChild(el("div", {}, [el("span", {textContent: d.path}), el("small", {textContent: d.ms ? fmtTime(d.ms) : ""})])));
  const v = await dialog("Bozze di recupero", [el("p", {className: "note", textContent: "Bozze delle modifiche non ancora salvate. Sopravvivono a una chiusura imprevista e spariscono quando salvi il file."}), box],
    [{label: "Chiudi", value: null}].concat(ds.length ? [{label: "Elimina tutte le bozze", cls: "danger", value: "clear"}] : []), {wide: true});
  if (v === "clear") {
    if (!(await confirmBox("Eliminare le bozze?", "Le modifiche non salvate in sospeso andranno perse. I file sul disco non vengono toccati.", "Elimina", true))) return;
    for (const d of ds) { try { await api("draft_clear", {path: d.path}); } catch (e) { /* già sparita */ } }
    toast("Bozze eliminate.");
  }
}

/* ---------------------------------------------------------------- avanzate */
function scExport() {
  const data = {kind: "klyvcode-settings", version: 1, exported: new Date().toISOString(), language: window.LC_LANG ? LC_LANG.get() : "it", profiles: PROF};
  const blob = new Blob([JSON.stringify(data, null, 2)], {type: "application/json"});
  const url = URL.createObjectURL(blob);
  const a = el("a", {href: url, download: "klyvcode-impostazioni.json"});
  document.body.appendChild(a); a.click();
  setTimeout(() => { URL.revokeObjectURL(url); a.remove(); }, 0);
  toast("Impostazioni esportate in «klyvcode-impostazioni.json».");
}
function scImport() {
  const inp = el("input", {type: "file", accept: ".json,application/json"});
  inp.onchange = () => {
    const f = inp.files && inp.files[0]; if (!f) return;
    const rd = new FileReader();
    rd.onload = () => {
      try {
        const d = JSON.parse(String(rd.result));
        if (!d || (d.kind !== "klyvcode-settings" && d.kind !== "lonecode-settings" /* file esportati col nome precedente */) || !d.profiles || !d.profiles.list || !d.profiles.list[d.profiles.active]) throw new Error("Il file non contiene impostazioni di KlyvCode.");
        PROF = d.profiles; saveProfiles(); applySettings();
        if (d.language && window.LC_LANG) LC_LANG.set(d.language);
        toast("Impostazioni importate dal file.");
        settingsDialog();
      } catch (e) { showMsg("Importazione non riuscita: " + e.message); }
    };
    rd.readAsText(f);
  };
  inp.click();
}
async function scResetAll() {
  if (!(await confirmBox("Ripristinare tutte le impostazioni?", "Tornano i valori predefiniti di KlyvCode: colori delle quattro aree, tema, font, editor, terminale, salvataggio e scorciatoie del profilo «" + PROF.active + "».\n\nNon vengono toccati progetti, file, codice, repository Git o documenti.", "Ripristina", true))) return;
  PROF.list[PROF.active].settings = {};
  PROF.list[PROF.active].keys = {};
  saveProfiles(); applySettings();
  if (window.LC_LANG) LC_LANG.set("it");
  toast("Impostazioni predefinite ripristinate. I tuoi file non sono stati toccati.");
  settingsDialog();
}
async function scSysInfo() {
  let a = null, d = null;
  try { a = await callJ("account"); } catch (e) { /* non rilevabile */ }
  try { d = await callJ("diag_info"); } catch (e) { /* non disponibile */ }
  const lines = [
    "KlyvCode " + APP_TITLE,
    "Versione del programma: " + (d && d.version ? d.version : (APP_TITLE.split("v.")[1] || "?")),
    "Sistema: " + (navigator.platform || "?"),
    "Browser: " + navigator.userAgent,
    a ? "Account: " + a.display + (a.login !== a.display ? " (accesso: " + a.login + ")" : "") : "Account: non rilevabile",
    a ? "Cartella personale: " + a.home : "",
    d && d.port ? "Server locale: porta " + d.port : ""
  ].filter(Boolean);
  await dialog("Informazioni sul sistema", [el("pre", {className: "lcmsg", textContent: lines.join("\n")}),
    el("p", {className: "note", textContent: "Le impostazioni stanno nella cartella di KlyvCode (%APPDATA%\\KlyvCode su Windows). Nessun dato esce dal computer."})],
    [{label: "Chiudi", cls: "primary", value: true}], {wide: true});
}

/* ---------------------------------------------------------------- pagine */
function settingsDialog(startPage) {
  const content = el("div", {className: "sc"});
  const nav = el("div", {className: "scnav"});
  const body = el("div", {className: "scbody"});
  const search = el("input", {type: "text", className: "scq", spellcheck: false, placeholder: "Cerca un'impostazione (colori, font, lingua…)", "aria-label": "Cerca un'impostazione"});
  const results = el("div", {className: "scres", hidden: true});
  nav.appendChild(search);
  body.appendChild(results);
  content.appendChild(nav); content.appendChild(body);

  const pages = [], tabs = {}, index = [];
  let current = "";

  const show = (id) => {
    current = id;
    pages.forEach((p) => p.node.classList.toggle("on", p.id === id));
    Object.keys(tabs).forEach((k) => tabs[k].classList.toggle("on", k === id));
    body.scrollTop = 0;
  };
  const page = (id, name, ico, desc, build) => {
    const node = el("div", {className: "scpage"});
    node.appendChild(el("h3", {textContent: name}, [el("small", {textContent: desc})]));
    build(node);
    pages.push({id, name, node});
    const tab = el("button", {className: "sccat", type: "button"}, [el("span", {className: "ci", textContent: ico}), el("span", {textContent: name})]);
    tab.onclick = () => { search.value = ""; results.hidden = true; show(id); };
    tabs[id] = tab; nav.appendChild(tab);
    body.appendChild(node);
    node.querySelectorAll(".scrow").forEach((row) => {
      const lab = row.querySelector(".lab");
      index.push({id, cat: name, row, label: (lab ? lab.textContent : row.textContent).replace(/\s+/g, " ").trim().slice(0, 160)});
    });
  };

  /* --- Generali --- */
  page("generali", "Generali", "◈", "Avvio, sessione, salvataggio automatico e modalità di utilizzo", (p) => {
    const profSel = el("select", {});
    Object.keys(PROF.list).forEach((n) => profSel.appendChild(el("option", {value: n, textContent: n})));
    profSel.value = PROF.active;
    profSel.onchange = () => { PROF.active = profSel.value; saveProfiles(); applySettings(); settingsDialog(); };
    p.appendChild(scSec("Profilo e modalità", [
      scRow("Profilo attivo", profSel, "Ogni profilo ha impostazioni e scorciatoie separate"),
      scRow("Profilo", [scBtn("Nuovo", async () => {
        const n = await askText("Nuovo profilo", "Nome", "");
        if (n && !PROF.list[n]) { PROF.list[n] = {settings: JSON.parse(JSON.stringify(PROF.list[PROF.active].settings)), keys: JSON.parse(JSON.stringify(USERKEYS()))}; PROF.active = n; saveProfiles(); applySettings(); settingsDialog(); }
      }, "sm"), scBtn("Da modello…", scNear(profileNewFromTemplate), "sm"), scBtn("Rinomina", scNear(profileRename), "sm"), scBtn("Elimina", scNear(profileDelete), "sm danger")], "Il profilo raccoglie tutte le preferenze"),
      scRow("Modalità di utilizzo", scSel("mode", Object.keys(MODES).map((k) => [k, MODES[k].label])), "Developer: tutto · Education: più spiegazioni · Beginner: interfaccia semplice")
    ]));
    p.appendChild(scSec("Avvio e sessione", [
      scRow("Riapri le schede della sessione precedente", scSw("restoreTabs"), "All'avvio tornano i file che avevi aperto"),
      scRow("Riapri l'ultima cartella di lavoro", scSw("reopenLast"), "All'avvio torna la cartella usata l'ultima volta"),
      scRow("Mostra la schermata iniziale", scSw("welcome"), "Quando non c'è nessun file aperto, mostra il logo e le scorciatoie"),
      scRow("Cartella di lavoro predefinita", scTxt("defaultDir", "es. C:\\Users\\Nome\\Progetti"), "Vuoto = cartella personale")
    ]));
    p.appendChild(scSec("Salvataggio automatico", [
      scRow("Salvataggio automatico", scSel("autoSave", [["off", "Spento (si salva con Ctrl+S)"], ["delay", "Dopo alcuni secondi senza modifiche"], ["blur", "Quando passi a un'altra finestra"]]), "Non sovrascrive mai un file cambiato da un altro programma"),
      scRow("Secondi senza modifiche", scNum("autoSaveSecs", 5, 600), "Attesa prima del salvataggio automatico"),
      scRow("Bozze di recupero", scSw("autoBackup"), "Salva una copia delle modifiche non ancora salvate, per recuperarle dopo una chiusura imprevista")
    ]));
    p.appendChild(scSec("Chiusura dei file", [
      scRow("Chiedi conferma prima di chiudere un file non salvato", scSw("confirmClose"), "Se spento, il file viene salvato automaticamente prima di chiudersi")
    ]));
  });

  /* --- Lingua --- */
  page("lingua", "Lingua", "文", "Lingua dell'interfaccia, mantenuta dopo ogni riavvio", (p) => {
    const sel = el("select", {});
    SC_LANGS.forEach(([v, l]) => sel.appendChild(el("option", {value: v, textContent: l})));
    sel.value = window.LC_LANG ? LC_LANG.get() : "it";
    sel.onchange = () => {
      if (window.LC_LANG) LC_LANG.set(sel.value);
      localStorage_setLang(sel.value);
      const name = (SC_LANGS.find((x) => x[0] === sel.value) || ["", sel.value])[1];
      toast("Lingua dell'interfaccia: " + name + ".");
    };
    p.appendChild(scSec("Lingua dell'interfaccia", [
      scRow("Lingua", sel, "La scelta si applica subito e resta salvata dopo la chiusura"),
      scRow("Lingue disponibili", el("span", {className: "note", textContent: SC_LANGS.map((x) => x[1]).join(", ")}), "Le traduzioni già presenti sono mantenute"),
      el("div", {className: "scnote", textContent: "Il codice nell'editor, l'output dei programmi e il testo dei file non vengono tradotti: cambia solo l'interfaccia di KlyvCode."})
    ]));
  });

  /* --- Aspetto e colori --- */
  page("aspetto", "Aspetto e colori", "◐", "Tema, colori delle quattro aree e densità dell'interfaccia", (p) => {
    const a = scAreaMap(SET());
    const swatches = el("div", {className: "row"});
    SC_AREAS.forEach((x) => {
      swatches.appendChild(el("span", {title: x.n, style: "display:inline-flex;align-items:center;gap:6px;font-size:12.5px;color:var(--muted)"}, [
        el("span", {style: "width:16px;height:16px;border-radius:4px;border:1px solid var(--line2);background:" + a[x.k]}),
        el("span", {textContent: a[x.k].toUpperCase()})
      ]));
    });
    p.appendChild(scSec("Colori delle quattro aree", [
      scRow("Colori dell'interfaccia", [scBtn("CAMBIA COLORI", scNear(scColorsDialog), "primary")], "Editor, pannello inferiore, sidebar sinistra e pannello destro: ognuno con il suo colore, indipendente e salvato"),
      scRow("Colori attuali", swatches, "AREA 1 · AREA 2 · AREA 3 · AREA 4")
    ]));
    const acc = scHex(SET().accent);
    const accInp = el("input", {type: "color", value: acc || "#fd8201", title: "Colore dell'accento"});
    accInp.oninput = () => setSetting("accent", accInp.value);
    p.appendChild(scSec("Tema e accento", [
      scRow("Tema", scSel("theme", Object.keys(THEMES).map((n) => [n, n])), "Varianti dello stesso design; i colori delle aree restano quelli scelti"),
      scRow("Colore dell'accento", [accInp, scBtn("Predefinito", () => { setSetting("accent", ""); settingsDialog(); }, "sm")], "Pulsanti principali, schede attive, cursore"),
      scRow("Dimensione delle icone", scSel("icons", [["normale", "Normale"], ["piccole", "Piccole"], ["grandi", "Grandi"]]), "Icone di barra e pulsanti"),
      scRow("Densità dell'interfaccia", scSel("density", [["normale", "Normale"], ["compatta", "Compatta"], ["comoda", "Ampia"]]), "Spaziature e grandezza del testo dell'interfaccia; se non la scegli, Beginner ed Education usano Ampia"),
      scRow("Animazioni", scSw("anims"), "Transizioni e aperture animate; spegnendole l'interfaccia resta identica ma senza movimento")
    ]));
    p.appendChild(el("div", {className: "scnote", textContent: "Il testo delle quattro aree diventa chiaro o scuro da solo in base al colore scelto, così resta leggibile. I colori della sintassi si scuriscono quando l'editor ha uno sfondo chiaro."}));
  });

  /* --- Editor --- */
  page("editor", "Editor", "⌨", "Testo, righe, minimappa, rientro, sintassi e salvataggio", (p) => {
    p.appendChild(scSec("Testo", [
      scRow("Dimensione del carattere", scNum("fontSize", 8, 32, 0.5), "In pixel, da 8 a 32"),
      scRow("Tipo di carattere", scSel("fontFamily", SC_FONTS), "Carattere a spaziatura fissa dell'editor e della vista divisa"),
      scRow("Dimensione dei tab", scNum("tab", 1, 8), "Numero di spazi di una tabulazione")
    ]));
    p.appendChild(scSec("Visualizzazione", [
      scRow("Numeri di riga", scSw("lineNums")),
      scRow("Evidenzia la riga corrente", scSw("curLine")),
      scRow("Minimappa", scSw("minimap"), "La forma del file a destra dell'editor"),
      scRow("Mostra spazi, tabulazioni e a capo", scSw("showWs"), "Spazi (·), tabulazioni (→), a capo (↵)"),
      scRow("Editor nuovo (CodeMirror, in prova)", scSw("cmEditor"), "Vale per i file aperti da ora: cursori multipli con Alt+clic, ripiegamento e colori più precisi"),
      scRow("Evidenziazione della sintassi", scSw("syntaxOn"), "Colori per parole chiave, stringhe, numeri, funzioni"),
      scRow("Percorso nel codice", scSw("breadcrumbs"), "Progetto › file › classe › metodo sopra l'editor")
    ]));
    p.appendChild(scSec("Scrittura", [
      scRow("Rientro automatico", scSw("autoIndent")),
      scRow("Chiudi da solo parentesi e virgolette", scSw("autoClose")),
      scRow("Suggerimenti mentre scrivi", scSw("suggest"), "Ctrl+Spazio per richiamarli"),
      scRow("Evidenzia le altre occorrenze della parola", scSw("occ")),
      scRow("Evidenzia la parentesi corrispondente", scSw("bracket")),
      scRow("Modelli di codice", scSw("liveTemplatesOn"), "Abbreviazione + Tab"),
      scRow("Formatta al salvataggio", scSw("fmtOnSave"), "Usa il formatter reale del linguaggio, se installato"),
      scRow("Solo questi tipi di file", scTxt("fmtOnSaveExts", "es. py, rs, go, js"), "Vuoto = tutti quelli con un formatter"),
      scRow("Modelli di codice", scBtn("Apri l'elenco…", scNear(() => tplDialog()), "sm"))
    ]));
    p.appendChild(el("div", {className: "scnote", textContent: "A capo automatico (Word Wrap): l'editor disegna cursore, selezione e minimappa una riga alla volta, quindi l'a capo automatico non è disponibile in questa architettura e non viene mostrato come opzione finta."}));
  });

  /* --- Esecuzione e linguaggi --- */
  page("esecuzione", "Esecuzione e linguaggi", "▶", "Timeout, linguaggio predefinito, compilatori e configurazioni di avvio", (p) => {
    const names = (typeof CAT !== "undefined" && CAT.langs && CAT.langs.length) ? CAT.langs.filter((l) => l.run).map((l) => l.name) : ["Python", "C", "C++", "Java", "C#", "JavaScript", "Rust", "Go"];
    const uniq = names.filter((n, i) => names.indexOf(n) === i);
    const pairs = uniq.length ? uniq.map((n) => [n, n]) : [["Python", "Python"]];
    p.appendChild(scSec("Esecuzione", [
      scRow("Tempo massimo di esecuzione", scNum("runSecs", 0, 3600), "Secondi per «Esegui» e i test; 0 = nessun limite"),
      scRow("Linguaggio predefinito", scSel("lastLang", pairs.length ? pairs : [["Python", "Python"]]), "Usato quando crei un nuovo file"),
      scRow("Configurazione del file aperto", [scBtn("Argomenti, cartella e variabili…", scNear(runConfigDialog), "sm")], "Resta salvata nel progetto"),
      scRow("Cronologia delle esecuzioni", [scBtn("Apri…", scNear(runHistoryDialog), "sm")])
    ]));
    p.appendChild(scSec("Compilatori e interpreti", [
      scRow("Rilevati sul computer", [scBtn("Compilatori e interpreti…", scNear(compilersDialog), "sm"), scBtn("Installa…", scNear(() => compilersInstallDialog(false)), "sm")], "KlyvCode non installa nulla da solo: chiede sempre conferma"),
      scRow("Catalogo linguaggi", [scBtn("Apri il Catalogo", scNear(() => openTool("cat")), "sm")], "Quali strumenti sono presenti e come si esegue ogni linguaggio"),
      el("div", {className: "scnote", textContent: "I percorsi di compilatori e interpreti sono quelli del sistema (PATH) e si gestiscono dal Catalogo; non c'è un campo manuale separato, per non duplicare la stessa impostazione in due posti."})
    ]));
  });

  /* --- Terminale --- */
  page("terminale", "Terminale", "▤", "Aspetto dell'output e pulizia", (p) => {
    const clear = () => {
      const pr = (typeof procOf === "function") ? procOf(PR.sel) : null;
      if (pr) { pr.chunks = []; pr.size = 0; if (typeof renderOut === "function") renderOut(); }
      else { const o = document.getElementById("tout"); if (o) o.textContent = ""; }
      toast("Output del terminale svuotato.");
    };
    p.appendChild(scSec("Aspetto", [
      scRow("Carattere del terminale", scSel("termFontFamily", SC_FONTS), "Stesso elenco dell'editor oppure predefinito"),
      scRow("Dimensione del testo", scNum("termFontSize", 8, 32, 0.5), "In pixel")
    ]));
    p.appendChild(scSec("Uso", [
      scRow("Svuota l'output adesso", [scBtn("Pulisci output", clear, "sm")], "Non ferma il programma in esecuzione"),
      el("div", {className: "scnote", textContent: "Il terminale di KlyvCode mostra l'output dei programmi che esegui (e i comandi del terminale integrato). La shell è quella di Windows e non si sceglie da qui; la cronologia dei comandi non viene salvata su disco."})
    ]));
  });

  /* --- Backup e sicurezza --- */
  page("backup", "Backup e sicurezza", "⛨", "Bozze di recupero, versioni precedenti e conferme", (p) => {
    p.appendChild(scSec("Protezione del lavoro", [
      scRow("Bozze di recupero automatiche", scSw("autoBackup"), "Le modifiche non salvate restano in una bozza: dopo una chiusura imprevista vengono proposte al riavvio"),
      scRow("Recupera le bozze adesso", [scBtn("Recupera…", scNear(recoverDrafts), "sm")], "Apre le modifiche in sospeso come file non salvati"),
      scRow("Elenco e pulizia delle bozze", [scBtn("Apri…", scNear(scDraftsDialog), "sm")]),
      scRow("Versioni precedenti del file", [scBtn("Apri la cronologia", scNear(() => { showRight(true, "hist"); }), "sm")], "Ogni salvataggio conserva la versione precedente sul disco"),
      scRow("Conferma prima di chiudere un file non salvato", scSw("confirmClose"))
    ]));
    p.appendChild(el("div", {className: "scnote", textContent: "KlyvCode non elimina mai da solo progetti, file o cartelle. Le bozze e la cronologia restano nella cartella di KlyvCode; le cartelle non vengono escluse automaticamente perché il backup lavora solo sui file aperti."}));
  });

  /* --- Scorciatoie --- */
  page("scorciatoie", "Scorciatoie da tastiera", "⌘", "Vedi e cambia le combinazioni, senza conflitti", (p) => {
    scKeysSection().forEach((s) => p.appendChild(s));
  });

  /* --- AI --- */
  page("ai", "Intelligenza artificiale", "✦", "Facoltativa: spenta finché non la accendi. Provider, modelli, chiavi e agenti", (p) => {
    if (typeof aiSettingsPage === "function") aiSettingsPage(p);
  });

  /* --- Guida e tutorial --- */
  page("guida", "Guida e tutorial", "?", "KlyvCode Guide: tutorial passo passo per Developer, Education e Beginner", (p) => {
    if (typeof guideSettingsPage === "function") guideSettingsPage(p);
  });

  /* --- Estensioni --- */
  page("estensioni", "Estensioni", "⧉", "Estensioni installate e stato del sistema di plugin", (p) => {
    const box = el("div"); p.appendChild(scSec("Estensioni", [box])); extManager(box);
  });

  /* --- Aggiornamenti --- */
  page("aggiornamenti", "Aggiornamenti", "⟳", "Controllo della repository GitHub ufficiale", (p) => {
    const status = el("div", {className: "scnote", textContent: "Premi «Controlla aggiornamenti»: KlyvCode confronta la versione installata con l'ultima release ufficiale."});
    const btn = el("button", {className: "btn primary", type: "button", textContent: "CONTROLLA AGGIORNAMENTI"});
    btn.onclick = () => scUpdateCheck(status, btn);
    p.appendChild(scSec("Aggiornamenti di KlyvCode", [
      scRow("Versione installata", el("span", {textContent: "v." + (APP_TITLE.split("v.")[1] || "?")}), APP_TITLE),
      scRow("Controllo", btn, "Contatta GitHub solo quando lo premi"),
      scRow("Repository e opzioni", [scBtn("Apri le opzioni…", scNear(updateDialog), "sm")], "Repository ufficiale, controllo all'avvio, stato del download")
    ]));
    p.appendChild(status);
    p.appendChild(el("div", {className: "scnote", textContent: "Se scegli «Sì, aggiorna» si apre la procedura completa: download dalla repository ufficiale, verifica SHA-256, copia di sicurezza e ritorno alla versione precedente se qualcosa va storto. Impostazioni, progetti e file non vengono toccati."}));
  });

  /* --- Avanzate --- */
  page("avanzate", "Avanzate", "⚙", "Diagnostica, informazioni, importazione ed esportazione", (p) => {
    p.appendChild(scSec("Diagnostica e informazioni", [
      scRow("Diagnostica interna", [scBtn("Apri…", scNear(diagInfoDialog), "sm")], "Registro, errori dell'interfaccia e stato dei processi"),
      scRow("Informazioni sul sistema", [scBtn("Mostra…", scNear(scSysInfo), "sm")], "Versione, sistema, account e cartella dei dati"),
      scRow("Cartella dei dati", el("span", {className: "note", textContent: "%APPDATA%\\KlyvCode"}), "Impostazioni, bozze e cronologia")
    ]));
    p.appendChild(scSec("Impostazioni", [
      scRow("Esporta", [scBtn("Esporta tutte le impostazioni…", scExport, "sm")], "Un file JSON con profili, scorciatoie, colori e lingua"),
      scRow("Importa", [scBtn("Importa da un file…", scImport, "sm")], "Sostituisce i profili del computer con quelli del file"),
      scRow("Ripristino completo", [scBtn("RIPRISTINA TUTTE LE IMPOSTAZIONI PREDEFINITE", scResetAll, "danger")], "Chiede conferma; non tocca progetti, file, codice o repository Git")
    ]));
    p.appendChild(el("div", {className: "scnote", textContent: "KlyvCode salva le preferenze nella cartella di KlyvCode e le ricarica all'avvio. Se un valore manca o è danneggiato, usa il valore predefinito senza fermarsi."}));
  });

  show(typeof startPage === "string" && tabs[startPage] ? startPage : "generali");
  search.oninput = () => {
    const q = search.value.trim().toLowerCase();
    results.textContent = "";
    if (!q) { results.hidden = true; return; }
    const words = q.split(/\s+/);
    const hits = index.filter((it) => words.every((w) => (it.label + " " + it.cat).toLowerCase().includes(w))).slice(0, 40);
    results.hidden = false;
    if (!hits.length) results.appendChild(el("div", {className: "r"}, [el("span", {textContent: "Nessuna impostazione contiene «" + q + "»."})]));
    hits.forEach((it) => {
      const r = el("div", {className: "r"}, [el("span", {textContent: it.label}), el("small", {textContent: it.cat})]);
      r.onclick = () => {
        search.value = ""; results.hidden = true; show(it.id);
        setTimeout(() => {
          it.row.scrollIntoView({block: "center"});
          it.row.classList.remove("scflash"); void it.row.offsetWidth; it.row.classList.add("scflash");
        }, 0);
      };
      results.appendChild(r);
    });
  };
  search.onkeydown = (e) => { if (e.key === "Enter") { const first = results.querySelector(".r"); if (first) first.click(); } };

  const pr = dialog("Centro Impostazioni", [content], [{label: "Chiudi", cls: "primary", value: true}]);
  const mb = content.closest(".mbox"); if (mb) { mb.style.width = "min(1180px, 97vw)"; mb.style.maxWidth = "min(1180px, 97vw)"; }
  setTimeout(() => search.focus(), 0);
  return pr;
}

/* la lingua si ricorda anche nel profilo (esportazione) oltre che in localStorage */
function localStorage_setLang(v) {
  try { localStorage.setItem("lcLang", v); } catch (e) { /* niente */ }
  PROF.list[PROF.active].settings.lang = v;
  saveProfiles();
}

(function () {
  const b = document.getElementById("setbtn");
  if (b) {
    b.onclick = () => settingsDialog();
    b.onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); settingsDialog(); } };
  }
})();
