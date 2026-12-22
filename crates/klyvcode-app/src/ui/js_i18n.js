/* ===================== KlyvCode: lingua dell'interfaccia (Language Pack) =====================
   La lingua si sceglie nel Centro Impostazioni (categoria Lingua). Il pacchetto traduce il testo visibile
   dell'interfaccia: barra in alto, pannelli, schede, terminale, piede, finestre di dialogo,
   palette dei comandi e Centro Impostazioni. Il codice nell'editor, l'output dei programmi,
   i nomi dei file e il testo dei file non vengono mai toccati.
   I pacchetti di lingua sono i file ui/lang/<codice>.tsv (testo italiano<TAB>traduzione;
   «^» davanti = vale anche come inizio di un testo più lungo, per esempio «Versione installata: 0.1.50»).
   La lingua scelta resta nel profilo (impostazione «lang», su disco) e, per l'avvio
   immediato, anche nel browser interno (localStorage "lcLang").
   I messaggi generati dal motore (errori del compilatore, resoconti) restano in italiano.   */
(function () {
  const LANGS = [["it", "Italiano"], ["en", "English (UK)"], ["en-US", "English (US)"], ["es", "Español"], ["fr", "Français"],
    ["de", "Deutsch"], ["pt", "Português (Brasil)"], ["ru", "Русский"], ["zh", "中文（简体）"], ["ja", "日本語"]];
  const HTML_LANG = {it: "it", en: "en-GB", "en-US": "en-US", es: "es", fr: "fr", de: "de", pt: "pt-BR", ru: "ru", zh: "zh-CN", ja: "ja"};
  /* posizione nel piede («file · riga N, colonna M») e nomi dei tasti nelle scorciatoie */
  const PAIRS = {
    en: [["· riga ", "· line "], [", colonna ", ", col "], ["Maiusc+", "Shift+"]],
    es: [["· riga ", "· línea "], [", colonna ", ", col "], ["Maiusc+", "Mayús+"]],
    fr: [["· riga ", "· ligne "], [", colonna ", ", col "], ["Maiusc+", "Maj+"]],
    de: [["· riga ", "· Zeile "], [", colonna ", ", Spalte "], ["Maiusc+", "Umschalt+"]],
    pt: [["· riga ", "· linha "], [", colonna ", ", col "], ["Maiusc+", "Shift+"]],
    ru: [["· riga ", "· строка "], [", colonna ", ", столбец "], ["Maiusc+", "Shift+"]],
    zh: [["· riga ", "· 行 "], [", colonna ", "，列 "], ["Maiusc+", "Shift+"]],
    ja: [["· riga ", "· 行 "], [", colonna ", "、列 "], ["Maiusc+", "Shift+"]]
  };
  PAIRS["en-US"] = PAIRS.en;
  /* dove si traduce: la cornice e le finestre; mai l'editor, il terminale, l'output, i simboli del codice */
  /* tutta la finestra; restano fuori solo il codice, il terminale, l'output dei programmi e i testi dei file
     (classe «nt» = non tradurre, per i contenuti dell'utente) */
  const SKIP = "pre:not(.lcmsg),code,textarea,script,style,.mono,#code,#tout,#txt,#out,.diffv,.crd,.nt,[contenteditable]";
  const EL = (id) => document.getElementById(id);
  const packs = {};   // codice → {exact: Map, pre: [[it, tr]]}
  function pack(code) {
    if (code === "it") return null;
    if (packs[code]) return packs[code];
    const node = EL("lcpack-" + code);
    if (!node) return null;
    const exact = new Map(), pre = [];
    for (const line of node.textContent.split("\n")) {
      if (!line || line[0] === "#") continue;
      const tab = line.indexOf("\t"); if (tab < 1) continue;
      let it = line.slice(0, tab); const tr = line.slice(tab + 1);
      if (it[0] === "^") { it = it.slice(1); pre.push([it, tr]); }
      exact.set(it, tr);
    }
    pre.sort((a, b) => b[0].length - a[0].length);
    /* pezzi di frase (almeno due parole): servono per i messaggi composti, per esempio
       «Il file » + nome + « è stato salvato.»; si sostituiscono dentro il testo, dal più lungo */
    const frag = [...exact.keys()].filter((k) => /[A-Za-zÀ-ÿ]{2,}[^A-Za-zÀ-ÿ]+[A-Za-zÀ-ÿ]{2,}/.test(k) && k.length >= 6).sort((a, b) => b.length - a.length);
    const esc = (x) => x.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    /* confine di parola solo dove il pezzo comincia o finisce con una lettera
       (un pezzo come «): la cartella…» deve valere anche dopo «react») */
    const L = /^[A-Za-zÀ-ÿ]/, R = /[A-Za-zÀ-ÿ]$/;
    const alt = frag.map((k) => (L.test(k) ? "(?<![A-Za-zÀ-ÿ])" : "") + esc(k) + (R.test(k) ? "(?![A-Za-zÀ-ÿ])" : ""));
    const re = frag.length ? new RegExp("(?:" + alt.join("|") + ")", "g") : null;
    return (packs[code] = {exact, pre, re});
  }
  let cur = "it";
  /* traduzione di un testo italiano dell'interfaccia (uguale se non c'è nel pacchetto) */
  function T(src, code) {
    const lang = code || cur, p = pack(lang);
    if (!p || src == null) return src;
    const s = String(src), t = s.trim(); if (!t) return s;
    let out = null;
    if (p.exact.has(t)) out = s.replace(t, p.exact.get(t));
    else {
      for (const [a, b] of p.pre) if (t.startsWith(a)) { out = s.replace(a, b); break; }
      const base = out == null ? s : out;
      if (p.re && /[A-Za-zÀ-ÿ]/.test(base)) { const r2 = base.replace(p.re, (m) => p.exact.get(m)); if (r2 !== base) out = r2; }
    }
    let r = out == null ? s : out;
    for (const [a, b] of PAIRS[lang] || []) if (r.includes(a)) r = r.split(a).join(b);
    return r;
  }
  /* ogni nodo ricorda il testo italiano da cui è partito: si può cambiare lingua quante volte si vuole */
  const done = new WeakMap(), attrDone = new WeakMap();
  function apply(root) {
    const w = document.createTreeWalker(root, NodeFilter.SHOW_TEXT, {acceptNode: (n) => (n.parentElement && n.parentElement.closest(SKIP) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT)});
    let n;
    while ((n = w.nextNode())) {
      const rec = done.get(n), now = n.nodeValue;
      const src = rec && now === rec.out ? rec.src : now;
      if (!src.trim()) continue;
      const out = T(src);
      if (out !== now) n.nodeValue = out;
      if (out !== src) done.set(n, {src, out}); else done.delete(n);
    }
    for (const e of root.querySelectorAll("[title],[placeholder],[aria-label]")) {
      if (e.closest(SKIP) && !e.matches("textarea,input")) continue;
      let m = attrDone.get(e); if (!m) { m = {}; attrDone.set(e, m); }
      for (const a of ["title", "placeholder", "aria-label"]) {
        const now = e.getAttribute(a); if (!now) continue;
        const rec = m[a], src = rec && now === rec.out ? rec.src : now, out = T(src);
        if (out !== now) e.setAttribute(a, out);
        m[a] = {src, out};
      }
    }
  }
  function applyAll() { apply(document.body); }
  function save(lang) {
    try { localStorage.setItem("lcLang", lang); } catch (e) { }
    try { if (typeof setSetting === "function" && typeof SET === "function" && SET().lang !== lang) setSetting("lang", lang); } catch (e) { }
  }
  function pick(lang, quiet) {
    if (!LANGS.some((x) => x[0] === lang)) lang = "it";
    cur = lang;
    document.documentElement.lang = HTML_LANG[lang] || lang;
    const s = EL("lang"); if (s && s.value !== lang) s.value = lang;
    applyAll();
    if (!quiet) save(lang);
  }
  window.LC_T = (s) => T(s);
  /* il Centro Impostazioni (categoria Lingua) e l'esportazione delle impostazioni usano questa API */
  window.LC_LANG = {
    get: () => cur,
    set: (l) => pick(l),
    available: () => LANGS.map((x) => x[0]),
    list: () => LANGS.slice(),
    name: (l) => (LANGS.find((x) => x[0] === l) || ["", l])[1],
    t: (s, l) => T(s, l),
    /* dopo il caricamento del profilo: vale la lingua salvata su disco */
    sync: () => { try { const l = typeof SET === "function" ? SET().lang : ""; if (l && l !== cur) pick(l, true); } catch (e) { } }
  };
  function init() {
    const sel = EL("lang");
    if (sel && !sel.options.length) {
      for (const [v, l] of LANGS) { const o = document.createElement("option"); o.value = v; o.textContent = l; sel.appendChild(o); }
      sel.addEventListener("change", () => pick(sel.value));
    }
    let start = "it";
    try { const s = localStorage.getItem("lcLang"); if (s && LANGS.some((x) => x[0] === s)) start = s; } catch (e) { }
    pick(start, true);
    window.LC_LANG.sync();
    /* pannelli, finestre e terminale vengono ridisegnati spesso: si traducono anche i nodi nuovi */
    /* si traducono solo le parti cambiate (il terminale e l'editor cambiano spesso e non si toccano) */
    let timer = 0; const dirty = new Set();
    new MutationObserver((recs) => {
      if (cur === "it") return;
      for (const r of recs) {
        const n = r.target.nodeType === 1 ? r.target : r.target.parentElement;
        if (!n || !n.closest || n.closest(SKIP)) continue;
        dirty.add(n);
      }
      if (dirty.size && !timer) timer = setTimeout(() => { timer = 0; const l = [...dirty]; dirty.clear(); for (const e of l) if (e.isConnected) apply(e); }, 30);
    }).observe(document.body, {childList: true, characterData: true, subtree: true, attributes: true, attributeFilter: ["title", "placeholder"]});
  }
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init); else init();
})();
