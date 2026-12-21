/* ===================== Intelligenza artificiale FACOLTATIVA =====================
   Spenta finché l'utente non la accende (Impostazioni → Intelligenza artificiale). Nessuna funzione di
   KlyvCode ne dipende; nessun popup la propone. Il server rifiuta ogni richiesta quando è spenta.
   Prima di ogni invio si vede esattamente cosa parte e verso chi; la risposta è solo testo: il codice
   generato non viene mai eseguito. Le chiavi non tornano mai all'interfaccia. */

const AI_ACTIONS = [
  ["explain", "Spiega il codice", "Spiega in italiano, in modo chiaro e ordinato, cosa fa questo codice e come funziona. Indica anche eventuali punti delicati."],
  ["analyze", "Analizza il codice", "Analizza questo codice: struttura, leggibilità, possibili errori, sicurezza e manutenibilità. Rispondi con un elenco di osservazioni concrete, in italiano."],
  ["bugs", "Trova errori", "Cerca errori e bug in questo codice (logici, casi limite, eccezioni, sicurezza). Per ognuno indica la riga, il problema e perché è un problema. Rispondi in italiano."],
  ["fix", "Suggerisci correzioni", "Suggerisci le correzioni per i problemi di questo codice. Mostra il codice corretto e spiega in breve ogni modifica, in italiano."],
  ["generate", "Genera una funzione (descrivila sotto)", "Scrivi il codice richiesto nella descrizione, nel linguaggio indicato, con commenti brevi in italiano. Restituisci solo il codice e una breve spiegazione."],
  ["convert", "Converti in un altro linguaggio (indicalo sotto)", "Converti questo codice nel linguaggio indicato nella richiesta, mantenendo lo stesso comportamento. Segnala ciò che non ha un equivalente diretto."],
  ["docs", "Crea la documentazione", "Scrivi la documentazione di questo codice: commenti di documentazione per funzioni e classi nello stile del linguaggio e un breve riepilogo in Markdown, in italiano."],
  ["tests", "Genera i test", "Scrivi dei test automatici per questo codice con il framework più comune per il linguaggio (es. pytest, Jest, JUnit, cargo test), coprendo anche i casi limite."],
  ["debug", "Aiuto con un errore (incolla l'errore sotto)", "Aiuta a capire e risolvere l'errore riportato nella richiesta, guardando il codice. Spiega la causa probabile e come correggerla, in italiano."],
  ["optimize", "Suggerisci ottimizzazioni", "Suggerisci ottimizzazioni di prestazioni e memoria per questo codice, spiegando il guadagno atteso e i compromessi. Rispondi in italiano."],
  ["project", "Analizza il progetto (riepilogo Auto-Detect, senza il contenuto dei file)", "Questo è il riepilogo di un progetto software ricavato automaticamente. Descrivi l'architettura probabile, i punti di attenzione e i prossimi passi consigliati, in italiano."],
  ["ask", "Domanda libera", "Rispondi alla domanda dell'utente, in italiano, in modo chiaro e corretto."]
];
let AI_ST = null;
async function aiStatus(force) { if (!AI_ST || force) AI_ST = await callJ("ai_status"); return AI_ST; }
const aiActive = (st) => st.providers.filter((p) => p.enabled);

