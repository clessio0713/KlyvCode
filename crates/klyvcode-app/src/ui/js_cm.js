/* ---------- editor nuovo (facoltativo): CodeMirror 6 ----------
   Impostazioni → Editor → «Editor nuovo (CodeMirror)». Vale per i file aperti da quel momento.
   Il contenitore si comporta come la textarea (value, selectionStart/End, setSelectionRange, setRangeText,
   scrollTop, focus, evento «input»): il resto di KlyvCode non sa quale dei due editor sta usando.
   Come la textarea, «input» arriva solo per le modifiche dell'utente (scrittura, incolla, annulla), non per value=… */
const cmOn = () => !!SET().cmEditor && typeof CM !== "undefined";
const CM_MARKS = typeof CM === "undefined" ? null : CM.StateEffect.define();
const cmBpMarker = typeof CM === "undefined" ? null : new (class extends CM.GutterMarker { toDOM() { return el("span", {className: "cmbp", textContent: "●"}); } })();
function cmMarksField() {
  const build = (doc, v) => {
    const bps = new CM.RangeSetBuilder(), deco = new CM.RangeSetBuilder();
    v.bps.filter((n) => n >= 1 && n <= doc.lines).sort((x, y) => x - y).forEach((n) => bps.add(doc.line(n).from, doc.line(n).from, cmBpMarker));
    if (v.dbg >= 1 && v.dbg <= doc.lines) deco.add(doc.line(v.dbg).from, doc.line(v.dbg).from, CM.Decoration.line({class: "cmdbg"}));
    return {bps: bps.finish(), deco: deco.finish()};
  };
  return CM.StateField.define({
    create: (st) => build(st.doc, {bps: [], dbg: 0}),
    update(val, tr) {
      for (const e of tr.effects) if (e.is(CM_MARKS)) return build(tr.state.doc, e.value);
      return tr.docChanged ? {bps: val.bps.map(tr.changes), deco: val.deco.map(tr.changes)} : val;
    },
    provide: (f) => CM.EditorView.decorations.from(f, (v) => v.deco)
  });
}
function cmMakeTa(t) {
  const S = SET(), marks = cmMarksField(), look = new CM.Compartment(), light = () => document.body.classList.contains("editor-light");
  const style = (l) => CM.syntaxHighlighting(l ? CM.defaultHighlightStyle : CM.oneDarkHighlightStyle);
  const w = el("div", {className: "cmwrap"});
  w.setAttribute("aria-label", "Editor: " + baseName(t.path));
  const later = (f) => Promise.resolve().then(f);   // fuori dall'aggiornamento di CodeMirror (che non accetta modifiche annidate)
  const view = new CM.EditorView({
    parent: w,
    state: CM.EditorState.create({doc: t.text, extensions: [
      CM.lineNumbers(), CM.highlightActiveLineGutter(), CM.highlightSpecialChars(), CM.history(), CM.foldGutter(), CM.drawSelection(), CM.dropCursor(),
      CM.EditorState.allowMultipleSelections.of(true), CM.indentOnInput(), CM.bracketMatching(), CM.closeBrackets(), CM.rectangularSelection(), CM.crosshairCursor(),
      CM.highlightActiveLine(), CM.highlightSelectionMatches(), CM.EditorState.tabSize.of(S.tab), CM.indentUnit.of(" ".repeat(S.tab)),
      // Ctrl+clic resta «vai alla definizione» come nell'editor classico: i cursori multipli si aggiungono con Alt+clic
      CM.EditorView.clickAddsSelectionRange.of((e) => e.altKey),
      CM.keymap.of([...CM.closeBracketsKeymap, ...CM.defaultKeymap, ...CM.historyKeymap, ...CM.foldKeymap, CM.indentWithTab]),
      CM.gutter({class: "cmbpg", markers: (v) => v.state.field(marks).bps, initialSpacer: () => cmBpMarker,
        domEventHandlers: {mousedown: (v, line) => { if (t === curTab()) toggleBp(v.state.doc.lineAt(line.from).number); return true; }}}),
      marks, look.of(style(light())),
      CM.languages[t.ext] ? CM.languages[t.ext]() : [],
      CM.EditorView.updateListener.of((u) => {
        if (u.docChanged && u.transactions.some((tr) => tr.annotation(CM.Transaction.userEvent))) later(() => w.dispatchEvent(new Event("input", {bubbles: true})));
        else if (u.selectionSet && t === curTab()) later(onCaret);
      })
    ]})
  });
  const clamp = (n) => Math.max(0, Math.min(n, view.state.doc.length));
  let doc0 = null, text0 = "";   // il testo si ricostruisce solo quando cambia (value si legge molte volte a ogni tasto)
  Object.defineProperties(w, {
    value: {get: () => (view.state.doc === doc0 ? text0 : (text0 = (doc0 = view.state.doc).toString())), set: (v) => view.dispatch({changes: {from: 0, to: view.state.doc.length, insert: String(v)}, selection: {anchor: 0}})},
    selectionStart: {get: () => view.state.selection.main.from},
    selectionEnd: {get: () => view.state.selection.main.to},
    scrollTop: {get: () => view.scrollDOM.scrollTop, set: (v) => { view.scrollDOM.scrollTop = v; }},
    scrollLeft: {get: () => view.scrollDOM.scrollLeft, set: (v) => { view.scrollDOM.scrollLeft = v; }},
    clientHeight: {get: () => view.scrollDOM.clientHeight}
  });
  w.cm = view;
  w._look = light();
  w.relook = () => { if (w._look !== light()) { w._look = light(); view.dispatch({effects: look.reconfigure(style(w._look))}); } };
  w.focus = () => view.focus();
  w.select = () => view.dispatch({selection: {anchor: 0, head: view.state.doc.length}});
  w.setSelectionRange = (s, e) => { s = clamp(s); e = clamp(e == null ? s : e); view.dispatch({selection: {anchor: s, head: e}, effects: CM.EditorView.scrollIntoView(e, {y: "nearest"})}); };
  w.setRangeText = (text, s, e, mode) => {
    s = clamp(s == null ? view.state.selection.main.from : s); e = clamp(e == null ? view.state.selection.main.to : e);
    const end = s + text.length, sel = mode === "end" ? {anchor: end} : mode === "start" ? {anchor: s} : mode === "select" ? {anchor: s, head: end} : undefined;
    view.dispatch({changes: {from: s, to: e, insert: text}, selection: sel});
  };
  w.addEventListener("input", (e) => { if (!e.isTrusted) onInput(t); });   // quelli del browser li gestisce già CodeMirror
  // tasti dei suggerimenti e dei modelli prima di CodeMirror; tutto il resto (rientro, parentesi, Tab, Invio) lo fa CodeMirror
  w.addEventListener("keydown", (e) => {
    if (AC.open && ["ArrowDown", "ArrowUp", "Enter", "Tab", "Escape"].includes(e.key)) { onEditorKey(e, t); e.stopPropagation(); return; }
    if (e.key === " " && e.ctrlKey) { e.preventDefault(); e.stopPropagation(); acUpdate(true); return; }
    if (e.key === "Tab" && !e.shiftKey && !e.ctrlKey && !e.altKey && typeof tplTab === "function" && view.state.selection.main.empty && tplTab(t, false)) { e.preventDefault(); e.stopPropagation(); }
  }, true);
  w.addEventListener("focusout", () => setTimeout(acClose, 150));
  w.addEventListener("mousedown", acClose);
  w.addEventListener("click", (e) => { if ((e.ctrlKey || e.metaKey) && t === curTab()) goDefinition(false); });
  return w;
}
/* breakpoint e riga del debugger: si aggiornano a ogni ridisegno (stesso momento dell'editor classico) */
function cmRefresh(t) {
  const a = t.ta, dbg = DBG.id && DBG.path === t.path ? DBG.line : 0, key = [...t.bps].join(",") + "|" + dbg;
  a.relook();
  if (a._marks !== key) { a._marks = key; a.cm.dispatch({effects: CM_MARKS.of({bps: [...t.bps], dbg})}); }
}
function edUndo(a, redo) { if (a.cm) (redo ? CM.redo : CM.undo)(a.cm); else { a.focus(); document.execCommand(redo ? "redo" : "undo"); } }
