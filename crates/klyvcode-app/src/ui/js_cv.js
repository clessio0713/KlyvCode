/* ===================== KlyvCode Computer Vision Studio (modulo dell'Hub, si spegne da Hub → Moduli) =====================
   Le operazioni girano con OpenCV per Python (cvstudio.rs + cvstudio/ops.py): ogni risultato è un file NUOVO,
   l'originale non cambia mai. Niente riconoscimento di persone, volti o targhe. */
const CV_IMG = /\.(png|jpe?g|bmp|webp|tiff?)$/i, CV_VID = /\.(mp4|avi|mov|mkv|webm)$/i;
async function cvFiles(re) {
  if (!cwd) return [];
  try { return (await call("ls", {dir: cwd})).split("\n").slice(2).filter((l) => l.startsWith("f\t") && re.test(l)).map((l) => join(cwd, l.slice(2))); } catch (e) { return []; }
}
function cvPicker(re, label) {
  const s = el("select", {style: "min-width:260px"}), refresh = async () => {
    const fs = await cvFiles(re); s.textContent = "";
    if (!fs.length) s.appendChild(el("option", {value: "", textContent: cwd ? "Nessun file adatto nella cartella di lavoro" : "Scegli prima una cartella di lavoro"}));
    fs.forEach((f) => s.appendChild(el("option", {value: f, textContent: baseName(f)})));
  };
  refresh(); s.refresh = refresh;
  return [s, el("label", {}, [label + " ", s, el("button", {className: "btn sm", textContent: "↻", title: "Aggiorna l'elenco", onclick: refresh})])];
}
function cvUI(b) {
  const n = errNote(), out = el("div"), st = el("div", {className: "note"});
  const check = async () => {
    st.textContent = "Controllo di OpenCV…";
    try {
      const r = await callJ("cv_check", {});
      st.textContent = "Python " + r.python + " · OpenCV " + r.opencv + " · NumPy " + r.numpy + (r.aruco ? " · realtà aumentata (aruco) disponibile" : " · manca il modulo aruco: per la realtà aumentata installa opencv-contrib-python");
    } catch (e) {
      st.textContent = ""; st.append(el("span", {textContent: e.message + " "}), el("button", {className: "btn sm primary", textContent: "Installa OpenCV…", onclick: cvInstall}));
    }
  };
  const tabs = el("div", {className: "row", style: "gap:4px;margin:6px 0"}), body = el("div");
  const show = (k) => { body.textContent = ""; out.textContent = ""; n.set(""); [...tabs.children].forEach((x) => x.classList.toggle("primary", x.dataset.k === k)); ({img: cvImgUI, vid: cvVidUI, ex: cvExUI})[k](body, n, out); };
  [["img", "Immagini"], ["vid", "Video"], ["ex", "Esempi"]].forEach(([k, t]) => { const x = el("button", {className: "btn sm", textContent: t, onclick: () => show(k)}); x.dataset.k = k; tabs.appendChild(x); });
  b.append(el("div", {className: "note", textContent: "Elaborazione di immagini e video con OpenCV. Ogni risultato è un file nuovo nella cartella di lavoro: l'originale non cambia mai."}), st, tabs, body, n, out);
  check(); show("img");
}
async function cvInstall() {
  let cmd; try { cmd = (await callJ("cv_install_cmd", {})).cmd; } catch (e) { toast(e.message); return; }
  if (!cwd) { toast("Scegli prima una cartella di lavoro."); return; }
  if (!(await confirmBox("Installare OpenCV?", "Viene eseguito il comando ufficiale di pip (serve internet):\n\n" + cmd + "\n\nAlla fine riapri «Computer Vision Studio» per verificare l'installazione.", "Installa"))) return;
  try { addProc(await callJ("task_start", {dir: cwd, cmd, name: "Installa OpenCV", confirm: "1", secs: "0"})); } catch (e) { showMsg(e.message); }
}
function cvShow(out, r) {
  out.textContent = "";
  if (r.preview) out.appendChild(el("img", {src: "data:image/jpeg;base64," + r.preview, alt: "Anteprima del risultato", style: "max-width:100%;max-height:46vh;border:1px solid var(--line);border-radius:6px;display:block;margin:6px 0"}));
  const rows = [];
  if (r.out) rows.push(["File creato", r.out]);
  if (r.w) rows.push(["Dimensioni", r.w + " × " + r.h + " pixel"]);
  Object.entries(r.extra || {}).forEach(([k, v]) => rows.push([k.replace(/_/g, " "), Array.isArray(v) ? (v.length > 12 ? v.slice(0, 12).join(", ") + " …" : v.join(", ")) || "—" : String(v)]));
  [["fps", "Fotogrammi al secondo"], ["frames", "Fotogrammi"], ["secs", "Durata (s)"], ["channels", "Canali"]].forEach(([k, t]) => { if (r[k] != null) rows.push([t, String(r[k])]); });
  if (r.segments) rows.push(["Movimento", r.segments.length ? r.segments.map((s) => s.from + "–" + s.to + " s").join(", ") : "nessun movimento rilevato"]);
  out.appendChild(kvTable(rows));
}
async function cvRun(n, out, params) {
  n.set("Elaborazione con OpenCV…");
  try { const r = await callJ("cv_op", Object.assign({out_dir: cwd || ""}, params)); n.set("Fatto."); cvShow(out, r); } catch (e) { n.set(e.message, true); }
}
const cvRow = (...xs) => el("div", {className: "row", style: "gap:6px;flex-wrap:wrap;align-items:center;margin:4px 0"}, xs);
function cvImgUI(b, n, out) {
  const [src, srcL] = cvPicker(CV_IMG, "Immagine"), [src2, src2L] = cvPicker(CV_IMG, "Seconda immagine (confronto)");
  const num = (v) => el("input", {type: "number", value: v, style: "width:70px"});
  const scale = num("0.5"), deg = num("90"), bright = num("20"), contrast = num("1.2"), k = num("9"), t1 = num("80"), t2 = num("160");
  const cx = num("0"), cy = num("0"), cw = num("200"), ch = num("200"), fmt = el("select", {}, ["png", "jpg", "webp", "bmp", "tif"].map((f) => el("option", {value: f, textContent: f.toUpperCase()})));
  const go = (op, p) => { if (!src.value) { n.set("Scegli un'immagine nella cartella di lavoro.", true); return; } cvRun(n, out, {op, path: src.value, path2: src2.value, params: JSON.stringify(p || {})}); };
  const btn = (t, f) => el("button", {className: "btn sm", textContent: t, onclick: f});
  b.append(cvRow(srcL), cvRow(btn("Informazioni", () => go("info")), btn("Grigi", () => go("gray")), btn("Nitidezza", () => go("sharpen")), btn("Soglia (Otsu)", () => go("threshold")), btn("Istogramma", () => go("histogram")), btn("Specchio", () => go("flip", {mode: 1}))),
    cvRow(labelOf("Scala ", scale), btn("Ridimensiona", () => go("resize", {scale: +scale.value})), labelOf("Gradi ", deg), btn("Ruota", () => go("rotate", {deg: +deg.value}))),
    cvRow(labelOf("Luminosità ", bright), labelOf("Contrasto ", contrast), btn("Applica", () => go("bright", {brightness: +bright.value, contrast: +contrast.value})), labelOf("Sfocatura ", k), btn("Sfoca", () => go("blur", {k: +k.value}))),
    cvRow(labelOf("Soglie ", t1), t2, btn("Bordi (Canny)", () => go("edges", {t1: +t1.value, t2: +t2.value})), btn("Contorni", () => go("contours")), btn("Forme geometriche", () => go("shapes")), btn("Marker AR", () => go("markers"))),
    cvRow(labelOf("x ", cx), labelOf("y ", cy), labelOf("larghezza ", cw), labelOf("altezza ", ch), btn("Ritaglia", () => go("crop", {x: +cx.value, y: +cy.value, w: +cw.value, h: +ch.value}))),
    cvRow(labelOf("Formato ", fmt), btn("Converti", () => go("convert", {format: fmt.value}))),
    cvRow(src2L, btn("Confronta", () => { if (!src2.value) { n.set("Scegli la seconda immagine.", true); return; } go("compare"); })));
}
function cvVidUI(b, n, out) {
  const [src, srcL] = cvPicker(CV_VID, "Video"), filt = el("select", {}, [["gray", "grigi"], ["edges", "bordi"], ["blur", "sfocato"]].map(([v, t]) => el("option", {value: v, textContent: t})));
  const go = (op, p) => { if (!src.value) { n.set("Scegli un video nella cartella di lavoro.", true); return; } cvRun(n, out, {op, path: src.value, params: JSON.stringify(p || {})}); };
  b.append(cvRow(srcL), cvRow(el("button", {className: "btn sm", textContent: "Informazioni", onclick: () => go("video_info")}), el("button", {className: "btn sm", textContent: "Rileva il movimento", onclick: () => go("video_motion")}), labelOf("Filtro ", filt), el("button", {className: "btn sm", textContent: "Esporta video filtrato (MP4)", onclick: () => go("video_export", {filter: filt.value})})),
    el("div", {className: "note", textContent: "Per la webcam usa l'esempio «Webcam in tempo reale» (scheda Esempi): apre una finestra con l'immagine dal vivo."}));
}
async function cvExUI(b, n) {
  let list; try { list = await callJ("cv_examples", {}); } catch (e) { n.set(e.message, true); return; }
  [...new Set(list.map((x) => x.category))].forEach((c) => {
    b.appendChild(el("div", {className: "grp", textContent: c}));
    list.filter((x) => x.category === c).forEach((x) => b.appendChild(el("div", {style: "border:1px solid var(--line);border-radius:6px;padding:6px 8px;margin:4px 0"}, [
      el("b", {textContent: x.title}), el("span", {className: "note", textContent: "  " + x.language + " · " + x.file}),
      el("div", {textContent: x.desc}), el("div", {className: "note", textContent: "Dipendenze: " + x.deps + " · Risultato atteso: " + x.expected}),
      el("button", {className: "btn sm", textContent: "Crea nella cartella di lavoro e apri", onclick: async () => {
        if (!cwd) { n.set("Scegli prima una cartella di lavoro.", true); return; }
        try { const r = await callJ("cv_example_write", {id: x.id, dir: cwd}); await openFile(r.path); n.set("Creato «" + baseName(r.path) + "»: premi F5 per eseguirlo; i risultati vanno nella cartella «risultati»."); } catch (e) { n.set(e.message, true); }
      }})])));
  });
}
hubModule({id: "cv", name: "Computer Vision Studio", cat: "Computer Vision", version: "1.0",
  desc: "Immagini e video con OpenCV: filtri, bordi, contorni e forme, istogrammi, confronto, movimento; esempi di realtà aumentata con marker e visione 3D",
  deps: ["Python", "OpenCV per Python (opencv-contrib-python), installabile da qui"], perms: ["legge i file che scegli e crea file nuovi nella cartella di lavoro"], ui: cvUI,
  test: async () => { const r = await callJ("cv_examples", {}); if (!r.length) throw new Error("catalogo vuoto"); await callJ("cv_check", {}); return true; }});