/* ---------- Impostazioni → Intelligenza artificiale ---------- */
async function aiSettingsPage(p) {
  const box = el("div"); p.appendChild(box);
  const draw = async () => {
    box.textContent = "";
    let st; try { st = await aiStatus(true); } catch (e) { box.appendChild(el("div", {className: "scnote", textContent: e.message})); return; }
    const master = el("input", {type: "checkbox", checked: st.enabled, onchange: async () => { try { AI_ST = await callJ("ai_set", {enabled: master.checked ? "1" : "0"}); toast(master.checked ? "AI accesa: scegli e configura un provider." : "AI spenta: nessuna richiesta partirà verso i servizi AI."); draw(); } catch (e) { toast(e.message); } }});
    box.appendChild(scSec("Stato", [
      scRow("Usa l'intelligenza artificiale", el("label", {className: "chk"}, [master, master.checked ? " Accesa" : " Spenta (consigliato se non ti serve)"]), "Facoltativa: KlyvCode funziona tutto anche senza. Quando è spenta non parte nessuna richiesta verso i provider."),
      el("div", {className: "scnote", textContent: "Non serve per Developer, Education, Beginner o la Guida. Se la accendi: scegli un provider, inserisci la tua chiave (o usa un modello locale con Ollama) e scegli il modello. Ogni invio mostra prima il testo che parte; il codice generato non viene mai eseguito da solo."})
    ]));
    if (!st.enabled) {
      box.appendChild(el("div", {className: "scnote", textContent: "L'AI è spenta: i provider qui sotto si possono configurare solo dopo averla accesa. Nessun provider è collegato e nessun dato viene inviato."}));
      return;
    }
    const def = el("select", {}, [el("option", {value: "", textContent: "(il primo attivo)"})].concat(aiActive(st).map((x) => el("option", {value: x.id, textContent: x.name}))));
    def.value = st.default || ""; def.onchange = async () => { AI_ST = await callJ("ai_set", {default: def.value}); };
    box.appendChild(scSec("Provider predefinito", [scRow("Provider usato dall'assistente", def, "Si può cambiare a ogni richiesta")]));
    st.providers.forEach((pr) => box.appendChild(aiProviderSection(pr, st, draw)));
    const agents = el("div", {className: "note", textContent: "Ricerca degli agenti installati…"});
    box.appendChild(scSec("Agenti completi (Claude Code, OpenAI Codex, Gemini CLI, GitHub Copilot CLI)", [agents,
      el("div", {className: "scnote", textContent: "Un provider dà accesso a un MODELLO tramite API (risponde a una domanda alla volta). Un agente è un PROGRAMMA completo che lavora da solo nella cartella del progetto (legge e modifica i file, esegue comandi) con le sue regole e i suoi permessi. KlyvCode non imita gli agenti: se sono installati, li apre in una finestra di terminale nella cartella del progetto; l'accesso si configura nell'agente stesso. GitHub Copilot non offre un'API per editor di terze parti come KlyvCode: è disponibile solo come agente da riga di comando (Copilot CLI), se installato."})]));
    try {
      const ag = await callJ("ai_agents"); agents.textContent = "";
      ag.forEach((a) => agents.appendChild(el("div", {className: "row", style: "gap:6px;margin:3px 0;align-items:center"}, [el("b", {textContent: a.name}), el("span", {className: "note", textContent: a.installed ? "installato" : "non installato"}),
        a.installed ? el("button", {className: "btn sm", textContent: "Apri nella cartella del progetto", onclick: () => aiAgentOpen(a)}) : el("button", {className: "btn sm", textContent: "Come installarlo", onclick: () => { try { window.open(a.site, "_blank"); } catch (e) { /* niente */ } showText(a.name, "Pagina ufficiale:\n" + a.site); }})])));
    } catch (e) { agents.textContent = e.message; }
    box.appendChild(scSec("Registro e privacy", [scRow("Registro delle richieste", [scBtn("Mostra…", async () => { try { const t = await callJ("ai_log"); showText("Registro AI (senza contenuto)", t ? t.split("\n").map((l) => { const [ts, ...r] = l.split("\t"); return fmtTime(+ts * 1000) + "  " + r.join("  "); }).join("\n") : "Nessuna richiesta."); } catch (e) { toast(e.message); } }, "sm")], "Data, provider, modello e numero di caratteri: mai il testo inviato"),
      el("div", {className: "scnote", textContent: "Chiavi: mai scritte in chiaro. «Salva cifrata» usa la cifratura di Windows legata al tuo account (DPAPI); «Solo per questa sessione» la tiene in memoria fino alla chiusura; in alternativa KlyvCode legge la variabile d'ambiente indicata. «Scollega» toglie la chiave da KlyvCode. I file non vengono mai inviati senza che tu li veda e confermi."})]));
  };
  draw();
}
function aiProviderSection(pr, st, redraw) {
  const on = el("input", {type: "checkbox", checked: pr.enabled}), model = el("input", {type: "text", spellcheck: false, value: pr.model || "", placeholder: pr.suggested ? "es. " + pr.suggested : "nome del modello"});
  const base = el("input", {type: "text", spellcheck: false, value: pr.base || "", placeholder: pr.id === "ollama" ? "http://127.0.0.1:11434 (predefinito)" : "https://… oppure http://localhost:porta/v1"});
  const status = el("span", {className: "note", textContent: pr.needsKey ? "Chiave: " + pr.keyLabel : "Nessuna chiave necessaria"});
  const save = async (extra) => { try { AI_ST = await callJ("ai_set", Object.assign({provider: pr.id, pEnabled: on.checked ? "1" : "0", model: model.value}, pr.fixedBase && pr.id !== "ollama" ? {} : {base: base.value}, extra || {})); return true; } catch (e) { toast(e.message); return false; } };
  on.onchange = async () => { await save(); redraw(); }; model.onchange = () => save(); base.onchange = () => save();
  const rows = [scRow("Attivo", el("label", {className: "chk"}, [on, " usa " + pr.name]), pr.site ? "Chiavi e informazioni: " + pr.site : "")];
  if (pr.enabled) {
    if (!pr.fixedBase || pr.id === "ollama") rows.push(scRow("Indirizzo del servizio", base, pr.id === "ollama" ? "Ollama gira sul tuo computer: nessun dato esce dal PC" : "HTTPS, oppure http://localhost per un servizio sul tuo computer"));
    const pick = el("button", {className: "btn sm", textContent: "Scegli dall'elenco del servizio…", onclick: async () => { await save(); try { const l = await callJ("ai_models", {provider: pr.id}); if (!l.length) { toast("Il servizio non ha restituito modelli."); return; } const box = el("div", {className: "plist"}); l.forEach((m) => box.appendChild(el("div", {onclick: () => closeModal && closeModal(m)}, [el("span", {className: "nt", textContent: m})]))); const v = await dialog("Modelli di " + pr.name, [box], [{label: "Annulla", value: null}], {wide: true}); if (v) { model.value = v; await save(); toast("Modello: " + v); } } catch (e) { toast(e.message); } }});
    rows.push(scRow("Modello", [model, pick], "Elenco chiesto al servizio (serve la chiave; per Ollama i modelli scaricati sul PC)"));
    if (pr.needsKey) {
      const key = el("input", {type: "password", spellcheck: false, autocomplete: "off", placeholder: "Incolla la chiave API"});
      rows.push(scRow("Chiave API", [key,
        scBtn(st.canSave ? "Salva cifrata" : "Salva cifrata (solo Windows)", async () => { if (!key.value) return; try { toast(await callJ("ai_key_set", {provider: pr.id, key: key.value, where: "saved"})); key.value = ""; redraw(); } catch (e) { toast(e.message); } }, "sm"),
        scBtn("Solo per questa sessione", async () => { if (!key.value) return; try { toast(await callJ("ai_key_set", {provider: pr.id, key: key.value, where: "session"})); key.value = ""; redraw(); } catch (e) { toast(e.message); } }, "sm"),
        scBtn("Scollega", async () => { if (!(await confirmBox("Scollega " + pr.name, "Togliere la chiave di " + pr.name + " da KlyvCode (salvata e di sessione)? La variabile d'ambiente " + pr.env + ", se c'è, resta: è del sistema.", "Scollega", true))) return; try { toast(await callJ("ai_key_clear", {provider: pr.id})); redraw(); } catch (e) { toast(e.message); } }, "sm")], ""));
      rows.push(scRow("Stato della chiave", status, "Oppure imposta la variabile d'ambiente " + pr.env + " (KlyvCode la legge e basta)"));
    }
    rows.push(scRow("Prova", [scBtn("Prova la connessione", async () => { if (!(await save())) return; const ok = await confirmBox("Prova " + pr.name, "Verrà inviata a " + pr.name + " la frase di prova «Rispondi solo con la parola: pronto».", "Invia la prova"); if (!ok) return; try { const t = await callJ("ai_chat", {provider: pr.id, model: model.value, system: "Sei un assistente.", prompt: "Rispondi solo con la parola: pronto", confirm: "1"}); toast(pr.name + " risponde: " + t.slice(0, 80)); } catch (e) { toast(e.message); } }, "sm")], "Una sola richiesta minima"));
  }
  return scSec(pr.name, rows);
}
async function aiAgentOpen(a) {
  if (!cwd) { toast("Scegli prima una cartella di lavoro: l'agente lavora nella cartella del progetto."); return; }
  if (!(await confirmBox(a.name, a.name + " si aprirà in una finestra di terminale nella cartella:\n\n" + cwd + "\n\nÈ un agente completo: può leggere e modificare i file del progetto ed eseguire comandi, secondo le sue regole e i permessi che gli darai. KlyvCode non controlla cosa fa: fai un commit o uno snapshot prima, se vuoi poter tornare indietro.", "Apri " + a.name))) return;
  try { toast(await callJ("ai_agent_open", {cmd: a.cmd, dir: cwd, confirm: "1"})); } catch (e) { toast(e.message); }
}

