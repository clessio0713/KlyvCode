/* ===================== Barra dei menu a tendina (prompt master KlyvCode, punti 8-9) =====================
   Ogni voce è un comando della palette (CMDS): se il comando non esiste la voce non compare, quindi niente
   voci finte. Si apre con un clic (non al passaggio del mouse), niente icone, sottomenu a più livelli.
   Personalizzazione nel profilo: voci nascoste (menuHidden) e comandi aggiunti (menuCustom). */
const JELLYKIT_URL = "https://jellykit.site/developer/";
const MENU_DEF = [
  ["File", ["new", "newdir", "open", "quickopen", "-", "save", "saveas", "saveall", "rename", "clear", "-", "eolpick", "encpick", "-", "close", "closeall", "closeoth", "reopen"]],
  ["Modifica", ["undo", "redo", "-", "cliphist", "-", "comment", "dup", "delline", "up", "down", "indent", "outdent", "-", "format", "fmtsel", "fmtsave", "-", {sub: "Righe e testo", items: ["sortaz", "sortza", "dedup", "blanks", "trimend", "joinl", "-", "upper", "lower", "titlec"]}, {sub: "Macro", items: ["macrorec", "macrostop", "macroplay", "macrodlg"]}]],
  ["Selezione", ["msnext", "msall", "-", "colmode", "col", "-", "suggest", "paramhint"]],
  ["Visualizza", ["side", "termtog", "toolstog", "preview", "-", "split", "splitedit", "minimap", "crumbs", "showws", "-", "zoomin", "zoomout", "zoom0", "-", "fn", "hist", "tasks", "problems", "dbgview", "-", "theme", "mode"]],
  ["Navigazione", ["goline", "gotosym", "gotosymall", "-", "godef", "godecl", "goimpl", "refs", "-", "navback", "navfwd", "-", "probnext", "probprev", {sub: "Segnalibri", items: ["bmtog", "bmnext", "bmprev", "bmlist", "bmclear"]}, {sub: "Ripiegamento", items: ["fold", "unfold", "foldall", "unfoldall"]}]],
  ["Cerca", ["find", "replace", "findnext", "findprev", "-", "t_search", "replfiles", "symproj"]],
  ["Esegui", ["run", "stop", "rerun", "runcfg", "runhist", "-", "builddbg", "buildrel", "package", "vsproj", "-", "dbg", "bp", "bpcond", "watch", "dbgsetvar", "visual", "-", "testall", "tests", "profile"]],
  ["Terminale", ["term", "termtog", "stop"]],
  ["CodeFlow", ["t_git", "cf_versions", "cf_activity", "cf_stash", "-", "clone", "recentrepos", "openrepo", "-", "convert", "gui", "flowview"]],
  ["Catalogo", ["t_cat", "langcard", "-", "compilers", "compinst", "lspservers"]],
  ["Generale", ["settings", "updates", "mode", "-", "palette", "workspace", "profnew"]],
  ["Sicurezza", ["t_scan", "t_snap", "-", "smart", "smartall", "smartlive", "diag"]],
  ["Education", ["edu", "edudash", "-", "lab", "labopen", "labnew", "-", "guide", "examples", "quickref"]],
  ["Utili", ["calc", "units", "jsontool", "xmltool", "sqltool", "enctool", "gentool", "-", "t_diff", "tplins", "tplmgr"]],
  ["Finestra", ["side", "termtog", "toolstog", "split", "-", "layout_save", "layout_load", "-", "menu_custom"]],
  ["Aiuto", ["guidecenter", "manual", "help", "-", "guide", "examples", "quickref", "-", "diaginfo"]],
  ["Developer", ["hub", "tools", {sub: "Strumenti dell'Hub", hub: true}, "-", "docfn", "docproj", "docreadme", "-", "hover", "quickfix", "lspactions", "lsporganize", "renamesym", "typehier", "callhier", "lspstop", "-", {url: JELLYKIT_URL, label: "Jellykit per sviluppatori (sito)"}]],
  ["Estensioni", ["ext", "ai"]],
  ["Progetti", ["newproj", "projset", "deps", "-", "wsadd", "wsrm", "-", "openrepo", "clone", "recentrepos"]]
];
/* in Beginner si vede solo quello che la modalità mostra (gli strumenti restano nella palette) */
const MENU_BEGINNER_HIDE = /^(t_scan|t_snap|t_git|cf_|bp|dbg|watch|tests|testall|visual|lsp|typehier|callhier|macro|edu$|edudash|lab)/;
const cmdById = (id) => CMDS.find((c) => c[0] === id);
const menuHidden = () => new Set(Array.isArray(SET().menuHidden) ? SET().menuHidden : []);
const menuCustom = () => (Array.isArray(SET().menuCustom) ? SET().menuCustom : []).filter((x) => x && typeof x.menu === "string" && typeof x.id === "string");
let MENU_OPEN = null;

