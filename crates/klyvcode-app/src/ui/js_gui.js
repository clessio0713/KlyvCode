/* ===================== CodeFlow: Crea interfaccia grafica (generazione automatica della GUI) =====================
   Il motore sta nel programma (convert/gui*.rs): analizza il programma Python (input(), funzioni, tipi,
   messaggi, errori), propone i controlli e genera i file. Qui c'è il progettista: tipo di interfaccia,
   titolo, dimensioni, colori, disposizione, testi, ordine e tipo dei controlli, con l'anteprima vera
   (la pagina generata, eseguita nel riquadro). I file vanno in una cartella nuova: niente viene
   sovrascritto e niente viene avviato da solo (per provarla: apri il file principale e premi Esegui). */
const GUI_KINDS = {text: "Campo di testo", textarea: "Area di testo", int: "Numero intero", float: "Numero decimale", select: "Elenco a discesa", radio: "Pulsanti di opzione", checkbox: "Casella di spunta", date: "Data", time: "Ora", list: "Elenco (uno per riga)", lines: "Un valore per riga"};
const GUI_FIELD_KINDS = ["text", "textarea", "int", "float", "select", "radio", "checkbox", "date", "time"];
function guiParamKinds(type) {
  if (type === "int") return ["int", "select", "radio"];
  if (type === "float") return ["float", "select", "radio"];
  if (type === "bool") return ["checkbox"];
  if (type.startsWith("list")) return ["list"];
  return ["text", "textarea", "select", "radio", "date", "time"];
}
const GUI_LAST = {kind: ""};

/* da CodeFlow, dalla palette o dal resoconto della conversione (fromTab = il programma Python) */
async function guiCreate(fromTab, to) {
  const t = fromTab || curTab();
  if (!t || !t.ta) { toast("Apri un programma Python nell'editor: l'interfaccia grafica si crea da lì."); return; }
  if (extOf(t.path) !== "py") { showMsg("L'interfaccia grafica si crea dai programmi Python (.py), anche dopo averli convertiti in un altro linguaggio.\n\nApri il programma Python originale e riprova."); return; }
  if (!t.ta.value.trim()) { toast("Il documento è vuoto: scrivi o apri un programma."); return; }
  if (t.vmap) { toast("Il file ha blocchi ripiegati: espandili prima di creare l'interfaccia."); return; }
  const text = t.ta.value;
  setMsg("Crea interfaccia grafica: analisi del programma…");
  let a; try { a = await callJ("gui_analyze", {path: t.path, text, to: to || ""}); } catch (e) { setMsg(""); showMsg(e.message); return; }
  setMsg("");
  guiDesigner(t, text, a, !!to);
}

function guiOpts(sel, list, cur) {
  sel.textContent = "";
  list.forEach((k) => sel.appendChild(el("option", {value: k, textContent: GUI_KINDS[k] || k, selected: k === cur})));
}

