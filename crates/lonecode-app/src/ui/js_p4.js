/* ---------- Compila (Debug / Release) per C, C++, Rust e Go: programma in build\debug o build\release ---------- */
async function buildLocal(release) {
  const t = curTab();
  if (!t || !t.path) { showMsg("Apri e salva prima il file da compilare."); return; }
  if (isDirty(t)) { if (!(await confirmBox("Modifiche non salvate", "«" + baseName(t.path) + "» ha modifiche non salvate. Salvare e compilare?", "Salva e compila"))) return; await saveTab(t); if (isDirty(t)) return; }
  const mode = release ? "Release" : "Debug";
  setMsg("Compilazione " + mode + " di " + baseName(t.path) + "…");
  let r; try { r = await callJ("pkg_build", {path: t.path, mode: release ? "release" : "debug", confirm: "1"}); } catch (e) { setMsg(""); showMsg(e.message); return; }
  setMsg("");
  probFromRun(t.path, r.log, r.ok);
  if (r.ok) {
    toast("Compilato (" + mode + "): " + r.exe);
    if (r.log.split("\n").some((l) => /warning|avviso/i.test(l))) showText("Compilazione " + mode + " riuscita — avvisi del compilatore", r.log, false);
  } else {
    showText("Compilazione " + mode + " non riuscita", r.log, false);
  }
}

/* ---------- Anteprima HTML: nel pannello a destra, si aggiorna mentre scrivi ---------- */
const PV = {path: "", url: "", note: "", timer: 0, n: 0, ext: "", net: false};
async function previewOpen() {
  const t = curTab();
  if (!t || !t.path || !/\.(html?|svg)$/i.test(t.path)) { showMsg("Apri una pagina .html (o un'immagine .svg) per vederne l'anteprima."); return; }
  try {
    const r = await callJ("preview_open", {path: t.path, text: t.ta ? t.ta.value : t.text});
    PV.path = t.path; PV.url = r.url; PV.note = r.note; PV.n++; PV.ext = ""; PV.net = false; if (typeof WEB !== "undefined") { WEB.mode = "static"; WEB.detect = null; WEB.pid = 0; }
    showRight(true, "prev");
  } catch (e) { showMsg(e.message); }
}
/* chiamata quando il testo cambia: aggiorna l'anteprima della stessa pagina dopo una breve pausa */
function previewEdited(t) {
  if (!PV.url || !t || t.path !== PV.path) return;
  clearTimeout(PV.timer);
  PV.timer = setTimeout(async () => {
    try { await call("preview_update", {text: t.ta ? t.ta.value : t.text}); PV.n++; const f = $("pvframe"); if (f) f.src = PV.url + "?v=" + PV.n; } catch (e) { /* anteprima chiusa */ }
  }, 700);
}
/* rPrev (pannello Anteprima) è in js_web.js: pagine, server locali, console della pagina */

/* ---------- Catalogo linguaggi: scheda di un linguaggio (dalle tabelle vere di LoneCode) ---------- */
async function catInfoDialog(name) {
  let c; try { c = await callJ("cat_info", {name}); } catch (e) { showMsg(e.message); return; }
  const hl = typeof LANGS !== "undefined" && LANGS[c.ext] ? "sì (colori per parole chiave, stringhe, numeri e commenti)" : "testo semplice (formato senza sintassi da colorare)";
  const row = (k, v) => el("div", {className: "row2", style: "align-items:flex-start"}, [el("b", {textContent: k, style: "min-width:150px"}), el("span", {textContent: v, style: "white-space:pre-wrap"})]);
  const box = el("div", {});
  [["Estensioni", "." + c.ext + (c.more.length ? "  (anche " + c.more.map((m) => "." + m).join(" ") + ")" : "")], ["Categoria", c.category], ["Tipo di documento", c.doctype], ["Colori della sintassi", hl],
   ["Formattazione", c.format], ["Esecuzione", c.run], ["Compila Debug/Release", c.build], ["Diagnostica", c.diag], ["Debug", c.debug], ["Crea programma", c.package]].forEach(([k, v]) => box.appendChild(row(k, v)));
  box.appendChild(el("div", {className: "grp", textContent: "Strumenti necessari", style: "margin-top:8px"}));
  if (!c.tools.length) box.appendChild(el("div", {className: "note", textContent: "Nessuno: LoneCode apre, colora e salva questi file da solo."}));
  c.tools.forEach((x) => box.appendChild(el("div", {}, [el("span", {textContent: (x.found ? "✓ " : "✗ ") + x.name, style: x.found ? "color:var(--ok)" : "color:var(--err2)"}), el("small", {className: "note", textContent: x.found ? "  " + x.path : "  non trovato nel PATH"})])));
  const missing = c.tools.some((x) => !x.found);
  if (missing && (c.winget || c.manual)) box.appendChild(el("div", {className: "note", textContent: "Per installarlo: «Compilatori e interpreti» → " + c.install_name + (c.winget ? " (winget " + c.winget + ")" : "") + (c.manual ? " · oppure " + c.manual : "") + ". Non viene installato nulla senza la tua conferma."}));
  // spostare il linguaggio in un'altra categoria (prima era un menu nella riga del catalogo)
  const me = typeof CAT !== "undefined" && CAT.langs ? CAT.langs.find((x) => x.name === c.name) : null;
  if (me) {
    const mv = el("select", {className: "sm", style: "background:var(--bg);border:1px solid var(--line);border-radius:6px"}, CAT.cats.map((x) => el("option", {value: x.id, textContent: x.name, selected: x.id === me.cat})));
    mv.onchange = async () => { try { await call("cat_move", {lang: c.name, cat: mv.value}); me.cat = mv.value; toast(c.name + " → " + mv.options[mv.selectedIndex].textContent); if (tool.id === "cat") buildForm(); } catch (e) { showMsg(e.message); } };
    box.appendChild(el("div", {className: "row2", style: "margin-top:8px"}, [el("b", {textContent: "Sposta in", style: "min-width:150px"}), mv]));
  }
  const v = await dialog("Catalogo linguaggi — " + c.name, [box], [{label: "Chiudi", value: null}].concat(missing ? [{label: "Compilatori e interpreti…", value: "comp"}] : []).concat([{label: "Nuovo file " + c.name + "…", cls: "primary", value: "new"}]), {wide: true});
  if (v === "new") newFileDialog(c.name); else if (v === "comp") compilersDialog();
}

/* ---------- tema dalla palette dei comandi (gli stessi temi delle Impostazioni) ---------- */
async function themePick() {
  const names = Object.keys(THEMES), now = SET().theme || "Scuro (predefinito)";
  const box = el("div", {className: "plist"});
  names.forEach((n) => box.appendChild(el("div", {className: n === now ? "on" : "", onclick: () => { closeModal && closeModal(n); }}, [el("span", {textContent: (n === now ? "● " : "  ") + n})])));
  const v = await dialog("Cambia tema", [box, el("div", {className: "note", textContent: "Lo stesso elenco delle Impostazioni; la scelta resta salvata."})], [{label: "Chiudi", value: null}]);
  if (v) { setSetting("theme", v); toast("Tema: " + v); }
}
