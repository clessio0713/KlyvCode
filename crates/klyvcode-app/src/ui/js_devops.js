/* ===================== KlyvCode DevOps (modulo dell'Hub, si spegne da Hub → Moduli) =====================
   Configurazioni del progetto (YAML, JSON, Kubernetes, Docker Compose, Argo CD), cronologia con Git e
   collegamento a un Argo CD esterno con le sue API ufficiali (devops.rs). Niente parte da solo: sincronizzazione,
   rollback e ripristino chiedono conferma; la sincronizzazione automatica non viene mai accesa. */
function dvDiff(rows) {
  const pre = el("pre", {className: "nt", style: "max-height:40vh;overflow:auto;font-size:12px;border:1px solid var(--line);border-radius:6px;padding:6px"});
  if (!rows.some((r) => r[0] !== " ")) { pre.textContent = "Nessuna differenza."; return pre; }
  rows.forEach(([k, t]) => pre.appendChild(el("div", {textContent: k + " " + t, style: k === "+" ? "color:var(--ok);background:rgba(56,227,86,.08)" : k === "-" ? "color:var(--err2);background:rgba(250,22,11,.08)" : "opacity:.75"})));
  return pre;
}
const dvWhen = (ms) => new Date(ms).toLocaleString();
function devopsUI(b) {
  const tabs = el("div", {className: "row", style: "gap:4px;margin:6px 0"}), body = el("div"), n = errNote();
  const show = (k) => { body.textContent = ""; n.set(""); [...tabs.children].forEach((x) => x.classList.toggle("primary", x.dataset.k === k)); ({cfg: dvCfgUI, argo: dvArgoUI, log: dvLogUI})[k](body, n); };
  [["cfg", "Configurazioni"], ["argo", "Argo CD"], ["log", "Attività"]].forEach(([k, t]) => { const x = el("button", {className: "btn sm", textContent: t, onclick: () => show(k)}); x.dataset.k = k; tabs.appendChild(x); });
  b.append(el("div", {className: "note", textContent: "Configurazioni del progetto, cronologia con Git e collegamento ad Argo CD. Ogni operazione che cambia qualcosa chiede conferma."}), tabs, n, body);
  show("cfg");
}
async function dvCfgUI(b, n) {
  if (!cwd) { n.set("Scegli prima una cartella di lavoro (il progetto con i file di configurazione).", true); return; }
  const out = el("div"), detail = el("div");
  b.append(el("div", {className: "row", style: "gap:6px"}, [el("button", {className: "btn sm primary", textContent: "Controlla le configurazioni del progetto", onclick: scan})]), out, detail);
  async function scan() {
    n.set("Controllo…"); out.textContent = ""; detail.textContent = "";
    let files; try { files = await callJ("devops_scan", {dir: cwd}); } catch (e) { n.set(e.message, true); return; }
    const errs = files.reduce((a, f) => a + f.diags.filter((d) => d.level === "errore").length, 0), warns = files.reduce((a, f) => a + f.diags.filter((d) => d.level === "avviso").length, 0);
    n.set(files.length ? files.length + " file di configurazione · " + errs + " errori · " + warns + " avvisi" : "Nessun file YAML o JSON nel progetto.");
    out.appendChild(dataTable({cols: ["file", "tipo", "errori", "avvisi"], rows: files.map((f) => [relOf(f.path), f.kind, String(f.diags.filter((d) => d.level === "errore").length), String(f.diags.filter((d) => d.level === "avviso").length)])},
      (row) => { const f = files.find((x) => relOf(x.path) === row[0]); if (f) dvFile(f, detail, n); }));
  }
  scan();
}
function dvFile(f, box, n) {
  box.textContent = "";
  box.append(el("div", {className: "grp", textContent: relOf(f.path) + " — " + f.kind}));
  if (!f.diags.length) box.appendChild(el("div", {className: "note", textContent: "Nessun problema trovato."}));
  f.diags.forEach((d) => box.appendChild(el("div", {style: "cursor:pointer;margin:2px 0", title: "Apri il file a questa riga", onclick: () => openFile(f.path, d.line || 1)}, [
    el("b", {textContent: d.level + (d.line ? " · riga " + d.line : "") + ": ", style: d.level === "errore" ? "color:var(--err2)" : d.level === "avviso" ? "color:var(--warn, #e0a030)" : ""}), document.createTextNode(d.msg)])));
  const acts = el("div", {className: "row", style: "gap:6px;margin:6px 0"}, [el("button", {className: "btn sm", textContent: "Apri", onclick: () => openFile(f.path)}), el("button", {className: "btn sm", textContent: "Cronologia (Git)", onclick: () => dvHistory(f, box, n)})]);
  if (f.kind === "Docker Compose") acts.appendChild(el("button", {className: "btn sm", textContent: "Controlla anche con Docker", title: "docker compose config (solo lettura)", onclick: async () => {
    try { const r = await callJ("devops_check", {path: f.path, deep: "1"}); dvFile(Object.assign({}, f, {diags: r.diags}), box, n); } catch (e) { n.set(e.message, true); }
  }}));
  box.appendChild(acts);
}
async function dvHistory(f, box, n) {
  let revs; try { revs = await callJ("devops_history", {path: f.path}); } catch (e) { n.set(e.message, true); return; }
  const view = el("div");
  box.append(el("div", {className: "grp", textContent: "Revisioni di " + baseName(f.path)}), revs.length ? dataTable({cols: ["revisione", "data", "messaggio"], rows: revs.map((r) => [r.rev.slice(0, 10), dvWhen(r.time * 1000), r.msg])}, async (row) => {
    const r = revs.find((x) => x.rev.startsWith(row[0])); view.textContent = "";
    try {
      const diff = await callJ("devops_compare", {path: f.path, rev: r.rev});
      view.append(el("div", {className: "note", textContent: "Da «" + r.msg + "» (−) alla versione attuale (+)"}), dvDiff(diff), el("button", {className: "btn sm danger", textContent: "Ripristina questa revisione…", onclick: async () => {
        if (!(await confirmBox("Ripristinare?", "«" + baseName(f.path) + "» torna alla revisione " + r.rev.slice(0, 10) + " («" + r.msg + "»). La versione attuale viene copiata accanto al file (.prima-del-ripristino).", "Ripristina", true))) return;
        try { const x = await callJ("devops_restore", {path: f.path, rev: r.rev, confirm: "1"}); toast("Ripristinato; copia di sicurezza: " + baseName(x.backup)); reloadIfOpen(f.path); } catch (e) { n.set(e.message, true); }
      }}));
    } catch (e) { n.set(e.message, true); }
  }) : el("div", {className: "note", textContent: "Nessuna revisione in Git per questo file."}), view);
}
function reloadIfOpen(path) { const t = tabs.find((x) => samePath(x.path, path)); if (t) reloadTab(t, true); }
async function dvArgoUI(b, n) {
  let c; try { c = await callJ("devops_argo_get", {}); } catch (e) { n.set(e.message, true); return; }
  const server = txt("https://argocd.esempio.it", c.server), token = el("input", {type: "password", placeholder: c.token ? "token già impostato (lascia vuoto per tenerlo)" : "token di Argo CD (Settings → Accounts → Generate token)", autocomplete: "off"});
  const [ins, insL] = chk("Certificato non verificato (solo per server interni con certificato autofirmato)"); ins.checked = !!c.insecure;
  const [save, saveL] = chk(c.can_save ? "Ricorda il token (cifrato con il tuo account di Windows)" : "Il token resta solo per questa sessione (qui non c'è una cifratura legata all'account)"); save.disabled = !c.can_save;
  const apps = el("div"), detail = el("div");
  b.append(el("div", {className: "note", textContent: "KlyvCode si collega a un Argo CD che hai già (non lo installa) con le API ufficiali. Il token non viene mai mostrato né scritto in chiaro."}),
    labelOf("Server ", server), labelOf("Token ", token), el("div", {}, [insL]), el("div", {}, [saveL]),
    el("div", {className: "row", style: "gap:6px;margin:6px 0"}, [
      el("button", {className: "btn sm primary", textContent: "Salva e collega", onclick: async () => {
        if (ins.checked && !(await confirmBox("Certificato non verificato?", "Senza verifica del certificato qualcuno sulla rete potrebbe fingersi il server e leggere il token. Usalo solo su una rete interna fidata.", "Continua", true))) return;
        try { await callJ("devops_argo_set", {server: server.value, token: token.value, insecure: ins.checked ? "1" : "0", save: save.checked ? "1" : "0"}); token.value = ""; loadApps(); } catch (e) { n.set(e.message, true); }
      }}),
      el("button", {className: "btn sm", textContent: "Aggiorna", onclick: () => loadApps()}),
      el("button", {className: "btn sm", textContent: "Dimentica il token", onclick: async () => { try { await callJ("devops_argo_forget", {}); toast("Token dimenticato."); apps.textContent = ""; } catch (e) { n.set(e.message, true); } }})]),
    apps, detail);
  async function loadApps() {
    n.set("Lettura delle applicazioni da Argo CD…"); apps.textContent = ""; detail.textContent = "";
    let list; try { list = await callJ("devops_argo_apps", {}); } catch (e) { n.set(e.message, true); return; }
    const out = list.filter((a) => a.sync !== "Synced").length, sick = list.filter((a) => a.health && a.health !== "Healthy").length;
    n.set(list.length + " applicazioni · " + out + " da sincronizzare · " + sick + " non in salute");
    apps.appendChild(dataTable({cols: ["applicazione", "progetto", "sincronizzazione", "salute", "automatica", "sorgente", "destinazione"], rows: list.map((a) => [a.name, a.project, a.sync, a.health, a.auto ? "sì" : "no", a.repo + (a.path ? " · " + a.path : ""), a.dest])},
      (row) => dvApp(list.find((a) => a.name === row[0]), detail, n, loadApps)));
  }
  if (c.server && c.token) loadApps();
}
function dvApp(a, box, n, reload) {
  box.textContent = "";
  const view = el("div");
  box.append(el("div", {className: "grp", textContent: a.name + " — " + a.sync + " / " + (a.health || "?")}),
    a.message ? el("div", {className: "note", textContent: "Ultima operazione: " + a.message}) : el("span"),
    a.auto ? el("div", {className: "note", textContent: "Questa applicazione ha la sincronizzazione automatica accesa in Argo CD: KlyvCode non la cambia."}) : el("span"),
    el("div", {className: "row", style: "gap:6px;margin:6px 0;flex-wrap:wrap"}, [
      el("button", {className: "btn sm", textContent: "Differenze (stato desiderato ↔ reale)", onclick: async () => {
        view.textContent = ""; n.set("Confronto…");
        try {
          const d = await callJ("devops_argo_drift", {app: a.name}); n.set(d.length ? d.length + " risorse diverse dallo stato desiderato" : "Nessuna differenza: il cluster corrisponde a Git.");
          d.forEach((r) => view.append(el("div", {className: "grp", textContent: r.kind + " " + (r.namespace ? r.namespace + "/" : "") + r.name + " — " + r.state}), dvDiff(r.diff)));
        } catch (e) { n.set(e.message, true); }
      }}),
      el("button", {className: "btn sm", textContent: "Prova la sincronizzazione (a secco)", onclick: async () => { try { await callJ("devops_argo_sync", {app: a.name, dry: "1"}); n.set("Prova a secco avviata in Argo CD: nessuna modifica al cluster. L'esito compare nello stato dell'applicazione."); } catch (e) { n.set(e.message, true); } }}),
      el("button", {className: "btn sm primary", textContent: "Sincronizza…", onclick: async () => {
        if (!(await confirmBox("Sincronizzare «" + a.name + "»?", "Argo CD applica al cluster lo stato descritto in Git (" + a.repo + "). Le risorse in più non vengono cancellate (prune spento). Conviene guardare prima le differenze.", "Sincronizza"))) return;
        try { await callJ("devops_argo_sync", {app: a.name, confirm: "1"}); toast("Sincronizzazione avviata."); setTimeout(reload, 3000); } catch (e) { n.set(e.message, true); }
      }}),
      el("button", {className: "btn sm", textContent: "Cronologia e rollback", onclick: async () => {
        view.textContent = "";
        try {
          const h = await callJ("devops_argo_history", {app: a.name});
          h.conditions.forEach((c) => view.appendChild(el("div", {className: "note", style: "color:var(--err2)", textContent: c})));
          view.appendChild(h.history.length ? dataTable({cols: ["id", "revisione", "applicata il", "sorgente"], rows: h.history.map((x) => [String(x.id), x.revision.slice(0, 10), x.deployedAt, x.source])}, async (row) => {
            if (!(await confirmBox("Rollback?", "«" + a.name + "» torna alla revisione " + row[1] + " (id " + row[0] + ", applicata il " + row[2] + "). Argo CD non accetta il rollback se la sincronizzazione automatica è accesa.", "Rollback", true))) return;
            try { await callJ("devops_argo_rollback", {app: a.name, id: row[0], confirm: "1"}); toast("Rollback avviato."); setTimeout(reload, 3000); } catch (e) { n.set(e.message, true); }
          }) : el("div", {className: "note", textContent: "Nessuna sincronizzazione nella cronologia."}));
        } catch (e) { n.set(e.message, true); }
      }})]), view);
}
async function dvLogUI(b, n) {
  try {
    const l = await callJ("devops_activity", {});
    b.appendChild(l.length ? dataTable({cols: ["quando", "operazione", "su", "esito"], rows: l.map((x) => [dvWhen(x.ms), x.what, x.app, x.outcome])}) : el("div", {className: "note", textContent: "Nessuna attività registrata."}));
  } catch (e) { n.set(e.message, true); }
}
hubModule({id: "devops", name: "DevOps (Argo CD, Kubernetes, Compose)", cat: "DevOps", version: "1.0",
  desc: "Controlla YAML, JSON, manifest Kubernetes e Docker Compose; cronologia delle configurazioni con Git; stato, differenze, sincronizzazione e rollback delle applicazioni Argo CD",
  deps: ["Git (per la cronologia)", "un server Argo CD e un suo token (per la parte Argo CD)", "Docker (facoltativo)"], perms: ["legge i file del progetto", "rete: solo verso il server Argo CD che imposti", "sincronizzazione, rollback e ripristino solo dopo conferma"], ui: devopsUI,
  test: async () => { const r = await callJ("devops_argo_get", {}); if (typeof r.token !== "boolean") throw new Error("risposta inattesa"); return true; }});