async function guiDesigner(t, text, a, fromConv) {
  const S = JSON.parse(JSON.stringify(a.spec));
  // ---- tipo di interfaccia ----
  const kindSel = el("select", {ariaLabel: "Tipo di interfaccia"});
  a.kinds.forEach((k) => kindSel.appendChild(el("option", {value: k.id, textContent: k.name + " — " + k.framework + (k.ok ? "" : " (non disponibile)"), disabled: !k.ok})));
  const pick = !fromConv && GUI_LAST.kind && a.kinds.some((k) => k.id === GUI_LAST.kind && k.ok) ? GUI_LAST.kind : (a.kinds.find((k) => k.id === a.suggested && k.ok) || a.kinds.find((k) => k.ok) || {}).id;
  if (pick) kindSel.value = pick;
  const kindNote = el("div", {className: "note"});
  const updKind = () => { const k = a.kinds.find((x) => x.id === kindSel.value); kindNote.textContent = k && k.note ? k.note : ""; kindNote.hidden = !kindNote.textContent; };
  kindSel.onchange = () => { updKind(); later(); }; updKind();
  const others = el("details", {}, [el("summary", {textContent: "Altri linguaggi"})].concat(a.others.map((o) => el("div", {className: "note", textContent: o.lang + ": " + o.why}))));
  // ---- aspetto ----
  const inp = (v, type, attrs) => { const i = el("input", Object.assign({type: type || "text", value: String(v), spellcheck: false}, attrs || {})); i.oninput = later; return i; };
  const title = inp(S.title), width = inp(S.width, "number", {min: 320, max: 2400, step: 10}), height = inp(S.height, "number", {min: 240, max: 1600, step: 10});
  const bg = inp(S.bg, "color"), fg = inp(S.fg, "color"), accent = inp(S.accent, "color");
  const layout = el("select", {ariaLabel: "Disposizione"}, [el("option", {value: "colonna", textContent: "Una colonna"}), el("option", {value: "due", textContent: "Due colonne"})]);
  layout.value = S.layout; layout.onchange = later;
  const runLabel = inp(S.run_label), outLabel = inp(S.out_label);
  const [runShow, runShowL] = chk("Mostra il pulsante che esegue tutto il programma"); runShow.checked = S.run_show; runShow.disabled = !S.has_program; runShow.onchange = later;
  const look = el("div", {className: "gcard"}, [
    el("div", {className: "grp", textContent: "Aspetto"}),
    labelOf("Titolo della finestra", title),
    el("div", {className: "gcols"}, [labelOf("Larghezza (px)", width), labelOf("Altezza (px)", height), labelOf("Disposizione", layout)]),
    el("div", {className: "gcols"}, [labelOf("Sfondo", bg), labelOf("Testo", fg), labelOf("Pulsanti", accent)]),
    runShowL, labelOf("Testo del pulsante del programma", runLabel), labelOf("Titolo del riquadro dei risultati", outLabel)
  ]);
  // ---- ingressi (input) ----
  const fieldsBox = el("div", {className: "gcard"});
  const funcsBox = el("div", {className: "gcard"});
  const move = (arr, i, d, redraw) => { const j = i + d; if (j < 0 || j >= arr.length) return; [arr[i], arr[j]] = [arr[j], arr[i]]; redraw(); later(); };
  const optsInput = (o, show) => { const i = inp((o.options || []).join(", ")); i.placeholder = "opzioni, separate da virgole"; i.oninput = () => { o.options = i.value.split(",").map((x) => x.trim()).filter(Boolean); later(); }; i.hidden = !show; return i; };
  function drawFields() {
    fieldsBox.textContent = "";
    fieldsBox.appendChild(el("div", {className: "grp", textContent: "Valori chiesti dal programma (input)"}));
    if (!S.fields.length) fieldsBox.appendChild(el("div", {className: "note", textContent: "Il programma non chiede valori con input()."}));
    S.fields.forEach((f, i) => {
      const lab = inp(f.label); lab.ariaLabel = "Etichetta"; lab.oninput = () => { f.label = lab.value; later(); };
      const kind = el("select", {ariaLabel: "Tipo di controllo"});
      if (f.repeat) { guiOpts(kind, ["lines"], "lines"); kind.disabled = true; } else guiOpts(kind, GUI_FIELD_KINDS, f.kind);
      const opts = optsInput(f, ["select", "radio", "checkbox"].includes(f.kind) && !f.repeat);
      kind.onchange = () => { f.kind = kind.value; opts.hidden = !["select", "radio", "checkbox"].includes(f.kind); if (f.kind === "checkbox" && f.options.length !== 2) opts.placeholder = "due valori: spuntata, non spuntata (es. s, n)"; later(); };
      const up = el("button", {className: "btn sm", textContent: "↑", title: "Sposta su", ariaLabel: "Sposta su", onclick: () => move(S.fields, i, -1, drawFields)});
      const dn = el("button", {className: "btn sm", textContent: "↓", title: "Sposta giù", ariaLabel: "Sposta giù", onclick: () => move(S.fields, i, 1, drawFields)});
      const conv = f.conv === "int" ? " · convertito con int()" : f.conv === "float" ? " · convertito con float()" : "";
      fieldsBox.appendChild(el("div", {className: "grow"}, [lab, kind, up, dn]));
      fieldsBox.appendChild(opts);
      fieldsBox.appendChild(el("div", {className: "note", textContent: "riga " + f.line + " · " + (f.prompt === null ? "domanda calcolata" : "input(" + JSON.stringify(f.prompt) + ")") + conv + (f.repeat ? " · dentro un ciclo" : "")}));
    });
  }
  function drawFuncs() {
    funcsBox.textContent = "";
    funcsBox.appendChild(el("div", {className: "grp", textContent: "Funzioni (un pulsante per funzione)"}));
    if (!S.funcs.length) funcsBox.appendChild(el("div", {className: "note", textContent: "Il programma non ha funzioni."}));
    S.funcs.forEach((f, i) => {
      const [show, showL] = chk(f.name + "(" + f.params.map((p) => p.name).join(", ") + ") — riga " + f.line + (f.ret !== "None" ? " → " + f.ret : ""));
      show.checked = f.show; show.disabled = !!f.problem; show.onchange = () => { f.show = show.checked; body.hidden = !f.show; later(); };
      const up = el("button", {className: "btn sm", textContent: "↑", title: "Sposta su", ariaLabel: "Sposta su", onclick: () => move(S.funcs, i, -1, drawFuncs)});
      const dn = el("button", {className: "btn sm", textContent: "↓", title: "Sposta giù", ariaLabel: "Sposta giù", onclick: () => move(S.funcs, i, 1, drawFuncs)});
      const lab = inp(f.label); lab.oninput = () => { f.label = lab.value; later(); };
      const btn = inp(f.button); btn.oninput = () => { f.button = btn.value; later(); };
      const body = el("div", {style: "display:flex;flex-direction:column;gap:4px;margin-left:22px"}, [el("div", {className: "gcols", style: "grid-template-columns:1fr 1fr"}, [labelOf("Titolo", lab), labelOf("Testo del pulsante", btn)])]);
      f.params.forEach((p) => {
        const pl = inp(p.label); pl.ariaLabel = "Etichetta di " + p.name; pl.oninput = () => { p.label = pl.value; later(); };
        const pk = el("select", {ariaLabel: "Tipo di controllo di " + p.name}); guiOpts(pk, guiParamKinds(p.type), p.kind);
        const po = optsInput(p, ["select", "radio"].includes(p.kind));
        pk.onchange = () => { p.kind = pk.value; po.hidden = !["select", "radio"].includes(p.kind); later(); };
        body.appendChild(el("div", {className: "grow", style: "grid-template-columns:1fr 150px"}, [pl, pk]));
        body.appendChild(po);
        body.appendChild(el("div", {className: "note", textContent: "parametro " + p.name + " · tipo " + p.type + (p.default ? " · valore iniziale " + p.default : "")}));
      });
      body.hidden = !f.show;
      funcsBox.appendChild(el("div", {className: "grow", style: "grid-template-columns:1fr auto auto"}, [showL, up, dn]));
      if (f.problem) funcsBox.appendChild(el("div", {className: "note gbad", textContent: "Da configurare a mano: " + f.problem}));
      funcsBox.appendChild(body);
    });
  }
  drawFields(); drawFuncs();
  // ---- analisi ----
  const an = el("details", {}, [el("summary", {textContent: "Analisi del programma"})]);
  const li = (txt) => an.appendChild(el("div", {className: "note", textContent: txt}));
  li("Valori chiesti (input): " + S.fields.length + " · funzioni: " + S.funcs.length + " · il programma principale " + (S.has_program ? "fa qualcosa da solo" : "definisce solo funzioni"));
  if (S.calls.length) li("Chiamate tra funzioni: " + S.calls.map((c) => c[0] + " → " + c[1]).join(", "));
  if (S.errors.length) li("Errori che il programma può sollevare: " + S.errors.join(", "));
  if (S.messages.length) li("Messaggi: " + S.messages.slice(0, 12).map((m) => "«" + m.trim() + "»").join(", ") + (S.messages.length > 12 ? "…" : ""));
  const probs = el("div", {}); S.problems.forEach((p) => probs.appendChild(el("div", {className: "note gbad", textContent: p})));
  // ---- anteprima ----
  const frame = el("iframe", {title: "Anteprima dell'interfaccia", sandbox: "allow-scripts"});
  frame.setAttribute("sandbox", "allow-scripts");
  const prevNote = el("div", {className: "note"});
  const prevErr = el("div", {className: "note gbad", role: "alert"});
  function userSpec() {
    return JSON.stringify({title: title.value, width: Number(width.value) || S.width, height: Number(height.value) || S.height, bg: bg.value, fg: fg.value, accent: accent.value, layout: layout.value,
      run_label: runLabel.value, out_label: outLabel.value, run_show: runShow.checked,
      fields: S.fields.map((f) => ({id: f.id, label: f.label, kind: f.kind, options: f.options})),
      funcs: S.funcs.map((f) => ({name: f.name, label: f.label, button: f.button, show: f.show, params: f.params.map((p) => ({name: p.name, label: p.label, kind: p.kind, options: p.options}))}))});
  }
  let timer = 0, ok = true, seq = 0;
  function later() { clearTimeout(timer); timer = setTimeout(preview, 350); }
  async function preview() {
    const my = ++seq;
    try {
      const r = await callJ("gui_preview", {path: t.path, text, spec: userSpec()});
      if (my !== seq) return;
      ok = true; prevErr.textContent = ""; frame.srcdoc = r.html;
    } catch (e) { if (my !== seq) return; ok = false; prevErr.textContent = e.message; }
    const k = a.kinds.find((x) => x.id === kindSel.value);
    prevNote.textContent = kindSel.value === "web" ? "Anteprima della pagina vera: i pulsanti funzionano già." : "Anteprima nel browser con la stessa disposizione e gli stessi collegamenti; la finestra " + (k ? k.framework : "") + " ha l'aspetto del suo sistema.";
  }
  preview();
  const left = el("div", {className: "gset"}, [labelOf("Tipo di interfaccia", kindSel), kindNote, others, look, fieldsBox, funcsBox, an, probs]);
  const right = el("div", {style: "display:flex;flex-direction:column;gap:6px;min-width:0"}, [prevNote, prevErr, frame]);
  const v = await dialog("Crea interfaccia grafica — " + baseName(t.path), [el("div", {className: "guid"}, [left, right]),
    el("div", {className: "note", textContent: "I file vanno in una cartella nuova accanto al programma: il programma originale e i file che esistono già non vengono toccati."})],
    [{label: "Annulla", value: null}, {label: "Crea l'interfaccia", cls: "primary", value: true, check: async () => { clearTimeout(timer); await preview(); if (!ok) toast("Correggi prima: " + prevErr.textContent); return ok; }}], {huge: true, noEnter: true});
  clearTimeout(timer);
  if (!v) return;
  GUI_LAST.kind = kindSel.value;
  setMsg("Crea interfaccia grafica: creazione e controllo dei file…");
  let r; try { r = await callJ("gui_build", {path: t.path, text, spec: userSpec(), kind: kindSel.value}); } catch (e) { setMsg(""); showMsg(e.message); return; }
  setMsg("");
  guiReport(r);
}

