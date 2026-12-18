//! Generatore C dalla rappresentazione intermedia.
//!
//! C non ha liste, dizionari, testo come valore, classi né eccezioni: li porta il supporto
//! (c_rt.c), con le dichiarazioni in testa al file e le funzioni in fondo. Tipi: int →
//! int64_t, float → double, str → char* (UTF-8), list → List*, dict → Dict* (valori in
//! una union Val, con la descrizione del tipo per stamparli e confrontarli). Le variabili
//! di una funzione si dichiarano tutte all'inizio; quelle del programma sono variabili
//! globali. Le eccezioni usano setjmp/longjmp; break, continue e return dentro un try passano
//! con un codice e un goto. Una famiglia di classi è una struct con il nome della classe vera
//! dentro: i metodi scelgono l'implementazione giusta come in Python. Serve GCC o Clang.

use super::infer::{Info, EXC};
use super::ir::*;
use super::Options;
use std::collections::BTreeSet;

pub const RUNTIME: &str = include_str!("c_rt.c");

const RESERVED: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else", "enum", "extern", "float",
    "for", "goto", "if", "inline", "int", "long", "register", "restrict", "return", "short", "signed", "sizeof",
    "static", "struct", "switch", "typedef", "union", "unsigned", "void", "volatile", "while", "bool", "true",
    "false", "NULL", "EOF", "main", "List", "Dict", "Val", "PyT", "PyExc", "PyTry", "errno", "stdin", "stdout",
    "stderr", "index", "rindex", "time", "exit", "abs", "labs", "div", "free", "malloc", "calloc", "realloc",
    "printf", "puts", "putchar", "getchar", "gets", "fopen", "remove", "rename", "rand", "srand", "system", "signal",
    "raise", "log", "log2", "log10", "exp", "pow", "sqrt", "sin", "cos", "tan", "asin", "acos", "atan", "floor",
    "ceil", "round", "fabs", "fmod", "y0", "y1", "yn", "j0", "j1", "jn", "gamma", "lgamma", "erf", "trunc", "rint",
    "nan", "isnan", "isinf", "assert", "link", "unlink", "read", "write", "open", "close", "select", "sleep",
    "random", "srandom", "kill", "fork", "pipe", "dup", "atoi", "atol", "strlen", "strcmp", "strcpy", "memcpy",
    "memset", "qsort", "bsearch", "clock", "alarm", "access", "send", "recv", "accept", "bind", "listen", "connect",
    "socket", "wait", "c_", "r_", "self",
];