/* voci visibili di un menu, già filtrate: comando esistente, non nascosto, adatto alla modalità */
function menuItems(name, list) {
  const hid = menuHidden(), beg = typeof modeNow === "function" && modeNow() === "beginner";
  const all = list.concat(menuCustom().filter((x) => x.menu === name).map((x) => x.id));
  const out = [];
  all.forEach((it) => {
    if (it === "-") { if (out.length && out[out.length - 1] !== "-") out.push("-"); return; }
    if (typeof it === "object") {
      if (it.url) { if (!hid.has(name + "/" + it.url)) out.push(it); return; }
      const sub = it.hub ? hubMenuItems() : menuItems(name + "/" + it.sub, it.items);
      if (sub.length && !hid.has(name + "/" + it.sub)) out.push({sub: it.sub, items: sub});
      return;
    }
    const c = cmdById(it);
    if (c && !hid.has(name + "/" + it) && !(beg && MENU_BEGINNER_HIDE.test(it)) && (typeof cmdVisible !== "function" || cmdVisible(it))) out.push(c);
  });
  while (out.length && out[out.length - 1] === "-") out.pop();
  return out;
}
/* «Schede: chiudi tutte» → «Chiudi tutte»: il nome del menu fa già da prefisso */
const menuLabel = (t) => { const x = t.replace(/^[^:]{2,22}: /, ""); return x.charAt(0).toUpperCase() + x.slice(1); };
function hubMenuItems() { return CMDS.filter((c) => c[0].startsWith("hub_")); }

function menuClose() { document.querySelectorAll(".mdrop").forEach((d) => d.remove()); document.querySelectorAll("#menubar > button").forEach((b) => b.setAttribute("aria-expanded", "false")); MENU_OPEN = null; }
function menuPanel(items, x, y, level) {
  const p = el("div", {className: "mdrop", role: "menu", style: "left:" + x + "px;top:" + y + "px"});
  p.dataset.level = level;
  items.forEach((it) => {
    if (it === "-") { p.appendChild(el("div", {className: "msep", role: "separator"})); return; }
    let b;
    if (it.sub) {
      b = el("button", {className: "mitem", role: "menuitem", "aria-haspopup": "true", onclick: (e) => {
        e.stopPropagation();
        document.querySelectorAll(".mdrop").forEach((d) => { if (+d.dataset.level > level) d.remove(); });
        const r = b.getBoundingClientRect();
        const sp = menuPanel(it.items, Math.min(r.right - 2, innerWidth - 300), r.top - 5, level + 1);
        const f = sp.querySelector(".mitem"); if (f) f.focus();
      }}, [el("span", {textContent: it.sub}), el("span", {className: "mkey", textContent: "›"})]);
    } else if (it.url) {
      b = el("button", {className: "mitem", role: "menuitem", onclick: () => { menuClose(); window.open(it.url, "_blank", "noopener"); }}, [el("span", {textContent: it.label}), el("span", {className: "mkey", textContent: "↗"})]);
    } else {
      const c = it, key = typeof keyOf === "function" ? keyOf(c) : c[2];
      b = el("button", {className: "mitem", role: "menuitem", onclick: () => { menuClose(); setTimeout(() => c[3](), 0); }}, [el("span", {textContent: menuLabel(c[1])}), el("span", {className: "mkey", textContent: key || ""})]);
    }
    p.appendChild(b);
  });
  document.body.appendChild(p);
  const r = p.getBoundingClientRect(); if (r.bottom > innerHeight - 8) p.style.top = Math.max(8, innerHeight - 8 - r.height) + "px";
  return p;
}
function menuOpen(i, btn) {
  if (MENU_OPEN === i) { menuClose(); return; }
  menuClose();
  const [name, list] = menuList()[i], items = menuItems(name, list);
  const r = btn.getBoundingClientRect();
  menuPanel(items.length ? items : [], Math.min(r.left, innerWidth - 300), r.bottom + 2, 0);
  btn.setAttribute("aria-expanded", "true"); MENU_OPEN = i;
}
function menuList() { return MENU_DEF; }
function buildMenubar() {
  const bar = $("menubar"); if (!bar) return;
  bar.textContent = "";
  menuList().forEach(([name, list], i) => {
    if (typeof menuVisible === "function" && !menuVisible(name)) return; // menu non previsto in questa modalità
    if (!menuItems(name, list).length) return; // menu vuoto in questa modalità: non si mostra
    const b = el("button", {textContent: name, "aria-haspopup": "true", "aria-expanded": "false", onclick: (e) => { e.stopPropagation(); menuOpen(i, b); }});
    b.onmouseenter = () => { if (MENU_OPEN !== null && MENU_OPEN !== i) menuOpen(i, b); }; // come nei menu di sistema: solo se un menu è già aperto con un clic
    bar.appendChild(b);
  });
}
document.addEventListener("click", (e) => { if (MENU_OPEN !== null && !e.target.closest(".mdrop")) menuClose(); });
document.addEventListener("keydown", (e) => {
  if (MENU_OPEN === null) return;
  if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); const b = document.querySelectorAll("#menubar > button")[0]; menuClose(); if (b) b.focus(); return; }
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  const panel = document.activeElement && document.activeElement.closest(".mdrop") || document.querySelector(".mdrop");
  if (!panel) return;
  const its = [...panel.querySelectorAll(".mitem")], k = its.indexOf(document.activeElement);
  e.preventDefault(); const n = its[(k + (e.key === "ArrowDown" ? 1 : its.length - 1)) % its.length]; if (n) n.focus();
}, true);

