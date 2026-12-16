/* ===================== Strumenti per sviluppatori: funzioni pure (Universal Developer Hub) =====================
   Solo calcolo, niente interfaccia e niente rete: ogni funzione è provata dai test di modulo del Hub
   (hubSelfTest) e dai test automatici. Nessun codice copiato da altri siti: sono implementazioni di LoneCode. */

/* ---------- espressioni regolari ---------- */
function rxTest(pattern, flags, text) {
  let re; try { re = new RegExp(pattern, flags.includes("g") ? flags : flags + "g"); } catch (e) { throw new Error("Espressione non valida: " + e.message); }
  const out = []; let m, guard = 0;
  while ((m = re.exec(text)) && guard++ < 5000) {
    const line = text.slice(0, m.index).split("\n").length;
    out.push({index: m.index, line, text: m[0], groups: m.slice(1), named: m.groups ? Object.assign({}, m.groups) : null});
    if (m[0] === "") re.lastIndex++;
    if (!flags.includes("g")) break;
  }
  return out;
}
function rxReplace(pattern, flags, text, repl) {
  let re; try { re = new RegExp(pattern, flags); } catch (e) { throw new Error("Espressione non valida: " + e.message); }
  return text.replace(re, repl);
}

/* ---------- confronto di testi (LCS sulle righe) ---------- */
function textDiff(a, b) {
  const A = a.split("\n"), B = b.split("\n"), n = A.length, m = B.length;
  if (n * m > 4e6) throw new Error("Testi troppo lunghi per il confronto qui (usa Confronta nel pannello in basso).");
  const L = Array.from({length: n + 1}, () => new Uint32Array(m + 1));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) L[i][j] = A[i] === B[j] ? L[i + 1][j + 1] + 1 : Math.max(L[i + 1][j], L[i][j + 1]);
  const out = []; let i = 0, j = 0, add = 0, del = 0;
  while (i < n && j < m) {
    if (A[i] === B[j]) { out.push("  " + A[i]); i++; j++; }
    else if (L[i + 1][j] >= L[i][j + 1]) { out.push("- " + A[i]); i++; del++; }
    else { out.push("+ " + B[j]); j++; add++; }
  }
  while (i < n) { out.push("- " + A[i++]); del++; }
  while (j < m) { out.push("+ " + B[j++]); add++; }
  return {text: out.join("\n"), add, del, same: add === 0 && del === 0};
}

