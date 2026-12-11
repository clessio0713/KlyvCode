//! Generatore Rust dalla rappresentazione intermedia.
//!
//! Rust ha i tipi fissi: int → i64, float → f64, list → List<T>, dict → Dict<K, V>
//! (condivisi come in Python: dentro c'è un Rc<RefCell<…>>). Le variabili di una funzione
//! si dichiarano tutte all'inizio (in Python valgono in tutta la funzione); quelle del
//! programma sono variabili del thread (thread_local!), lette e scritte con `with`.
//! Le eccezioni viaggiano con panic: try/except diventa catch_unwind su una chiusura e
//! break, continue e return dentro il try passano con un codice. Una famiglia di classi
//! (una classe e le sue sottoclassi) diventa un solo tipo con il nome della classe vera
//! dentro: i metodi scelgono l'implementazione giusta come in Python. Il supporto di
//! Python (rust_rt.rs) è in fondo al file generato.

use super::infer::{Info, EXC};
use super::ir::*;
use super::Options;
use std::collections::BTreeSet;

pub const RUNTIME: &str = include_str!("rust_rt.rs");

const RESERVED: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in",
    "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "Self", "static", "struct", "super", "trait",
    "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do",
    "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "union", "gen", "main",
    "std", "core", "String", "Vec", "Rc", "RefCell", "Option", "Some", "None", "Ok", "Err", "Box", "i64", "f64",
    "bool", "str", "char", "List", "Dict", "DictD", "PyExc", "PyV", "HK", "HashMap", "Any", "r_", "c_", "p_", "f_",
    "drop", "print", "println", "format", "vec", "panic", "Default",
];

pub fn rs_str(s: &str) -> String {
    let mut o = String::from("String::from(\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if (c as u32) < 32 => o.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => o.push(c),
        }
    }
    o.push_str("\")");
    o
}
/// testo fisso &str (per i nomi delle eccezioni e i formati)
fn lit(s: &str) -> String {
    let t = rs_str(s);
    t["String::from(".len()..t.len() - 1].to_string()
}

fn copy_ty(t: &Ty) -> bool {
    matches!(t, Ty::Int | Ty::Float | Ty::Bool)
}

/// try in corso: cicli aperti dentro (break/continue li riguardano) e codici usati
struct Frame {
    loops: usize,
    codes: u8,
}

pub struct Gen<'a> {
    info: &'a Info,
    opt: &'a Options,
    out: Vec<String>,
    ind: usize,
    pub diags: Vec<Diag>,
    pub changes: Vec<String>,
    scope: String,
    class: Option<String>,
    tmp: usize,
    ret: Ty,
    frames: Vec<Frame>,
    cur_exc: Option<String>,
    module_body: Vec<Stmt>,
    renames: Vec<(String, String)>,
    /// variabili locali della funzione in corso (le altre sono del programma)
    locals: Vec<String>,
}