/* ---------- Personalizza menu: nascondi voci, aggiungi comandi (salvato nel profilo) ---------- */
async function menuCustomDialog() {
  const hid = menuHidden(), box = el("div", {style: "max-height:52vh;overflow:auto"});
  const label = (it) => (it.url ? it.label : it.sub ? it.sub + " ›" : (cmdById(it) || [0, it])[1]);
  menuList().forEach(([name, list]) => {
    const ids = list.filter((it) => it !== "-" && (typeof it === "object" || cmdById(it)));
    box.appendChild(el("div", {style: "margin:10px 0 4px;font-weight:600", textContent: name}));
    ids.forEach((it) => {
      const key = name + "/" + (typeof it === "object" ? (it.url || it.sub) : it);
      const cb = el("input", {type: "checkbox", checked: !hid.has(key), onchange: () => { if (cb.checked) hid.delete(key); else hid.add(key); }});
      box.appendChild(el("label", {style: "display:flex;gap:8px;align-items:center;padding:2px 0"}, [cb, el("span", {textContent: label(it)})]));
    });
  });
  const custom = menuCustom().slice(), list = el("div", {});
  const drawCustom = () => { list.textContent = ""; custom.forEach((x, k) => list.appendChild(el("div", {className: "row", style: "gap:8px;align-items:center"}, [el("span", {textContent: x.menu + " → " + (cmdById(x.id) || [0, x.id])[1]}), el("button", {className: "btn sm", textContent: "Togli", onclick: () => { custom.splice(k, 1); drawCustom(); }})]))); };
  drawCustom();
  const selM = el("select", {"aria-label": "Menu"}, menuList().map(([n]) => el("option", {value: n, textContent: n})));
  const selC = el("select", {"aria-label": "Comando da aggiungere"}, CMDS.slice().sort((a, b) => a[1].localeCompare(b[1])).map((c) => el("option", {value: c[0], textContent: c[1]})));
  const add = el("button", {className: "btn sm", textContent: "Aggiungi al menu", onclick: () => { if (!custom.some((x) => x.menu === selM.value && x.id === selC.value)) custom.push({menu: selM.value, id: selC.value}); drawCustom(); }});
  const v = await dialog("Personalizza i menu", [
    el("div", {className: "note", textContent: "Togli la spunta alle voci che non usi. Le voci nascoste restano nella palette dei comandi (Ctrl+Maiusc+P). Le scelte sono salvate nel profilo attivo."}), box,
    el("div", {style: "margin:12px 0 4px;font-weight:600", textContent: "Comandi personalizzati"}), list,
    el("div", {className: "row", style: "gap:8px;flex-wrap:wrap;margin-top:6px"}, [selM, selC, add])
  ], [{label: "Ripristina menu iniziali", value: "reset"}, {label: "Annulla", value: null}, {label: "Salva", cls: "primary", value: "save"}], {wide: true});
  if (v === "save") { setSetting("menuHidden", [...hid]); setSetting("menuCustom", custom); toast("Menu salvati."); }
  else if (v === "reset") { setSetting("menuHidden", []); setSetting("menuCustom", []); toast("Menu ripristinati."); }
}