/* ---------- JSON: schema, differenze, JSONPath ---------- */
function jsonType(v) { return v === null ? "null" : Array.isArray(v) ? "array" : Number.isInteger(v) ? "integer" : typeof v; }
function jsonSchemaOf(v) {
  const t = jsonType(v);
  if (t === "object") {
    const props = {}; Object.keys(v).forEach((k) => { props[k] = jsonSchemaOf(v[k]); });
    return {type: "object", properties: props, required: Object.keys(v)};
  }
  if (t === "array") {
    if (!v.length) return {type: "array", items: {}};
    const items = v.map(jsonSchemaOf), types = [...new Set(items.map((s) => JSON.stringify(s)))];
    if (types.length === 1) return {type: "array", items: items[0]};
    if (items.every((s) => s.type === "object")) {
      const props = {}, keys = new Set(); items.forEach((s) => Object.keys(s.properties).forEach((k) => { keys.add(k); props[k] = props[k] || s.properties[k]; }));
      const required = [...keys].filter((k) => items.every((s) => s.required.includes(k)));
      return {type: "array", items: {type: "object", properties: props, required}};
    }
    return {type: "array", items: {type: [...new Set(items.map((s) => s.type))]}};
  }
  if (t === "number") return {type: "number"};
  return {type: t};
}
function jsonSchema(v) { return Object.assign({$schema: "https://json-schema.org/draft/2020-12/schema"}, jsonSchemaOf(v)); }
function jsonDiff(a, b, path, out) {
  path = path || "$"; out = out || [];
  const ta = jsonType(a), tb = jsonType(b);
  if (ta !== tb && !(ta === "integer" && tb === "number") && !(ta === "number" && tb === "integer")) { out.push("~ " + path + ": tipo " + ta + " → " + tb + " (" + JSON.stringify(a) + " → " + JSON.stringify(b) + ")"); return out; }
  if (ta === "object") {
    Object.keys(a).forEach((k) => { const p = path + (/^[A-Za-z_$][\w$]*$/.test(k) ? "." + k : "[" + JSON.stringify(k) + "]"); if (!(k in b)) out.push("- " + p + ": " + JSON.stringify(a[k])); else jsonDiff(a[k], b[k], p, out); });
    Object.keys(b).forEach((k) => { if (!(k in a)) out.push("+ " + path + (/^[A-Za-z_$][\w$]*$/.test(k) ? "." + k : "[" + JSON.stringify(k) + "]") + ": " + JSON.stringify(b[k])); });
  } else if (ta === "array") {
    for (let i = 0; i < Math.max(a.length, b.length); i++) {
      if (i >= b.length) out.push("- " + path + "[" + i + "]: " + JSON.stringify(a[i]));
      else if (i >= a.length) out.push("+ " + path + "[" + i + "]: " + JSON.stringify(b[i]));
      else jsonDiff(a[i], b[i], path + "[" + i + "]", out);
    }
  } else if (a !== b) out.push("~ " + path + ": " + JSON.stringify(a) + " → " + JSON.stringify(b));
  return out;
}
/* JSONPath (sottoinsieme documentato): $ . .. * [n] [-n] [a,b] [start:end:step] ['nome'] [?(@.campo op valore)] */
function jsonPathTokens(expr) {
  expr = expr.trim(); if (!expr.startsWith("$")) throw new Error("Un JSONPath comincia con $");
  const toks = []; let i = 1;
  while (i < expr.length) {
    if (expr.startsWith("..", i)) { i += 2; const m = /^(\*|[A-Za-z_$][\w$-]*)/.exec(expr.slice(i)); if (m) { toks.push({deep: m[1]}); i += m[1].length; } else toks.push({deep: null}); }
    else if (expr[i] === ".") { i++; const m = /^(\*|[A-Za-z_$][\w$-]*)/.exec(expr.slice(i)); if (!m) throw new Error("Nome atteso dopo «.» (posizione " + i + ")"); toks.push(m[1] === "*" ? {all: true} : {key: m[1]}); i += m[1].length; }
    else if (expr[i] === "[") {
      let depth = 0, j = i, q = null;
      for (; j < expr.length; j++) { const c = expr[j]; if (q) { if (c === "\\") j++; else if (c === q) q = null; } else if (c === "'" || c === '"') q = c; else if (c === "[") depth++; else if (c === "]" && --depth === 0) break; }
      if (j >= expr.length) throw new Error("Parentesi [ non chiusa");
      const inner = expr.slice(i + 1, j).trim(); i = j + 1;
      if (inner === "*") toks.push({all: true});
      else if (/^\?\(.*\)$/.test(inner)) toks.push({filter: inner.slice(2, -1).trim()});
      else if (/^-?\d*:-?\d*(:-?\d+)?$/.test(inner)) { const [s, e, st] = inner.split(":"); toks.push({slice: [s === "" ? null : +s, e === "" || e == null ? null : +e, st ? +st : 1]}); }
      else toks.push({union: inner.split(",").map((x) => { x = x.trim(); if (/^-?\d+$/.test(x)) return +x; const m = /^(['"])(.*)\1$/.exec(x); if (m) return m[2]; throw new Error("Selettore non valido: " + x); })});
    } else throw new Error("Carattere inatteso «" + expr[i] + "» (posizione " + i + ")");
  }
  return toks;
}
function jpFilter(node, f) {
  const m = /^@((?:\.[A-Za-z_$][\w$]*)+)\s*(==|!=|<=|>=|<|>)\s*(.+)$/.exec(f), ex = /^@((?:\.[A-Za-z_$][\w$]*)+)$/.exec(f);
  const get = (p) => p.split(".").slice(1).reduce((v, k) => (v != null && typeof v === "object" ? v[k] : undefined), node);
  if (ex) return get(ex[1]) !== undefined;
  if (!m) throw new Error("Filtro non supportato: " + f + " (es. ?(@.prezzo < 10) oppure ?(@.nome == 'Ada'))");
  const v = get(m[1]); let w = m[3].trim(); const q = /^(['"])(.*)\1$/.exec(w);
  w = q ? q[2] : w === "true" ? true : w === "false" ? false : w === "null" ? null : Number(w);
  return {"==": v === w, "!=": v !== w, "<": v < w, ">": v > w, "<=": v <= w, ">=": v >= w}[m[2]];
}
function jsonPath(obj, expr) {
  let cur = [obj];
  const kids = (v) => (Array.isArray(v) ? v : v && typeof v === "object" ? Object.values(v) : []);
  const desc = (v, acc) => { acc.push(v); kids(v).forEach((k) => desc(k, acc)); return acc; };
  for (const t of jsonPathTokens(expr)) {
    const next = [];
    for (const v of cur) {
      if (t.key !== undefined) { if (v && typeof v === "object" && !Array.isArray(v) && t.key in v) next.push(v[t.key]); }
      else if (t.all) next.push(...kids(v));
      else if (t.deep !== undefined) desc(v, []).forEach((d) => { if (t.deep === null || t.deep === "*") next.push(...kids(d)); else if (d && typeof d === "object" && !Array.isArray(d) && t.deep in d) next.push(d[t.deep]); });
      else if (t.union) t.union.forEach((k) => { if (Array.isArray(v) && typeof k === "number") { const i = k < 0 ? v.length + k : k; if (i >= 0 && i < v.length) next.push(v[i]); } else if (v && typeof v === "object" && typeof k === "string" && k in v) next.push(v[k]); });
      else if (t.slice && Array.isArray(v)) { const n = v.length, [s0, e0, st] = t.slice; if (st <= 0) throw new Error("Passo dello slice deve essere positivo"); const s = s0 == null ? 0 : s0 < 0 ? Math.max(0, n + s0) : Math.min(s0, n), e = e0 == null ? n : e0 < 0 ? Math.max(0, n + e0) : Math.min(e0, n); for (let i = s; i < e; i += st) next.push(v[i]); }
      else if (t.filter) kids(v).forEach((k) => { if (jpFilter(k, t.filter)) next.push(k); });
    }
    cur = next;
  }
  return cur;
}

/* ---------- YAML (sottoinsieme comune, documentato) ---------- */
function yamlScalar(s, line) {
  s = s.trim();
  if (s === "" || s === "~" || s === "null" || s === "Null" || s === "NULL") return null;
  if (/^(true|True|TRUE|yes|Yes)$/.test(s)) return /^y/i.test(s) ? s : true;
  if (/^(false|False|FALSE)$/.test(s)) return false;
  if (/^[-+]?\d+$/.test(s) && !/^[-+]?0\d/.test(s)) return parseInt(s, 10);
  if (/^0x[0-9a-fA-F]+$/.test(s)) return parseInt(s, 16);
  if (/^[-+]?(\d+\.\d*|\.\d+|\d+)([eE][-+]?\d+)?$/.test(s)) return parseFloat(s);
  if (/^[-+]?\.inf$/i.test(s)) return s[0] === "-" ? -Infinity : Infinity;
  if (/^\.nan$/i.test(s)) return NaN;
  if (s[0] === '"') { try { return JSON.parse(s); } catch (e) { throw new Error("riga " + line + ": stringa tra virgolette non valida"); } }
  if (s[0] === "'") { if (!/'$/.test(s) || s.length < 2) throw new Error("riga " + line + ": apice non chiuso"); return s.slice(1, -1).replace(/''/g, "'"); }
  if (s[0] === "[" || s[0] === "{") return yamlFlow(s, line);
  if (/^[&*!]/.test(s)) throw new Error("riga " + line + ": ancore, alias e tag (&, *, !) non sono supportati da questo strumento");
  return s;
}
function yamlFlow(s, line) {
  let i = 0;
  const ws = () => { while (i < s.length && /\s/.test(s[i])) i++; };
  const val = () => {
    ws();
    if (s[i] === "[") { i++; const a = []; ws(); if (s[i] === "]") { i++; return a; } for (;;) { a.push(val()); ws(); if (s[i] === ",") { i++; continue; } if (s[i] === "]") { i++; return a; } throw new Error("riga " + line + ": atteso , o ] nella lista"); } }
    if (s[i] === "{") { i++; const o = {}; ws(); if (s[i] === "}") { i++; return o; } for (;;) { ws(); const k = atom(":"); ws(); if (s[i] !== ":") throw new Error("riga " + line + ": atteso «:» nella mappa"); i++; o[String(k)] = val(); ws(); if (s[i] === ",") { i++; continue; } if (s[i] === "}") { i++; return o; } throw new Error("riga " + line + ": atteso , o } nella mappa"); } }
    return atom(",]}");
  };
  const atom = (stop) => {
    ws(); if (s[i] === '"' || s[i] === "'") { const q = s[i]; let j = i + 1; while (j < s.length && s[j] !== q) { if (s[j] === "\\" && q === '"') j++; j++; } const r = yamlScalar(s.slice(i, j + 1), line); i = j + 1; return r; }
    let j = i; while (j < s.length && !stop.includes(s[j]) && !(stop === ":" && s[j] === ":")) j++;
    const r = yamlScalar(s.slice(i, j), line); i = j; return r;
  };
  const v = val(); ws(); if (i < s.length) throw new Error("riga " + line + ": testo in più dopo la parentesi");
  return v;
}
function yamlStripComment(l) {
  let q = null;
  for (let i = 0; i < l.length; i++) { const c = l[i]; if (q) { if (c === "\\" && q === '"') i++; else if (c === q) q = null; } else if (c === '"' || c === "'") { if (i === 0 || /[\s:\-[{,]/.test(l[i - 1])) q = c; } else if (c === "#" && (i === 0 || /\s/.test(l[i - 1]))) return l.slice(0, i); }
  return l;
}
function yamlParse(text) {
  const raw = text.replace(/\r\n?/g, "\n").replace(/^\uFEFF/, "").split("\n");
  if (raw.some((l) => /^\t/.test(l))) throw new Error("YAML non accetta le tabulazioni per il rientro: usa gli spazi");
  const lines = []; let started = false;
  for (let n = 0; n < raw.length; n++) {
    const l = raw[n];
    if (/^---\s*$/.test(l)) { if (started) throw new Error("riga " + (n + 1) + ": più documenti (---) non supportati: uno per volta"); continue; }
    if (/^\.\.\.\s*$/.test(l)) break;
    if (/^%/.test(l)) continue;
    lines.push({n: n + 1, raw: l}); if (l.trim() && !/^\s*#/.test(l)) started = true;
  }
  let p = 0;
  const ind = (l) => l.raw.length - l.raw.trimStart().length;
  const skip = () => { while (p < lines.length && (!lines[p].raw.trim() || /^\s*#/.test(lines[p].raw))) p++; };
  const block = (minIndent, style, parentIndent) => {
    const head = lines[p - 1]; const out = []; let indent = -1;
    while (p < lines.length) {
      const l = lines[p];
      if (!l.raw.trim()) { out.push(""); p++; continue; }
      if (ind(l) <= parentIndent) break;
      if (indent < 0) indent = ind(l);
      if (ind(l) < indent) break;
      out.push(l.raw.slice(indent)); p++;
    }
    while (out.length && out[out.length - 1] === "") out.pop();
    void head; void minIndent;
    return style[0] === "|" ? out.join("\n") + (style.includes("-") ? "" : "\n") : out.join("\n").replace(/([^\n])\n(?=[^\n])/g, "$1 ") + (style.includes("-") ? "" : "\n");
  };
  const node = (indent) => {
    skip(); if (p >= lines.length) return null;
    const l = lines[p], i = ind(l), t = yamlStripComment(l.raw).trim();
    if (i < indent) return null;
    if (t === "-" || t.startsWith("- ")) return seq(i);
    if (/^("[^"]*"|'[^']*'|[^\s#'"[{][^#]*?)\s*:(\s|$)/.test(t) || /^\?\s/.test(t)) return map(i);
    p++;
    let s = t;
    while (p < lines.length && lines[p].raw.trim() && ind(lines[p]) > i - 1 && !/^\s*#/.test(lines[p].raw) && (s[0] === "[" || s[0] === "{") && !/[\]}]\s*$/.test(s)) { s += " " + yamlStripComment(lines[p].raw).trim(); p++; }
    return yamlScalar(s, l.n);
  };
  const afterKey = (rest, i, n) => {
    rest = rest.trim();
    if (rest === "") { skip(); if (p < lines.length && (ind(lines[p]) > i || (ind(lines[p]) === i && /^-( |$)/.test(lines[p].raw.trim())))) return node(ind(lines[p]) > i ? i + 1 : i); return null; }
    if (/^[|>][+-]?\d*$/.test(rest)) return block(i + 1, rest, i);
    let s = rest;
    if ((s[0] === "[" || s[0] === "{") && !/[\]}]$/.test(s)) { while (p < lines.length && !/[\]}]\s*$/.test(s)) { s += " " + yamlStripComment(lines[p].raw).trim(); p++; } }
    else if (s[0] !== '"' && s[0] !== "'") { while (p < lines.length && lines[p].raw.trim() && ind(lines[p]) > i && !/^\s*#/.test(lines[p].raw) && !/:\s|:$/.test(lines[p].raw) && !/^\s*- /.test(lines[p].raw)) { s += " " + lines[p].raw.trim(); p++; } }
    return yamlScalar(s, n);
  };
  const seq = (i) => {
    const a = [];
    for (;;) {
      skip(); if (p >= lines.length) break;
      const l = lines[p], t = yamlStripComment(l.raw).trim();
      if (ind(l) !== i || !(t === "-" || t.startsWith("- "))) { if (ind(l) > i) throw new Error("riga " + l.n + ": rientro inatteso"); break; }
      const rest = t.slice(1).trimStart();
      if (/^("[^"]*"|'[^']*'|[^\s#'"[{][^#]*?)\s*:(\s|$)/.test(rest)) {
        /* mappa che comincia sulla stessa riga del trattino */
        const off = l.raw.indexOf(rest); lines[p] = {n: l.n, raw: " ".repeat(off) + rest}; a.push(map(off));
      } else { p++; a.push(afterKey(rest, i, l.n)); }
    }
    return a;
  };
  const map = (i) => {
    const o = {};
    for (;;) {
      skip(); if (p >= lines.length) break;
      const l = lines[p], t = yamlStripComment(l.raw).trim();
      if (ind(l) < i) break;
      if (ind(l) > i) throw new Error("riga " + l.n + ": rientro inatteso");
      if (t.startsWith("- ") || t === "-") break;
      const m = /^("(?:[^"\\]|\\.)*"|'(?:[^']|'')*'|[^\s#'"[{][^#]*?)\s*:(?:\s+(.*)|$)/.exec(t);
      if (!m) throw new Error("riga " + l.n + ": atteso «chiave: valore»");
      const k = /^["']/.test(m[1]) ? yamlScalar(m[1], l.n) : m[1];
      if (Object.prototype.hasOwnProperty.call(o, String(k))) throw new Error("riga " + l.n + ": chiave «" + k + "» ripetuta");
      p++; o[String(k)] = afterKey(m[2] || "", i, l.n);
    }
    return o;
  };
  skip(); if (p >= lines.length) return null;
  const v = node(0); skip();
  if (p < lines.length) throw new Error("riga " + lines[p].n + ": rientro o struttura non valida");
  return v;
}
function yamlQuote(s) {
  if (s === "" || /^[\s]|[\s]$|^[-?:,[\]{}#&*!|>'"%@`]|: | #|\n/.test(s) || /^(true|false|null|yes|no|on|off|~)$/i.test(s) || !isNaN(Number(s))) return JSON.stringify(s);
  return s;
}
function yamlDump(v, indent) {
  indent = indent || 0; const pad = " ".repeat(indent);
  const scalar = (x) => (x === null || x === undefined ? "null" : typeof x === "string" ? yamlQuote(x) : typeof x === "number" ? (Number.isFinite(x) ? String(x) : isNaN(x) ? ".nan" : x > 0 ? ".inf" : "-.inf") : String(x));
  const isScalar = (x) => x === null || typeof x !== "object" || (Array.isArray(x) ? !x.length : !Object.keys(x).length);
  const empty = (x) => (Array.isArray(x) ? "[]" : "{}");
  if (isScalar(v)) return typeof v === "object" && v !== null ? empty(v) : scalar(v);
  if (Array.isArray(v)) return v.map((x) => pad + "- " + (isScalar(x) ? (typeof x === "object" && x !== null ? empty(x) : scalar(x)) : yamlDump(x, indent + 2).trimStart())).join("\n");
  return Object.keys(v).map((k) => { const x = v[k]; return pad + yamlQuote(k) + ":" + (isScalar(x) ? " " + (typeof x === "object" && x !== null ? empty(x) : scalar(x)) : "\n" + yamlDump(x, Array.isArray(x) ? indent : indent + 2)); }).join("\n");
}

/* ---------- SQL: controllo di base, CSV/JSON → SQL ---------- */
function sqlCheck(src) {
  const issues = []; let depth = 0, q = null, line = 1;
  for (let i = 0; i < src.length; i++) {
    const c = src[i]; if (c === "\n") line++;
    if (q) { if (c === q) { if (src[i + 1] === q) i++; else q = null; } continue; }
    if (c === "-" && src[i + 1] === "-") { while (i < src.length && src[i] !== "\n") i++; line++; continue; }
    if (c === "/" && src[i + 1] === "*") { const j = src.indexOf("*/", i + 2); if (j < 0) { issues.push("riga " + line + ": commento /* non chiuso"); break; } line += src.slice(i, j).split("\n").length - 1; i = j + 1; continue; }
    if (c === "'" || c === '"' || c === "`") { q = c; continue; }
    if (c === "(") depth++; else if (c === ")" && --depth < 0) { issues.push("riga " + line + ": «)» senza «(»"); depth = 0; }
  }
  if (q) issues.push("stringa aperta con " + q + " e mai chiusa");
  if (depth > 0) issues.push(depth + " parentesi «(» non chiuse");
  const stmts = sqlTokens(src).filter((t) => t.k !== "c").map((t) => t.v).join(" ").split(";").map((s) => s.trim()).filter(Boolean);
  stmts.forEach((s, n) => {
    const w = s.split(/\s+/)[0].toLowerCase();
    if (!["select", "insert", "update", "delete", "create", "alter", "drop", "with", "begin", "commit", "rollback", "pragma", "explain", "grant", "revoke", "truncate", "replace", "merge", "use", "set", "show", "describe", "values", "call"].includes(w)) issues.push("istruzione " + (n + 1) + ": comincia con «" + w + "», parola SQL non riconosciuta");
    if (w === "select" && !/\bfrom\b/i.test(s) && /\bwhere\b/i.test(s)) issues.push("istruzione " + (n + 1) + ": WHERE senza FROM");
    if (w === "insert" && !/\binto\b/i.test(s)) issues.push("istruzione " + (n + 1) + ": INSERT senza INTO");
    if (w === "update" && !/\bset\b/i.test(s)) issues.push("istruzione " + (n + 1) + ": UPDATE senza SET");
    if ((w === "update" || w === "delete") && !/\bwhere\b/i.test(s)) issues.push("istruzione " + (n + 1) + ": " + w.toUpperCase() + " senza WHERE cambia TUTTE le righe (attenzione)");
  });
  return {ok: !issues.length, issues, statements: stmts.length};
}
function sqlIdent(s) { const t = String(s).trim() || "colonna"; return /^[A-Za-z_][A-Za-z0-9_]*$/.test(t) ? t : '"' + t.replace(/"/g, '""') + '"'; }
function sqlLit(v) { if (v === null || v === undefined || v === "") return "NULL"; if (typeof v === "boolean") return v ? "TRUE" : "FALSE"; if (typeof v === "number") return Number.isFinite(v) ? String(v) : "NULL"; if (typeof v === "object") v = JSON.stringify(v); return "'" + String(v).replace(/'/g, "''") + "'"; }
function sqlColType(vals) {
  const xs = vals.filter((v) => v !== null && v !== undefined && v !== "");
  if (!xs.length) return "TEXT";
  if (xs.every((v) => typeof v === "boolean" || /^(true|false)$/i.test(String(v)))) return "BOOLEAN";
  if (xs.every((v) => /^-?\d+$/.test(String(v)))) return "INTEGER";
  if (xs.every((v) => /^-?\d+(\.\d+)?([eE][-+]?\d+)?$/.test(String(v)))) return "REAL";
  return "TEXT";
}
function rowsToSql(table, cols, rows) {
  if (!cols.length) throw new Error("Nessuna colonna");
  const types = cols.map((c, i) => sqlColType(rows.map((r) => r[i])));
  const conv = (v, t) => (v === "" || v == null ? null : t === "INTEGER" || t === "REAL" ? Number(v) : t === "BOOLEAN" ? (typeof v === "boolean" ? v : /^true$/i.test(String(v))) : v);
  const t = sqlIdent(table || "tabella");
  return "CREATE TABLE " + t + " (\n" + cols.map((c, i) => "  " + sqlIdent(c) + " " + types[i]).join(",\n") + "\n);\n\n" +
    rows.map((r) => "INSERT INTO " + t + " (" + cols.map(sqlIdent).join(", ") + ") VALUES (" + cols.map((c, i) => sqlLit(conv(r[i], types[i]))).join(", ") + ");").join("\n") + "\n";
}
function csvToSql(text, table) { const rows = csvParse(text); if (rows.length < 2) throw new Error("Servono la riga delle intestazioni e almeno una riga di dati"); return rowsToSql(table, rows[0], rows.slice(1)); }
function jsonToSql(text, table) {
  let v = jsonParse(text); if (!Array.isArray(v)) v = [v];
  if (!v.length || !v.every((x) => x && typeof x === "object" && !Array.isArray(x))) throw new Error("Serve un elenco di oggetti, es. [{\"id\":1,\"nome\":\"Ada\"}]");
  const cols = [...new Set(v.flatMap((o) => Object.keys(o)))];
  return rowsToSql(table, cols, v.map((o) => cols.map((c) => o[c])));
}

/* ---------- cURL ↔ codice ---------- */
function shellWords(s) {
  s = s.replace(/\\\r?\n/g, " ").replace(/\^\r?\n/g, " ");
  const out = []; let cur = null, i = 0;
  while (i < s.length) {
    const c = s[i];
    if (/\s/.test(c)) { if (cur !== null) { out.push(cur); cur = null; } i++; continue; }
    cur = cur || "";
    if (c === "'") { const j = s.indexOf("'", i + 1); if (j < 0) throw new Error("Apice ' non chiuso"); cur += s.slice(i + 1, j); i = j + 1; continue; }
    if (c === '"') { let j = i + 1; while (j < s.length && s[j] !== '"') { if (s[j] === "\\" && j + 1 < s.length) { cur += s[j + 1]; j += 2; continue; } cur += s[j++]; } if (j >= s.length) throw new Error("Virgolette \" non chiuse"); i = j + 1; continue; }
    if (c === "\\" && i + 1 < s.length) { cur += s[i + 1]; i += 2; continue; }
    cur += c; i++;
  }
  if (cur !== null) out.push(cur);
  return out;
}
function curlParse(cmd) {
  const w = shellWords(cmd.trim()); if (!w.length || !/^curl(\.exe)?$/i.test(w[0])) throw new Error("Il comando deve cominciare con curl");
  const r = {method: "", url: "", headers: [], body: "", form: [], user: ""};
  for (let i = 1; i < w.length; i++) {
    const a = w[i], nx = () => { if (i + 1 >= w.length) throw new Error("Manca il valore dopo " + a); return w[++i]; };
    if (a === "-X" || a === "--request") r.method = nx().toUpperCase();
    else if (a === "-H" || a === "--header") { const h = nx(), k = h.indexOf(":"); if (k > 0) r.headers.push([h.slice(0, k).trim(), h.slice(k + 1).trim()]); }
    else if (["-d", "--data", "--data-raw", "--data-binary", "--data-ascii"].includes(a)) r.body = r.body ? r.body + "&" + nx() : nx();
    else if (a === "--data-urlencode") { const v = nx(); const k = v.indexOf("="); const enc = k >= 0 ? v.slice(0, k + 1) + encodeURIComponent(v.slice(k + 1)) : encodeURIComponent(v); r.body = r.body ? r.body + "&" + enc : enc; }
    else if (a === "--json") { r.body = nx(); r.headers.push(["Content-Type", "application/json"], ["Accept", "application/json"]); }
    else if (a === "-F" || a === "--form") r.form.push(nx());
    else if (a === "-u" || a === "--user") r.user = nx();
    else if (a === "-A" || a === "--user-agent") r.headers.push(["User-Agent", nx()]);
    else if (a === "-b" || a === "--cookie") r.headers.push(["Cookie", nx()]);
    else if (a === "-e" || a === "--referer") r.headers.push(["Referer", nx()]);
    else if (a === "--url") r.url = nx();
    else if (a === "-G" || a === "--get") r.method = "GET";
    else if (/^-/.test(a)) { if (["-o", "--output", "-m", "--max-time", "--connect-timeout", "-w", "--write-out", "-x", "--proxy", "--retry"].includes(a)) i++; }
    else if (!r.url) r.url = a;
  }
  if (!r.url) throw new Error("Nessun indirizzo nel comando");
  if (!/^[a-z]+:\/\//i.test(r.url)) r.url = "http://" + r.url;
  if (!r.method) r.method = r.body || r.form.length ? "POST" : "GET";
  if (r.user) r.headers.push(["Authorization", "Basic " + b64enc(r.user)]);
  if (r.body && !r.headers.some(([k]) => /^content-type$/i.test(k)) && !r.form.length) r.headers.push(["Content-Type", "application/x-www-form-urlencoded"]);
  return r;
}
function reqToCode(r, lang) {
  const hs = r.headers || [], body = r.body || "", hasBody = !!body && !["GET", "HEAD"].includes(r.method);
  const isJson = hs.some(([k, v]) => /^content-type$/i.test(k) && /json/i.test(v));
  let parsed = null; if (isJson && body) { try { parsed = JSON.parse(body); } catch (e) { parsed = null; } }
  const js = (o, ind) => JSON.stringify(o, null, 2).replace(/\n/g, "\n" + ind);
  if (lang === "fetch") {
    const opts = ["  method: " + JSON.stringify(r.method)];
    if (hs.length) opts.push("  headers: " + js(Object.fromEntries(hs), "  "));
    if (hasBody) opts.push("  body: " + (parsed !== null ? "JSON.stringify(" + js(parsed, "  ") + ")" : JSON.stringify(body)));
    return "const risposta = await fetch(" + JSON.stringify(r.url) + ", {\n" + opts.join(",\n") + "\n});\nconst dati = await risposta." + (/json/i.test((hs.find(([k]) => /^accept$/i.test(k)) || [])[1] || "") || isJson ? "json" : "text") + "();\nconsole.log(risposta.status, dati);\n";
  }
  if (lang === "axios") {
    const o = {method: r.method.toLowerCase(), url: r.url}; if (hs.length) o.headers = Object.fromEntries(hs); if (hasBody) o.data = parsed !== null ? parsed : body;
    return "import axios from \"axios\";\n\nconst risposta = await axios(" + JSON.stringify(o, null, 2) + ");\nconsole.log(risposta.status, risposta.data);\n";
  }
  if (lang === "python") {
    const lines = ["import requests", "", "risposta = requests.request(", "    " + JSON.stringify(r.method) + ",", "    " + JSON.stringify(r.url) + ","];
    if (hs.length) lines.push("    headers=" + JSON.stringify(Object.fromEntries(hs)) + ",");
    if (hasBody) lines.push(parsed !== null ? "    json=" + JSON.stringify(parsed).replace(/\btrue\b/g, "True").replace(/\bfalse\b/g, "False").replace(/\bnull\b/g, "None") + "," : "    data=" + JSON.stringify(body) + ",");
    lines.push("    timeout=30,", ")", "print(risposta.status_code, risposta.text)");
    return lines.join("\n") + "\n";
  }
  if (lang === "curl") {
    const q = (s) => "'" + String(s).replace(/'/g, "'\\''") + "'";
    return ["curl -X " + r.method + " " + q(r.url)].concat(hs.map(([k, v]) => "  -H " + q(k + ": " + v))).concat(hasBody ? ["  --data-raw " + q(body)] : []).join(" \\\n") + "\n";
  }
  throw new Error("Linguaggio sconosciuto: " + lang);
}

/* ---------- URL ---------- */
function urlParts(s) {
  let u; try { u = new URL(s.trim()); } catch (e) { throw new Error("Indirizzo non valido (deve essere completo, es. https://esempio.it/percorso?x=1)"); }
  const q = []; u.searchParams.forEach((v, k) => q.push([k, v]));
  return {protocollo: u.protocol, utente: u.username, host: u.hostname, porta: u.port, percorso: decodeURIComponent(u.pathname), query: q, frammento: u.hash, origine: u.origin};
}

/* ---------- JWT, hash, HMAC ---------- */
function b64urlDecode(s) { s = s.replace(/-/g, "+").replace(/_/g, "/"); while (s.length % 4) s += "="; const bin = atob(s); return new TextDecoder().decode(Uint8Array.from(bin, (c) => c.charCodeAt(0))); }
function b64urlBytes(s) { s = s.replace(/-/g, "+").replace(/_/g, "/"); while (s.length % 4) s += "="; return Uint8Array.from(atob(s), (c) => c.charCodeAt(0)); }
function jwtDecode(tok) {
  const parts = tok.trim().split(".");
  if (parts.length !== 3) throw new Error("Un JWT ha tre parti separate da punti (intestazione.contenuto.firma)");
  let h, p; try { h = JSON.parse(b64urlDecode(parts[0])); p = JSON.parse(b64urlDecode(parts[1])); } catch (e) { throw new Error("Intestazione o contenuto non sono JSON Base64URL validi"); }
  const now = Date.now() / 1000, info = [];
  ["iat", "nbf", "exp"].forEach((k) => { if (typeof p[k] === "number") info.push(k + ": " + new Date(p[k] * 1000).toISOString()); });
  const expired = typeof p.exp === "number" && p.exp < now, notYet = typeof p.nbf === "number" && p.nbf > now;
  return {header: h, payload: p, signature: parts[2], expired, notYet, info};
}
async function jwtVerifyHmac(tok, secret) {
  const parts = tok.trim().split("."), h = JSON.parse(b64urlDecode(parts[0]));
  const alg = {HS256: "SHA-256", HS384: "SHA-384", HS512: "SHA-512"}[h.alg];
  if (!alg) throw new Error("Verifica possibile solo per HS256/HS384/HS512 (qui: " + h.alg + "): per RS/ES serve la chiave pubblica e un'altra libreria");
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(secret), {name: "HMAC", hash: alg}, false, ["verify"]);
  return crypto.subtle.verify("HMAC", key, b64urlBytes(parts[2]), new TextEncoder().encode(parts[0] + "." + parts[1]));
}
async function hmacHex(algo, key, msg) {
  const k = await crypto.subtle.importKey("raw", new TextEncoder().encode(key), {name: "HMAC", hash: algo}, false, ["sign"]);
  const s = await crypto.subtle.sign("HMAC", k, new TextEncoder().encode(msg));
  return Array.from(new Uint8Array(s), (x) => x.toString(16).padStart(2, "0")).join("");
}
/* MD5 (RFC 1321): solo per confronti e compatibilità, non per la sicurezza */
function md5(str) {
  const b = new TextEncoder().encode(str), n = ((b.length + 8) >>> 6) + 1, w = new Uint32Array(n * 16);
  for (let i = 0; i < b.length; i++) w[i >> 2] |= b[i] << ((i % 4) * 8);
  w[b.length >> 2] |= 0x80 << ((b.length % 4) * 8); w[n * 16 - 2] = (b.length * 8) >>> 0; w[n * 16 - 1] = Math.floor(b.length / 0x20000000);
  const S = [7, 12, 17, 22, 5, 9, 14, 20, 4, 11, 16, 23, 6, 10, 15, 21], K = Array.from({length: 64}, (_, i) => Math.floor(Math.abs(Math.sin(i + 1)) * 4294967296) >>> 0);
  let a0 = 0x67452301, b0 = 0xefcdab89, c0 = 0x98badcfe, d0 = 0x10325476;
  for (let o = 0; o < w.length; o += 16) {
    let A = a0, B = b0, C = c0, D = d0;
    for (let i = 0; i < 64; i++) {
      let F, g; const r = i >> 4;
      if (r === 0) { F = (B & C) | (~B & D); g = i; } else if (r === 1) { F = (D & B) | (~D & C); g = (5 * i + 1) % 16; } else if (r === 2) { F = B ^ C ^ D; g = (3 * i + 5) % 16; } else { F = C ^ (B | ~D); g = (7 * i) % 16; }
      F = (F + A + K[i] + w[o + g]) >>> 0; A = D; D = C; C = B; const s = S[r * 4 + (i % 4)]; B = (B + ((F << s) | (F >>> (32 - s)))) >>> 0;
    }
    a0 = (a0 + A) >>> 0; b0 = (b0 + B) >>> 0; c0 = (c0 + C) >>> 0; d0 = (d0 + D) >>> 0;
  }
  return [a0, b0, c0, d0].map((x) => Array.from({length: 4}, (_, i) => ((x >>> (i * 8)) & 255).toString(16).padStart(2, "0")).join("")).join("");
}

/* ---------- UUID v7, dati di prova ---------- */
function uuid7(ms) {
  const t = BigInt(ms == null ? Date.now() : ms), r = crypto.getRandomValues(new Uint8Array(10)), h = t.toString(16).padStart(12, "0");
  const hex = Array.from(r, (x) => x.toString(16).padStart(2, "0")).join("");
  return h.slice(0, 8) + "-" + h.slice(8, 12) + "-7" + hex.slice(1, 4) + "-" + ((parseInt(hex.slice(4, 6), 16) & 0x3f) | 0x80).toString(16) + hex.slice(6, 8) + "-" + hex.slice(8, 20);
}
function prng(seed) { let s = (seed >>> 0) || 1; return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; }; }
const MOCK = {
  nomi: "Ada Bruno Carla Dario Elena Fabio Giulia Hugo Irene Luca Marta Nico Olga Paolo Rita Sara Tommaso Vera Walter Zoe".split(" "),
  cognomi: "Rossi Bianchi Verdi Russo Ferrari Esposito Romano Colombo Ricci Marino Greco Bruno Gallo Conti Costa Fontana Moretti Barbieri Lombardi Galli".split(" "),
  citta: "Roma Milano Napoli Torino Palermo Genova Bologna Firenze Bari Catania Venezia Verona Messina Padova Trieste Parma Brescia Modena Perugia Cagliari".split(" "),
  parole: "lupo codice rosso argento nodo ponte luce vento mare fiume monte bosco sole luna stella tempo ritmo fuoco seme radice".split(" ")
};
function mockValue(type, rnd, a, b) {
  const pick = (arr) => arr[Math.floor(rnd() * arr.length)], int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
  switch (type) {
    case "nome": return pick(MOCK.nomi);
    case "cognome": return pick(MOCK.cognomi);
    case "nomecompleto": return pick(MOCK.nomi) + " " + pick(MOCK.cognomi);
    case "email": return (pick(MOCK.nomi) + "." + pick(MOCK.cognomi)).toLowerCase() + int(1, 99) + "@esempio.it";
    case "telefono": return "+39 3" + int(10, 99) + " " + int(100, 999) + " " + int(1000, 9999);
    case "citta": return pick(MOCK.citta);
    case "intero": return int(a == null ? 0 : a, b == null ? 100 : b);
    case "decimale": return Math.round(((a == null ? 0 : a) + rnd() * ((b == null ? 100 : b) - (a == null ? 0 : a))) * 100) / 100;
    case "booleano": return rnd() < 0.5;
    case "data": { const d = new Date(Date.UTC(int(1970, 2025), int(0, 11), int(1, 28))); return d.toISOString().slice(0, 10); }
    case "uuid": { const h = Array.from({length: 32}, () => Math.floor(rnd() * 16).toString(16)).join(""); return h.slice(0, 8) + "-" + h.slice(8, 12) + "-4" + h.slice(13, 16) + "-" + "89ab"[Math.floor(rnd() * 4)] + h.slice(17, 20) + "-" + h.slice(20); }
    case "parola": return pick(MOCK.parole);
    case "frase": { const n = int(4, 9), w = Array.from({length: n}, () => pick(MOCK.parole)); w[0] = w[0][0].toUpperCase() + w[0].slice(1); return w.join(" ") + "."; }
    case "ip": return [int(1, 223), int(0, 255), int(0, 255), int(1, 254)].join(".");
    case "url": return "https://www." + pick(MOCK.parole) + pick(MOCK.parole) + ".it/" + pick(MOCK.parole);
    case "colore": return "#" + Array.from({length: 3}, () => int(0, 255).toString(16).padStart(2, "0")).join("");
    default: throw new Error("Tipo sconosciuto: " + type + " (tipi: nome, cognome, nomecompleto, email, telefono, citta, intero, decimale, booleano, data, uuid, parola, frase, ip, url, colore)");
  }
}
function mockData(spec, count, seed) {
  const fields = spec.split("\n").map((l) => l.trim()).filter(Boolean).map((l) => {
    const m = /^([A-Za-z_][\w]*)\s*:\s*([a-z]+)(?:\s*\(\s*(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)\s*\))?$/.exec(l);
    if (!m) throw new Error("Riga non valida: «" + l + "» (formato: nome: tipo, oppure eta: intero(18, 90))");
    return {name: m[1], type: m[2], a: m[3] == null ? null : +m[3], b: m[4] == null ? null : +m[4]};
  });
  if (!fields.length) throw new Error("Scrivi almeno un campo");
  const n = Math.max(1, Math.min(10000, count | 0)), rnd = prng(seed == null ? Date.now() : seed);
  return Array.from({length: n}, () => Object.fromEntries(fields.map((f) => [f.name, mockValue(f.type, rnd, f.a, f.b)])));
}

/* ---------- cron ---------- */
const CRON_MON = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"], CRON_DOW = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];
const CRON_MACROS = {"@yearly": "0 0 1 1 *", "@annually": "0 0 1 1 *", "@monthly": "0 0 1 * *", "@weekly": "0 0 * * 0", "@daily": "0 0 * * *", "@midnight": "0 0 * * *", "@hourly": "0 * * * *"};
function cronField(s, lo, hi, names) {
  const set = new Set();
  for (const part of s.split(",")) {
    const m = /^(\*|[\w]+(?:-[\w]+)?)(?:\/(\d+))?$/.exec(part.trim().toLowerCase());
    if (!m) throw new Error("Campo non valido: «" + part + "»");
    const val = (x) => { if (names && names.includes(x)) return names.indexOf(x) + lo; if (!/^\d+$/.test(x)) throw new Error("Valore non valido: «" + x + "»"); const v = +x; if (v < lo || v > hi + (names === CRON_DOW ? 1 : 0)) throw new Error("«" + x + "» fuori dall'intervallo " + lo + "-" + hi); return names === CRON_DOW && v === 7 ? 0 : v; };
    let a = lo, b = hi;
    if (m[1] !== "*") { const r = m[1].split("-"); a = val(r[0]); b = r.length > 1 ? val(r[1]) : m[2] ? hi : a; }
    const step = m[2] ? +m[2] : 1; if (step < 1) throw new Error("Passo non valido");
    for (let v = a; v <= b; v += step) set.add(v);
  }
  return set;
}
function cronParse(expr) {
  let e = expr.trim(); if (CRON_MACROS[e]) e = CRON_MACROS[e];
  const f = e.split(/\s+/);
  if (f.length !== 5) throw new Error("Servono 5 campi: minuto ora giorno-del-mese mese giorno-della-settimana (es. */15 9-17 * * 1-5)");
  return {min: cronField(f[0], 0, 59), hour: cronField(f[1], 0, 23), dom: cronField(f[2], 1, 31), mon: cronField(f[3], 1, 12, CRON_MON), dow: cronField(f[4], 0, 6, CRON_DOW), domStar: f[2] === "*", dowStar: f[4] === "*", src: f};
}
function cronNext(expr, from, count) {
  const c = cronParse(expr), out = [], d = new Date(from || Date.now()); d.setSeconds(0, 0); d.setMinutes(d.getMinutes() + 1);
  for (let guard = 0; out.length < (count || 5) && guard < 600000; guard++) {
    const dayOk = c.domStar && c.dowStar ? true : c.domStar ? c.dow.has(d.getDay()) : c.dowStar ? c.dom.has(d.getDate()) : c.dom.has(d.getDate()) || c.dow.has(d.getDay());
    if (!c.mon.has(d.getMonth() + 1)) { d.setMonth(d.getMonth() + 1, 1); d.setHours(0, 0); continue; }
    if (!dayOk) { d.setDate(d.getDate() + 1); d.setHours(0, 0); continue; }
    if (!c.hour.has(d.getHours())) { d.setHours(d.getHours() + 1, 0); continue; }
    if (!c.min.has(d.getMinutes())) { d.setMinutes(d.getMinutes() + 1); continue; }
    out.push(new Date(d)); d.setMinutes(d.getMinutes() + 1);
  }
  return out;
}
function cronDescribe(expr) {
  const c = cronParse(expr), [mi, ho, dm, mo, dw] = c.src;
  const list = (set, fmt) => [...set].sort((a, b) => a - b).map(fmt).join(", ");
  const giorni = ["domenica", "lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato"], mesi = ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"];
  let t;
  if (mi === "*" && ho === "*") t = "ogni minuto";
  else if (/^\*\/\d+$/.test(mi) && ho === "*") t = "ogni " + mi.slice(2) + " minuti";
  else if (ho === "*") t = "al minuto " + list(c.min, String) + " di ogni ora";
  else if (c.min.size === 1 && c.hour.size <= 6) t = "alle " + list(c.hour, (h) => String(h).padStart(2, "0") + ":" + String([...c.min][0]).padStart(2, "0"));
  else t = "ai minuti " + list(c.min, String) + " delle ore " + list(c.hour, String);
  if (dm !== "*") t += ", il giorno " + list(c.dom, String) + " del mese";
  if (dw !== "*") t += (dm !== "*" ? " oppure" : ",") + " di " + list(c.dow, (d) => giorni[d]);
  if (mo !== "*") t += ", a " + list(c.mon, (m) => mesi[m - 1]);
  return t.charAt(0).toUpperCase() + t.slice(1) + ".";
}

/* ---------- MIME ---------- */
const MIME = {txt: "text/plain", html: "text/html", htm: "text/html", css: "text/css", csv: "text/csv", tsv: "text/tab-separated-values", js: "text/javascript", mjs: "text/javascript", json: "application/json", jsonld: "application/ld+json", xml: "application/xml", yaml: "application/yaml", yml: "application/yaml", toml: "application/toml", md: "text/markdown", ics: "text/calendar", rtf: "application/rtf",
  png: "image/png", jpg: "image/jpeg", jpeg: "image/jpeg", gif: "image/gif", webp: "image/webp", avif: "image/avif", svg: "image/svg+xml", ico: "image/vnd.microsoft.icon", bmp: "image/bmp", tif: "image/tiff", tiff: "image/tiff", heic: "image/heic",
  mp3: "audio/mpeg", wav: "audio/wav", ogg: "audio/ogg", oga: "audio/ogg", flac: "audio/flac", aac: "audio/aac", m4a: "audio/mp4", opus: "audio/opus", weba: "audio/webm", mid: "audio/midi", midi: "audio/midi",
  mp4: "video/mp4", webm: "video/webm", ogv: "video/ogg", mov: "video/quicktime", avi: "video/x-msvideo", mkv: "video/x-matroska", mpeg: "video/mpeg", "3gp": "video/3gpp",
  woff: "font/woff", woff2: "font/woff2", ttf: "font/ttf", otf: "font/otf", eot: "application/vnd.ms-fontobject",
  pdf: "application/pdf", zip: "application/zip", gz: "application/gzip", tar: "application/x-tar", "7z": "application/x-7z-compressed", rar: "application/vnd.rar", bz2: "application/x-bzip2", xz: "application/x-xz",
  doc: "application/msword", docx: "application/vnd.openxmlformats-officedocument.wordprocessingml.document", xls: "application/vnd.ms-excel", xlsx: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", ppt: "application/vnd.ms-powerpoint", pptx: "application/vnd.openxmlformats-officedocument.presentationml.presentation", odt: "application/vnd.oasis.opendocument.text", ods: "application/vnd.oasis.opendocument.spreadsheet", odp: "application/vnd.oasis.opendocument.presentation", epub: "application/epub+zip",
  wasm: "application/wasm", exe: "application/vnd.microsoft.portable-executable", msi: "application/x-msi", jar: "application/java-archive", apk: "application/vnd.android.package-archive", bin: "application/octet-stream", sh: "application/x-sh", php: "application/x-httpd-php", py: "text/x-python", java: "text/x-java-source", c: "text/x-c", cpp: "text/x-c++", rs: "text/x-rust", go: "text/x-go", ts: "application/typescript", sql: "application/sql", graphql: "application/graphql", wsdl: "application/wsdl+xml", webmanifest: "application/manifest+json", map: "application/json"};
function mimeLookup(q) {
  q = q.trim().toLowerCase().replace(/^\*?\./, ""); if (!q) return [];
  if (q.includes("/")) return Object.entries(MIME).filter(([, m]) => m.includes(q)).map(([e, m]) => [e, m]);
  return Object.entries(MIME).filter(([e]) => e === q || e.startsWith(q)).map(([e, m]) => [e, m]);
}

/* ---------- colori e contrasto (WCAG 2.x) ---------- */
function colorParse(s) {
  s = s.trim().toLowerCase();
  let m = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/.exec(s);
  if (m) { let h = m[1]; if (h.length === 3) h = h.split("").map((c) => c + c).join(""); return [0, 2, 4].map((i) => parseInt(h.slice(i, i + 2), 16)); }
  m = /^rgba?\(\s*(\d+)\s*[, ]\s*(\d+)\s*[, ]\s*(\d+)/.exec(s); if (m) { const v = m.slice(1, 4).map(Number); if (v.some((x) => x > 255)) throw new Error("RGB va da 0 a 255"); return v; }
  m = /^hsla?\(\s*(-?\d+(?:\.\d+)?)\s*[, ]\s*(\d+(?:\.\d+)?)%\s*[, ]\s*(\d+(?:\.\d+)?)%/.exec(s); if (m) return hslToRgb(+m[1], +m[2], +m[3]);
  throw new Error("Colore non riconosciuto: usa #rrggbb, #rgb, rgb(r, g, b) o hsl(h, s%, l%)");
}
function hslToRgb(h, s, l) { s /= 100; l /= 100; h = ((h % 360) + 360) % 360; const c = (1 - Math.abs(2 * l - 1)) * s, x = c * (1 - Math.abs(((h / 60) % 2) - 1)), m = l - c / 2; const [r, g, b] = h < 60 ? [c, x, 0] : h < 120 ? [x, c, 0] : h < 180 ? [0, c, x] : h < 240 ? [0, x, c] : h < 300 ? [x, 0, c] : [c, 0, x]; return [r, g, b].map((v) => Math.round((v + m) * 255)); }
function rgbToHsl(r, g, b) { r /= 255; g /= 255; b /= 255; const mx = Math.max(r, g, b), mn = Math.min(r, g, b), l = (mx + mn) / 2; let h = 0, s = 0; if (mx !== mn) { const d = mx - mn; s = l > 0.5 ? d / (2 - mx - mn) : d / (mx + mn); h = mx === r ? (g - b) / d + (g < b ? 6 : 0) : mx === g ? (b - r) / d + 2 : (r - g) / d + 4; h *= 60; } return [Math.round(h), Math.round(s * 100), Math.round(l * 100)]; }
function colorFormats(s) {
  const [r, g, b] = colorParse(s), hex = "#" + [r, g, b].map((x) => x.toString(16).padStart(2, "0")).join(""), [h, sl, l] = rgbToHsl(r, g, b);
  const k = 1 - Math.max(r, g, b) / 255, cmyk = k >= 1 ? [0, 0, 0, 100] : [r, g, b].map((x) => Math.round(((1 - x / 255 - k) / (1 - k)) * 100)).concat(Math.round(k * 100));
  return {hex, rgb: "rgb(" + r + ", " + g + ", " + b + ")", hsl: "hsl(" + h + ", " + sl + "%, " + l + "%)", cmyk: "cmyk(" + cmyk.join("%, ") + "%)", rgbArr: [r, g, b]};
}
function relLum([r, g, b]) { const f = (c) => { c /= 255; return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); }; return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b); }
function contrastRatio(a, b) { const la = relLum(colorParse(a)), lb = relLum(colorParse(b)); const r = (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05); return Math.round(r * 100) / 100; }
function contrastGrade(r) { return {aaNormal: r >= 4.5, aaLarge: r >= 3, aaaNormal: r >= 7, aaaLarge: r >= 4.5, ui: r >= 3}; }

/* ---------- minificazione e formattazione (CSS, HTML, JS sicuro) ---------- */
function cssMinify(src) {
  let out = "", i = 0, q = null;
  while (i < src.length) {
    const c = src[i];
    if (q) { out += c; if (c === "\\") { out += src[i + 1] || ""; i += 2; continue; } if (c === q) q = null; i++; continue; }
    if (c === '"' || c === "'") { q = c; out += c; i++; continue; }
    if (c === "/" && src[i + 1] === "*") { const j = src.indexOf("*/", i + 2); i = j < 0 ? src.length : j + 2; continue; }
    if (/\s/.test(c)) { while (i < src.length && /\s/.test(src[i])) i++; if (out && !/[{};:,>~+(]$/.test(out) && i < src.length && !/[{};:,>~+)!]/.test(src[i])) out += " "; continue; }
    out += c; i++;
  }
  return out.replace(/;}/g, "}").trim();
}
function cssFormat(src) {
  const m = cssMinify(src); let out = "", depth = 0, q = null, paren = 0;
  const ind = () => "  ".repeat(depth);
  for (let i = 0; i < m.length; i++) {
    const c = m[i];
    if (q) { out += c; if (c === "\\") { out += m[++i] || ""; continue; } if (c === q) q = null; continue; }
    if (c === '"' || c === "'") { q = c; out += c; continue; }
    if (c === "(") paren++; else if (c === ")") paren = Math.max(0, paren - 1);
    if (c === "{" && !paren) { out = out.trimEnd() + " {\n"; depth++; out += ind(); }
    else if (c === "}" && !paren) { out = out.trimEnd(); if (!/[{};]$/.test(out)) out += ";"; depth = Math.max(0, depth - 1); out += "\n" + ind() + "}\n" + (depth ? ind() : "\n"); }
    else if (c === ";" && !paren) out += ";\n" + ind();
    else out += c;
  }
  return out.split("\n").map((l) => (/;\s*$/.test(l) && !/^\s*@/.test(l) ? l.replace(/^(\s*[-\w]+):(?!\s)/, "$1: ") : l)).join("\n").replace(/\n{3,}/g, "\n\n").trim() + "\n";
}
function htmlMinify(src) {
  const keep = []; let s = src.replace(/<(pre|textarea|script|style)\b[\s\S]*?<\/\1>/gi, (m) => { keep.push(m); return "\u0000" + (keep.length - 1) + "\u0000"; });
  s = s.replace(new RegExp("<" + "!--(?!\\[if)[\\s\\S]*?--" + ">", "g"), "").replace(/\s+/g, " ").replace(/>\s+(?=<|\u0000)/g, ">").replace(/(\u0000\d+\u0000)\s+</g, "$1<").trim();
  return s.replace(/\u0000(\d+)\u0000/g, (_, k) => keep[+k]);
}
/* JavaScript: toglie commenti e spazi a inizio/fine riga e le righe vuote, MA tiene gli a capo
   (così l'inserimento automatico dei punti e virgola resta identico: il programma non cambia) */
function jsSafeMinify(src) {
  let out = "", i = 0, q = null, prevSig = "";
  const regexOk = () => !prevSig || /[(,=:[!&|?{};+\-*%<>~^]$/.test(prevSig) || /\b(return|typeof|case|do|else|in|of|new|delete|void|throw|yield|await)$/.test(prevSig);
  while (i < src.length) {
    const c = src[i];
    if (q) { out += c; if (c === "\\") { out += src[i + 1] || ""; i += 2; continue; } if (c === q && q !== "/") q = null; else if (q === "/" && c === "/") q = null; else if (q === "`" && c === "$" && src[i + 1] === "{") { /* template con espressioni: copiato così com'è */ } i++; continue; }
    if (c === "/" && src[i + 1] === "/") { while (i < src.length && src[i] !== "\n") i++; continue; }
    if (c === "/" && src[i + 1] === "*") { const j = src.indexOf("*/", i + 2); i = j < 0 ? src.length : j + 2; out += " "; continue; }
    if (c === '"' || c === "'" || c === "`") { q = c; out += c; i++; continue; }
    if (c === "/" && regexOk()) { q = "/"; out += c; i++; let cls = false; while (i < src.length) { const d = src[i]; out += d; i++; if (d === "\\") { out += src[i] || ""; i++; continue; } if (d === "[") cls = true; else if (d === "]") cls = false; else if (d === "/" && !cls) break; if (d === "\n") break; } q = null; continue; }
    out += c; if (!/\s/.test(c)) prevSig = (prevSig + c).slice(-12); i++;
  }
  return out.split("\n").map((l) => l.trim()).filter(Boolean).join("\n") + "\n";
}

/* ---------- basi numeriche ---------- */
function baseConvert(s) {
  s = s.trim().replace(/_/g, "").toLowerCase(); let v;
  try {
    if (/^-?0x[0-9a-f]+$/.test(s)) v = BigInt(s.replace("-", "")) * (s[0] === "-" ? -1n : 1n);
    else if (/^-?0b[01]+$/.test(s)) v = BigInt(s.replace("-", "")) * (s[0] === "-" ? -1n : 1n);
    else if (/^-?0o[0-7]+$/.test(s)) v = BigInt(s.replace("-", "")) * (s[0] === "-" ? -1n : 1n);
    else if (/^-?\d+$/.test(s)) v = BigInt(s);
    else throw 0;
  } catch (e) { throw new Error("Numero intero non valido (decimale, 0x esadecimale, 0b binario, 0o ottale)"); }
  const neg = v < 0n, a = neg ? -v : v, sg = neg ? "-" : "";
  return {dec: v.toString(10), hex: sg + "0x" + a.toString(16), bin: sg + "0b" + a.toString(2), oct: sg + "0o" + a.toString(8)};
}

/* ---------- comandi Git, modelli .gitignore ---------- */
const GIT_REF = [
  ["git init", "Crea un repository nella cartella"], ["git clone <url>", "Copia un repository remoto"], ["git status", "Stato dei file (modificati, preparati, nuovi)"],
  ["git add <file>", "Prepara un file per il commit"], ["git add -A", "Prepara tutte le modifiche"], ["git commit -m \"messaggio\"", "Registra le modifiche preparate"],
  ["git commit --amend", "Modifica l'ultimo commit (solo se non è già stato pubblicato)"], ["git log --oneline --graph", "Cronologia compatta con i rami"], ["git diff", "Modifiche non ancora preparate"],
  ["git diff --staged", "Modifiche preparate per il commit"], ["git show <commit>", "Dettagli di un commit"], ["git branch", "Elenco dei rami"], ["git branch <nome>", "Crea un ramo"],
  ["git switch <ramo>", "Passa a un ramo"], ["git switch -c <ramo>", "Crea un ramo e ci passa"], ["git merge <ramo>", "Unisce un ramo in quello attuale"], ["git rebase <ramo>", "Riapplica i tuoi commit sopra un altro ramo (riscrive la storia)"],
  ["git branch -d <ramo>", "Elimina un ramo già unito"], ["git remote -v", "Elenco dei repository remoti"], ["git remote add origin <url>", "Collega un repository remoto"], ["git fetch", "Scarica le novità senza unirle"],
  ["git pull", "Scarica e unisce le novità del ramo"], ["git push", "Pubblica i commit sul remoto"], ["git push -u origin <ramo>", "Pubblica un ramo nuovo e lo collega"], ["git stash", "Mette da parte le modifiche"],
  ["git stash pop", "Riprende le modifiche messe da parte"], ["git restore <file>", "Annulla le modifiche non preparate di un file (perdute!)"], ["git restore --staged <file>", "Toglie un file dalla preparazione"],
  ["git revert <commit>", "Crea un commit che annulla un commit precedente (sicuro)"], ["git reset --soft HEAD~1", "Annulla l'ultimo commit tenendo le modifiche"], ["git reset --hard <commit>", "Riporta tutto a un commit: PERDE le modifiche"],
  ["git tag v1.0", "Etichetta la versione corrente"], ["git push --tags", "Pubblica le etichette"], ["git blame <file>", "Chi ha scritto ogni riga"], ["git cherry-pick <commit>", "Copia un commit nel ramo attuale"],
  ["git clean -n", "Mostra i file non tracciati che verrebbero cancellati"], ["git config --global user.name \"Nome\"", "Imposta il nome per i commit"], ["git config --global user.email \"email\"", "Imposta l'email per i commit"],
  ["git bisect start", "Cerca il commit che ha introdotto un errore"], ["git reflog", "Storia di dove è stato HEAD (per recuperare commit persi)"], ["git log -p <file>", "Cronologia delle modifiche di un file"],
  ["git shortlog -sn", "Numero di commit per autore"], ["git worktree add ../cartella <ramo>", "Un'altra cartella di lavoro sullo stesso repository"], ["git submodule update --init", "Scarica i sottomoduli"]
];
const GITIGNORE = {
  "Python": "__pycache__/\n*.py[cod]\n*.egg-info/\n.venv/\nvenv/\n.env\n.pytest_cache/\n.mypy_cache/\ndist/\nbuild/",
  "Node.js": "node_modules/\nnpm-debug.log*\nyarn-error.log*\n.pnpm-store/\ndist/\n.env\n.env.local\ncoverage/",
  "Rust": "target/\n**/*.rs.bk",
  "Java": "*.class\ntarget/\nbuild/\n.gradle/\n*.jar\n*.war\nout/",
  "C / C++": "*.o\n*.obj\n*.exe\n*.out\n*.a\n*.lib\n*.so\n*.dll\nbuild/\ncmake-build-*/",
  "C# / .NET": "bin/\nobj/\n*.user\n*.suo\n.vs/\n*.nupkg",
  "Go": "*.exe\n*.test\n*.out\nvendor/",
  "PHP": "vendor/\n.env\ncomposer.phar",
  "Ruby": ".bundle/\nvendor/bundle/\nlog/\ntmp/\n*.gem",
  "Visual Studio Code": ".vscode/*\n!.vscode/settings.json\n!.vscode/extensions.json",
  "JetBrains": ".idea/\n*.iml",
  "Windows": "Thumbs.db\nDesktop.ini\n$RECYCLE.BIN/",
  "macOS": ".DS_Store\n.AppleDouble\n._*",
  "Linux": "*~\n.directory",
  "LoneCode": ".lonecode-snapshots/"
};
function gitignoreFor(names) { return names.filter((n) => GITIGNORE[n]).map((n) => "# " + n + "\n" + GITIGNORE[n]).join("\n\n") + "\n"; }

/* ---------- OpenAPI: elenco delle operazioni ---------- */
function openApiOps(text) {
  let spec; try { spec = JSON.parse(text); } catch (e) { try { spec = yamlParse(text); } catch (e2) { throw new Error("Specifica non leggibile: serve JSON o YAML (" + e2.message + ")"); } }
  if (!spec || !spec.paths) throw new Error("Nessuna sezione «paths»: non sembra una specifica OpenAPI/Swagger");
  const base = spec.servers && spec.servers[0] && spec.servers[0].url ? spec.servers[0].url : spec.host ? (spec.schemes && spec.schemes[0] ? spec.schemes[0] : "https") + "://" + spec.host + (spec.basePath || "") : "";
  const ops = [];
  Object.entries(spec.paths).forEach(([p, item]) => Object.entries(item || {}).forEach(([m, op]) => { if (["get", "post", "put", "patch", "delete", "head", "options"].includes(m)) ops.push({method: m.toUpperCase(), path: p, url: base.replace(/\/$/, "") + p, summary: (op && (op.summary || op.operationId)) || ""}); }));
  return {title: (spec.info && spec.info.title) || "API", version: (spec.info && spec.info.version) || "", ops};
}