pub fn c_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            '?' => o.push_str("\\?"),
            c if (c as u32) < 32 => o.push_str(&format!("\\{:03o}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// try in corso: cicli aperti dentro, codici usati, numero del try e se siamo in un except
struct Frame {
    loops: usize,
    codes: u8,
    n: usize,
    handler: bool,
    /// le etichette o (fine del try) e h (fine degli except) sono usate
    used_o: bool,
    used_h: bool,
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
    /// descrizioni dei tipi composti (nome, definizione), nell'ordine in cui servono
    descs: Vec<(String, String)>,
    protos: Vec<String>,
    structs: Vec<String>,
    tries: usize,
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
            descs: Vec::new(),
            protos: Vec::new(),
            structs: Vec::new(),
            tries: 0,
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
        if let Some((_, r)) = self.renames.iter().rev().find(|x| x.0 == n) {
            return r.clone();
        }
        if n == "self" && self.class.is_some() {
            return "self".into();
        }
        let mut s = n.to_string();
        if RESERVED.contains(&s.as_str()) || s.starts_with("py_") || s.starts_with("T_") {
            let o = s.clone();
            s = format!("{s}_");
            self.change(format!("«{o}» è una parola riservata di C (o un nome della libreria standard): rinominato «{s}»"));
        }
        s
    }

    // ----------------------------------------------------------- classi e tipi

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
    fn impl_of(&self, c: &str, m: &str) -> Option<String> {
        self.ancestors(c).into_iter().find(|k| self.info.classes.get(k).is_some_and(|ci| ci.methods.contains_key(m)))
    }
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

    pub fn cty(&mut self, t: &Ty, line: usize, what: &str) -> String {
        match t {
            Ty::Int => "int64_t".into(),
            Ty::Float => "double".into(),
            Ty::Bool => "bool".into(),
            Ty::Str => "char*".into(),
            Ty::None => "void".into(),
            Ty::List(e) => {
                let _ = self.cty(e, line, what);
                "List*".into()
            }
            Ty::Dict(k, v) => {
                if !matches!(**k, Ty::Int | Ty::Str | Ty::Bool | Ty::Float) {
                    self.err(line, format!("{what}: in C le chiavi di un dizionario devono essere numeri o testi"));
                }
                let _ = self.cty(v, line, what);
                "Dict*".into()
            }
            Ty::Obj(c) => {
                if self.is_exc(c) {
                    "PyExc*".into()
                } else {
                    let r = self.root(c);
                    format!("{}*", self.id(&r))
                }
            }
            Ty::Unknown => {
                self.err(line, format!("{what}: il tipo non si può stabilire (per esempio una lista sempre vuota): C ha bisogno di un tipo; aggiungi un'annotazione come «x: list[int] = []»"));
                "void*".into()
            }
            Ty::Mixed => {
                self.err(line, format!("{what}: contiene valori di tipi diversi; in C una variabile ha un solo tipo"));
                "void*".into()
            }
        }
    }
    fn mangle(&mut self, t: &Ty) -> String {
        match t {
            Ty::Int => "i".into(),
            Ty::Float => "f".into(),
            Ty::Bool => "b".into(),
            Ty::Str => "s".into(),
            Ty::List(e) => format!("l_{}", self.mangle(e)),
            Ty::Dict(k, v) => format!("d_{}_{}", self.mangle(k), self.mangle(v)),
            Ty::Obj(c) if self.is_exc(c) => "e".into(),
            Ty::Obj(c) => {
                let r = self.root(c);
                format!("o_{}", self.id(&r))
            }
            _ => "i".into(),
        }
    }
    /// descrizione del tipo (per stampare, confrontare e cercare i valori)
    fn desc(&mut self, t: &Ty) -> String {
        let m = self.mangle(t);
        let name = format!("T_{m}");
        if matches!(m.as_str(), "i" | "f" | "b" | "s" | "e") {
            return format!("&{name}");
        }
        if !self.descs.iter().any(|d| d.0 == name) {
            let def = match t {
                Ty::List(e) => {
                    let a = self.desc(e);
                    format!("static const PyT {name} = {{'l', {a}, 0, 0}};")
                }
                Ty::Dict(k, v) => {
                    let a = self.desc(k);
                    let b = self.desc(v);
                    format!("static const PyT {name} = {{'d', {a}, {b}, 0}};")
                }
                _ => {
                    let r = m.trim_start_matches("o_").to_string();
                    format!("static const PyT {name} = {{'o', 0, 0, {r}__pystr}};")
                }
            };
            self.descs.push((name.clone(), def));
        }
        format!("&{name}")
    }
    fn boxv(&self, s: &str, t: &Ty) -> String {
        match t {
            Ty::Int => format!("py_vi({s})"),
            Ty::Float => format!("py_vf({s})"),
            Ty::Bool => format!("py_vb({s})"),
            Ty::Str => format!("py_vs({s})"),
            _ => format!("py_vp({s})"),
        }
    }
    fn unbox(&mut self, s: &str, t: &Ty) -> String {
        match t {
            Ty::Int => format!("({s}).i"),
            Ty::Float => format!("({s}).f"),
            Ty::Bool => format!("({s}).b"),
            Ty::Str => format!("({s}).s"),
            _ => {
                let ct = self.cty(t, 0, "valore");
                format!("(({ct})({s}).p)")
            }
        }
    }

    // ----------------------------------------------------------- espressioni

    fn coerce(&mut self, e: &Expr, want: &Ty) -> String {
        match (&e.k, want) {
            // None dove serve un oggetto: il puntatore vuoto
            (E::None, Ty::Obj(c)) if !self.is_exc(c) => return "NULL".into(),
            (E::List(v) | E::Tuple(v), Ty::List(et)) if v.is_empty() => {
                let d = self.desc(et);
                return format!("py_list_new({d})");
            }
            (E::Dict(v), Ty::Dict(k, val)) if v.is_empty() => {
                let a = self.desc(k);
                let b = self.desc(val);
                return format!("py_dict_new({a}, {b})");
            }
            _ => {}
        }
        let s = self.expr(e);
        if *want == Ty::Float && e.ty == Ty::Int {
            return format!("(double)({s})");
        }
        s
    }
    /// valore messo in una lista o in un dizionario
    fn boxed(&mut self, e: &Expr, want: &Ty) -> String {
        let s = self.coerce(e, want);
        let t = if *want == Ty::Unknown { e.ty.clone() } else { want.clone() };
        self.boxv(&s, &t)
    }
    fn num(&mut self, e: &Expr, float: bool) -> String {
        let s = self.expr(e);
        if float && e.ty == Ty::Int {
            format!("(double)({s})")
        } else {
            s
        }
    }
    fn truthy(&mut self, e: &Expr) -> String {
        let s = self.expr(e);
        match &e.ty {
            Ty::Bool => s,
            Ty::Int | Ty::Float => format!("(({s}) != 0)"),
            Ty::Str => format!("(*({s}) != 0)"),
            Ty::List(_) => format!("(py_list_len({s}) > 0)"),
            Ty::Dict(..) => format!("(py_dict_len({s}) > 0)"),
            Ty::Obj(_) => format!("(({s}) != NULL)"),
            _ => {
                self.err(e.line, "condizione su un valore di tipo non noto: non convertibile in C");
                "false".into()
            }
        }
    }
    fn py_str(&mut self, e: &Expr) -> String {
        match &e.ty {
            Ty::Str => self.expr(e),
            Ty::Int => {
                let s = self.expr(e);
                format!("py_istr({s})")
            }
            Ty::Float => {
                let s = self.expr(e);
                format!("py_fstr({s})")
            }
            Ty::Bool => {
                let s = self.expr(e);
                format!("py_bstr({s})")
            }
            Ty::None => {
                if !matches!(e.k, E::None) {
                    let s = self.expr(e);
                    self.line(format!("{s};"));
                }
                "\"None\"".into()
            }
            t => {
                if let Ty::Obj(c) = t {
                    if !self.is_exc(c) && !self.has_method(c, "__str__") {
                        self.warn(e.line, format!("stampare un oggetto «{c}» senza __str__: Python scrive anche il suo indirizzo in memoria, C solo il nome della classe"));
                    }
                }
                let t = t.clone();
                let d = self.desc(&t);
                let s = self.expr(e);
                let b = self.boxv(&s, &t);
                format!("py_str({d}, {b})")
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
    /// sorgente di un ciclo o di sorted/list come List*
    fn iterable(&mut self, it: &Expr) -> String {
        if let E::Call(f, a, _) = &it.k {
            if matches!(&f.k, E::Name(n) if n == "range") {
                return self.range_call(a);
            }
        }
        let s = self.expr(it);
        match &it.ty {
            Ty::Str => format!("py_chars({s})"),
            Ty::Dict(..) => format!("py_dict_keys({s})"),
            _ => s,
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
            E::Int(n) => {
                if *n > i32::MAX as i64 || *n < i32::MIN as i64 {
                    format!("INT64_C({n})")
                } else {
                    n.to_string()
                }
            }
            E::Float(f) => {
                if f.is_infinite() {
                    if *f > 0.0 { "INFINITY".into() } else { "(-INFINITY)".into() }
                } else {
                    let s = format!("{f:?}");
                    if s.contains(['.', 'e']) { s } else { format!("{s}.0") }
                }
            }
            E::Str(s) => c_str(s),
            E::Bool(b) => b.to_string(),
            E::None => {
                self.err(line, "None come valore: in C non ancora convertibile (una variabile ha sempre un valore del suo tipo)");
                "0".into()
            }
            E::FStr(parts) => {
                let mut v = Vec::new();
                for p in parts {
                    match p {
                        FPart::Lit(s) => v.push(c_str(s)),
                        FPart::Expr(x, spec, repr) => {
                            if *repr {
                                let t = x.ty.clone();
                                let d = self.desc(&t);
                                let s = self.expr(x);
                                let b = self.boxv(&s, &t);
                                v.push(format!("py_repr({d}, {b})"));
                            } else if spec.is_empty() {
                                v.push(self.py_str(x));
                            } else {
                                let t = x.ty.clone();
                                let d = self.desc(&t);
                                let s = self.expr(x);
                                let b = self.boxv(&s, &t);
                                v.push(format!("py_fmt({d}, {b}, {})", c_str(spec)));
                            }
                        }
                    }
                }
                match v.len() {
                    0 => "\"\"".into(),
                    1 => v[0].clone(),
                    n => format!("py_cat_n({n}, {})", v.join(", ")),
                }
            }
            E::Name(n) => {
                if n == "__name__" {
                    return "\"__main__\"".into();
                }
                if let Some((m, x)) = self.info.from_names.get(n).cloned() {
                    return self.lib_attr(&m, &x, line);
                }
                self.id(n)
            }
            E::List(v) | E::Tuple(v) => {
                let et = Self::elem_ty(&e.ty);
                let _ = self.cty(&et, line, "lista");
                let d = self.desc(&et);
                let items: Vec<String> = v.iter().map(|x| self.boxed(x, &et)).collect();
                if items.is_empty() {
                    format!("py_list_new({d})")
                } else {
                    format!("py_list_of({d}, {}, {})", items.len(), items.join(", "))
                }
            }
            E::Dict(v) => {
                let (kt, vt) = match &e.ty {
                    Ty::Dict(k, val) => ((**k).clone(), (**val).clone()),
                    _ => (Ty::Unknown, Ty::Unknown),
                };
                let _ = self.cty(&e.ty, line, "dizionario");
                let a = self.desc(&kt);
                let b = self.desc(&vt);
                let mut s = format!("py_dict_new({a}, {b})");
                for (k, val) in v {
                    let ks = self.boxed(k, &kt);
                    let vs = self.boxed(val, &vt);
                    s = format!("py_dict_with({s}, {ks}, {vs})");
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
                    self.err(line, "«and»/«or» tra valori che non sono True/False: in C non danno un valore; scrivi la condizione con un confronto");
                    "false".into()
                }
            }
            E::Un(op, a) => match op {
                UnOp::Not => {
                    let s = self.truthy(a);
                    format!("!{s}")
                }
                UnOp::Neg => {
                    let s = self.expr(a);
                    format!("(-{s})")
                }
                UnOp::Pos => self.expr(a),
                UnOp::Inv => {
                    let s = self.expr(a);
                    format!("(~{s})")
                }
            },
            E::IfExp(a, c, b) => {
                let cs = self.truthy(c);
                let x = self.coerce(a, &e.ty);
                let y = self.coerce(b, &e.ty);
                format!("({cs} ? {x} : {y})")
            }
            E::Attr(o, n) => {
                if let E::Name(m) = &o.k {
                    if let Some(module) = self.info.modules.get(m).cloned() {
                        return self.lib_attr(&module, n, line);
                    }
                }
                if let Ty::Obj(c) = &o.ty {
                    if self.is_exc(c) {
                        self.err(line, format!("attributo «{n}» di un'eccezione: in C non ancora convertibile"));
                        return "0".into();
                    }
                }
                let s = self.expr(o);
                let f = self.id(n);
                if s == "self" {
                    format!("self->{f}")
                } else {
                    let ct = self.cty(&o.ty, line, "oggetto");
                    format!("(({ct})py_nn({s}))->{f}")
                }
            }
            E::Index(o, i) => {
                let s = self.expr(o);
                match &o.ty {
                    Ty::Dict(k, v) => {
                        let (kk, vv) = ((**k).clone(), (**v).clone());
                        let ks = self.boxed(i, &kk);
                        self.unbox(&format!("py_dict_get({s}, {ks})"), &vv)
                    }
                    Ty::Str => {
                        let ix = self.expr(i);
                        format!("py_char_at({s}, {ix})")
                    }
                    Ty::List(et) => {
                        let et = (**et).clone();
                        let ix = self.expr(i);
                        self.unbox(&format!("py_list_get({s}, {ix})"), &et)
                    }
                    _ => {
                        self.err(line, "indice su un valore che non è una lista, un testo o un dizionario: non convertibile in C");
                        "0".into()
                    }
                }
            }
            E::Slice(o, a, b) => {
                let s = self.expr(o);
                let a = a.as_ref().map(|x| self.expr(x)).unwrap_or_else(|| "0".into());
                let b = b.as_ref().map(|x| self.expr(x)).unwrap_or_else(|| "INT64_MAX".into());
                if o.ty == Ty::Str {
                    format!("py_str_slice({s}, {a}, {b})")
                } else {
                    format!("py_list_slice({s}, {a}, {b})")
                }
            }
            E::ListComp(el, var, it, cond) => {
                let src = self.iterable(it);
                let elt = el.ty.clone();
                let _ = self.cty(&elt, line, "elemento della lista");
                let d = self.desc(&elt);
                let vt = Self::elem_ty(&it.ty);
                let vt = if matches!(&it.k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "range")) { Ty::Int } else { vt };
                let vct = self.cty(&vt, line, "variabile della comprensione");
                let n = self.tmp + 1;
                self.tmp += 1;
                let v = format!("{}_c{n}", self.id(var));
                self.renames.push((var.clone(), v.clone()));
                let body = self.boxed(el, &elt);
                let filt = cond.as_ref().map(|c| self.truthy(c));
                self.renames.pop();
                let get = self.unbox(&format!("s_c{n}->a[k_c{n}]"), &vt);
                let add = match filt {
                    Some(c) => format!("if ({c}) py_list_append(r_c{n}, {body});"),
                    None => format!("py_list_append(r_c{n}, {body});"),
                };
                format!("({{ List *r_c{n} = py_list_new({d}); List *s_c{n} = {src}; for (int64_t k_c{n} = 0; k_c{n} < s_c{n}->n; k_c{n}++) {{ {vct} {v} = {get}; {add} }} r_c{n}; }})")
            }
            E::Call(f, args, kw) => self.call(f, args, kw, line, &e.ty),
        }
    }

    fn lib_attr(&mut self, m: &str, x: &str, line: usize) -> String {
        match (m, x) {
            ("math", "pi") => "3.141592653589793".into(),
            ("math", "e") => "2.718281828459045".into(),
            ("math", "inf") => "INFINITY".into(),
            _ => {
                self.err(line, format!("«{m}.{x}» usato come valore: non convertibile"));
                "0".into()
            }
        }
    }

    fn lib_call(&mut self, m: &str, x: &str, args: &[Expr], line: usize) -> String {
        let f: Vec<String> = args.iter().map(|a| self.num(a, true)).collect();
        let i: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
        let fj = f.join(", ");
        match (m, x) {
            ("math", "sqrt") => format!("py_sqrt({fj})"),
            ("math", "floor") => format!("(int64_t)floor({fj})"),
            ("math", "ceil") => format!("(int64_t)ceil({fj})"),
            ("math", "fabs") => format!("fabs({fj})"),
            ("math", "pow") => format!("pow({fj})"),
            ("math", "hypot") => format!("hypot({fj})"),
            ("math", "sin" | "cos" | "tan" | "exp" | "log10") => format!("{x}({fj})"),
            ("math", "log") if f.len() == 2 => format!("(py_log({}) / py_log({}))", f[0], f[1]),
            ("math", "log") => format!("py_log({fj})"),
            ("math", "gcd") => format!("py_gcd({})", i.join(", ")),
            ("math", "isqrt") => format!("(int64_t)sqrt({fj})"),
            ("random", "randint") => {
                self.change("random.randint → generatore di numeri casuali nel supporto (numeri diversi da quelli di Python)");
                format!("py_randint({})", i.join(", "))
            }
            ("random", "random") => "py_random()".into(),
            ("random", "choice") => {
                let et = Self::elem_ty(&args[0].ty);
                self.unbox(&format!("py_choice({})", i[0]), &et)
            }
            ("random", "seed") => {
                self.warn(line, "random.seed(): C usa un generatore diverso da Python, quindi i numeri casuali sono diversi anche con lo stesso seme");
                format!("py_seed({})", i.join(", "))
            }
            ("sys", "exit") => format!("py_exit({})", if i.is_empty() { "0".into() } else { i[0].clone() }),
            _ => {
                self.err(line, format!("«{m}.{x}»: non convertibile"));
                "0".into()
            }
        }
    }

    fn bin(&mut self, op: BinOp, a: &Expr, b: &Expr, line: usize, ty: &Ty) -> String {
        let ints = matches!((&a.ty, &b.ty), (Ty::Int, Ty::Int));
        let float = *ty == Ty::Float || a.ty == Ty::Float || b.ty == Ty::Float;
        match op {
            BinOp::Add => match (&a.ty, &b.ty) {
                (Ty::List(_), _) => {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("py_concat({x}, {y})")
                }
                (Ty::Str, _) => {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    format!("py_cat({x}, {y})")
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
                    let s = self.expr(s);
                    let n = self.expr(n);
                    format!("py_repeat({s}, {n})")
                }
                (Ty::List(_), _) | (_, Ty::List(_)) => {
                    let (l, n) = if matches!(a.ty, Ty::List(_)) { (a, b) } else { (b, a) };
                    let l = self.expr(l);
                    let n = self.expr(n);
                    format!("py_repeat_list({l}, {n})")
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
                    format!("pow({x}, {y})")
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
        let num = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Bool);
        let float = a.ty == Ty::Float || b.ty == Ty::Float;
        match op {
            CmpOp::Eq | CmpOp::Ne | CmpOp::Is | CmpOp::IsNot => {
                let neg = matches!(op, CmpOp::Ne | CmpOp::IsNot);
                if matches!(b.k, E::None) || matches!(a.k, E::None) {
                    let x = if matches!(a.k, E::None) { b } else { a };
                    if matches!(&x.ty, Ty::Obj(c) if !self.is_exc(c)) {
                        let s = self.expr(x);
                        return format!("(({s}) {} NULL)", if neg { "!=" } else { "==" });
                    }
                    self.err(a.line, "confronto con None: in C non ancora convertibile");
                    return "false".into();
                }
                if num(&a.ty) && num(&b.ty) {
                    let x = self.num(a, float);
                    let y = self.num(b, float);
                    return format!("({x} {} {y})", if neg { "!=" } else { "==" });
                }
                if a.ty == Ty::Str && b.ty == Ty::Str {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    return format!("{}py_streq({x}, {y})", if neg { "!" } else { "" });
                }
                if matches!(op, CmpOp::Is | CmpOp::IsNot) || matches!(a.ty, Ty::Obj(_)) {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    return format!("({x} {} {y})", if neg { "!=" } else { "==" });
                }
                let t = a.ty.clone();
                let d = self.desc(&t);
                let x = self.boxed(a, &t);
                let y = self.boxed(b, &t);
                format!("{}py_eq({d}, {x}, {y})", if neg { "!" } else { "" })
            }
            CmpOp::In | CmpOp::NotIn => {
                let neg = if op == CmpOp::NotIn { "!" } else { "" };
                let ys = self.expr(b);
                match &b.ty {
                    Ty::Dict(k, _) => {
                        let kk = (**k).clone();
                        let x = self.boxed(a, &kk);
                        format!("{neg}py_dict_has({ys}, {x})")
                    }
                    Ty::Str => {
                        let x = self.expr(a);
                        format!("{neg}py_contains({ys}, {x})")
                    }
                    _ => {
                        let et = Self::elem_ty(&b.ty);
                        let x = self.boxed(a, &et);
                        format!("{neg}py_list_contains({ys}, {x})")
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
                if a.ty == Ty::Str && b.ty == Ty::Str {
                    let x = self.expr(a);
                    let y = self.expr(b);
                    return format!("(strcmp({x}, {y}) {o} 0)");
                }
                if !num(&a.ty) || !num(&b.ty) || a.ty == Ty::Bool {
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
                self.warn(b.line, "confronto a catena con un'espressione al centro: in C viene calcolata due volte");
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

    fn args_for(&mut self, class: Option<&str>, name: &str, args: &[Expr], kw: &[(String, Expr)]) -> Vec<String> {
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
        a
    }

    fn exc_new(&mut self, name: &str, args: &[Expr]) -> String {
        let msg = args.first().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
        format!("py_exc_new({}, {msg})", c_str(name))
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
                        return "0".into();
                    };
                    let mut a = vec!["self".to_string()];
                    a.extend(self.args_for(Some(&base), m, args, kw));
                    let ci = self.id(&imp);
                    let mm = self.mname(m);
                    return format!("{ci}__{mm}({})", a.join(", "));
                }
            }
            if let Ty::Obj(c) = &o.ty {
                let c = c.clone();
                if self.is_exc(&c) {
                    self.err(line, format!("metodo «{m}» di un'eccezione: in C non ancora convertibile"));
                    return "0".into();
                }
                let s = self.expr(o);
                let mut a = vec![s];
                a.extend(self.args_for(Some(&c), m, args, kw));
                let r = self.root(&c);
                let r = self.id(&r);
                let mm = self.mname(m);
                return format!("{r}_{mm}({})", a.join(", "));
            }
            return self.method(o, m, args, kw, line);
        }
        let E::Name(name) = &f.k else {
            self.err(line, "chiamata di un valore che non è una funzione: non convertibile");
            return "0".into();
        };
        if self.info.funcs.contains_key(name) {
            let a = self.args_for(None, name, args, kw);
            let n = self.id(name);
            return format!("{n}({})", a.join(", "));
        }
        if self.info.classes.contains_key(name) {
            if self.is_exc(name) {
                return self.exc_new(name, args);
            }
            let a = self.args_for(Some(name), "__init__", args, kw);
            let n = self.id(name);
            return format!("{n}_new({})", a.join(", "));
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
                        let ct = if x.ty == Ty::None { "int".to_string() } else { self.cty(&x.ty, line, "valore") };
                        if x.ty == Ty::None {
                            self.line(format!("{val};"));
                            v.push("\"None\"".to_string());
                            continue;
                        }
                        self.line(format!("{ct} {t} = {val};"));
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
                    0 => "\"\"".to_string(),
                    1 => parts[0].clone(),
                    n => format!("py_join_n({}, {n}, {})", sep.unwrap_or_else(|| "\" \"".into()), parts.join(", ")),
                };
                match end {
                    Some(en) => format!("py_print(py_cat({body}, {en}))"),
                    None => format!("py_println({body})"),
                }
            }
            "input" => {
                let p = args.first().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
                format!("py_input({p})")
            }
            "len" => {
                let s = self.expr(&args[0]);
                match t0 {
                    Ty::Str => format!("py_len({s})"),
                    Ty::Dict(..) => format!("py_dict_len({s})"),
                    _ => format!("py_list_len({s})"),
                }
            }
            "int" => {
                let s = self.expr(&args[0]);
                match &t0 {
                    Ty::Int => s,
                    Ty::Float | Ty::Bool => format!("(int64_t)({s})"),
                    _ => format!("py_int({s})"),
                }
            }
            "float" => {
                let s = self.expr(&args[0]);
                match &t0 {
                    Ty::Int => format!("(double)({s})"),
                    Ty::Float => s,
                    _ => format!("py_float({s})"),
                }
            }
            "str" => self.py_str(&args[0]),
            "repr" => {
                let d = self.desc(&t0);
                let b = self.boxed(&args[0], &t0);
                format!("py_repr({d}, {b})")
            }
            "bool" => self.truthy(&args[0]),
            "abs" => {
                let s = self.expr(&args[0]);
                if t0 == Ty::Int { format!("py_abs_i({s})") } else { format!("fabs({s})") }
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
                    let et = if matches!(&args[0].k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "range")) { Ty::Int } else { Self::elem_ty(&t0) };
                    let src = self.iterable(&args[0]);
                    self.unbox(&format!("py_{name}({src})"), &et)
                } else {
                    if matches!(ty, Ty::Mixed) {
                        self.err(line, format!("{name}() tra interi e decimali: in Python il tipo del risultato dipende dal valore, in C no; converti prima con float()"));
                    }
                    let t = if *ty == Ty::Float { Ty::Float } else { ty.clone() };
                    let d = self.desc(&t);
                    let a: Vec<String> = args.iter().map(|x| self.boxed(x, &t)).collect();
                    self.unbox(&format!("py_{name}(py_list_of({d}, {}, {}))", a.len(), a.join(", ")), &t)
                }
            }
            "sum" => {
                let s = self.expr(&args[0]);
                if Self::elem_ty(&t0) == Ty::Float { format!("py_sum_f({s})") } else { format!("py_sum_i({s})") }
            }
            "range" => self.range_call(args),
            "sorted" | "reversed" => {
                let src = self.iterable(&args[0]);
                if name == "reversed" {
                    return format!("py_reversed({src})");
                }
                let rev = kw.iter().find(|k| k.0 == "reverse").map(|k| self.expr(&k.1)).unwrap_or_else(|| "false".into());
                format!("py_sorted({src}, {rev})")
            }
            "list" => {
                if args.is_empty() {
                    let et = Self::elem_ty(ty);
                    let d = self.desc(&et);
                    format!("py_list_new({d})")
                } else {
                    let src = self.iterable(&args[0]);
                    if matches!(args[0].ty, Ty::List(_)) { format!("py_list_copy({src})") } else { src }
                }
            }
            "dict" => {
                let (k, v) = match ty {
                    Ty::Dict(k, v) => ((**k).clone(), (**v).clone()),
                    _ => (Ty::Unknown, Ty::Unknown),
                };
                let _ = self.cty(ty, line, "dizionario");
                let a = self.desc(&k);
                let b = self.desc(&v);
                format!("py_dict_new({a}, {b})")
            }
            "ord" => {
                let s = self.expr(&args[0]);
                format!("py_ord({s})")
            }
            "chr" => {
                let s = self.expr(&args[0]);
                format!("py_chr({s})")
            }
            "pow" => {
                if *ty == Ty::Int {
                    let x = self.expr(&args[0]);
                    let y = self.expr(&args[1]);
                    format!("py_ipow({x}, {y})")
                } else {
                    let x = self.num(&args[0], true);
                    let y = self.num(&args[1], true);
                    format!("pow({x}, {y})")
                }
            }
            _ => {
                self.err(line, format!("funzione «{name}()»: non convertibile in C"));
                "0".into()
            }
        }
    }

    fn method(&mut self, o: &Expr, m: &str, args: &[Expr], kw: &[(String, Expr)], line: usize) -> String {
        let s = self.expr(o);
        let (kt, et) = match &o.ty {
            Ty::List(e) => (Ty::Int, (**e).clone()),
            Ty::Dict(k, v) => ((**k).clone(), (**v).clone()),
            _ => (Ty::Unknown, Ty::Unknown),
        };
        let raw: Vec<String> = args.iter().map(|x| self.expr(x)).collect();
        let a0 = raw.first().cloned().unwrap_or_default();
        match (&o.ty, m) {
            (Ty::Str, "upper") => format!("py_upper({s})"),
            (Ty::Str, "lower") => format!("py_lower({s})"),
            (Ty::Str, "strip" | "lstrip" | "rstrip") => {
                let how = match m {
                    "lstrip" => 1,
                    "rstrip" => 2,
                    _ => 0,
                };
                format!("py_strip({s}, {}, {how})", if raw.is_empty() { "NULL" } else { &a0 })
            }
            (Ty::Str, "replace") => format!("py_replace({s}, {a0}, {})", raw[1]),
            (Ty::Str, "split") if raw.is_empty() => format!("py_split({s})"),
            (Ty::Str, "split") => format!("py_split_sep({s}, {a0})"),
            (Ty::Str, "join") => {
                let src = self.iterable(&args[0]);
                format!("py_join({s}, {src})")
            }
            (Ty::Str, "find") => format!("py_find({s}, {a0})"),
            (Ty::Str, "index") => format!("py_sindex({s}, {a0})"),
            (Ty::Str, "count") => format!("py_count({s}, {a0})"),
            (Ty::Str, "startswith") => format!("py_startswith({s}, {a0})"),
            (Ty::Str, "endswith") => format!("py_endswith({s}, {a0})"),
            (Ty::Str, "isdigit" | "isalpha" | "isspace" | "isupper" | "islower" | "title" | "capitalize") => format!("py_{m}({s})"),
            (Ty::Str, "zfill" | "ljust" | "rjust" | "center") => format!("py_{m}({s}, {a0})"),
            (Ty::List(_), "append") => {
                let v = self.boxed(&args[0], &et);
                format!("py_list_append({s}, {v})")
            }
            (Ty::List(_), "extend") => format!("py_list_extend({s}, {a0})"),
            (Ty::List(_), "insert") => {
                let v = self.boxed(&args[1], &et);
                format!("py_list_insert({s}, {a0}, {v})")
            }
            (Ty::List(_), "pop") => {
                let i = if raw.is_empty() { "-1".to_string() } else { a0 };
                self.unbox(&format!("py_list_pop({s}, {i})"), &et)
            }
            (Ty::List(_), "remove" | "index" | "count") => {
                let v = self.boxed(&args[0], &et);
                format!("py_list_{m}({s}, {v})")
            }
            (Ty::List(_), "clear" | "reverse" | "copy") => format!("py_list_{m}({s})"),
            (Ty::List(_), "sort") => {
                let rev = kw.iter().find(|k| k.0 == "reverse").map(|k| self.expr(&k.1)).unwrap_or_else(|| "false".into());
                format!("py_sort({s}, {rev})")
            }
            (Ty::Dict(..), "get") if args.len() == 1 => {
                self.warn(line, "d.get(chiave) senza valore predefinito: se la chiave manca Python dà None, in C il programma si ferma con KeyError");
                let k = self.boxed(&args[0], &kt);
                self.unbox(&format!("py_dict_get({s}, {k})"), &et)
            }
            (Ty::Dict(..), "get") => {
                let k = self.boxed(&args[0], &kt);
                let d = self.boxed(&args[1], &et);
                self.unbox(&format!("py_dict_get_or({s}, {k}, {d})"), &et)
            }
            (Ty::Dict(..), "keys" | "values" | "clear") => format!("py_dict_{m}({s})"),
            (Ty::Dict(..), "pop") => {
                let k = self.boxed(&args[0], &kt);
                self.unbox(&format!("py_dict_pop({s}, {k})"), &et)
            }
            (Ty::Dict(..), "update") => format!("py_dict_update({s}, {a0})"),
            _ => {
                self.err(line, format!("metodo «.{m}()» su {}: non convertibile in C", o.ty.name()));
                "0".into()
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
            Target::Name(n) => {
                let id = self.id(n);
                self.line(format!("{id} = {val};"));
            }
            Target::Attr(o, f) => {
                let s = self.expr(o);
                let f = self.id(f);
                if s == "self" {
                    self.line(format!("self->{f} = {val};"));
                } else {
                    let ct = self.cty(&o.ty, line, "oggetto");
                    self.line(format!("(({ct})py_nn({s}))->{f} = {val};"));
                }
            }
            Target::Index(o, i) => {
                let s = self.expr(o);
                match &o.ty {
                    Ty::Dict(k, v) => {
                        let (kk, vv) = ((**k).clone(), (**v).clone());
                        let ks = self.boxed(i, &kk);
                        let b = self.boxv(&val, &vv);
                        self.line(format!("py_dict_set({s}, {ks}, {b});"));
                    }
                    Ty::List(e) => {
                        let e = (**e).clone();
                        let ix = self.expr(i);
                        let b = self.boxv(&val, &e);
                        self.line(format!("py_list_set({s}, {ix}, {b});"));
                    }
                    _ => self.err(line, "assegnazione con indice su un valore che non è una lista o un dizionario: non convertibile in C"),
                }
            }
            Target::Tuple(_) => self.err(line, "assegnazione multipla da una lista: in C scrivila una variabile per volta"),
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

    fn frame_label(f: &mut Frame) -> String {
        if f.handler {
            f.used_h = true;
            format!("h{}_", f.n)
        } else {
            f.used_o = true;
            format!("o{}_", f.n)
        }
    }
    /// break (1) e continue (2): dentro un try (fuori dai suoi cicli) passano con un codice
    fn jump(&mut self, code: u8) {
        let kw = if code == 1 { "break;" } else { "continue;" };
        match self.frames.last_mut() {
            Some(f) if f.loops == 0 => {
                f.codes |= 1 << code;
                let l = Self::frame_label(f);
                let n = f.n;
                self.line(format!("{{ c{n}_ = {code}; goto {l}; }}"));
            }
            _ => self.line(kw),
        }
    }
    fn ret(&mut self, val: Option<String>) {
        match self.frames.last_mut() {
            Some(f) => {
                f.codes |= 1 << 3;
                let l = Self::frame_label(f);
                let n = f.n;
                match val {
                    Some(v) => self.line(format!("{{ r_ = {v}; c{n}_ = 3; goto {l}; }}")),
                    None => self.line(format!("{{ c{n}_ = 3; goto {l}; }}")),
                }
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
                    if e.ty == Ty::None {
                        self.line(format!("{x};"));
                    } else {
                        self.line(format!("(void)({x});"));
                    }
                }
                self.comment(&s.comment);
            }
            S::Assign(t, v, _) => {
                if let (Target::Tuple(ts), E::Tuple(vs)) = (t, &v.k) {
                    if ts.len() == vs.len() {
                        // a, b = b, a: prima tutti i valori, poi le assegnazioni
                        let mut tmps = Vec::new();
                        for (x, y) in ts.iter().zip(vs.iter()) {
                            let w = self.target_ty(x);
                            let val = self.coerce(y, &w);
                            let ct = self.cty(&w, line, "valore");
                            let tv = self.tmpv();
                            self.line(format!("{ct} {tv} = {val};"));
                            tmps.push(tv);
                        }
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
                    self.err(line, "una variabile intera diventa decimale: in C una variabile ha un solo tipo; inizializzala con un decimale (per esempio 0.0)");
                }
                let simple = matches!(t, Target::Name(_) | Target::Attr(..))
                    && matches!(op, BinOp::Add | BinOp::Sub)
                    && cur.ty.is_num()
                    && v.ty.is_num()
                    && !(cur.ty == Ty::Int && v.ty == Ty::Float);
                if simple {
                    let lhs = self.expr(&cur);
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
                        self.line(format!("if ({cs}) {{"));
                    } else {
                        self.line(format!("}} else if ({cs}) {{"));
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
                    self.line("while (1) {");
                } else {
                    let cs = self.truthy(c);
                    self.line(format!("while ({cs}) {{"));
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
                    Some(c) => self.line(format!("py_throw({c});")),
                    None => self.err(line, "«raise» senza eccezione fuori da un except"),
                },
            },
            S::Try(b, hs, fin) => self.try_stmt(b, hs, fin),
            S::Assert(c, m) => {
                let cs = self.truthy(c);
                let msg = m.as_ref().map(|x| self.py_str(x)).unwrap_or_else(|| "\"\"".into());
                self.line(format!("if (!{cs}) py_throw(py_exc_new(\"AssertionError\", {msg}));"));
            }
        }
    }

    /// try/except/finally con setjmp: un errore torna al setjmp; break, continue e return
    /// impostano il codice cN_ e saltano alla fine del blocco con goto
    fn try_stmt(&mut self, b: &[Stmt], hs: &[Handler], fin: &[Stmt]) {
        self.tries += 1;
        let n = self.tries;
        self.line("{");
        self.ind += 1;
        let c_line = self.out.len();
        self.line(format!("volatile int c{n}_ = 0;"));
        self.line(format!("PyExc *volatile x{n}_ = NULL;"));
        self.line(format!("PyTry j{n}_;"));
        self.line(format!("j{n}_.prev = py_tries;"));
        self.line(format!("py_tries = &j{n}_;"));
        self.line(format!("if (setjmp(j{n}_.jb) == 0) {{"));
        self.frames.push(Frame { loops: 0, codes: 0, n, handler: false, used_o: false, used_h: false });
        self.block(b);
        self.line("} else {");
        self.line(format!("    x{n}_ = py_exc_cur;"));
        self.line("}");
        let used_o = self.frames.last().is_some_and(|f| f.used_o);
        self.line(format!("{}py_tries = j{n}_.prev;", if used_o { format!("o{n}_: ") } else { String::new() }));
        if !hs.is_empty() {
            if let Some(f) = self.frames.last_mut() {
                f.handler = true;
            }
            self.line(format!("if (x{n}_) {{"));
            self.ind += 1;
            self.line(format!("PyExc *volatile e{n}_ = x{n}_;"));
            self.line(format!("PyTry k{n}_;"));
            self.line(format!("k{n}_.prev = py_tries;"));
            self.line(format!("py_tries = &k{n}_;"));
            self.line(format!("if (setjmp(k{n}_.jb) == 0) {{"));
            self.ind += 1;
            let prev = self.cur_exc.replace(format!("e{n}_"));
            let mut first = true;
            for h in hs {
                let cond = match &h.kind {
                    None => None,
                    Some(k) if k == "Exception" => None,
                    Some(k) => Some(format!("py_is(e{n}_, {})", c_str(k))),
                };
                match (&cond, first) {
                    (Some(c), true) => self.line(format!("if ({c}) {{")),
                    (Some(c), false) => self.line(format!("}} else if ({c}) {{")),
                    (None, true) => self.line("{"),
                    (None, false) => self.line("} else {"),
                }
                let catch_all = cond.is_none();
                self.ind += 1;
                self.line(format!("x{n}_ = NULL;"));
                if let Some(v) = &h.var {
                    let id = self.id(v);
                    self.line(format!("{id} = e{n}_;"));
                }
                for st in &h.body {
                    self.stmt(st);
                }
                self.ind -= 1;
                first = false;
                if catch_all {
                    break;
                }
            }
            self.line("}");
            self.cur_exc = prev;
            self.ind -= 1;
            self.line("} else {");
            self.line(format!("    x{n}_ = py_exc_cur;"));
            self.line("}");
            let used_h = self.frames.last().is_some_and(|f| f.used_h);
            self.line(format!("{}py_tries = k{n}_.prev;", if used_h { format!("h{n}_: ") } else { String::new() }));
            self.ind -= 1;
            self.line("}");
        }
        let fr = self.frames.pop().unwrap_or(Frame { loops: 0, codes: 0, n, handler: false, used_o: false, used_h: false });
        if fr.codes == 0 {
            self.out[c_line] = "\u{0}".into();
        }
        // finally: dopo il try e gli except, sempre
        for s in fin {
            self.stmt(s);
        }
        self.line(format!("if (x{n}_) py_throw(x{n}_);"));
        for code in [1u8, 2, 3] {
            if fr.codes & (1 << code) == 0 {
                continue;
            }
            self.line(format!("if (c{n}_ == {code}) {{"));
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
        self.ind -= 1;
        self.line("}");
    }

    fn set_loop_var(&mut self, n: &str, val: String) {
        if n == "_" {
            return;
        }
        let id = self.id(n);
        self.line(format!("    {id} = {val};"));
    }

    fn for_loop(&mut self, vars: &[String], it: &Expr, b: &[Stmt], line: usize) {
        if let E::Call(f, a, _) = &it.k {
            if matches!(&f.k, E::Name(n) if n == "range") && vars.len() == 1 {
                let (start, end, step) = self.range_args(a);
                if let Ok(st) = step.trim_matches(|c| c == '(' || c == ')').replace(' ', "").parse::<i64>() {
                    if st == 0 {
                        self.err(line, "range() con passo zero");
                        return;
                    }
                    let lv = self.tmpv();
                    let en = self.tmpv();
                    let cmp = if st < 0 { ">" } else { "<" };
                    self.line(format!("for (int64_t {lv} = {start}, {en} = {end}; {lv} {cmp} {en}; {lv} += {st}) {{"));
                    self.set_loop_var(&vars[0], lv);
                    self.loop_body(b);
                    self.line("}");
                    return;
                }
            }
        }
        let is_enum = matches!(&it.k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "enumerate"));
        let is_items = matches!(&it.k, E::Call(f, a, _) if a.is_empty() && matches!(&f.k, E::Attr(_, m) if m == "items"));
        let k = self.tmpv();
        let s = self.tmpv();
        if is_items && vars.len() == 2 {
            let E::Call(f, _, _) = &it.k else { return };
            let E::Attr(o, _) = &f.k else { return };
            let (kt, vt) = match &o.ty {
                Ty::Dict(a, b) => ((**a).clone(), (**b).clone()),
                _ => (Ty::Unknown, Ty::Unknown),
            };
            let src = self.expr(o);
            let d = self.tmpv();
            self.line(format!("{{ Dict *{d} = {src}; List *{s} = py_dict_keys({d}); for (int64_t {k} = 0; {k} < {s}->n; {k}++) {{"));
            let kv = self.unbox(&format!("{s}->a[{k}]"), &kt);
            let vv = self.unbox(&format!("py_dict_get({d}, {s}->a[{k}])"), &vt);
            self.set_loop_var(&vars[0], kv);
            self.set_loop_var(&vars[1], vv);
            self.loop_body(b);
            self.line("} }");
            return;
        }
        if is_enum && vars.len() == 2 {
            let E::Call(_, a, _) = &it.k else { return };
            let et = Self::elem_ty(&a[0].ty);
            let src = self.iterable(&a[0]);
            self.line(format!("{{ List *{s} = {src}; for (int64_t {k} = 0; {k} < {s}->n; {k}++) {{"));
            let xv = self.unbox(&format!("{s}->a[{k}]"), &et);
            self.set_loop_var(&vars[0], k.clone());
            self.set_loop_var(&vars[1], xv);
            self.loop_body(b);
            self.line("} }");
            return;
        }
        if is_enum || is_items {
            self.err(line, "enumerate()/items() con una sola variabile: in C non ancora convertibile");
            return;
        }
        let et = if matches!(&it.k, E::Call(f, _, _) if matches!(&f.k, E::Name(n) if n == "range")) { Ty::Int } else { Self::elem_ty(&it.ty) };
        let src = self.iterable(it);
        // come Python: la lista si scorre mentre cambia (gli elementi aggiunti vengono visitati)
        self.line(format!("{{ List *{s} = {src}; for (int64_t {k} = 0; {k} < {s}->n; {k}++) {{"));
        let xv = self.unbox(&format!("{s}->a[{k}]"), &et);
        if vars.len() == 1 {
            self.set_loop_var(&vars[0], xv);
        } else {
            let it2 = Self::elem_ty(&et);
            let lst = xv;
            for (i, v) in vars.iter().enumerate() {
                let g = self.unbox(&format!("py_list_get({lst}, {i})"), &it2);
                self.set_loop_var(v, g);
            }
        }
        self.loop_body(b);
        self.line("} }");
    }

    /// variabili locali della funzione (tutte all'inizio, come valgono in Python)
    fn declare_locals(&mut self, scope: &str, skip: &[String], line: usize, body: &[Stmt], vol: bool) {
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
            let ct = self.cty(&t, line, &format!("la variabile «{n}»"));
            let id = self.id(&n);
            let v = if vol { " volatile" } else { "" };
            self.line(format!("{ct}{v} {id} = 0;"));
        }
    }

    fn sig(&mut self, f: &Func, skip: usize, suffix: &str) -> (Vec<(String, String)>, String) {
        let mut ps = Vec::new();
        for (i, (p, _, _)) in f.params.iter().enumerate().skip(skip) {
            let t = f.ptys.get(i).cloned().unwrap_or(Ty::Unknown);
            let ct = self.cty(&t, f.line, &format!("il parametro «{p}» di «{}»", f.name));
            let id = self.id(p);
            ps.push((ct, format!("{id}{suffix}")));
        }
        let ret = if f.name == "__init__" { Ty::None } else { f.ret.clone() };
        let rt = self.cty(&ret, f.line, &format!("il valore restituito da «{}»", f.name));
        (ps, rt)
    }
    fn params_str(self_ty: Option<&str>, ps: &[(String, String)]) -> String {
        let mut v: Vec<String> = Vec::new();
        if let Some(r) = self_ty {
            v.push(format!("{r} *self"));
        }
        v.extend(ps.iter().map(|(t, n)| format!("{t} {n}")));
        if v.is_empty() { "void".into() } else { v.join(", ") }
    }

    fn func(&mut self, f: &Func, class: Option<&str>) {
        let saved = (self.scope.clone(), self.tmp, self.ret.clone(), self.class.clone(), self.tries);
        self.scope = match class {
            Some(c) => format!("{c}.{}", f.name),
            None => f.name.clone(),
        };
        self.class = class.map(String::from);
        self.ret = if f.name == "__init__" { Ty::None } else { f.ret.clone() };
        self.tries = 0;
        if let (Some(d), true) = (&f.doc, self.opt.keep_comments) {
            for l in d.lines() {
                self.line(format!("// {}", l.trim()));
            }
        }
        let skip = if class.is_some() { 1 } else { 0 };
        let renamed_self = matches!((class, f.params.first()), (Some(_), Some((p0, _, _))) if p0 != "self");
        if renamed_self {
            self.renames.push((f.params[0].0.clone(), "self".into()));
        }
        let has_try = format!("{:?}", f.body).contains("Try(");
        let (ps, rt) = self.sig(f, skip, if has_try { "_a" } else { "" });
        let header = match class {
            Some(c) => {
                if f.name.starts_with("__") && f.name.ends_with("__") && f.name != "__init__" && f.name != "__str__" {
                    self.err(f.line, format!("metodo speciale «{}»: non ancora convertibile in C", f.name));
                }
                let ci = self.id(c);
                let r = self.root(c);
                let r = self.id(&r);
                let mn = self.mname(&f.name);
                format!("{rt} {ci}__{mn}({})", Self::params_str(Some(&r), &ps))
            }
            None => format!("{rt} {}({})", self.id(&f.name), Self::params_str(None, &ps)),
        };
        self.protos.push(format!("{header};"));
        self.line(format!("{header} {{"));
        self.ind += 1;
        if has_try {
            // le variabili cambiate dentro un try devono essere volatile (setjmp/longjmp)
            for (t, n) in &ps {
                let id = n.trim_end_matches("_a");
                self.line(format!("{t} volatile {id} = {n};"));
            }
        }
        let params: Vec<String> = f.params.iter().map(|p| p.0.clone()).collect();
        let scope = self.scope.clone();
        self.declare_locals(&scope, &params, f.line, &f.body, has_try);
        if self.ret != Ty::None && has_try {
            self.line(format!("{rt} volatile r_ = 0;"));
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
            self.line("py_raise(\"RuntimeError\", \"la funzione è finita senza return (in Python darebbe None)\");");
        }
        self.ind -= 1;
        self.line("}");
        self.line("");
        if renamed_self {
            self.renames.pop();
        }
        self.scope = saved.0;
        self.tmp = saved.1;
        self.ret = saved.2;
        self.class = saved.3;
        self.tries = saved.4;
    }

    /// una famiglia di classi: una struct con la classe vera e tutti gli attributi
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
                    self.err(c.line, format!("classe base «{b}»: non convertibile in C"));
                }
            }
        }
        let name = self.id(root);
        let mut fields: Vec<(String, Ty)> = Vec::new();
        for c in &classes {
            for (f, t) in &c.fields {
                match fields.iter().find(|x| &x.0 == f) {
                    Some((_, t0)) if t0 != t => {
                        self.err(c.line, format!("l'attributo «{f}» ha tipi diversi nelle classi di «{root}»: in C deve avere un solo tipo"));
                    }
                    Some(_) => {}
                    None => fields.push((f.clone(), t.clone())),
                }
            }
        }
        let mut st = vec![format!("struct {name} {{"), "    const char *cls_; // la classe vera dell'oggetto (anche una sottoclasse)".to_string()];
        for (f, t) in &fields {
            let ct = self.cty(t, classes[0].line, &format!("l'attributo «{f}»"));
            let id = self.id(f);
            st.push(format!("    {ct} {id};"));
        }
        st.push("};".into());
        self.structs.push(format!("typedef struct {name} {name};"));
        self.structs.extend(st);
        // costruttori: creano l'oggetto e chiamano __init__ (anche quello ereditato)
        for c in &classes {
            let cn = self.id(&c.name);
            let init = self.find_func(Some(&c.name), "__init__");
            let (ps, call) = match &init {
                Some(f) => {
                    let (ps, _) = self.sig(f, 1, "");
                    let call: Vec<String> = ps.iter().map(|p| p.1.clone()).collect();
                    (ps, call)
                }
                None => (Vec::new(), Vec::new()),
            };
            let header = format!("{name} *{cn}_new({})", Self::params_str(None, &ps));
            self.protos.push(format!("{header};"));
            self.line(format!("{header} {{"));
            self.line(format!("    {name} *o = py_alloc(sizeof({name}));"));
            self.line(format!("    o->cls_ = \"{}\";", c.name));
            if let Some(imp) = self.impl_of(&c.name, "__init__") {
                let ii = self.id(&imp);
                let mut a = vec!["o".to_string()];
                a.extend(call);
                self.line(format!("    {ii}__init_({});", a.join(", ")));
            }
            self.line("    return o;");
            self.line("}");
            self.line("");
        }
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
            let (ps, rt) = self.sig(&def, 1, "");
            let args: Vec<String> = std::iter::once("self".to_string()).chain(ps.iter().map(|p| p.1.clone())).collect();
            let mn = self.mname(m);
            let header = format!("{rt} {name}_{mn}({})", Self::params_str(Some(&name), &ps));
            self.protos.push(format!("{header};"));
            self.line(format!("{header} {{"));
            self.line("    py_nn(self);");
            for c in &classes {
                if let Some(imp) = self.impl_of(&c.name, m) {
                    let ii = self.id(&imp);
                    let r = if rt == "void" { "" } else { "return " };
                    self.line(format!("    if (!strcmp(self->cls_, \"{}\")) {{ {r}{ii}__{mn}({}); return; }}", c.name, args.join(", ")).replace("; return; }", if rt == "void" { "; return; }" } else { "; }" }));
                }
            }
            self.line(format!("    py_throw(py_exc_new(\"AttributeError\", py_cat_n(3, \"'\", self->cls_, \"' object has no attribute '{m}'\")));"));
            self.line("}");
            self.line("");
        }
        // testo dell'oggetto (str/print): __str__ se c'è, altrimenti il nome della classe
        let header = format!("char *{name}__pystr(void *p)");
        self.protos.push(format!("{header};"));
        self.line(format!("{header} {{"));
        self.line(format!("    {name} *o = p;"));
        self.line("    if (!o) return \"None\";");
        if names.iter().any(|m| m == "__str__") {
            self.line(format!("    if ({}) return {name}_str_(o);", classes.iter().filter(|c| self.has_method(&c.name, "__str__")).map(|c| format!("!strcmp(o->cls_, \"{}\")", c.name)).collect::<Vec<_>>().join(" || ")));
        }
        self.line("    return py_cat_n(3, \"<__main__.\", o->cls_, \" object>\");");
        self.line("}");
        self.line("");
        if classes.len() > 1 {
            self.change(format!("«{root}» e le sue sottoclassi sono in C una sola struct «{name}» che ricorda la classe vera di ogni oggetto: i metodi ridefiniti funzionano come in Python"));
        }
    }

    /// Tutto il file: dichiarazioni del supporto, tipi, variabili, funzioni, main, supporto.
    pub fn module(mut self, m: &Module) -> (String, Vec<Diag>, Vec<String>) {
        self.module_body = m.body.clone();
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
                    self.err(c.line, format!("eccezione «{}» con attributi o metodi: in C non ancora convertibile (vanno bene le eccezioni con solo «pass»)", c.name));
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
        self.line("int main(void) {");
        self.ind += 1;
        self.line("py_init();");
        let excs: BTreeSet<(String, String)> = self.info.classes.iter().filter(|(_, ci)| ci.is_exc).map(|(k, ci)| (k.clone(), ci.base.clone().unwrap_or_else(|| "Exception".into()))).collect();
        for (k, b) in excs {
            self.line(format!("py_add_exc({}, {});", c_str(&k), c_str(&b)));
        }
        self.scope = String::new();
        self.tries = 1000;
        for s in &m.body {
            if matches!(s.k, S::Def(_) | S::Class(_)) {
                continue;
            }
            self.stmt(s);
        }
        self.line("py_flush();");
        self.line("return 0;");
        self.ind -= 1;
        self.line("}");
        // variabili del programma: globali, così le funzioni le vedono come in Python
        let globals: Vec<(String, Ty)> = self.info.scopes.get("").map(|s| s.iter().map(|(k, v)| (k.clone(), v.clone())).collect()).unwrap_or_default();
        let mut gl = Vec::new();
        for (n, t) in globals {
            if self.info.funcs.contains_key(&n) || self.info.classes.contains_key(&n) || self.info.modules.contains_key(&n) || self.info.from_names.contains_key(&n) {
                continue;
            }
            let ct = self.cty(&t, 0, &format!("la variabile «{n}»"));
            let id = self.id(&n);
            gl.push(format!("static {ct} {id};"));
        }
        let (head, tail) = RUNTIME.split_once("// ==== IMPLEMENTAZIONE ====\n").unwrap_or((RUNTIME, ""));
        let mut text = String::new();
        if let (Some(d), true) = (&m.doc, self.opt.keep_comments) {
            for l in d.lines() {
                text.push_str(&format!("// {}\n", l.trim()));
            }
        }
        text.push_str(head);
        text.push_str("// ---- fine delle dichiarazioni del supporto: qui comincia il programma ----\n\n");
        for l in &self.structs {
            text.push_str(l);
            text.push('\n');
        }
        if !self.structs.is_empty() {
            text.push('\n');
        }
        for p in &self.protos {
            text.push_str(p);
            text.push('\n');
        }
        if !self.protos.is_empty() {
            text.push('\n');
        }
        for (_, d) in &self.descs {
            text.push_str(d);
            text.push('\n');
        }
        for g in &gl {
            text.push_str(g);
            text.push('\n');
        }
        text.push('\n');
        let body: Vec<&String> = self.out.iter().filter(|l| l.as_str() != "\u{0}").collect();
        text.push_str(&body.iter().map(|l| l.as_str()).collect::<Vec<_>>().join("\n"));
        text.push_str("\n\n");
        text.push_str(tail);
        (text, self.diags, self.changes)
    }
}
