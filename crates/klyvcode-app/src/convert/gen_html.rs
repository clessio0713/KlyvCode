//! Generatore HTML: il programma diventa una pagina web che si apre con doppio clic nel
//! browser. Il codice è quello del generatore JavaScript (`gen_js`); cambiano solo
//! l'uscita (print scrive nel riquadro della pagina) e input() (una finestra del browser
//! chiede il valore). Gli errori non gestiti compaiono in rosso nella pagina.

/// input() nel browser: chiede con una finestra; la risposta resta visibile nella pagina
const BROWSER_INPUT: &str = "// input() di Python nella pagina: chiede il valore con una finestra del browser\nfunction __input(prompt = \"\") {\n  if (prompt) __w(String(prompt));\n  const r = window.prompt(String(prompt));\n  if (r === null) throw new PyError(\"EOFError\", \"EOF when reading a line\");\n  __w(r + \"\\n\", \"in\");\n  return r;\n}";

/// collegamento tra il programma e la pagina (console, process, require come in Node.js)
const SHIM: &str = "// ---- collegamento con la pagina (aggiunto da KlyvCode): print scrive nel riquadro ----\nconst __outEl = document.getElementById(\"out\");\nfunction __w(s, cls) {\n  const sp = document.createElement(\"span\");\n  if (cls) sp.className = cls;\n  sp.textContent = s;\n  __outEl.appendChild(sp);\n}\nconst console = { log: (...a) => __w(a.join(\" \") + \"\\n\"), error: (...a) => __w(a.join(\" \") + \"\\n\", \"err\") };\nclass __Exit extends Error { constructor(c) { super(\"exit\"); this.code = c; } }\nconst process = { stdout: { write: (s) => { __w(String(s)); return true; } }, exit: (c) => { throw new __Exit(c); } };\nconst module = {};\nconst require = { main: module };";

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Pagina completa da codice JavaScript prodotto da `gen_js` (per Node.js).
pub fn page(js: &str, title: &str) -> String {
    let node_input = super::gen_js::helper_code("__input").0;
    let mut code = js.replace(node_input, BROWSER_INPUT);
    if let Some(rest) = code.strip_prefix("\"use strict\";\n") {
        code = rest.to_string();
    }
    // «</script» dentro una stringa chiuderebbe lo script della pagina
    let code = code.replace("</", "<\\/");
    let ind = |s: &str| {
        s.lines()
            .map(|l| {
                if l.is_empty() {
                    String::new()
                } else {
                    format!("  {l}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let t = esc_html(title);
    format!(
        "<!DOCTYPE html>\n<html lang=\"it\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{t}</title>\n<style>\n  body {{ font-family: system-ui, sans-serif; margin: 24px; background: #f6f7f9; color: #1d2330; }}\n  h1 {{ font-size: 20px; }}\n  #out {{ background: #fff; border: 1px solid #d8dce3; border-radius: 8px; padding: 12px; min-height: 120px; white-space: pre-wrap; font: 14px/1.45 ui-monospace, Consolas, monospace; }}\n  #out .in {{ color: #0b63ce; }}\n  #out .err {{ color: #c62828; }}\n  @media (prefers-color-scheme: dark) {{ body {{ background: #15181e; color: #e4e7ec; }} #out {{ background: #1d2129; border-color: #333a46; }} #out .in {{ color: #6cb4ff; }} #out .err {{ color: #ff7b7b; }} }}\n</style>\n</head>\n<body>\n<h1>{t}</h1>\n<pre id=\"out\"></pre>\n<script>\n\"use strict\";\n{shim}\n// ---- fine del collegamento ----\ntry {{\n{body}\n}} catch (e) {{\n  if (!(e instanceof __Exit)) __w((e && e.pyType ? e.pyType : e && e.name ? e.name : \"Error\") + \": \" + (e && e.message !== undefined ? e.message : String(e)) + \"\\n\", \"err\");\n}}\n</script>\n</body>\n</html>\n",
        shim = SHIM,
        body = ind(&code)
    )
}

/// Il programma JavaScript dentro la pagina (per il controllo della sintassi).
pub fn script_of(page: &str) -> String {
    let a = page.find("<script>\n").map(|i| i + 9).unwrap_or(0);
    let b = page.rfind("</script>").unwrap_or(page.len());
    page[a..b.max(a)].to_string()
}