function guiReport(r) {
  const c = r.check;
  const head = c.done ? (c.ok ? "INTERFACCIA CREATA E CONTROLLATA" : "INTERFACCIA CREATA, MA IL CONTROLLO HA TROVATO ERRORI") : "INTERFACCIA CREATA, NON CONTROLLATA";
  const col = c.done ? (c.ok ? "var(--ok, #3fb950)" : "var(--err2)") : "var(--warn, #d29922)";
  const kids = [el("div", {style: "font-weight:700;font-size:1.1em;color:" + col, textContent: head})];
  const row = (k, v) => kids.push(el("div", {className: "row2"}, [el("span", {textContent: k + ": "}), el("b", {textContent: v})]));
  row("Cartella", r.dir); row("File da avviare", r.main);
  row("Controllo", c.done ? (c.ok ? "superato (" + c.tool + ")" : "NON superato (" + c.tool + ")") : (c.output || "non eseguito"));
  const fl = el("div", {className: "plist"}); r.files.forEach((f) => fl.appendChild(el("div", {textContent: f}))); kids.push(el("div", {className: "grp", textContent: "File creati"}), fl);
  if (r.problems.length) { const pl = el("div", {className: "plist"}); r.problems.forEach((p) => pl.appendChild(el("div", {textContent: p}))); kids.push(el("div", {className: "grp", textContent: "Da sapere"}), pl); }
  if (c.done && !c.ok && c.output) kids.push(el("pre", {textContent: c.output.slice(0, 4000), style: "max-height:200px;overflow:auto"}));
  kids.push(el("div", {className: "note", textContent: "Per provarla: apri il file da avviare e premi Esegui. Le pagine web si aprono nell'anteprima del browser."}));
  showOut(head + " — " + r.dir, c.done && !c.ok);
  dialog("Interfaccia grafica", kids, [{label: "Chiudi", value: null}, {label: "Apri il file da avviare", cls: "primary", value: "open"}], {wide: true}).then(async (v) => {
    if (v === "open") { await openFile(r.main); toast("Premi Esegui per avviare l'interfaccia."); }
  });
}