/* ---------- Layout: salva e richiama (pannello laterale, terminale, pannello destro, vista divisa) ---------- */
function layoutNow() { return {side: !$("side").hidden, term: !$("term").hidden, right: !$("rside").hidden}; }
async function layoutSave() {
  const name = await askText("Salva layout", "Nome del layout", "Il mio layout"); if (!name || !name.trim()) return;
  const all = Object.assign({}, SET().layouts || {}); all[name.trim()] = layoutNow();
  setSetting("layouts", all); setSetting("layoutActive", name.trim()); toast("Layout «" + name.trim() + "» salvato.");
}
function layoutApply(l) {
  if (!l) return;
  if (!!SET().sideHidden !== !l.side) setSetting("sideHidden", !l.side);
  if (typeof showTerm === "function") showTerm(!!l.term);
  if (typeof showRight === "function") showRight(!!l.right);
}
async function layoutLoad() {
  const all = Object.assign({"Predefinito": {side: true, term: true, right: false}, "Solo editor": {side: false, term: false, right: false}, "Debug": {side: true, term: true, right: true}}, SET().layouts || {});
  const box = el("div", {className: "plist"});
  Object.keys(all).forEach((n) => box.appendChild(el("div", {style: "display:block;padding:8px", onclick: () => closeModal && closeModal(n)}, [el("b", {textContent: n})])));
  const v = await dialog("Richiama layout", [box], [{label: "Chiudi", value: null}]);
  if (v && all[v]) { layoutApply(all[v]); setSetting("layoutActive", v); toast("Layout «" + v + "»."); }
}

/* ---------- Barra laterale: nascondibile e ridimensionabile, larghezza e stato salvati nel profilo ---------- */
const SIDE_MIN = 180, SIDE_MAX = 600;
function sideApply() {
  const s = SET(), w = Math.min(SIDE_MAX, Math.max(SIDE_MIN, +s.sideW || 276));
  document.querySelector("main").style.setProperty("--side-w", w + "px");
  $("side").hidden = !!s.sideHidden;
}
function sideToggle() { setSetting("sideHidden", !$("side").hidden); }
{
  const grip = $("sidegrip");
  if (grip) grip.onpointerdown = (e) => {
    e.preventDefault(); grip.setPointerCapture(e.pointerId); grip.classList.add("on");
    const main = document.querySelector("main"), x0 = e.clientX, w0 = $("side").getBoundingClientRect().width;
    let w = w0;
    grip.onpointermove = (m) => { w = Math.round(Math.min(SIDE_MAX, Math.max(SIDE_MIN, w0 + m.clientX - x0))); main.style.setProperty("--side-w", w + "px"); };
    grip.onpointerup = () => { grip.onpointermove = grip.onpointerup = null; grip.classList.remove("on"); if (w !== w0) setSetting("sideW", w); };
  };
}

CMDS.push(["menu_custom", "Finestra: personalizza i menu…", "", menuCustomDialog], ["layout_save", "Finestra: salva il layout…", "", layoutSave], ["layout_load", "Finestra: richiama un layout…", "", layoutLoad], ["sidetog", "Vista: mostra/nascondi la barra laterale", "Ctrl+Alt+E", sideToggle], ["vsproj", "Esegui: crea il progetto per il debug (F5)", "", () => ideProject()]);
MENU_DEF[3][1].unshift("sidetog"); MENU_DEF[14][1].unshift("sidetog");
if (typeof buildKeymap === "function") buildKeymap();
buildMenubar();
/* preferenze dei menu, modalità e barra laterale: si riapplicano dopo ogni applySettings */
{ const prev = applySettings; applySettings = function () { prev.apply(this, arguments); sideApply(); buildMenubar(); }; }
/* all'avvio, quando il profilo è caricato, si riapre l'ultimo layout scelto */
{ const prev = loadProfiles; loadProfiles = async function () { const r = await prev.apply(this, arguments); sideApply(); const s = SET(), l = s.layouts && s.layoutActive && s.layouts[s.layoutActive]; if (l) layoutApply(Object.assign({}, l, {right: false})); /* all'avvio il pannello destro resta chiuso */ buildMenubar(); return r; }; }
</script>
</body>
</html>
