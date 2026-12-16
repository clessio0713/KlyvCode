/* ===================== KlyvCode Education: classi, compiti, consegne, registro =====================
   Il server (PC del docente o server della scuola) controlla account e permessi (edu/db.rs);
   qui c'è solo l'interfaccia. Le password non restano mai nell'interfaccia. */
const EDU = {info: null, cls: null, data: {}, dash: null, last: 0, timer: 0, tab: "classi"};
const eduUser = () => (EDU.info && EDU.info.logged && EDU.info.user) || null;
const eduTeacher = () => { const u = eduUser(); return !!u && (u.role === "admin" || u.role === "teacher"); };
async function eduCall(action, params) {
  const r = await callJ("edu_call", Object.assign({action}, params || {}));
  if (r && r.queued) toast(r.note || "Salvato sul PC: verrà inviato appena il server risponde.");
  if (r && r.offline) setMsg("Education senza rete: dati dell'ultima connessione");
  return r;
}
async function eduRefresh() {
  try { EDU.info = await callJ("edu_info"); } catch (e) { EDU.info = null; }
  return EDU.info;
}
const pw = (ph) => el("input", {type: "password", placeholder: ph || "", autocomplete: "off"});
function eduWhen(ms) { return ms ? fmtTime(ms).slice(0, 16) : "—"; }
function eduRole(r) { return {admin: "docente amministratore", teacher: "docente", student: "studente"}[r] || r; }