impl<'a> Gen<'a> {
    pub fn new(info: &'a Info, opt: &'a Options) -> Gen<'a> {
        Gen {
            info,
            opt,
            out: Vec::new(),
            ind: 0,
            diags: Vec::new(),
            changes: Vec::new(),
            scope: String::new(),
            class: None,
            tmp: 0,
            ret: Ty::None,
            frames: Vec::new(),
            cur_exc: None,
            module_body: Vec::new(),
            renames: Vec::new(),
            locals: Vec::new(),
        }
    }
    fn line(&mut self, s: impl AsRef<str>) {
        self.out.push(format!("{}{}", "    ".repeat(self.ind), s.as_ref()));
    }
    fn err(&mut self, line: usize, m: impl Into<String>) {
        let d = Diag::err(line, m);
        if !self.diags.contains(&d) {
            self.diags.push(d);
        }
    }
    fn warn(&mut self, line: usize, m: impl Into<String>) {
        let d = Diag::warn(line, m);
        if !self.diags.contains(&d) {
            self.diags.push(d);
        }
    }
    fn change(&mut self, m: impl Into<String>) {
        let m = m.into();
        if !self.changes.contains(&m) {
            self.changes.push(m);
        }
    }
    fn tmpv(&mut self) -> String {
        self.tmp += 1;
        format!("t{}_", self.tmp)
    }
    pub fn id(&mut self, n: &str) -> String {
        if n == "self" && self.class.is_some() {
            return "self".into();
        }
        let mut s = n.to_string();
        if RESERVED.contains(&s.as_str()) || s.starts_with("py_") || s.starts_with("G_") || s.starts_with("get_") || s.starts_with("set_") || s.starts_with("new_") {
            let o = s.clone();
            s = format!("{s}_");
            self.change(format!("«{o}» è una parola riservata di Rust (o del supporto): rinominato «{s}»"));
        }
        s
    }

    // ----------------------------------------------------------- classi

    fn is_exc(&self, c: &str) -> bool {
        EXC.contains(&c) || self.info.classes.get(c).is_some_and(|ci| ci.is_exc)
    }
    fn ancestors(&self, c: &str) -> Vec<String> {
        let mut v = vec![c.to_string()];
        let mut cur = self.info.classes.get(c).and_then(|ci| ci.base.clone());
        while let Some(b) = cur {
            if v.contains(&b) || !self.info.classes.contains_key(&b) {
                break;
            }
            v.push(b.clone());
            cur = self.info.classes.get(&b).and_then(|ci| ci.base.clone());
        }
        v
    }
    fn root(&self, c: &str) -> String {
        self.ancestors(c).last().cloned().unwrap_or_else(|| c.to_string())
    }
    fn has_method(&self, c: &str, m: &str) -> bool {
        self.ancestors(c).iter().any(|k| self.info.classes.get(k).is_some_and(|ci| ci.methods.contains_key(m)))
    }
    /// la classe (fra `c` e le sue basi) che definisce il metodo `m`
    fn impl_of(&self, c: &str, m: &str) -> Option<String> {
        self.ancestors(c).into_iter().find(|k| self.info.classes.get(k).is_some_and(|ci| ci.methods.contains_key(m)))
    }
    /// classi della famiglia di `root`, nell'ordine del programma
    fn family(&self, root: &str) -> Vec<String> {
        self.module_body
            .iter()
            .filter_map(|s| match &s.k {
                S::Class(c) if !self.is_exc(&c.name) && self.root(&c.name) == root => Some(c.name.clone()),
                _ => None,
            })
            .collect()
    }
    fn mname(&mut self, m: &str) -> String {
        match m {
            "__init__" => "init_".into(),
            "__str__" => "str_".into(),
            m => self.id(m),
        }
    }

    pub fn rty(&mut self, t: &Ty, line: usize, what: &str) -> String {
        match t {
            Ty::Int => "i64".into(),
            Ty::Float => "f64".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "String".into(),
            Ty::None => "()".into(),
            Ty::List(e) => format!("List<{}>", self.rty(e, line, what)),
            Ty::Dict(k, v) => {
                if !matches!(**k, Ty::Int | Ty::Str | Ty::Bool | Ty::Float) {
                    self.err(line, format!("{what}: in Rust le chiavi di un dizionario devono essere numeri o testi"));
                }
                format!("Dict<{}, {}>", self.rty(k, line, what), self.rty(v, line, what))
            }
            Ty::Obj(c) => {
                if self.is_exc(c) {
                    "PyExc".into()
                } else {
                    let r = self.root(c);
                    self.id(&r)
                }
            }
            Ty::Unknown => {
                self.err(line, format!("{what}: il tipo non si può stabilire (per esempio una lista sempre vuota): Rust ha bisogno di un tipo; aggiungi un'annotazione come «x: list[int] = []»"));
                "()".into()
            }
            Ty::Mixed => {
                self.err(line, format!("{what}: contiene valori di tipi diversi; in Rust una variabile ha un solo tipo"));
                "()".into()
            }
        }
    }

    // ----------------------------------------------------------- nomi

    fn is_global(&self, n: &str) -> bool {
        if self.renames.iter().any(|x| x.0 == n) {
            return false;
        }
        if !self.scope.is_empty() && self.locals.iter().any(|x| x == n) {
            return false;
        }
        if n == "self" && self.class.is_some() {
            return false;
        }
        self.info.scopes.get("").is_some_and(|s| s.contains_key(n))
            && !self.info.funcs.contains_key(n)
            && !self.info.classes.contains_key(n)
            && !self.info.modules.contains_key(n)
    }
    fn gname(&mut self, n: &str) -> String {
        format!("G_{}", self.id(n))
    }
    /// valore di una variabile (copiato: per liste, dizionari e oggetti si copia solo il riferimento)
    fn name_val(&mut self, n: &str, ty: &Ty) -> String {
        if let Some((_, r)) = self.renames.iter().rev().find(|x| x.0 == n).cloned() {
            return if copy_ty(ty) { r } else { format!("{r}.clone()") };
        }
        if self.is_global(n) {
            let g = self.gname(n);
            return format!("{g}()");
        }
        let id = self.id(n);
        if copy_ty(ty) { id } else { format!("{id}.clone()") }
    }
    /// oggetto di una chiamata di metodo: una variabile locale si usa senza copiarla
    fn recv(&mut self, e: &Expr) -> String {
        if let E::Name(n) = &e.k {
            if let Some((_, r)) = self.renames.iter().rev().find(|x| &x.0 == n).cloned() {
                return r;
            }
            if !self.is_global(n) && !self.info.from_names.contains_key(n) && n != "__name__" {
                return self.id(n);
            }
        }
        let s = self.expr(e);
        format!("({s})")
    }
    fn set_name(&mut self, n: &str, val: String) {
        if self.is_global(n) {
            let g = self.gname(n);
            self.line(format!("{g}_set({val});"));
        } else {
            let id = self.id(n);
            self.line(format!("{id} = {val};"));
        }
    }

    // ----------------------------------------------------------- espressioni

    /// valore passato a una funzione generica: i numeri scritti con il loro tipo
    fn anyv(&mut self, e: &Expr) -> String {
        let s = self.expr(e);
        match e.ty {
            Ty::Int if s.trim_start_matches(['(', '-']).starts_with(|c: char| c.is_ascii_digit()) => format!("({s} as i64)"),
            _ => s,
        }
    }
    fn coerce(&mut self, e: &Expr, want: &Ty) -> String {
        match (&e.k, want) {
            // None dove serve un oggetto: il riferimento vuoto della famiglia
            (E::None, Ty::Obj(c)) if !self.is_exc(c) => {
                let r = self.root(c);
                return format!("{}(None)", self.id(&r));
            }
            (E::List(v) | E::Tuple(v), Ty::List(_)) if v.is_empty() => {
                let t = self.rty(want, e.line, "lista");
                return format!("{}::new(vec![])", t.replacen("List<", "List::<", 1));
            }
            (E::Dict(v), Ty::Dict(..)) if v.is_empty() => {
                let t = self.rty(want, e.line, "dizionario");
                return format!("{}::new()", t.replacen("Dict<", "Dict::<", 1));
            }
            _ => {}
        }
        let s = self.expr(e);
        if *want == Ty::Float && e.ty == Ty::Int {
            return format!("({s} as f64)");
        }
        s
    }
    fn num(&mut self, e: &Expr, float: bool) -> String {
        let s = self.expr(e);
        if float && e.ty == Ty::Int {
            format!("({s} as f64)")
        } else {
            s
        }
    }
    fn truthy(&mut self, e: &Expr) -> String {
        match &e.ty {
            Ty::Bool => self.expr(e),
            Ty::Int => {
                let s = self.expr(e);
                format!("({s} != 0)")
            }
            Ty::Float => {
                let s = self.expr(e);
                format!("({s} != 0.0)")
            }
            Ty::Str => {
                let s = self.recv(e);
                format!("!{s}.is_empty()")
            }
            Ty::List(_) | Ty::Dict(..) => {
                let s = self.recv(e);
                format!("({s}.len() > 0)")
            }
            Ty::Obj(_) => "true".into(),
            _ => {
                self.err(e.line, "condizione su un valore di tipo non noto: non convertibile in Rust");
                "false".into()
            }
        }
    }
    fn py_str(&mut self, e: &Expr) -> String {
        match &e.ty {
            Ty::Str => self.expr(e),
            Ty::Int => {
                let s = self.expr(e);
                format!("({s}).to_string()")
            }
            Ty::Float => {
                let s = self.expr(e);
                format!("py_fstr({s})")
            }
            Ty::Bool => {
                let s = self.expr(e);
                format!("py_bools({s})")
            }
            Ty::None => {
                if !matches!(e.k, E::None) {
                    let s = self.expr(e);
                    self.line(format!("let _ = {s};"));
                }
                "String::from(\"None\")".into()
            }
            Ty::Obj(c) if !self.is_exc(c) && !self.has_method(c, "__str__") => {
                self.warn(e.line, format!("stampare un oggetto «{c}» senza __str__: Python scrive anche il suo indirizzo in memoria, Rust solo il nome della classe"));
                let s = self.recv(e);
                format!("{s}.py_s()")
            }
            _ => {
                let s = self.recv(e);
                format!("{s}.py_s()")
            }
        }
    }
    fn elem_ty(t: &Ty) -> Ty {
        match t {
            Ty::List(e) => (**e).clone(),
            Ty::Str => Ty::Str,
            Ty::Dict(k, _) => (**k).clone(),
            _ => Ty::Unknown,
        }
    }
    /// sorgente di un ciclo o di sorted/list come List<T>
    fn iterable(&mut self, it: &Expr) -> String {
        if let E::Call(f, a, _) = &it.k {
            if matches!(&f.k, E::Name(n) if n == "range") {
                return self.range_call(a);
            }
        }
        match &it.ty {
            Ty::Str => {
                let s = self.recv(it);
                format!("py_chars(&{s})")
            }
            Ty::Dict(..) => {
                let s = self.recv(it);
                format!("{s}.keys()")
            }
            _ => self.expr(it),
        }
    }
    fn range_args(&mut self, a: &[Expr]) -> (String, String, String) {
        let v: Vec<String> = a.iter().map(|x| self.expr(x)).collect();
        match v.len() {
            1 => ("0".into(), v[0].clone(), "1".into()),
            2 => (v[0].clone(), v[1].clone(), "1".into()),
            _ => (v[0].clone(), v[1].clone(), v[2].clone()),
        }
    }
    fn range_call(&mut self, a: &[Expr]) -> String {
        let (x, y, z) = self.range_args(a);
        format!("py_range({x}, {y}, {z})")
    }

    pub fn expr(&mut self, e: &Expr) -> String {
        let line = e.line;
        match &e.k {
            E::Int(n) => n.to_string(),
            E::Float(f) => {
                if f.is_infinite() {
                    if *f > 0.0 { "f64::INFINITY".into() } else { "f64::NEG_INFINITY".into() }
                } else {
                    let s = format!("{f:?}");
                    if s.contains(['.', 'e']) { format!("{s}_f64") } else { format!("{s}.0") }
                }
            }
            E::Str(s) => rs_str(s),
            E::Bool(b) => b.to_string(),
            E::None => {
                self.err(line, "None come valore: in Rust non ancora convertibile (una variabile ha sempre un valore del suo tipo)");
                "()".into()
            }
            E::FStr(parts) => {
                let mut v = Vec::new();
                for p in parts {
                    match p {
                        FPart::Lit(s) => v.push(rs_str(s)),
                        FPart::Expr(x, spec, repr) => {
                            if *repr {
                                let s = self.anyv(x);
                                v.push(format!("({s}).py_r()"));
                            } else if spec.is_empty() {
                                v.push(self.py_str(x));
                            } else {
                                let s = self.anyv(x);
                                v.push(format!("py_fmt(&{s}, {})", lit(spec)));
                            }
                        }
                    }
                }
                if v.is_empty() { "String::new()".into() } else { format!("[{}].concat()", v.join(", ")) }
            }
            E::Name(n) => {
                if n == "__name__" {
                    return rs_str("__main__");
                }
                if let Some((m, x)) = self.info.from_names.get(n).cloned() {
                    return self.lib_attr(&m, &x, line);
                }
                let t = e.ty.clone();
                self.name_val(n, &t)
            }
            E::List(v) | E::Tuple(v) => {
                let et = Self::elem_ty(&e.ty);
                let rt = self.rty(&et, line, "lista");
                let items: Vec<String> = v.iter().map(|x| self.coerce(x, &et)).collect();
                format!("List::<{rt}>::new(vec![{}])", items.join(", "))
            }
            E::Dict(v) => {
                let t = match &e.ty {
                    Ty::Dict(k, val) => (k.clone(), val.clone()),
                    _ => (Box::new(Ty::Unknown), Box::new(Ty::Unknown)),
                };
                let kt = self.rty(&t.0, line, "dizionario");
                let vt = self.rty(&t.1, line, "dizionario");
                let mut s = format!("Dict::<{kt}, {vt}>::new()");
                for (a, b) in v {
                    let k = self.coerce(a, &t.0);
                    let val = self.coerce(b, &t.1);
                    s.push_str(&format!(".with({k}, {val})"));
                }
                s
            }
            E::Bin(op, a, b) => self.bin(*op, a, b, line, &e.ty),
            E::Cmp(a, v) => self.cmp(a, v),
            E::And(a, b) | E::Or(a, b) => {
                let and = matches!(e.k, E::And(..));
                if a.ty == Ty::Bool && b.ty == Ty::Bool {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("({x} {} {y})", if and { "&&" } else { "||" })
                } else {
                    self.err(line, "«and»/«or» tra valori che non sono True/False: in Rust non danno un valore; scrivi la condizione con un confronto");
                    "false".into()
                }
            }
            E::Un(op, a) => match op {
                UnOp::Not => {
                    let s = self.truthy(a);
                    format!("!({s})")
                }
                UnOp::Neg => {
                    let s = self.expr(a);
                    format!("(-{s})")
                }
                UnOp::Pos => self.expr(a),
                UnOp::Inv => {
                    let s = self.expr(a);
                    format!("(!{s})")
                }
            },
            E::IfExp(a, c, b) => {
                let cs = self.truthy(c);
                let x = self.coerce(a, &e.ty);
                let y = self.coerce(b, &e.ty);
                format!("(if {cs} {{ {x} }} else {{ {y} }})")
            }
            E::Attr(o, n) => {
                if let E::Name(m) = &o.k {
                    if let Some(module) = self.info.modules.get(m).cloned() {
                        return self.lib_attr(&module, n, line);
                    }
                }
                if let Ty::Obj(c) = &o.ty {
                    if self.is_exc(c) {
                        self.err(line, format!("attributo «{n}» di un'eccezione: in Rust non ancora convertibile"));
                        return "()".into();
                    }
                }
                let s = self.recv(o);
                let f = self.id(n);
                format!("{s}.get_{f}()")
            }
            E::Index(o, i) => {
                let s = self.recv(o);
                match &o.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        let ks = self.coerce(i, &kk);
                        format!("{s}.get({ks})")
                    }
                    Ty::Str => {
                        let ix = self.expr(i);
                        format!("py_char_at(&{s}, {ix})")
                    }
                    _ => {
                        let ix = self.expr(i);
                        format!("{s}.get({ix})")
                    }
                }
            }
            E::Slice(o, a, b) => {
                let s = self.recv(o);
                let a = a.as_ref().map(|x| self.expr(x)).unwrap_or_else(|| "0".into());
                let b = b.as_ref().map(|x| self.expr(x)).unwrap_or_else(|| "i64::MAX".into());
                if o.ty == Ty::Str {
                    format!("py_str_slice(&{s}, {a}, {b})")
                } else {
                    format!("{s}.slice({a}, {b})")
                }
            }
            E::ListComp(el, var, it, cond) => {
                let src = self.iterable(it);
                let et = self.rty(&el.ty, line, "elemento della lista");
                let vt = Self::elem_ty(&it.ty);
                let vt = if matches!(&it.k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "range")) { Ty::Int } else { vt };
                let _ = self.rty(&vt, line, "variabile della comprensione");
                let v = format!("{}_c", self.id(var));
                self.renames.push((var.clone(), v.clone()));
                let body = self.coerce(el, &el.ty);
                let filt = cond.as_ref().map(|c| self.truthy(c));
                self.renames.pop();
                let add = match filt {
                    Some(c) => format!("if {c} {{ r_c.append({body}); }}"),
                    None => format!("r_c.append({body});"),
                };
                format!("{{ let r_c = List::<{et}>::new(vec![]); for {v} in {src}.snap() {{ {add} }} r_c }}")
            }
            E::Call(f, args, kw) => self.call(f, args, kw, line, &e.ty),
        }
    }

    fn lib_attr(&mut self, m: &str, x: &str, line: usize) -> String {
        match (m, x) {
            ("math", "pi") => "std::f64::consts::PI".into(),
            ("math", "e") => "std::f64::consts::E".into(),
            ("math", "inf") => "f64::INFINITY".into(),
            _ => {
                self.err(line, format!("«{m}.{x}» usato come valore: non convertibile"));
                "()".into()
            }
        }
    }

    fn lib_call(&mut self, m: &str, x: &str, args: &[Expr], line: usize) -> String {
        let f: Vec<String> = args.iter().map(|a| self.num(a, true)).collect();
        let i: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
        let f0 = f.first().cloned().unwrap_or_default();
        let f1 = f.get(1).cloned().unwrap_or_default();
        match (m, x) {
            ("math", "sqrt") => format!("py_sqrt({f0})"),
            ("math", "floor") => format!("(({f0}).floor() as i64)"),
            ("math", "ceil") => format!("(({f0}).ceil() as i64)"),
            ("math", "fabs") => format!("({f0}).abs()"),
            ("math", "pow") => format!("({f0}).powf({f1})"),
            ("math", "hypot") => format!("({f0}).hypot({f1})"),
            ("math", "sin" | "cos" | "tan" | "exp" | "log10") => format!("({f0}).{x}()"),
            ("math", "log") if f.len() == 2 => format!("(py_log({f0}) / py_log({f1}))"),
            ("math", "log") => format!("py_log({f0})"),
            ("math", "gcd") => format!("py_gcd({})", i.join(", ")),
            ("math", "isqrt") => format!("(({f0}).sqrt() as i64)"),
            ("random", "randint") => {
                self.change("random.randint → generatore di numeri casuali nel supporto (numeri diversi da quelli di Python)");
                format!("py_randint({})", i.join(", "))
            }
            ("random", "random") => "py_random()".into(),
            ("random", "choice") => {
                let s = self.recv(&args[0]);
                format!("py_choice(&{s})")
            }
            ("random", "seed") => {
                self.warn(line, "random.seed(): Rust usa un generatore diverso da Python, quindi i numeri casuali sono diversi anche con lo stesso seme");
                format!("py_seed({})", i.join(", "))
            }
            ("sys", "exit") => format!("py_exit({})", if i.is_empty() { "0".into() } else { i[0].clone() }),
            _ => {
                self.err(line, format!("«{m}.{x}»: non convertibile"));
                "()".into()
            }
        }
    }

    fn bin(&mut self, op: BinOp, a: &Expr, b: &Expr, line: usize, ty: &Ty) -> String {
        let ints = matches!((&a.ty, &b.ty), (Ty::Int, Ty::Int));
        let float = *ty == Ty::Float || a.ty == Ty::Float || b.ty == Ty::Float;
        match op {
            BinOp::Add => match (&a.ty, &b.ty) {
                (Ty::List(_), _) => {
                    let x = self.recv(a);
                    let y = self.recv(b);
                    format!("py_concat(&{x}, &{y})")
                }
                (Ty::Str, _) if matches!(b.k, E::Str(_)) => {
                    let x = self.expr(a);
                    let E::Str(t) = &b.k else { unreachable!() };
                    format!("({x} + {})", lit(t))
                }
                (Ty::Str, _) => {
                    let x = self.expr(a);
                    let y = self.recv(b);
                    format!("({x} + &{y})")
                }
                _ => {
                    let x = self.num(a, float);
                    let y = self.num(b, float);
                    format!("({x} + {y})")
                }
            },
            BinOp::Sub => {
                let x = self.num(a, float);
                let y = self.num(b, float);
                format!("({x} - {y})")
            }
            BinOp::Mul => match (&a.ty, &b.ty) {
                (Ty::Str, _) | (_, Ty::Str) => {
                    let (s, n) = if a.ty == Ty::Str { (a, b) } else { (b, a) };
                    let s = self.recv(s);
                    let n = self.expr(n);
                    format!("py_repeat(&{s}, {n})")
                }
                (Ty::List(_), _) | (_, Ty::List(_)) => {
                    let (l, n) = if matches!(a.ty, Ty::List(_)) { (a, b) } else { (b, a) };
                    let l = self.recv(l);
                    let n = self.expr(n);
                    format!("py_repeat_list(&{l}, {n})")
                }
                _ if ints => {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("py_mul({x}, {y})")
                }
                _ => {
                    let x = self.num(a, true);
                    let y = self.num(b, true);
                    format!("({x} * {y})")
                }
            },
            BinOp::Div => {
                let x = self.num(a, true);
                let y = self.num(b, true);
                format!("py_div({x}, {y})")
            }
            BinOp::FloorDiv | BinOp::Mod => {
                let name = if op == BinOp::Mod { "py_mod" } else { "py_floordiv" };
                if ints {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("{name}({x}, {y})")
                } else {
                    let x = self.num(a, true);
                    let y = self.num(b, true);
                    format!("{name}_f({x}, {y})")
                }
            }
            BinOp::Pow => {
                if *ty == Ty::Int {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("py_ipow({x}, {y})")
                } else {
                    let x = self.num(a, true);
                    let y = self.num(b, true);
                    format!("({x}).powf({y})")
                }
            }
            _ => {
                if !ints {
                    self.err(line, "operazione sui bit tra valori che non sono interi: non convertibile");
                }
                let x = self.expr(a);
                let y = self.expr(b);
                let o = match op {
                    BinOp::BitAnd => "&",
                    BinOp::BitOr => "|",
                    BinOp::BitXor => "^",
                    BinOp::Shl => "<<",
                    _ => ">>",
                };
                format!("({x} {o} {y})")
            }
        }
    }

    fn cmp1(&mut self, a: &Expr, op: CmpOp, b: &Expr) -> String {
        let prim = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Bool | Ty::Str);
        let float = a.ty == Ty::Float || b.ty == Ty::Float;
        match op {
            CmpOp::Eq | CmpOp::Ne | CmpOp::Is | CmpOp::IsNot => {
                let neg = matches!(op, CmpOp::Ne | CmpOp::IsNot);
                if matches!(b.k, E::None) || matches!(a.k, E::None) {
                    let x = if matches!(a.k, E::None) { b } else { a };
                    if matches!(&x.ty, Ty::Obj(c) if !self.is_exc(c)) {
                        let s = self.recv(x);
                        return format!("{}{s}.is_none_()", if neg { "!" } else { "" });
                    }
                    self.err(a.line, "confronto con None: in Rust non ancora convertibile");
                    return "false".into();
                }
                if prim(&a.ty) && prim(&b.ty) {
                    let x = self.num(a, float);
                    let y = self.num(b, float);
                    return format!("({x} {} {y})", if neg { "!=" } else { "==" });
                }
                let x = self.anyv(a);
                let y = self.anyv(b);
                format!("{}py_eq(&{x}, &{y})", if neg { "!" } else { "" })
            }
            CmpOp::In | CmpOp::NotIn => {
                let neg = if op == CmpOp::NotIn { "!" } else { "" };
                let ys = self.recv(b);
                match &b.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        let x = self.coerce(a, &kk);
                        format!("{neg}{ys}.has({x})")
                    }
                    Ty::Str => {
                        let x = self.recv(a);
                        format!("{neg}py_contains(&{ys}, &{x})")
                    }
                    _ => {
                        let et = Self::elem_ty(&b.ty);
                        let x = self.coerce(a, &et);
                        format!("{neg}{ys}.contains({x})")
                    }
                }
            }
            _ => {
                let o = match op {
                    CmpOp::Lt => "<",
                    CmpOp::Le => "<=",
                    CmpOp::Gt => ">",
                    _ => ">=",
                };
                if !prim(&a.ty) || !prim(&b.ty) || a.ty == Ty::Bool {
                    self.err(a.line, format!("confronto «{o}» tra {} e {}: non convertibile", a.ty.name(), b.ty.name()));
                }
                let x = self.num(a, float);
                let y = self.num(b, float);
                format!("({x} {o} {y})")
            }
        }
    }

    fn cmp(&mut self, a: &Expr, v: &[(CmpOp, Expr)]) -> String {
        if v.len() == 1 {
            return self.cmp1(a, v[0].0, &v[0].1);
        }
        let mut parts = Vec::new();
        let mut left = a.clone();
        for (op, b) in v {
            if !matches!(b.k, E::Name(_) | E::Int(_) | E::Float(_) | E::Str(_)) {
                self.warn(b.line, "confronto a catena con un'espressione al centro: in Rust viene calcolata due volte");
            }
            parts.push(self.cmp1(&left, *op, b));
            left = b.clone();
        }
        format!("({})", parts.join(" && "))
    }

    fn find_func(&self, class: Option<&str>, name: &str) -> Option<Func> {
        let body = &self.module_body;
        let in_body = |class: Option<&str>| -> Option<Func> {
            for s in body {
                match (&s.k, class) {
                    (S::Def(f), None) if f.name == name => return Some((**f).clone()),
                    (S::Class(c), Some(cn)) if c.name == cn => {
                        if let Some(m) = c.methods.iter().find(|m| m.name == name) {
                            return Some(m.clone());
                        }
                    }
                    _ => {}
                }
            }
            None
        };
        match class {
            None => in_body(None),
            Some(c) => self.ancestors(c).iter().find_map(|k| in_body(Some(k))),
        }
    }

    fn args_for(&mut self, class: Option<&str>, name: &str, args: &[Expr], kw: &[(String, Expr)]) -> String {
        let def = self.find_func(class, name);
        let skip = if class.is_some() { 1 } else { 0 };
        let mut a = Vec::new();
        for (i, x) in args.iter().enumerate() {
            let pt = def.as_ref().and_then(|f| f.ptys.get(i + skip).cloned()).unwrap_or(Ty::Unknown);
            a.push(self.coerce(x, &pt));
        }
        if let Some(f) = &def {
            let params: Vec<_> = f.params.iter().skip(skip).cloned().collect();
            for (i, (p, d, _)) in params.iter().enumerate().skip(a.len()) {
                let pt = f.ptys.get(i + skip).cloned().unwrap_or(Ty::Unknown);
                if let Some((_, v)) = kw.iter().find(|k| &k.0 == p) {
                    let s = self.coerce(v, &pt);
                    a.push(s);
                } else if let Some(d) = d {
                    let s = self.coerce(d, &pt);
                    a.push(s);
                }
            }
        }
        a.join(", ")
    }

    fn exc_new(&mut self, name: &str, args: &[Expr]) -> String {
        let msg = args.first().map(|x| self.py_str(x)).unwrap_or_else(|| "String::new()".into());
        format!("PyExc::new({}, {msg})", lit(name))
    }

    fn call(&mut self, f: &Expr, args: &[Expr], kw: &[(String, Expr)], line: usize, ty: &Ty) -> String {
        if let E::Attr(o, m) = &f.k {
            if let E::Name(mn) = &o.k {
                if let Some(module) = self.info.modules.get(mn).cloned() {
                    return self.lib_call(&module, m, args, line);
                }
            }
            if let E::Call(sf, sa, _) = &o.k {
                if matches!(&sf.k, E::Name(n) if n == "super") && sa.is_empty() {
                    let cls = self.class.clone().unwrap_or_default();
                    let base = self.info.classes.get(&cls).and_then(|c| c.base.clone()).unwrap_or_default();
                    if self.is_exc(&base) {
                        return String::new();
                    }
                    let Some(imp) = self.impl_of(&base, m) else {
                        self.err(line, format!("super().{m}(): la classe base non ha questo metodo"));
                        return "()".into();
                    };
                    let a = self.args_for(Some(&base), m, args, kw);
                    let ci = self.id(&imp);
                    let mm = self.mname(m);
                    return format!("self.{ci}__{mm}({a})");
                }
            }
            if let Ty::Obj(c) = &o.ty {
                let c = c.clone();
                if self.is_exc(&c) {
                    self.err(line, format!("metodo «{m}» di un'eccezione: in Rust non ancora convertibile"));
                    return "()".into();
                }
                let s = self.recv(o);
                let a = self.args_for(Some(&c), m, args, kw);
                let mm = self.mname(m);
                return format!("{s}.{mm}({a})");
            }
            return self.method(o, m, args, kw, line);
        }
        let E::Name(name) = &f.k else {
            self.err(line, "chiamata di un valore che non è una funzione: non convertibile");
            return "()".into();
        };
        if self.info.funcs.contains_key(name) {
            let a = self.args_for(None, name, args, kw);
            let n = self.id(name);
            return format!("{n}({a})");
        }
        if self.info.classes.contains_key(name) {
            if self.is_exc(name) {
                return self.exc_new(name, args);
            }
            let a = self.args_for(Some(name), "__init__", args, kw);
            let r = self.root(name);
            let r = self.id(&r);
            let n = self.id(name);
            return format!("{r}::new_{n}({a})");
        }
        if EXC.contains(&name.as_str()) {
            return self.exc_new(name, args);
        }
        if let Some((m, x)) = self.info.from_names.get(name).cloned() {
            return self.lib_call(&m, &x, args, line);
        }
        let t0 = args.first().map(|x| x.ty.clone()).unwrap_or(Ty::Unknown);
        match name.as_str() {
            "print" => {
                let sep = kw.iter().find(|k| k.0 == "sep").map(|k| self.expr(&k.1));
                let end = kw.iter().find(|k| k.0 == "end").map(|k| self.expr(&k.1));
                // in Python print riceve prima tutti i valori e poi li scrive: se un argomento
                // cambia una lista che è anche stampata (print(l, l.pop())), conta il valore finale
                let mutable = args.iter().any(|x| matches!(x.ty, Ty::List(_) | Ty::Dict(..) | Ty::Obj(_)));
                let calls = args.iter().any(|x| format!("{x:?}").contains("Call("));
                let parts: Vec<String> = if mutable && calls && args.len() > 1 {
                    let mut v = Vec::new();
                    for x in args {
                        let val = self.expr(x);
                        let t = self.tmpv();
                        self.line(format!("let {t} = {val};"));
                        let n = Expr { k: E::Name(t.clone()), line: x.line, ty: x.ty.clone() };
                        self.renames.push((t.clone(), t.clone()));
                        v.push(self.py_str(&n));
                        self.renames.pop();
                    }
                    v
                } else {
                    args.iter().map(|x| self.py_str(x)).collect()
                };
                let body = match parts.len() {
                    0 => "String::new()".to_string(),
                    1 => parts[0].clone(),
                    _ => match sep {
                        Some(sp) => format!("[{}].join({sp}.as_str())", parts.join(", ")),
                        None => format!("[{}].join(\" \")", parts.join(", ")),
                    },
                };
                match end {
                    Some(en) => format!("py_print(&({body} + &{en}))"),
                    None => format!("py_println({body})"),
                }
            }
            "input" => {
                let p = args.first().map(|x| self.py_str(x)).unwrap_or_else(|| "String::new()".into());
                format!("py_input(&{p})")
            }
            "len" => {
                let s = self.recv(&args[0]);
                if t0 == Ty::Str { format!("py_len(&{s})") } else { format!("{s}.len()") }
            }
            "int" => match &t0 {
                Ty::Int => self.expr(&args[0]),
                Ty::Float | Ty::Bool => {
                    let s = self.expr(&args[0]);
                    format!("({s} as i64)")
                }
                _ => {
                    let s = self.recv(&args[0]);
                    format!("py_int(&{s})")
                }
            },
            "float" => match &t0 {
                Ty::Int => {
                    let s = self.expr(&args[0]);
                    format!("({s} as f64)")
                }
                Ty::Float => self.expr(&args[0]),
                _ => {
                    let s = self.recv(&args[0]);
                    format!("py_float(&{s})")
                }
            },
            "str" => self.py_str(&args[0]),
            "repr" => {
                let s = self.anyv(&args[0]);
                format!("({s}).py_r()")
            }
            "bool" => self.truthy(&args[0]),
            "abs" => {
                let s = self.expr(&args[0]);
                if t0 == Ty::Int { format!("py_abs_i({s})") } else { format!("({s}).abs()") }
            }
            "round" => {
                if args.len() == 1 {
                    let s = self.expr(&args[0]);
                    if t0 == Ty::Int { s } else { format!("py_round({s})") }
                } else {
                    let s = self.num(&args[0], true);
                    let n = self.expr(&args[1]);
                    format!("py_round_n({s}, {n})")
                }
            }
            "min" | "max" => {
                if args.len() == 1 {
                    let src = self.iterable(&args[0]);
                    format!("py_{name}_l(&{src})")
                } else {
                    if matches!(ty, Ty::Mixed) {
                        self.err(line, format!("{name}() tra interi e decimali: in Python il tipo del risultato dipende dal valore, in Rust no; converti prima con float()"));
                    }
                    let float = *ty == Ty::Float;
                    let rt = self.rty(ty, line, "valore");
                    let a: Vec<String> = args.iter().map(|x| self.num(x, float)).collect();
                    format!("py_{name}_l(&List::<{rt}>::new(vec![{}]))", a.join(", "))
                }
            }
            "sum" => {
                let s = self.recv(&args[0]);
                if Self::elem_ty(&t0) == Ty::Float { format!("py_sum_f(&{s})") } else { format!("py_sum_i(&{s})") }
            }
            "range" => self.range_call(args),
            "sorted" | "reversed" => {
                let src = self.iterable(&args[0]);
                if name == "reversed" {
                    return format!("py_reversed(&{src})");
                }
                let rev = kw.iter().find(|k| k.0 == "reverse").map(|k| self.expr(&k.1)).unwrap_or_else(|| "false".into());
                format!("py_sorted(&{src}, {rev})")
            }
            "list" => {
                if args.is_empty() {
                    let t = self.rty(ty, line, "lista");
                    format!("{}::new(vec![])", t.replacen("List<", "List::<", 1))
                } else {
                    let src = self.iterable(&args[0]);
                    if matches!(args[0].ty, Ty::List(_)) { format!("{src}.copy()") } else { src }
                }
            }
            "dict" => {
                let t = self.rty(ty, line, "dizionario");
                format!("{}::new()", t.replacen("Dict<", "Dict::<", 1))
            }
            "ord" => {
                let s = self.recv(&args[0]);
                format!("({s}.chars().next().unwrap_or('\\0') as i64)")
            }
            "chr" => {
                let s = self.expr(&args[0]);
                format!("char::from_u32({s} as u32).unwrap_or('\\u{{fffd}}').to_string()")
            }
            "pow" => {
                if *ty == Ty::Int {
                    let x = self.expr(&args[0]);
                    let y = self.expr(&args[1]);
                    format!("py_ipow({x}, {y})")
                } else {
                    let x = self.num(&args[0], true);
                    let y = self.num(&args[1], true);
                    format!("({x}).powf({y})")
                }
            }
            _ => {
                self.err(line, format!("funzione «{name}()»: non convertibile in Rust"));
                "()".into()
            }
        }
    }

    fn method(&mut self, o: &Expr, m: &str, args: &[Expr], kw: &[(String, Expr)], line: usize) -> String {
        let s = self.recv(o);
        let et = match &o.ty {
            Ty::List(e) => (**e).clone(),
            Ty::Dict(_, v) => (**v).clone(),
            _ => Ty::Unknown,
        };
        let kt = match &o.ty {
            Ty::Dict(k, _) => (**k).clone(),
            _ => Ty::Unknown,
        };
        let a: Vec<String> = match &o.ty {
            Ty::List(_) => args
                .iter()
                .enumerate()
                .map(|(i, x)| if (matches!(m, "insert" | "pop") && i == 0) || m == "extend" { self.expr(x) } else { self.coerce(x, &et) })
                .collect(),
            Ty::Dict(..) => args.iter().enumerate().map(|(i, x)| if i == 0 && m != "update" { self.coerce(x, &kt) } else { self.coerce(x, &et) }).collect(),
            Ty::Str => args.iter().map(|x| if x.ty == Ty::Str { self.recv(x) } else { self.expr(x) }).collect(),
            _ => args.iter().map(|x| self.expr(x)).collect(),
        };
        let a0 = a.first().cloned().unwrap_or_default();
        match (&o.ty, m) {
            (Ty::Str, "upper") => format!("{s}.to_uppercase()"),
            (Ty::Str, "lower") => format!("{s}.to_lowercase()"),
            (Ty::Str, "strip") if a.is_empty() => format!("{s}.trim().to_string()"),
            (Ty::Str, "lstrip") if a.is_empty() => format!("{s}.trim_start().to_string()"),
            (Ty::Str, "rstrip") if a.is_empty() => format!("{s}.trim_end().to_string()"),
            (Ty::Str, "strip" | "lstrip" | "rstrip") => format!("py_strip_chars(&{s}, &{a0}, \"{m}\")"),
            (Ty::Str, "replace") => format!("py_replace(&{s}, &{a0}, &{})", a[1]),
            (Ty::Str, "split") if a.is_empty() => format!("py_split(&{s})"),
            (Ty::Str, "split") => format!("py_split_sep(&{s}, &{a0})"),
            (Ty::Str, "join") => {
                let src = self.iterable(&args[0]);
                format!("py_join(&{s}, &{src})")
            }
            (Ty::Str, "find") => format!("py_find(&{s}, &{a0})"),
            (Ty::Str, "index") => format!("py_sindex(&{s}, &{a0})"),
            (Ty::Str, "count") => format!("py_count(&{s}, &{a0})"),
            (Ty::Str, "startswith") => format!("py_startswith(&{s}, &{a0})"),
            (Ty::Str, "endswith") => format!("py_endswith(&{s}, &{a0})"),
            (Ty::Str, "isdigit") => format!("py_isdigit(&{s})"),
            (Ty::Str, "isalpha") => format!("py_isalpha(&{s})"),
            (Ty::Str, "isspace") => format!("py_isspace(&{s})"),
            (Ty::Str, "isupper") => format!("py_isupper(&{s})"),
            (Ty::Str, "islower") => format!("py_islower(&{s})"),
            (Ty::Str, "title") => format!("py_title(&{s})"),
            (Ty::Str, "capitalize") => format!("py_capitalize(&{s})"),
            (Ty::Str, "zfill") => format!("py_zfill(&{s}, {a0})"),
            (Ty::Str, "ljust") => format!("py_ljust(&{s}, {a0})"),
            (Ty::Str, "rjust") => format!("py_rjust(&{s}, {a0})"),
            (Ty::Str, "center") => format!("py_center(&{s}, {a0})"),
            (Ty::List(_), "append") => format!("{s}.append({a0})"),
            (Ty::List(_), "extend") => format!("{s}.extend({a0})"),
            (Ty::List(_), "insert") => format!("{s}.insert({}, {})", a[0], a[1]),
            (Ty::List(_), "pop") => format!("{s}.pop({})", if a.is_empty() { "-1".to_string() } else { a0 }),
            (Ty::List(_), "remove") => format!("{s}.remove({a0})"),
            (Ty::List(_), "index") => format!("{s}.index({a0})"),
            (Ty::List(_), "count") => format!("{s}.count({a0})"),
            (Ty::List(_), "clear") => format!("{s}.clear()"),
            (Ty::List(_), "reverse") => format!("{s}.reverse()"),
            (Ty::List(_), "copy") => format!("{s}.copy()"),
            (Ty::List(_), "sort") => {
                let rev = kw.iter().find(|k| k.0 == "reverse").map(|k| self.expr(&k.1)).unwrap_or_else(|| "false".into());
                format!("py_sort(&{s}, {rev})")
            }
            (Ty::Dict(..), "get") if a.len() == 1 => {
                self.warn(line, "d.get(chiave) senza valore predefinito: se la chiave manca Python dà None, in Rust il programma si ferma con KeyError");
                format!("{s}.get({a0})")
            }
            (Ty::Dict(..), "get") => format!("{s}.get_or({a0}, {})", a[1]),
            (Ty::Dict(..), "keys") => format!("{s}.keys()"),
            (Ty::Dict(..), "values") => format!("{s}.values()"),
            (Ty::Dict(..), "pop") => format!("{s}.pop({a0})"),
            (Ty::Dict(..), "clear") => format!("{s}.clear()"),
            (Ty::Dict(..), "update") => format!("{s}.update({a0})"),
            _ => {
                self.err(line, format!("metodo «.{m}()» su {}: non convertibile in Rust", o.ty.name()));
                "()".into()
            }
        }
    }

    // ----------------------------------------------------------- istruzioni

    fn local_ty(&self, n: &str) -> Ty {
        self.info
            .scopes
            .get(&self.scope)
            .and_then(|s| s.get(n))
            .or_else(|| self.info.scopes.get("").and_then(|s| s.get(n)))
            .cloned()
            .unwrap_or(Ty::Unknown)
    }
    fn attr_ty(&self, o: &Expr, f: &str) -> Ty {
        if let Ty::Obj(c) = &o.ty {
            for k in self.ancestors(c) {
                if let Some(t) = self.info.classes.get(&k).and_then(|ci| ci.fields.iter().find(|x| x.0 == f)) {
                    return t.1.clone();
                }
            }
        }
        Ty::Unknown
    }
    fn target_ty(&self, t: &Target) -> Ty {
        match t {
            Target::Name(n) => self.local_ty(n),
            Target::Attr(o, f) => self.attr_ty(o, f),
            Target::Index(o, _) => match &o.ty {
                Ty::List(e) => (**e).clone(),
                Ty::Dict(_, v) => (**v).clone(),
                _ => Ty::Unknown,
            },
            Target::Tuple(_) => Ty::Unknown,
        }
    }

    fn assign(&mut self, t: &Target, val: String, line: usize) {
        match t {
            Target::Name(n) => self.set_name(n, val),
            Target::Attr(o, f) => {
                let s = self.recv(o);
                let f = self.id(f);
                self.line(format!("{s}.set_{f}({val});"));
            }
            Target::Index(o, i) => {
                let s = self.recv(o);
                let k = match &o.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        self.coerce(i, &kk)
                    }
                    _ => self.expr(i),
                };
                self.line(format!("{s}.set({k}, {val});"));
            }
            Target::Tuple(_) => self.err(line, "assegnazione multipla da una lista: in Rust scrivila una variabile per volta"),
        }
    }

    fn comment(&mut self, c: &Option<String>) {
        if let (Some(c), true) = (c, self.opt.keep_comments) {
            if let Some(l) = self.out.last_mut() {
                l.push_str(&format!(" // {c}"));
            }
        }
    }

    fn block(&mut self, b: &[Stmt]) {
        self.ind += 1;
        for s in b {
            self.stmt(s);
        }
        self.ind -= 1;
    }

    fn loop_body(&mut self, b: &[Stmt]) {
        if let Some(f) = self.frames.last_mut() {
            f.loops += 1;
        }
        self.block(b);
        if let Some(f) = self.frames.last_mut() {
            f.loops -= 1;
        }
    }

    /// break (1) e continue (2): dentro un try (fuori dai suoi cicli) passano con un codice
    fn jump(&mut self, code: u8) {
        let kw = if code == 1 { "break;" } else { "continue;" };
        match self.frames.last_mut() {
            Some(f) if f.loops == 0 => {
                f.codes |= 1 << code;
                self.line(format!("return {code};"));
            }
            _ => self.line(kw),
        }
    }
    fn ret(&mut self, val: Option<String>) {
        match self.frames.last_mut() {
            Some(f) => {
                f.codes |= 1 << 3;
                if let Some(v) = val {
                    self.line(format!("r_ = {v};"));
                }
                self.line("return 3;");
            }
            None => match val {
                Some(v) => self.line(format!("return {v};")),
                None => self.line("return;"),
            },
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        let line = s.line;
        match &s.k {
            S::Comment(c) => {
                if self.opt.keep_comments {
                    self.line(format!("// {c}"));
                }
            }
            S::Pass | S::Global(_) | S::Import(..) | S::FromImport(..) | S::Def(_) | S::Class(_) => {}
            S::Break => self.jump(1),
            S::Continue => self.jump(2),
            S::Expr(e) => {
                if let E::Str(_) = e.k {
                    return;
                }
                let x = self.expr(e);
                if !x.is_empty() {
                    if e.ty == Ty::None || x.starts_with("py_print") {
                        self.line(format!("{x};"));
                    } else {
                        self.line(format!("let _ = {x};"));
                    }
                }
                self.comment(&s.comment);
            }
            S::Assign(t, v, _) => {
                if let (Target::Tuple(ts), E::Tuple(vs)) = (t, &v.k) {
                    if ts.len() == vs.len() {
                        // a, b = b, a: prima tutti i valori, poi le assegnazioni
                        let vals: Vec<String> = ts
                            .iter()
                            .zip(vs.iter())
                            .map(|(x, y)| {
                                let w = self.target_ty(x);
                                self.coerce(y, &w)
                            })
                            .collect();
                        let tmps: Vec<String> = vals.iter().map(|_| self.tmpv()).collect();
                        self.line(format!("let ({},) = ({},);", tmps.join(", "), vals.join(", ")));
                        for (x, tv) in ts.iter().zip(tmps) {
                            self.assign(x, tv, line);
                        }
                        self.comment(&s.comment);
                        return;
                    }
                }
                let want = self.target_ty(t);
                let val = self.coerce(v, &want);
                self.assign(t, val, line);
                self.comment(&s.comment);
            }
            S::AugAssign(t, op, v) => {
                let cur = match t {
                    Target::Name(n) => Expr { k: E::Name(n.clone()), line, ty: self.local_ty(n) },
                    Target::Attr(o, f) => Expr { k: E::Attr(Box::new(o.clone()), f.clone()), line, ty: self.attr_ty(o, f) },
                    Target::Index(o, i) => {
                        let et = self.target_ty(t);
                        Expr { k: E::Index(Box::new(o.clone()), Box::new(i.clone())), line, ty: et }
                    }
                    Target::Tuple(_) => return,
                };
                let rt = super::infer::bin_ty(*op, &cur.ty, &v.ty).unwrap_or(Ty::Mixed);
                if rt == Ty::Float && cur.ty == Ty::Int {
                    self.err(line, "una variabile intera diventa decimale: in Rust una variabile ha un solo tipo; inizializzala con un decimale (per esempio 0.0)");
                }
                let simple = matches!(t, Target::Name(n) if !self.is_global(n))
                    && matches!(op, BinOp::Add | BinOp::Sub)
                    && cur.ty.is_num()
                    && v.ty.is_num()
                    && !(cur.ty == Ty::Int && v.ty == Ty::Float);
                if simple {
                    let lhs = match t {
                        Target::Name(n) => self.id(n),
                        _ => String::new(),
                    };
                    let rhs = self.coerce(v, &cur.ty);
                    self.line(format!("{lhs} {}= {rhs};", if *op == BinOp::Add { "+" } else { "-" }));
                } else {
                    let val = self.bin(*op, &cur, v, line, &rt);
                    self.assign(t, val, line);
                }
                self.comment(&s.comment);
            }
            S::If(arms, els) => {
                for (i, (c, b)) in arms.iter().enumerate() {
                    let main_check = matches!(&c.k, E::Cmp(a, v) if matches!(&a.k, E::Name(n) if n == "__name__") && v.len() == 1 && matches!(&v[0].1.k, E::Str(s) if s == "__main__"));
                    let cs = if main_check { "true".to_string() } else { self.truthy(c) };
                    if i == 0 {
                        self.line(format!("if {cs} {{"));
                    } else {
                        self.line(format!("}} else if {cs} {{"));
                    }
                    self.comment(&s.comment);
                    self.block(b);
                }
                if !els.is_empty() {
                    self.line("} else {");
                    self.block(els);
                }
                self.line("}");
            }
            S::While(c, b) => {
                if matches!(c.k, E::Bool(true)) {
                    self.line("loop {");
                } else {
                    let cs = self.truthy(c);
                    self.line(format!("while {cs} {{"));
                }
                self.loop_body(b);
                self.line("}");
            }
            S::For(vars, it, b) => self.for_loop(vars, it, b, line),
            S::Return(v) => {
                let val = match v {
                    Some(e) if self.ret != Ty::None => {
                        let r = self.ret.clone();
                        Some(self.coerce(e, &r))
                    }
                    _ => None,
                };
                self.ret(val);
            }
            S::Raise(v) => match v {
                Some(e) => {
                    let x = self.expr(e);
                    self.line(format!("py_throw({x});"));
                }
                None => match self.cur_exc.clone() {
                    Some(c) => self.line(format!("py_throw({c}.clone());")),
                    None => self.err(line, "«raise» senza eccezione fuori da un except"),
                },
            },
            S::Try(b, hs, fin) => self.try_stmt(b, hs, fin),
            S::Assert(c, m) => {
                let cs = self.truthy(c);
                let msg = m.as_ref().map(|x| self.py_str(x)).unwrap_or_else(|| "String::new()".into());
                self.line(format!("if !({cs}) {{"));
                self.line(format!("    py_raise(\"AssertionError\", {msg});"));
                self.line("}");
            }
        }
    }

    /// try/except/finally: il corpo e ogni except sono chiusure che restituiscono un codice
    /// (0 = finito, 1 = break, 2 = continue, 3 = return con il valore in r_)
    fn try_stmt(&mut self, b: &[Stmt], hs: &[Handler], fin: &[Stmt]) {
        let open = self.out.len();
        self.line("PLACEHOLDER");
        self.ind += 1;
        if !fin.is_empty() {
            self.line("let f_ = catch_unwind(AssertUnwindSafe(|| -> i32 {");
            self.ind += 1;
        }
        self.frames.push(Frame { loops: 0, codes: 0 });
        self.line("let p_ = catch_unwind(AssertUnwindSafe(|| -> i32 {");
        self.ind += 1;
        for s in b {
            self.stmt(s);
        }
        self.line("0");
        self.ind -= 1;
        self.line("}));");
        self.line("match p_ {");
        self.ind += 1;
        self.line("Ok(c) => c,");
        if hs.is_empty() {
            self.line("Err(p) => resume_unwind(p),");
        } else {
            let ev = format!("e{}_", self.tmpv().trim_end_matches('_'));
            self.line("Err(p) => {");
            self.ind += 1;
            self.line(format!("let {ev} = py_catch(p);"));
            let prev = self.cur_exc.replace(ev.clone());
            let mut first = true;
            let mut catch_all = false;
            for h in hs {
                let cond = match &h.kind {
                    None => None,
                    Some(k) if k == "Exception" => None,
                    Some(k) => Some(format!("{ev}.is({})", lit(k))),
                };
                match (&cond, first) {
                    (Some(c), true) => self.line(format!("if {c} {{")),
                    (Some(c), false) => self.line(format!("}} else if {c} {{")),
                    (None, true) => self.line("{"),
                    (None, false) => self.line("} else {"),
                }
                catch_all = cond.is_none();
                self.ind += 1;
                self.line("(|| -> i32 {");
                self.ind += 1;
                if let Some(v) = &h.var {
                    self.set_name(v, format!("{ev}.clone()"));
                }
                for st in &h.body {
                    self.stmt(st);
                }
                self.line("0");
                self.ind -= 1;
                self.line("})()");
                self.ind -= 1;
                first = false;
                if catch_all {
                    break;
                }
            }
            if catch_all {
                self.line("}");
            } else {
                self.line("} else {");
                self.line(format!("    py_throw({ev})"));
                self.line("}");
            }
            self.cur_exc = prev;
            self.ind -= 1;
            self.line("}");
        }
        self.ind -= 1;
        self.line("}");
        let fr = self.frames.pop().unwrap_or(Frame { loops: 0, codes: 0 });
        if !fin.is_empty() {
            self.ind -= 1;
            self.line("}));");
            // finally: fuori dalle chiusure, così un return o un break qui valgono subito
            for s in fin {
                self.stmt(s);
            }
            self.line("match f_ { Ok(c) => c, Err(p) => resume_unwind(p) }");
        }
        self.ind -= 1;
        let pad = "    ".repeat(self.ind);
        if fr.codes == 0 {
            self.out[open] = format!("{pad}let _ = {{");
            self.line("};");
            return;
        }
        self.out[open] = format!("{pad}let c_: i32 = {{");
        self.line("};");
        for code in [1u8, 2, 3] {
            if fr.codes & (1 << code) == 0 {
                continue;
            }
            self.line(format!("if c_ == {code} {{"));
            self.ind += 1;
            if code == 3 {
                if self.frames.is_empty() {
                    if self.ret != Ty::None {
                        self.line("return r_;");
                    } else {
                        self.line("return;");
                    }
                } else {
                    self.ret(None);
                }
            } else {
                self.jump(code);
            }
            self.ind -= 1;
            self.line("}");
        }
    }

    fn set_loop_var(&mut self, n: &str, val: String) {
        self.ind += 1;
        self.set_name(n, val);
        self.ind -= 1;
    }

    fn for_loop(&mut self, vars: &[String], it: &Expr, b: &[Stmt], line: usize) {
        if let E::Call(f, a, _) = &it.k {
            if matches!(&f.k, E::Name(n) if n == "range") && vars.len() == 1 {
                let (x, y, z) = self.range_args(a);
                let lv = self.tmpv();
                self.line(format!("for {lv} in py_range_iter({x}, {y}, {z}) {{"));
                self.set_loop_var(&vars[0], lv);
                self.loop_body(b);
                self.line("}");
                return;
            }
        }
        let is_enum = matches!(&it.k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "enumerate"));
        let is_items = matches!(&it.k, E::Call(f, a, _) if a.is_empty() && matches!(&f.k, E::Attr(_, m) if m == "items"));
        if is_items && vars.len() == 2 {
            let E::Call(f, _, _) = &it.k else { return };
            let E::Attr(o, _) = &f.k else { return };
            let src = self.recv(o);
            let k = self.tmpv();
            let v = self.tmpv();
            self.line(format!("for ({k}, {v}) in {src}.items() {{"));
            self.set_loop_var(&vars[0], k);
            self.set_loop_var(&vars[1], v);
            self.loop_body(b);
            self.line("}");
            return;
        }
        if is_enum && vars.len() == 2 {
            let E::Call(_, a, _) = &it.k else { return };
            let src = self.iterable(&a[0]);
            let i = self.tmpv();
            let x = self.tmpv();
            self.line(format!("for ({i}, {x}) in {src}.snap().into_iter().enumerate() {{"));
            self.set_loop_var(&vars[0], format!("{i} as i64"));
            self.set_loop_var(&vars[1], x);
            self.loop_body(b);
            self.line("}");
            return;
        }
        if is_enum || is_items {
            self.err(line, "enumerate()/items() con una sola variabile: in Rust non ancora convertibile");
            return;
        }
        let src = self.iterable(it);
        let x = self.tmpv();
        self.line(format!("for {x} in {src}.snap() {{"));
        if vars.len() == 1 {
            self.set_loop_var(&vars[0], x);
        } else {
            for (i, v) in vars.iter().enumerate() {
                self.set_loop_var(v, format!("{x}.get({i})"));
            }
        }
        self.loop_body(b);
        self.line("}");
    }

    /// variabili locali della funzione (tutte all'inizio, come valgono in Python)
    fn declare_locals(&mut self, scope: &str, skip: &[String], line: usize, body: &[Stmt]) {
        let mut assigned = Vec::new();
        super::gen_js::assigned_in(body, &mut assigned);
        assigned.extend(super::gen_js::handler_vars(body));
        let vars: Vec<(String, Ty)> = self.info.scopes.get(scope).map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        for (n, t) in vars {
            if !assigned.contains(&n) || skip.contains(&n) || n == "self" || n == "_" || self.info.funcs.contains_key(&n) || self.info.classes.contains_key(&n) || self.info.modules.contains_key(&n) {
                continue;
            }
            if self.info.globals_in.get(scope).is_some_and(|g| g.contains(&n)) {
                continue;
            }
            let rt = self.rty(&t, line, &format!("la variabile «{n}»"));
            let id = self.id(&n);
            self.line(format!("let mut {id}: {rt} = Default::default();"));
            self.locals.push(n);
        }
    }

    fn sig(&mut self, f: &Func, skip: usize) -> (String, String) {
        let mut ps = Vec::new();
        for (i, (p, _, _)) in f.params.iter().enumerate().skip(skip) {
            let t = f.ptys.get(i).cloned().unwrap_or(Ty::Unknown);
            let rt = self.rty(&t, f.line, &format!("il parametro «{p}» di «{}»", f.name));
            let id = self.id(p);
            ps.push(format!("mut {id}: {rt}"));
        }
        let ret = if f.name == "__init__" { Ty::None } else { f.ret.clone() };
        let rt = if ret == Ty::None { String::new() } else { format!(" -> {}", self.rty(&ret, f.line, &format!("il valore restituito da «{}»", f.name))) };
        (ps.join(", "), rt)
    }

    fn func(&mut self, f: &Func, class: Option<&str>) {
        let saved = (self.scope.clone(), self.tmp, self.ret.clone(), self.class.clone(), std::mem::take(&mut self.locals));
        self.scope = match class {
            Some(c) => format!("{c}.{}", f.name),
            None => f.name.clone(),
        };
        self.class = class.map(String::from);
        self.ret = if f.name == "__init__" { Ty::None } else { f.ret.clone() };
        if let (Some(d), true) = (&f.doc, self.opt.keep_comments) {
            for l in d.lines() {
                self.line(format!("/// {}", l.trim()));
            }
        }
        let skip = if class.is_some() { 1 } else { 0 };
        if let (Some(_), Some((p0, _, _))) = (class, f.params.first()) {
            if p0 != "self" {
                self.renames.push((p0.clone(), "self".into()));
            }
        }
        let (ps, rt) = self.sig(f, skip);
        let header = match class {
            Some(c) => {
                if f.name.starts_with("__") && f.name.ends_with("__") && f.name != "__init__" && f.name != "__str__" {
                    self.err(f.line, format!("metodo speciale «{}»: non ancora convertibile in Rust", f.name));
                }
                let ci = self.id(c);
                let mn = self.mname(&f.name);
                let sep = if ps.is_empty() { "" } else { ", " };
                format!("fn {ci}__{mn}(&self{sep}{ps}){rt}")
            }
            None => format!("fn {}({ps}){rt}", self.id(&f.name)),
        };
        self.line(format!("{header} {{"));
        self.ind += 1;
        let params: Vec<String> = f.params.iter().map(|p| p.0.clone()).collect();
        self.locals = params.clone();
        let scope = self.scope.clone();
        self.declare_locals(&scope, &params, f.line, &f.body);
        if self.ret != Ty::None && format!("{:?}", f.body).contains("Try(") {
            let r = self.ret.clone();
            let t = self.rty(&r, f.line, "valore restituito");
            self.line(format!("let mut r_: {t} = Default::default();"));
        }
        for s in &f.body {
            self.stmt(s);
        }
        fn ends(b: &[Stmt]) -> bool {
            match b.iter().rev().find(|s| !matches!(s.k, S::Comment(_))).map(|s| &s.k) {
                Some(S::Return(_) | S::Raise(_)) => true,
                Some(S::If(arms, els)) => !els.is_empty() && arms.iter().all(|(_, x)| ends(x)) && ends(els),
                _ => false,
            }
        }
        if self.ret != Ty::None && !ends(&f.body) {
            self.line("py_raise(\"RuntimeError\", \"la funzione è finita senza return (in Python darebbe None)\")");
        }
        self.ind -= 1;
        self.line("}");
        self.line("");
        if let (Some(_), Some((p0, _, _))) = (class, f.params.first()) {
            if p0 != "self" {
                self.renames.pop();
            }
        }
        self.scope = saved.0;
        self.tmp = saved.1;
        self.ret = saved.2;
        self.class = saved.3;
        self.locals = saved.4;
    }

    /// una famiglia di classi: un solo tipo (struttura condivisa con il nome della classe vera)
    fn family_type(&mut self, root: &str) {
        let fam = self.family(root);
        let classes: Vec<Class> = self
            .module_body
            .iter()
            .filter_map(|s| match &s.k {
                S::Class(c) if fam.contains(&c.name) => Some((**c).clone()),
                _ => None,
            })
            .collect();
        for c in &classes {
            if let Some(b) = &c.base {
                if !self.info.classes.contains_key(b) {
                    self.err(c.line, format!("classe base «{b}»: non convertibile in Rust"));
                }
            }
        }
        let name = self.id(root);
        // attributi di tutte le classi della famiglia
        let mut fields: Vec<(String, Ty)> = Vec::new();
        for c in &classes {
            for (f, t) in &c.fields {
                match fields.iter().find(|x| &x.0 == f) {
                    Some((_, t0)) if t0 != t => {
                        self.err(c.line, format!("l'attributo «{f}» ha tipi diversi nelle classi di «{root}»: in Rust deve avere un solo tipo"));
                    }
                    Some(_) => {}
                    None => fields.push((f.clone(), t.clone())),
                }
            }
        }
        if let (Some(d), true) = (&classes.first().and_then(|c| c.doc.clone()), self.opt.keep_comments) {
            for l in d.lines() {
                self.line(format!("/// {}", l.trim()));
            }
        }
        self.line("#[derive(Default)]");
        self.line(format!("pub struct {name}D {{"));
        self.line("    cls_: &'static str, // la classe vera dell'oggetto (anche una sottoclasse)");
        let mut fl = Vec::new();
        for (f, t) in &fields {
            let rt = self.rty(t, classes[0].line, &format!("l'attributo «{f}»"));
            let id = self.id(f);
            self.line(format!("    {id}: {rt},"));
            fl.push((id, rt));
        }
        self.line("}");
        self.line("");
        self.line("#[derive(Clone, Default)]");
        self.line(format!("pub struct {name}(Option<Rc<RefCell<{name}D>>>); // None = riferimento vuoto (None di Python)"));
        self.line("");
        self.line(format!("impl {name} {{"));
        self.ind += 1;
        self.line(format!("fn d(&self) -> &Rc<RefCell<{name}D>> {{"));
        self.line("    match &self.0 {");
        self.line("        Some(r) => r,");
        self.line("        None => py_raise(\"AttributeError\", \"'NoneType' object has no attribute\"),");
        self.line("    }");
        self.line("}");
        self.line("fn is_none_(&self) -> bool {");
        self.line("    self.0.is_none()");
        self.line("}");
        self.line("fn cls_(&self) -> &'static str {");
        self.line("    self.d().borrow().cls_");
        self.line("}");
        for (id, rt) in &fl {
            self.line(format!("fn get_{id}(&self) -> {rt} {{"));
            self.line(format!("    self.d().borrow().{id}.clone()"));
            self.line("}");
            self.line(format!("fn set_{id}(&self, v: {rt}) {{"));
            self.line(format!("    self.d().borrow_mut().{id} = v;"));
            self.line("}");
        }
        // costruttori: creano l'oggetto e chiamano __init__ (anche quello ereditato)
        for c in &classes {
            let cn = self.id(&c.name);
            let init = self.find_func(Some(&c.name), "__init__");
            let (ps, call) = match &init {
                Some(f) => {
                    let (ps, _) = self.sig(f, 1);
                    let call: Vec<String> = f.params.iter().skip(1).map(|p| self.id(&p.0)).collect();
                    (ps.replace("mut ", ""), call.join(", "))
                }
                None => (String::new(), String::new()),
            };
            self.line(format!("fn new_{cn}({ps}) -> {name} {{"));
            self.line(format!("    let o = {name}(Some(Rc::new(RefCell::new({name}D {{ cls_: \"{}\", ..Default::default() }}))));", c.name));
            if let Some(imp) = self.impl_of(&c.name, "__init__") {
                let ii = self.id(&imp);
                self.line(format!("    o.{ii}__init_({call});"));
            }
            self.line("    o");
            self.line("}");
        }
        // le implementazioni di ogni classe
        for c in &classes {
            for m in &c.methods {
                self.func(m, Some(&c.name));
            }
        }
        // ogni metodo sceglie l'implementazione della classe vera dell'oggetto, come in Python
        let mut names: Vec<String> = Vec::new();
        for c in &classes {
            for m in &c.methods {
                if m.name != "__init__" && !names.contains(&m.name) {
                    names.push(m.name.clone());
                }
            }
        }
        for m in &names {
            let Some(def) = classes.iter().find_map(|c| c.methods.iter().find(|x| &x.name == m)).cloned() else { continue };
            let (ps, rt) = self.sig(&def, 1);
            let args: Vec<String> = def.params.iter().skip(1).map(|p| self.id(&p.0)).collect();
            let mn = self.mname(m);
            let sep = if ps.is_empty() { "" } else { ", " };
            self.line(format!("fn {mn}(&self{sep}{}){rt} {{", ps.replace("mut ", "")));
            self.line("    match self.cls_() {");
            for c in &classes {
                if let Some(imp) = self.impl_of(&c.name, m) {
                    let ii = self.id(&imp);
                    self.line(format!("        \"{}\" => self.{ii}__{mn}({}),", c.name, args.join(", ")));
                }
            }
            self.line(format!("        c => py_raise(\"AttributeError\", format!(\"'{{c}}' object has no attribute '{m}'\")),"));
            self.line("    }");
            self.line("}");
        }
        self.ind -= 1;
        self.line("}");
        self.line("");
        self.line(format!("impl PyV for {name} {{"));
        self.line("    fn py_r(&self) -> String {");
        self.line("        if self.is_none_() {");
        self.line("            return \"None\".into();");
        self.line("        }");
        if names.iter().any(|m| m == "__str__") {
            self.line("        match self.cls_() {");
            for c in &classes {
                if self.has_method(&c.name, "__str__") {
                    self.line(format!("            \"{}\" => self.str_(),", c.name));
                }
            }
            self.line("            c => format!(\"<__main__.{c} object>\"),");
            self.line("        }");
        } else {
            self.line("        format!(\"<__main__.{} object>\", self.cls_())");
        }
        self.line("    }");
        self.line("    fn py_eq_(&self, o: &Self) -> bool {");
        self.line("        match (&self.0, &o.0) {");
        self.line("            (Some(a), Some(b)) => Rc::ptr_eq(a, b),");
        self.line("            (a, b) => a.is_none() && b.is_none(),");
        self.line("        }");
        self.line("    }");
        self.line("}");
        self.line("");
        if classes.len() > 1 {
            self.change(format!("«{root}» e le sue sottoclassi sono in Rust un solo tipo «{name}» che ricorda la classe vera di ogni oggetto: i metodi ridefiniti funzionano come in Python"));
        }
    }

    /// Tutto il file: variabili del programma, classi, funzioni, main, supporto.
    pub fn module(mut self, m: &Module) -> (String, Vec<Diag>, Vec<String>) {
        self.module_body = m.body.clone();
        if let (Some(d), true) = (&m.doc, self.opt.keep_comments) {
            for l in d.lines() {
                self.line(format!("//! {}", l.trim()));
            }
        }
        self.line("#![allow(warnings)] // il codice viene da Python: nomi e stile restano quelli del programma");
        self.line("");
        // variabili del programma: del thread, così le funzioni le vedono come in Python
        let globals: Vec<(String, Ty)> = self.info.scopes.get("").map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        let mut gl = Vec::new();
        for (n, t) in globals {
            if self.info.funcs.contains_key(&n) || self.info.classes.contains_key(&n) || self.info.modules.contains_key(&n) || self.info.from_names.contains_key(&n) {
                continue;
            }
            let rt = self.rty(&t, 0, &format!("la variabile «{n}»"));
            let g = self.gname(&n);
            gl.push((g, rt));
        }
        if !gl.is_empty() {
            self.line("// variabili del programma: Rust le tiene nel thread; G_x() legge x, G_x_set(v) la cambia");
            self.line("thread_local! {");
            for (g, rt) in &gl {
                self.line(format!("    static V{g}: RefCell<{rt}> = RefCell::new(Default::default());"));
            }
            self.line("}");
            for (g, rt) in &gl {
                self.line(format!("fn {g}() -> {rt} {{ V{g}.with(|v| v.borrow().clone()) }}"));
                self.line(format!("fn {g}_set(x: {rt}) {{ V{g}.with(|v| *v.borrow_mut() = x) }}"));
            }
            self.line("");
        }
        let roots: Vec<String> = m
            .body
            .iter()
            .filter_map(|s| match &s.k {
                S::Class(c) if !self.is_exc(&c.name) && self.root(&c.name) == c.name => Some(c.name.clone()),
                _ => None,
            })
            .collect();
        for s in &m.body {
            if let S::Class(c) = &s.k {
                if self.is_exc(&c.name) && (!c.fields.is_empty() || c.methods.iter().any(|m| m.name != "__init__")) {
                    self.err(c.line, format!("eccezione «{}» con attributi o metodi: in Rust non ancora convertibile (vanno bene le eccezioni con solo «pass»)", c.name));
                }
            }
        }
        for r in roots {
            self.family_type(&r);
        }
        for s in &m.body {
            if let S::Def(f) = &s.k {
                self.func(f, None);
            }
        }
        self.line("fn main() {");
        self.ind += 1;
        self.line("py_top(|| {");
        self.ind += 1;
        let excs: BTreeSet<(String, String)> = self.info.classes.iter().filter(|(_, ci)| ci.is_exc).map(|(k, ci)| (k.clone(), ci.base.clone().unwrap_or_else(|| "Exception".into()))).collect();
        for (k, b) in excs {
            self.line(format!("py_add_exc({}, {});", lit(&k), lit(&b)));
        }
        self.scope = String::new();
        self.locals.clear();
        for s in &m.body {
            if matches!(s.k, S::Def(_) | S::Class(_)) {
                continue;
            }
            self.stmt(s);
        }
        self.ind -= 1;
        self.line("});");
        self.ind -= 1;
        self.line("}");
        self.line("");
        let mut text = self.out.join("\n");
        text.push('\n');
        text.push_str(RUNTIME);
        (text, self.diags, self.changes)
    }
}