/* ---------- Assistente AI ---------- */
async function aiAssistant(actionId) {
  let st; try { st = await aiStatus(true); } catch (e) { toast(e.message); return; }
  if (!st.enabled || !aiActive(st).length) {
    const v = await dialog("Assistente AI (facoltativo)", [el("p", {textContent: !st.enabled ? "L'intelligenza artificiale è spenta." : "Nessun provider AI è attivo."}), el("div", {className: "note", textContent: "Non serve per usare KlyvCode: è un aiuto in più. Si accende in Impostazioni → Intelligenza artificiale, scegliendo un provider (Claude, ChatGPT/Codex, Gemini, Mistral, DeepSeek, un servizio compatibile) o un modello locale con Ollama."})],
      [{label: "Chiudi", value: null}, {label: "Apri le impostazioni AI", cls: "primary", value: true}]);
    if (v) settingsDialog("ai");
    return;
  }
  const prov = (sel, val) => { aiActive(st).forEach((p) => sel.appendChild(el("option", {value: p.id, textContent: p.name + (p.model ? " · " + p.model : "")}))); if (val) sel.value = val; return sel; };
  const p1 = prov(el("select"), st.default && aiActive(st).some((p) => p.id === st.default) ? st.default : aiActive(st)[0].id), p2 = prov(el("select", {}, [el("option", {value: "", textContent: "(nessun confronto)"})]), "");
  const act = el("select", {}, AI_ACTIONS.map(([id, l]) => el("option", {value: id, textContent: l}))); if (actionId) act.value = actionId;
  const ctx = el("select", {}, [["sel", "Selezione (o tutto il file se niente è selezionato)"], ["file", "Tutto il file aperto"], ["none", "Niente codice"]].map(([v, l]) => el("option", {value: v, textContent: l})));
  const req = mono("Richiesta o dettagli (per «Genera», «Converti», «Errore», «Domanda»)", "", 60), preview = outArea(150), out1 = outArea(200), out2 = outArea(200), n = errNote();
  const t = curTab(), a = edTa();
  const code = () => { if (ctx.value === "none" || !a) return ""; if (ctx.value === "file") return a.value; return a.selectionStart !== a.selectionEnd ? a.value.slice(a.selectionStart, a.selectionEnd) : a.value; };
  let detect = "";
  const build = () => {
    const ac = AI_ACTIONS.find((x) => x[0] === act.value), lang = t ? (langName(t.ext) || t.ext) : "";
    let prompt = "";
    if (act.value === "project") prompt = detect || "(premi «Prepara» con una cartella di lavoro aperta)";
    else { const c = code(); if (c) prompt += "Linguaggio: " + (lang || "sconosciuto") + (t ? "\nFile: " + baseName(t.path) : "") + "\n\n```\n" + c + "\n```\n"; if (req.value.trim()) prompt += (prompt ? "\n" : "") + "Richiesta: " + req.value.trim(); }
    return {system: ac[2], prompt};
  };
  const refresh = () => { const b = build(); preview.value = "ISTRUZIONI\n" + b.system + "\n\nTESTO\n" + b.prompt; n.set(b.prompt.length + " caratteri verranno inviati a " + p1.options[p1.selectedIndex].text + (p2.value ? " e a " + p2.options[p2.selectedIndex].text : "") + ". Niente parte finché non premi «Invia»."); };
  [act, ctx, req, p1, p2].forEach((x) => { x.oninput = refresh; x.onchange = async () => { if (x === act && act.value === "project" && cwd && !detect) { try { const r = await callJ("auto_detect", {dir: cwd}); detect = "Linguaggi: " + r.langs.map(([l, c]) => l + " (" + c + " file)").join(", ") + "\nFramework: " + (r.frameworks.join(", ") || "—") + "\nGestori di pacchetti: " + (r.managers.join(", ") || "—") + "\nBuild: " + (r.build.join(", ") || "—") + "\nTest: " + (r.tests.join(", ") || "—") + "\nFile principali: " + (r.main.join(", ") || "—") + "\nCartelle: " + (r.dirs.join(", ") || "—") + "\nDipendenze: " + (r.libs.slice(0, 40).join(", ") || "—"); } catch (e) { detect = "(Auto-Detect non riuscito: " + e.message + ")"; } } refresh(); }; });
  const send = async () => {
    const b = build(); if (!b.prompt.trim()) { n.set("Niente da inviare: seleziona del codice o scrivi una richiesta.", true); return; }
    out1.value = "In attesa della risposta…"; out2.value = p2.value ? "In attesa della risposta…" : "";
    const one = (id, box) => callJ("ai_chat", {provider: id, model: (st.providers.find((p) => p.id === id) || {}).model || "", system: b.system, prompt: b.prompt, confirm: "1"}).then((r) => { box.value = r; }, (e) => { box.value = "Errore: " + e.message; });
    await Promise.all([one(p1.value, out1)].concat(p2.value ? [one(p2.value, out2)] : []));
  };
  const cmp = el("div", {style: "display:grid;grid-template-columns:1fr 1fr;gap:8px"}, [el("div", {}, [el("div", {className: "grp", textContent: "Risposta"}), out1, resultBtns(() => out1.value, (t && t.ext) || "md")]), el("div", {}, [el("div", {className: "grp", textContent: "Confronto"}), out2, resultBtns(() => out2.value, (t && t.ext) || "md")])]);
  p2.addEventListener("change", () => { cmp.style.gridTemplateColumns = p2.value ? "1fr 1fr" : "1fr"; cmp.lastChild.hidden = !p2.value; }); cmp.style.gridTemplateColumns = "1fr"; cmp.lastChild.hidden = true;
  refresh();
  dialog("Assistente AI (facoltativo)", [el("div", {className: "row", style: "flex-wrap:wrap;gap:6px"}, [labelOf("Provider ", p1), labelOf("Confronta con ", p2)]), el("div", {className: "row", style: "flex-wrap:wrap;gap:6px"}, [labelOf("Cosa fare ", act), labelOf("Codice ", ctx)]), req,
    el("details", {}, [el("summary", {textContent: "Cosa verrà inviato (anteprima esatta)"}), preview]), n,
    el("div", {className: "row"}, [el("button", {className: "btn primary", textContent: "Invia", onclick: send})]), cmp,
    el("div", {className: "note", textContent: "Le risposte dell'AI possono contenere errori: controllale. Il codice proposto non viene mai eseguito da solo: lo inserisci tu, se vuoi, e lo provi con Esegui. KlyvCode funziona tutto anche senza AI."})],
    [{label: "Chiudi", value: null}], {huge: true, noEnter: true});
}
function aiPaletteCmds() {
  return [["ai", "AI (facoltativa): assistente…", "", () => aiAssistant()], ["aiexplain", "AI (facoltativa): spiega il codice selezionato", "", () => aiAssistant("explain")], ["aiset", "AI (facoltativa): impostazioni e provider…", "", () => settingsDialog("ai")]];
}