/* ---------- collegamento, accesso, registrazione ---------- */
/* schermata di collegamento: indirizzo e porta del server della scuola, credenziali */
function eduAddr(host, port) { host = host.trim().replace(/^https?:\/\//, "").replace(/\/+$/, ""); return /:\d+$/.test(host) ? host : host + ":" + (String(port || "").trim() || "8740"); }
async function eduSetServer(addr) {
  try { const r = JSON.parse(await call("edu_server_set", {server: addr})); await eduRefresh(); return r; } catch (e) { showMsg(e.message); return null; }
}
async function eduLoginWith(user, password) {
  try { await callJ("edu_login", {user, password}); } catch (e) { showMsg(e.message); return false; }
  await eduRefresh();
  if (eduUser() && eduUser().must_change) await eduChangePassword(true);
  renderRight(); eduStartSync(); return true;
}
function eduLoginForm(b) {
  const i = EDU.info || {}, cur = (i.server || "").split(":");
  const host = txt("es. 192.168.1.20 oppure server-scuola", cur.length > 1 ? cur.slice(0, -1).join(":") : ""), port = txt("8740", cur.length > 1 ? cur[cur.length - 1] : "8740");
  const user = txt("nome utente"), pass = pw("password");
  port.inputMode = "numeric"; port.style.maxWidth = "110px";
  const server = async () => {
    if (!host.value.trim()) { showMsg("Scrivi l'indirizzo del server della scuola."); return false; }
    const addr = eduAddr(host.value, port.value);
    return (EDU.info || {}).server === addr ? true : !!(await eduSetServer(addr));
  };
  const go = async () => {
    if (!(await server())) return;
    if (!user.value.trim() || !pass.value) { showMsg("Scrivi nome utente e password."); return; }
    const p = pass.value; pass.value = "";
    await eduLoginWith(user.value.trim(), p);
  };
  pass.onkeydown = (e) => { if (e.key === "Enter") { e.preventDefault(); go(); } };
  b.appendChild(el("div", {className: "grp", textContent: "Collegamento al server della scuola"}));
  b.appendChild(el("label", {className: "fld"}, ["Indirizzo del server", host]));
  b.appendChild(el("label", {className: "fld"}, ["Porta", port]));
  b.appendChild(el("label", {className: "fld"}, ["Nome utente", user]));
  b.appendChild(el("label", {className: "fld"}, ["Password", pass]));
  b.appendChild(el("div", {className: "btns"}, [
    el("button", {className: "btn primary", textContent: "Accedi", onclick: go}),
    el("button", {className: "btn", textContent: "Prova il collegamento", onclick: async () => {
      if (!host.value.trim()) { showMsg("Scrivi l'indirizzo del server della scuola."); return; }
      const r = await eduSetServer(eduAddr(host.value, port.value));
      if (r) toast("Server raggiungibile: " + r.service + " v." + r.version + (r.initialized ? "" : " (nessun docente registrato: il primo che si registra sarà amministratore)"));
    }})]));
  b.appendChild(el("div", {className: "btns"}, [
    el("button", {className: "btn sm", textContent: "Registrati come docente…", onclick: async () => { if (await server()) eduRegister(); }}),
    el("button", {className: "btn sm", textContent: "Password dimenticata (docenti)…", onclick: async () => { if (await server()) eduRecover(); }})]));
  b.appendChild(el("div", {className: "note", textContent: "Indirizzo, porta e credenziali li dà la scuola (sul computer della scuola il server si avvia con «lonecode edu-server»). Studenti: la prima password la dà il docente, che può anche reimpostarla. La password non viene salvata sul PC: resta solo la sessione, protetta."}));
}
async function eduRegister() {
  const u = txt("es. m.rossi"), n = txt("es. Prof. Mario Rossi"), p1 = pw("almeno 8 caratteri"), p2 = pw("ripeti la password");
  const v = await dialog("Registrazione docente", [
    el("div", {className: "note", textContent: "Il primo docente che si registra su un server diventa amministratore. Gli altri docenti restano in attesa finché l'amministratore non li autorizza."}),
    el("label", {className: "fld"}, ["Nome utente", u]), el("label", {className: "fld"}, ["Nome visualizzato", n]),
    el("label", {className: "fld"}, ["Password", p1]), el("label", {className: "fld"}, ["Ripeti la password", p2])],
    [{label: "Annulla", value: null}, {label: "Registrati", cls: "primary", value: true, check: () => { if (p1.value !== p2.value) { showMsg("Le due password non coincidono."); return false; } return true; }}]);
  if (!v) return;
  let r; try { r = await eduCall("register_teacher", {user: u.value.trim(), name: n.value.trim(), password: p1.value}); } catch (e) { showMsg(e.message); return; } finally { p1.value = p2.value = ""; }
  await dialog("Account creato", [
    el("p", {textContent: r.role === "admin" ? "Sei il primo docente di questo server: sei l'amministratore (autorizzi gli altri docenti)." : "Account creato: l'amministratore deve autorizzarlo prima che tu possa accedere."}),
    el("p", {}, [el("b", {textContent: "Codice di recupero (mostrato solo ora): "}), el("code", {textContent: r.recovery})]),
    el("div", {className: "note", textContent: "Scrivilo e conservalo in un posto sicuro: serve per reimpostare la password se la dimentichi. KlyvCode non lo salva in chiaro e non può mostrarlo di nuovo."})],
    [{label: "L'ho scritto", cls: "primary", value: true}]);
}
async function eduRecover() {
  const u = txt("nome utente"), c = txt("XXXX-XXXX-XXXX-XXXX"), p1 = pw("nuova password");
  const v = await dialog("Recupero dell'accesso (docenti)", [el("label", {className: "fld"}, ["Nome utente", u]), el("label", {className: "fld"}, ["Codice di recupero", c]), el("label", {className: "fld"}, ["Nuova password", p1]),
    el("div", {className: "note", textContent: "Senza codice: chiedi all'amministratore di reimpostare la password (studenti: chiedi al docente)."})], [{label: "Annulla", value: null}, {label: "Reimposta", cls: "primary", value: true}]);
  if (!v) return;
  try {
    const r = await eduCall("recover", {user: u.value.trim(), code: c.value.trim(), new: p1.value});
    await dialog("Password reimpostata", [el("p", {textContent: "Ora puoi accedere con la nuova password. Il vecchio codice di recupero non vale più; quello nuovo è:"}), el("p", {}, [el("code", {textContent: r.recovery})])], [{label: "L'ho scritto", cls: "primary", value: true}]);
  } catch (e) { showMsg(e.message); } finally { p1.value = ""; }
}
async function eduChangePassword(forced) {
  const o = pw("password attuale"), p1 = pw("nuova password"), p2 = pw("ripeti la nuova password");
  const v = await dialog(forced ? "Scegli la tua password" : "Cambia password", [
    forced ? el("div", {className: "note", textContent: "Stai usando una password temporanea data dal docente: scegline una tua (almeno 8 caratteri, con lettere e un numero o un simbolo)."}) : el("span", {}),
    el("label", {className: "fld"}, [forced ? "Password temporanea" : "Password attuale", o]), el("label", {className: "fld"}, ["Nuova password", p1]), el("label", {className: "fld"}, ["Ripeti", p2])],
    [{label: "Annulla", value: null}, {label: "Cambia", cls: "primary", value: true, check: () => { if (p1.value !== p2.value) { showMsg("Le due password non coincidono."); return false; } return true; }}]);
  if (!v) return;
  try { await eduCall("change_password", {old: o.value, new: p1.value}); toast("Password cambiata."); await eduCall("me"); await eduRefresh(); } catch (e) { showMsg(e.message); }
  finally { o.value = p1.value = p2.value = ""; }
}
async function eduLogout() { try { await callJ("edu_logout", {}); } catch (e) { /* già uscito */ } await eduRefresh(); renderRight(); }

/* ---------- sincronizzazione (coda delle consegne, stato visibile allo studente) ---------- */
function eduActivity() {
  if (LAB.c && LAB.edu) return ["esercizio", (LAB.edu.title || "") + " · " + ((LAB.c.exercises[LAB.sel] || {}).title || "")];
  const t = curTab(); return [t ? "editor" : "in KlyvCode", t ? "file ." + (t.ext || "testo") : ""];
}
async function eduSync() {
  if (!eduUser()) return;
  const [state, detail] = eduActivity();
  try { const r = await callJ("edu_sync", {state, detail}); EDU.online = r.online; EDU.info = r.info || EDU.info; if (r.sent) toast(r.sent + (r.sent === 1 ? " consegna inviata" : " invii completati") + " dopo l'interruzione della rete."); } catch (e) { EDU.online = false; }
  if (rtab === "edu" && !$("rside").hidden && !closeModal) renderRight();
}
function eduStartSync() { clearInterval(EDU.timer); EDU.timer = setInterval(eduSync, 20000); eduSync(); }

/* ---------- pannello «Classe» ---------- */
function rEdu(b) {
  if (!EDU.info) { b.appendChild(el("div", {className: "note", textContent: "Caricamento…"})); eduRefresh().then(() => { renderRight(); if (eduUser()) eduStartSync(); }); return; }
  const i = EDU.info, u = eduUser();
  b.appendChild(el("div", {className: "grp", style: "display:flex;align-items:center;gap:8px"}, ["Education", typeof helpQ === "function" ? helpQ("education", "Education Guide: accesso, compiti, consegne, funzioni per studenti e docenti") : ""]));
  if (i.queued) b.appendChild(el("div", {className: "note", textContent: "In attesa di invio: " + i.queued + " (partono da sole quando il server risponde)."}));
  if (i.failed && i.failed.length) {
    b.appendChild(el("div", {className: "note", textContent: "Non accettate dal server: " + i.failed.map((f) => ({submit: "consegna", msg_send: "messaggio", grade: "correzione"}[f.action] || f.action || "") + ": " + (f.error || "")).join("; ")}));
    b.appendChild(el("button", {className: "btn sm", textContent: "Ho letto: togli l'avviso", onclick: async () => { EDU.info = await callJ("edu_dropped_clear", {}); renderRight(); }}));
  }
  if (!u) { eduLoginForm(b); return; }
  b.appendChild(el("div", {className: "note", textContent: "Server: " + i.server + " · " + u.name + " (" + eduRole(u.role) + ")" + (EDU.online === false ? " · senza rete" : "")}));
  if (eduTeacher()) {
    b.appendChild(el("button", {className: "btn primary", textContent: "Apri l'area docente", onclick: () => eduDashboard()}));
  } else {
    // trasparenza: lo studente vede esattamente che cosa arriva al docente
    const [st, de] = eduActivity();
    b.appendChild(el("div", {className: "note", textContent: "Il docente vede soltanto: che sei collegato a KlyvCode, «" + st + (de ? " — " + de : "") + "», le tue consegne e i messaggi. Non vede lo schermo, altri programmi o i tuoi file."}));
    eduStudentPanel(b);
  }
  b.appendChild(el("div", {className: "btns"}, [
    el("button", {className: "btn sm", textContent: "Cambia password", onclick: () => eduChangePassword(false)}),
    el("button", {className: "btn sm", textContent: "Esci", onclick: eduLogout})]));
}

/* ---------- area studente ---------- */
async function eduStudentPanel(b) {
  const box = el("div", {}); b.appendChild(box);
  let cl; try { cl = await eduCall("class_list"); } catch (e) { box.appendChild(el("div", {className: "note", textContent: e.message})); return; }
  if (!cl.classes.length) { box.appendChild(el("div", {className: "note", textContent: "Non sei ancora in una classe: chiedi al docente di aggiungerti."})); return; }
  if (!EDU.cls || !cl.classes.some((c) => c.id === EDU.cls)) EDU.cls = cl.classes[0].id;
  const sel = el("select", {onchange: () => { EDU.cls = Number(sel.value); renderRight(); }});
  cl.classes.forEach((c) => sel.appendChild(el("option", {value: c.id, textContent: c.name, selected: c.id === EDU.cls})));
  box.appendChild(el("label", {className: "fld"}, ["Classe", sel]));
  let a; try { a = await eduCall("assign_list", {class: String(EDU.cls)}); } catch (e) { box.appendChild(el("div", {className: "note", textContent: e.message})); return; }
  box.appendChild(el("div", {className: "grp", textContent: "Compiti"}));
  if (!a.assignments.length) box.appendChild(el("div", {className: "note", textContent: "Nessun compito assegnato."}));
  a.assignments.forEach((x) => {
    const subs = x.submissions || [], graded = subs.filter((s) => s.grade != null);
    const late = x.due && Date.now() > x.due;
    const line = el("div", {className: "item"}, [el("span", {textContent: x.title}), el("small", {textContent: (x.due ? "entro " + eduWhen(x.due) + (late ? " (scaduto)" : "") + " · " : "") + (subs.length ? subs.length + " consegne" : "da fare") + (graded.length ? " · voto " + graded[graded.length - 1].grade : "")})]);
    line.onclick = () => eduOpenAssignment(x);
    box.appendChild(line);
    subs.filter((s) => s.comment).slice(-1).forEach((s) => box.appendChild(el("div", {className: "note", textContent: "Correzione di " + (s.graded_by || "docente") + ": " + s.comment})));
  });
  let m; try { m = await eduCall("msg_list", {class: String(EDU.cls)}); } catch (e) { m = {messages: []}; }
  box.appendChild(el("div", {className: "grp", textContent: "Comunicazioni"}));
  m.messages.slice(-12).forEach((x) => box.appendChild(el("div", {className: "note nt", textContent: eduWhen(x.time) + " · " + x.from_name + (x.to ? " → " + x.to_name : "") + ": " + x.text})));
  const c = cl.classes.find((k) => k.id === EDU.cls);
  box.appendChild(el("button", {className: "btn sm", textContent: "Scrivi al docente…", onclick: async () => {
    const t = await askText("Messaggio al docente", "Testo", "", "Lo leggono i docenti della classe «" + c.name + "».");
    if (t && t.trim()) { try { await eduCall("msg_send", {class: String(EDU.cls), text: t}); toast("Messaggio inviato."); renderRight(); } catch (e) { showMsg(e.message); } }
  }}));
}
async function eduOpenAssignment(x) {
  if (!x.lab) { showMsg("Questo compito non si può aprire (raccolta non valida)."); return; }
  try {
    const path = await callJ("edu_lab_file", {assignment: String(x.id), lab: JSON.stringify(x.lab)});
    await labOpen(path);
    LAB.edu = {assignment: x.id, cls: x.class, title: x.title};
    renderRight(); eduSync();
  } catch (e) { showMsg(e.message); }
}
/* consegna dal Laboratorio: il codice del file di lavoro e l'esito dell'ultima verifica */
async function eduSubmit(i) {
  if (!LAB.edu) return;
  const ex = LAB.c.exercises[i], path = await labWorkFile(i); if (!path) return;
  const tab = tabs.find((t) => samePath(t.path, path)); if (tab && isDirty(tab)) { await saveTab(tab); if (isDirty(tab)) return; }
  let code; try { code = (await callJ("open", {path})).text; } catch (e) { showMsg(e.message); return; }
  const p = labProg(i);
  if (!p && !(await confirmBox("Consegnare senza verifica?", "Non hai ancora verificato questo esercizio: il docente vedrà la consegna con 0 casi superati. Puoi prima premere «Verifica».", "Consegna comunque"))) return;
  if (!(await confirmBox("Consegnare «" + ex.title + "»?", "Il docente riceve il codice di " + baseName(path) + (p ? " e l'esito dell'ultima verifica (" + p.passed + " casi su " + p.total + ")" : "") + ". Puoi consegnare di nuovo: conta l'ultima consegna.", "Consegna"))) return;
  try {
    const r = await eduCall("submit", {assignment: String(LAB.edu.assignment), exercise: String(i), code, passed: String(p ? p.passed : 0), total: String(p ? p.total : ex.tests.length)});
    if (!r.queued) toast("Consegnato: «" + ex.title + "».");
  } catch (e) { showMsg(e.message); }
}

/* ---------- area docente ---------- */
const EDU_TABS = [["classi", "Classi e studenti"], ["compiti", "Compiti"], ["consegne", "Consegne e correzioni"], ["registro", "Registro"], ["stat", "Statistiche"], ["monitor", "Monitoraggio"], ["msg", "Comunicazioni"], ["docenti", "Docenti"], ["server", "Collegamento e account"]];
async function eduDashboard(tab) {
  if (tab) EDU.tab = tab;
  const root = el("div", {className: "edudash"});
  const bar = el("div", {className: "btns"}), body = el("div", {});
  root.appendChild(bar); root.appendChild(body);
  const render = async () => {
    bar.textContent = "";
    EDU_TABS.filter(([id]) => id !== "docenti" || (eduUser() || {}).role === "admin").forEach(([id, l]) => bar.appendChild(el("button", {className: "btn sm" + (id === EDU.tab ? " primary" : ""), textContent: l, onclick: () => { EDU.tab = id; render(); }})));
    body.textContent = ""; body.appendChild(el("div", {className: "note", textContent: "Caricamento…"}));
    const box = el("div", {});
    try { await (EDU_VIEWS[EDU.tab] || EDU_VIEWS.classi)(box, render); } catch (e) { box.textContent = ""; box.appendChild(el("div", {className: "note", textContent: e.message})); }
    body.textContent = ""; body.appendChild(box);
  };
  EDU.dash = render;
  const p = dialog("Area docente — " + (eduUser() || {}).name, [root], [{label: "Chiudi", cls: "primary", value: true}], {wide: true});
  render(); await p; EDU.dash = null; renderRight();
}
async function eduClasses() { return (await eduCall("class_list")).classes; }
async function eduPickClass(box, render) {
  const cl = await eduClasses();
  if (!cl.length) { box.appendChild(el("div", {className: "note", textContent: "Nessuna classe: creala nella scheda «Classi e studenti»."})); return null; }
  if (!EDU.cls || !cl.some((c) => c.id === EDU.cls)) EDU.cls = cl[0].id;
  const sel = el("select", {onchange: () => { EDU.cls = Number(sel.value); render(); }});
  cl.forEach((c) => sel.appendChild(el("option", {value: c.id, textContent: c.name + (c.archived ? " (archiviata)" : ""), selected: c.id === EDU.cls})));
  box.appendChild(el("label", {className: "fld"}, ["Classe", sel]));
  return cl.find((c) => c.id === EDU.cls);
}
function eduTable(head, rows) {
  const t = el("table", {className: "edutab"});
  t.appendChild(el("tr", {}, head.map((h) => el("th", {textContent: h}))));
  rows.forEach((r) => t.appendChild(el("tr", {}, r.map((c) => el("td", {}, [typeof c === "string" || typeof c === "number" ? String(c) : c])))));
  return t;
}
async function eduShowPassword(title, who, password) {
  await dialog(title, [el("p", {textContent: who + ": password temporanea (da cambiare al primo accesso)"}), el("p", {}, [el("code", {className: "nt", textContent: password})]), el("div", {className: "note", textContent: "Comunicala di persona. Non viene salvata in chiaro: se si perde, reimpostala di nuovo."})], [{label: "Fatto", cls: "primary", value: true}]);
}
const EDU_VIEWS = {
  async classi(box, render) {
    const c = await eduPickClass(box, render);
    box.appendChild(el("div", {className: "btns"}, [
      el("button", {className: "btn sm", textContent: "Nuova classe…", onclick: async () => { const n = await askText("Nuova classe", "Nome", "", "Es. 3A Informatica"); if (n) { try { const r = await eduCall("class_create", {name: n}); EDU.cls = r.id; } catch (e) { showMsg(e.message); } } eduDashboard("classi"); }}),
      c ? el("button", {className: "btn sm", textContent: "Rinomina…", onclick: async () => { const n = await askText("Rinomina classe", "Nome", c.name); if (n) { try { await eduCall("class_update", {class: String(c.id), name: n}); } catch (e) { showMsg(e.message); } } eduDashboard("classi"); }}) : el("span"),
      c ? el("button", {className: "btn sm", textContent: c.archived ? "Riattiva" : "Archivia", onclick: async () => { try { await eduCall("class_update", {class: String(c.id), archived: c.archived ? "0" : "1"}); } catch (e) { showMsg(e.message); } render(); }}) : el("span"),
      c ? el("button", {className: "btn sm", textContent: "Aggiungi un docente…", onclick: async () => { const u = await askText("Docente della classe", "Nome utente del docente", ""); if (u) { try { await eduCall("class_add_teacher", {class: String(c.id), user: u}); toast("Docente aggiunto."); } catch (e) { showMsg(e.message); } } eduDashboard("classi"); }}) : el("span")]));
    if (!c) return;
    box.appendChild(el("div", {className: "note", textContent: "Docenti: " + c.teachers.map((t) => t.name).join(", ")}));
    box.appendChild(el("div", {className: "btns"}, [
      el("button", {className: "btn sm primary", textContent: "Nuovo studente…", onclick: async () => {
        const u = txt("es. luca.verdi"), n = txt("Nome e cognome");
        const v = await dialog("Nuovo studente in " + c.name, [el("label", {className: "fld"}, ["Nome utente", u]), el("label", {className: "fld"}, ["Nome", n])], [{label: "Annulla", value: null}, {label: "Crea", cls: "primary", value: true}]);
        if (!v) { eduDashboard("classi"); return; }
        try { const r = await eduCall("student_create", {class: String(c.id), user: u.value.trim(), name: n.value.trim()}); await eduShowPassword("Studente creato", n.value.trim(), r.password); } catch (e) { showMsg(e.message); }
        eduDashboard("classi");
      }}),
      el("button", {className: "btn sm", textContent: "Aggiungi studente esistente…", onclick: async () => { const u = await askText("Studente esistente", "Nome utente", ""); if (u) { try { await eduCall("student_add", {class: String(c.id), user: u}); } catch (e) { showMsg(e.message); } } eduDashboard("classi"); }})]));
    box.appendChild(eduTable(["Studente", "Nome utente", "Stato", "Ultimo segnale", ""], c.students.map((s) => [s.name, s.user, s.online ? "● online" : "○ offline", eduWhen(s.last_seen), el("span", {}, [
      el("button", {className: "btn sm", textContent: "Nuova password", onclick: async () => { if (!(await confirmBox("Reimpostare la password di " + s.name + "?", "Riceverà una password temporanea da cambiare al primo accesso; le sue sessioni aperte si chiudono.", "Reimposta"))) { eduDashboard("classi"); return; } try { const r = await eduCall("reset_password", {id: String(s.id)}); await eduShowPassword("Password reimpostata", s.name, r.password); } catch (e) { showMsg(e.message); } eduDashboard("classi"); }}),
      el("button", {className: "btn sm", textContent: "Togli dalla classe", onclick: async () => { if (!(await confirmBox("Togliere " + s.name + " da " + c.name + "?", "L'account e le consegne restano (nel registro); lo studente non vede più la classe.", "Togli", true))) { eduDashboard("classi"); return; } try { await eduCall("student_remove", {class: String(c.id), id: String(s.id)}); } catch (e) { showMsg(e.message); } eduDashboard("classi"); }})])])));
  },
  async compiti(box, render) {
    const c = await eduPickClass(box, render); if (!c) return;
    const a = await eduCall("assign_list", {class: String(c.id)});
    box.appendChild(el("div", {className: "btns"}, [el("button", {className: "btn sm primary", textContent: "Assegna una raccolta del Laboratorio…", onclick: async () => {
      const files = []; try { if (cwd) (await callJ("list_files", {dir: cwd})).files.filter((f) => f.endsWith(".lclab.json")).forEach((f) => files.push(f)); } catch (e) { /* cartella grande */ }
      const sel = el("select", {}); files.forEach((f) => sel.appendChild(el("option", {value: f, textContent: f})));
      const pth = txt("oppure il percorso completo di un file .lclab.json"), title = txt("titolo (facoltativo)"), due = el("input", {type: "datetime-local"});
      const v = await dialog("Nuovo compito per " + c.name, [files.length ? el("label", {className: "fld"}, ["Raccolta nella cartella di lavoro", sel]) : el("div", {className: "note", textContent: "Nessuna raccolta nella cartella di lavoro: scrivi il percorso, oppure creala con «Laboratorio: nuova raccolta»."}), el("label", {className: "fld"}, ["Percorso", pth]), el("label", {className: "fld"}, ["Titolo", title]), el("label", {className: "fld"}, ["Scadenza (facoltativa)", due])], [{label: "Annulla", value: null}, {label: "Assegna", cls: "primary", value: true}]);
      if (!v) { eduDashboard("compiti"); return; }
      const path = pth.value.trim() || (files.length ? join(cwd, sel.value) : "");
      try { const t = (await callJ("open", {path})).text; await eduCall("assign_create", {class: String(c.id), lab: t, title: title.value.trim(), due: due.value ? String(new Date(due.value).getTime()) : ""}); toast("Compito assegnato."); } catch (e) { showMsg(e.message); }
      eduDashboard("compiti");
    }})]));
    box.appendChild(eduTable(["Compito", "Esercizi", "Scadenza", "Consegne", ""], a.assignments.map((x) => [x.title, x.lab ? String(x.lab.exercises.length) : "?", eduWhen(x.due), String(x.submissions.length), el("button", {className: "btn sm", textContent: "Elimina", onclick: async () => {
      if (!(await confirmBox("Eliminare «" + x.title + "»?", "Gli studenti non lo vedranno più. Le consegne già fatte restano nel registro.", "Elimina", true))) { eduDashboard("compiti"); return; }
      try { await eduCall("assign_delete", {id: String(x.id), confirm: "1"}); } catch (e) { showMsg(e.message); } eduDashboard("compiti"); }})])));
  },
  async consegne(box, render) {
    const c = await eduPickClass(box, render); if (!c) return;
    const a = await eduCall("assign_list", {class: String(c.id)});
    if (!a.assignments.length) { box.appendChild(el("div", {className: "note", textContent: "Nessun compito."})); return; }
    a.assignments.forEach((x) => {
      box.appendChild(el("div", {className: "grp", textContent: x.title + " — " + x.submissions.length + " consegne"}));
      const rows = x.submissions.slice().sort((p, q) => q.time - p.time).map((s) => {
        const ex = x.lab && x.lab.exercises[s.exercise];
        return [s.student_name, ex ? ex.title : "#" + (s.exercise + 1), eduWhen(s.time) + (x.due && s.time > x.due ? " (in ritardo)" : ""), s.passed + "/" + s.total, s.grade == null ? "—" : String(s.grade),
          el("button", {className: "btn sm", textContent: "Apri e correggi", onclick: () => eduGrade(x, s)})];
      });
      box.appendChild(eduTable(["Studente", "Esercizio", "Consegnato", "Casi superati", "Voto", ""], rows));
    });
  },
  async registro(box, render) {
    const c = await eduPickClass(box, render); if (!c) return;
    const r = await eduCall("register", {class: String(c.id)});
    const head = ["Studente"].concat(r.assignments.map((a) => a.title), ["Media"]);
    box.appendChild(eduTable(head, r.rows.map((row) => [row.student.name].concat(row.cells.map((x) => x.submissions ? (x.grade == null ? "consegnato (" + x.passed + "/" + x.total + ")" : String(x.grade)) + (x.late ? " ⏰" : "") : "—"), [row.average == null ? "—" : String(row.average)]))));
    box.appendChild(el("button", {className: "btn sm", textContent: "Esporta registro (CSV)…", onclick: async () => {
      const rows = [head].concat(r.rows.map((row) => [row.student.name].concat(row.cells.map((x) => x.grade == null ? (x.submissions ? "consegnato" : "") : x.grade), [row.average == null ? "" : row.average])));
      const csv = rows.map((x) => x.map(csvCell).join(",")).join("\r\n") + "\r\n";
      if (!cwd) { showMsg("Scegli prima la cartella di lavoro."); return; }
      const p = await labCreateFile(cwd, "registro-" + r.class.replace(/[^\p{L}\p{N}_-]+/gu, "_") + "-" + Date.now() + ".csv", csv); if (p) toast("Registro esportato: " + baseName(p));
    }}));
    box.appendChild(el("div", {className: "grp", textContent: "Attività della classe"}));
    r.log.slice(0, 80).forEach((l) => box.appendChild(el("div", {className: "note nt", textContent: eduWhen(l.time) + " · " + l.who + " · " + l.action + (l.detail ? " — " + l.detail : "")})));
  },
  async stat(box, render) {
    const c = await eduPickClass(box, render); if (!c) return;
    const r = await eduCall("stats", {class: String(c.id)});
    box.appendChild(el("div", {className: "note", textContent: "Studenti: " + r.rows.length + " · media dei voti della classe: " + (r.average == null ? "—" : r.average)}));
    box.appendChild(eduTable(["Compito", "Studenti che hanno consegnato", "Consegne", "Tutti i casi superati", "Corrette", "Media"], r.assignments.map((a) => [a.title, a.students_submitted + " / " + r.rows.length, String(a.submissions), String(a.all_tests_passed), String(a.graded), a.average == null ? "—" : String(a.average)])));
  },
  async monitor(box, render) {
    const c = await eduPickClass(box, render); if (!c) return;
    const m = await eduCall("monitor", {class: String(c.id)});
    box.appendChild(el("div", {className: "note", textContent: "Solo l'attività didattica dentro KlyvCode, che lo studente vede nel suo pannello: collegamento, esercizio aperto, consegne. Si aggiorna ogni 20 secondi."}));
    box.appendChild(eduTable(["Studente", "Stato", "Attività", "Ultimo segnale", "Ultima consegna"], m.students.map((x) => [x.student.name, x.student.online ? "● online" : "○ offline", x.student.state ? x.student.state + (x.student.detail ? " — " + x.student.detail : "") : "—", eduWhen(x.student.last_seen), x.last_submission ? eduWhen(x.last_submission.time) + " (" + x.last_submission.passed + "/" + x.last_submission.total + ")" : "—"])));
    box.appendChild(el("button", {className: "btn sm", textContent: "Aggiorna", onclick: render}));
  },
  async msg(box, render) {
    const c = await eduPickClass(box, render); if (!c) return;
    const m = await eduCall("msg_list", {class: String(c.id)});
    const to = el("select", {}); to.appendChild(el("option", {value: "0", textContent: "Tutta la classe"})); c.students.forEach((s) => to.appendChild(el("option", {value: s.id, textContent: s.name})));
    const t = el("textarea", {rows: 3, placeholder: "Avviso o messaggio"});
    box.appendChild(el("label", {className: "fld"}, ["A", to])); box.appendChild(t);
    box.appendChild(el("button", {className: "btn sm primary", textContent: "Invia", onclick: async () => { if (!t.value.trim()) return; try { await eduCall("msg_send", {class: String(c.id), to: to.value, text: t.value}); } catch (e) { showMsg(e.message); } render(); }}));
    m.messages.slice().reverse().slice(0, 100).forEach((x) => box.appendChild(el("div", {className: "note nt", textContent: eduWhen(x.time) + " · " + x.from_name + (x.to ? " → " + x.to_name : " → tutta la classe") + ": " + x.text})));
  },
  async docenti(box, render) {
    const r = await eduCall("users_list");
    box.appendChild(el("div", {className: "note", textContent: "Il primo docente registrato è l'amministratore: autorizza gli altri docenti, può disattivarli e reimpostare le password."}));
    box.appendChild(eduTable(["Docente", "Nome utente", "Ruolo", "Stato", ""], r.users.map((u) => [u.name, u.user, eduRole(u.role), {active: "attivo", pending: "in attesa", disabled: "disattivato"}[u.status] || u.status, u.id === eduUser().id ? "(tu)" : el("span", {}, [
      u.status === "pending" ? el("button", {className: "btn sm primary", textContent: "Autorizza", onclick: async () => { try { await eduCall("teacher_approve", {id: String(u.id)}); } catch (e) { showMsg(e.message); } render(); }}) : el("span"),
      el("button", {className: "btn sm", textContent: u.status === "disabled" ? "Riattiva" : "Disattiva", onclick: async () => { try { await eduCall(u.status === "disabled" ? "user_enable" : "user_disable", {id: String(u.id)}); } catch (e) { showMsg(e.message); } render(); }}),
      el("button", {className: "btn sm", textContent: u.role === "admin" ? "Togli amministratore" : "Rendi amministratore", onclick: async () => { try { await eduCall("teacher_role", {id: String(u.id), admin: u.role === "admin" ? "0" : "1"}); } catch (e) { showMsg(e.message); } render(); }}),
      el("button", {className: "btn sm", textContent: "Nuova password", onclick: async () => { try { const x = await eduCall("reset_password", {id: String(u.id)}); await eduShowPassword("Password reimpostata", u.name, x.password); } catch (e) { showMsg(e.message); } eduDashboard("docenti"); }})])])));
  },
  async server(box) {
    const i = await eduRefresh();
    box.appendChild(el("div", {className: "note", textContent: "Collegato a: " + i.server}));
    box.appendChild(el("div", {className: "note", textContent: "Il server della scuola si avvia sul computer della scuola con «lonecode edu-server» (opzioni --port e --dir). I dati restano in quella cartella, con una copia di sicurezza al giorno; gli aggiornamenti di KlyvCode non li toccano."}));
    box.appendChild(el("div", {className: "btns"}, [
      el("button", {className: "btn sm", textContent: "Nuovo codice di recupero…", onclick: async () => { try { const r = await eduCall("new_recovery"); await dialog("Nuovo codice di recupero", [el("p", {}, [el("code", {textContent: r.recovery})]), el("div", {className: "note", textContent: "Il codice precedente non vale più. Conservalo in un posto sicuro."})], [{label: "L'ho scritto", cls: "primary", value: true}]); } catch (e) { showMsg(e.message); } eduDashboard("server"); }}),
      el("button", {className: "btn sm", textContent: "Cambia password", onclick: async () => { await eduChangePassword(false); eduDashboard("server"); }})]));
  }
};
async function eduGrade(x, s) {
  const ex = x.lab && x.lab.exercises[s.exercise];
  const g = txt("voto (vuoto = senza voto)", s.grade == null ? "" : String(s.grade)), cm = el("textarea", {rows: 4, value: s.comment || "", placeholder: "Commento per lo studente"});
  const v = await dialog("Correzione — " + s.student_name, [
    el("div", {className: "note", textContent: (ex ? ex.title + " · " : "") + "consegnato " + eduWhen(s.time) + " · casi superati alla consegna: " + s.passed + "/" + s.total}),
    el("pre", {className: "nt", textContent: s.code || "(vuoto)", style: "max-height:320px;overflow:auto"}),
    el("label", {className: "fld"}, ["Voto", g]), el("label", {className: "fld"}, ["Commento", cm])],
    [{label: "Annulla", value: null}, {label: "Copia il codice in un file…", value: "file"}, {label: "Salva correzione", cls: "primary", value: true}], {wide: true});
  if (v === "file") {
    if (!cwd) showMsg("Scegli prima la cartella di lavoro.");
    else { const p = await labCreateFile(cwd, "consegna-" + s.student_name.replace(/[^\p{L}\p{N}_-]+/gu, "_") + "-" + s.id + "." + s.ext, s.code); if (p) { await openFile(p); toast("Codice dello studente aperto: puoi eseguirlo con Esegui (gira con i tuoi permessi)."); return; } }
  } else if (v) {
    try { await eduCall("grade", {id: String(s.id), grade: g.value.trim(), comment: cm.value}); toast("Correzione salvata."); } catch (e) { showMsg(e.message); }
  }
  eduDashboard("consegne");
}
/* all'avvio: se c'è una sessione salvata, la sincronizzazione riparte (consegne in coda comprese) */
setTimeout(async () => { const i = await eduRefresh(); if (i && i.logged) eduStartSync(); }, 1500);
